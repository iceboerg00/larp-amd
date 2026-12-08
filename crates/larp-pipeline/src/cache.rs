use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::Converter;

/// Identifies one conversion result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CacheKey(blake3::Hash);

impl CacheKey {
    pub fn new(converter: &dyn Converter, input: &[u8]) -> Self {
        let mut h = blake3::Hasher::new();
        h.update(converter.id().as_bytes());
        h.update(&[0]);
        h.update(&converter.version().to_le_bytes());
        h.update(input);
        CacheKey(h.finalize())
    }

    pub fn to_hex(&self) -> String {
        self.0.to_hex().to_string()
    }
}

/// Content-addressed store under the user's cache directory.
#[derive(Debug, Clone)]
pub struct Cache {
    root: PathBuf,
}

impl Cache {
    /// Opens (creating) a cache at `root`. Refuses locations inside the repo.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        larp_core::ensure_outside_repo(&root)?;
        std::fs::create_dir_all(&root).with_context(|| format!("creating {}", root.display()))?;
        Ok(Cache { root })
    }

    pub fn path_for(&self, key: &CacheKey) -> PathBuf {
        let hex = key.to_hex();
        self.root.join(&hex[..2]).join(&hex[2..])
    }

    /// Returns the cached output for `input`, converting it first if needed.
    pub fn get_or_convert(&self, converter: &dyn Converter, input: &[u8]) -> Result<PathBuf> {
        let looking = larp_tracy::zone!("cache: look up");
        let key = CacheKey::new(converter, input);
        let path = self.path_for(&key);
        let found = path.is_file();
        drop(looking);
        if found {
            tracing::trace!(converter = converter.id(), key = %key.to_hex(), "cache: hit");
            return Ok(path);
        }
        let output = converter
            .convert(input)
            .with_context(|| format!("converter {} v{}", converter.id(), converter.version()))?;
        let _zone = larp_tracy::zone!("cache: write");
        let dir = path.parent().expect("hashed path has a parent");
        std::fs::create_dir_all(dir)?;
        // Write-then-rename so readers never see partial output.
        let tmp = tempfile_in(dir);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        let written = file.write_all(&output);
        drop(file);
        if let Err(err) = written {
            let _ = std::fs::remove_file(&tmp);
            return Err(err.into());
        }
        if let Err(err) = std::fs::rename(&tmp, &path) {
            let _ = std::fs::remove_file(&tmp);
            // Another thread or process may have published the same
            // content-addressed entry concurrently (on Windows, renaming
            // over an existing or open file fails instead of replacing).
            if !path.is_file() {
                return Err(err.into());
            }
        }
        Ok(path)
    }
}

fn tempfile_in(dir: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(".tmp-{}-{n}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestConverter {
        id: &'static str,
        version: u32,
        calls: AtomicUsize,
        fail: bool,
    }

    impl Converter for TestConverter {
        fn id(&self) -> &'static str {
            self.id
        }

        fn version(&self) -> u32 {
            self.version
        }

        fn convert(&self, input: &[u8]) -> Result<Vec<u8>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail {
                anyhow::bail!("simulated conversion failure");
            }
            Ok(input.iter().map(|b| b ^ 0x5A).collect())
        }
    }

    fn temp_cache_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "larp-cache-test-{label}-{}-{n}",
            std::process::id()
        ))
    }

    #[test]
    fn cache_key_distinguishes_id_version_and_input() {
        let c1 = TestConverter { id: "a", version: 1, calls: AtomicUsize::new(0), fail: false };
        let c2 = TestConverter { id: "b", version: 1, calls: AtomicUsize::new(0), fail: false };
        let c3 = TestConverter { id: "a", version: 2, calls: AtomicUsize::new(0), fail: false };

        assert_ne!(CacheKey::new(&c1, b"same"), CacheKey::new(&c2, b"same"));
        assert_ne!(CacheKey::new(&c1, b"same"), CacheKey::new(&c3, b"same"));
        assert_ne!(CacheKey::new(&c1, b"one"), CacheKey::new(&c1, b"two"));
        assert_eq!(CacheKey::new(&c1, b"same"), CacheKey::new(&c1, b"same"));
    }

    #[test]
    fn get_or_convert_caches_and_reuses_output() {
        let dir = temp_cache_dir("hit");
        let cache = Cache::open(&dir).unwrap();
        let conv = TestConverter { id: "xor", version: 1, calls: AtomicUsize::new(0), fail: false };

        let first = cache.get_or_convert(&conv, b"hello").unwrap();
        let second = cache.get_or_convert(&conv, b"hello").unwrap();

        assert_eq!(first, second);
        assert_eq!(conv.calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            std::fs::read(&first).unwrap(),
            b"hello".iter().map(|b| b ^ 0x5A).collect::<Vec<_>>()
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_conversion_leaves_no_entry() {
        let dir = temp_cache_dir("fail");
        let cache = Cache::open(&dir).unwrap();
        let conv = TestConverter { id: "fail", version: 1, calls: AtomicUsize::new(0), fail: true };
        let key = CacheKey::new(&conv, b"bad");

        assert!(cache.get_or_convert(&conv, b"bad").is_err());
        assert!(!cache.path_for(&key).exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_writers_same_key_all_succeed() {
        let dir = temp_cache_dir("concurrent");
        let cache = Arc::new(Cache::open(&dir).unwrap());
        let conv = Arc::new(TestConverter {
            id: "race",
            version: 1,
            calls: AtomicUsize::new(0),
            fail: false,
        });
        let input = vec![0xABu8; 4096];
        let expected: Vec<u8> = input.iter().map(|b| b ^ 0x5A).collect();

        let handles: Vec<_> = (0..8)
            .map(|_| {
                let cache = Arc::clone(&cache);
                let conv = Arc::clone(&conv);
                let input = input.clone();
                std::thread::spawn(move || cache.get_or_convert(conv.as_ref(), &input))
            })
            .collect();

        let mut paths = Vec::new();
        for h in handles {
            let p = h.join().unwrap().unwrap();
            assert_eq!(std::fs::read(&p).unwrap(), expected);
            paths.push(p);
        }
        assert!(paths.windows(2).all(|w| w[0] == w[1]));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_refuses_location_inside_repo() {
        let inside = Path::new(env!("CARGO_MANIFEST_DIR")).join("cache-nope");
        assert!(Cache::open(&inside).is_err());
    }
}
