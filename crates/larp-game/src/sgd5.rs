//! `SGD5`: the engine's shader file. Each record holds one shader container,
//! deflate-packed. The header tables are not decoded yet, so records are
//! found by their marker and cross-checked by their sizes:
//!
//! ```text
//! u8 name length (with NUL), name, NUL, u8 kind,
//! u32 n, u32 0x000DDCE7, u32 n, u32 unpacked size, raw deflate (n - 12 bytes)
//! ```

pub const MAGIC: &[u8; 4] = b"SGD5";
const MARKER: [u8; 4] = 0x000D_DCE7_u32.to_le_bytes();
/// Containers are at most a few MiB; refuse to allocate for absurd sizes.
const MAX_UNPACKED: usize = 64 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record<'a> {
    /// Offset of the marker in the file.
    pub offset: usize,
    /// Like `PS_<name>_<hash>_Wrapped`; `None` if the bytes before the
    /// record do not read as one.
    pub name: Option<&'a str>,
    /// Record type, meaning unknown (0x32 most shaders, 0x41 mesh shaders
    /// and some material families, 0x3c compute, 0x40, 0x42).
    pub kind: u8,
    packed: &'a [u8],
    unpacked_size: usize,
}

impl Record<'_> {
    /// The container, or `None` if the stream is corrupt.
    pub fn unpack(&self) -> Option<Vec<u8>> {
        let mut state = zlib_rs::Inflate::new(false, 15);
        let mut out = Vec::new();
        let (mut in_pos, mut out_pos) = (0usize, 0usize);
        loop {
            if out_pos == self.unpacked_size {
                let mut extra = [0u8; 1];
                let status = state
                    .decompress(
                        &self.packed[in_pos..],
                        &mut extra,
                        zlib_rs::InflateFlush::NoFlush,
                    )
                    .ok()?;
                return (status == zlib_rs::Status::StreamEnd
                    && state.total_out() as usize == self.unpacked_size)
                    .then_some(out);
            }
            if out_pos == out.len() {
                let next_len = if out.is_empty() {
                    self.unpacked_size
                        .min(self.packed.len().saturating_mul(4).max(4096))
                } else {
                    out.len().saturating_mul(2).min(self.unpacked_size)
                };
                out.resize(next_len, 0);
            }
            let status = state
                .decompress(
                    &self.packed[in_pos..],
                    &mut out[out_pos..],
                    zlib_rs::InflateFlush::NoFlush,
                )
                .ok()?;
            let next_in = state.total_in() as usize;
            let next_out = state.total_out() as usize;
            match status {
                zlib_rs::Status::StreamEnd => {
                    out.truncate(next_out);
                    return (next_out == self.unpacked_size).then_some(out);
                }
                zlib_rs::Status::Ok if next_in != in_pos || next_out != out_pos => {
                    in_pos = next_in;
                    out_pos = next_out;
                }
                zlib_rs::Status::Ok | zlib_rs::Status::BufError => return None,
            }
        }
    }
}

/// An SGD5 file, or a file holding one (an archive: records are found by
/// their marker, so no index is needed).
pub fn is_sgd5(file: &[u8]) -> bool {
    memchr::memmem::find(file, MAGIC).is_some()
}

/// Every record in an SGD5 file, in file order.
pub fn records(file: &[u8]) -> impl Iterator<Item = Record<'_>> {
    memchr::memmem::find_iter(file, &MARKER).filter_map(|at| record(file, at))
}

fn record(file: &[u8], at: usize) -> Option<Record<'_>> {
    let u32_at = |o: usize| {
        file.get(o..o + 4)
            .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")) as usize)
    };
    let n = u32_at(at.checked_sub(4)?)?;
    let unpacked_size = u32_at(at + 8)?;
    if u32_at(at + 4)? != n || n < 12 || unpacked_size > MAX_UNPACKED {
        return None;
    }
    let nul = at.checked_sub(6)?;
    Some(Record {
        offset: at,
        name: (file[nul] == 0).then(|| name_before(file, nul)).flatten(),
        kind: file[at - 5],
        packed: file.get(at + 12..at + n)?,
        unpacked_size,
    })
}

/// The printable name that ends at `nul` and follows its length byte.
fn name_before(file: &[u8], nul: usize) -> Option<&str> {
    let run = file[..nul]
        .iter()
        .rposition(|b| !b.is_ascii_graphic())
        .map_or(0, |p| p + 1);
    // From 32 characters on, the length byte is printable too.
    (run.saturating_sub(1)..nul)
        .find(|&l| usize::from(file[l]) == nul - l)
        .and_then(|l| std::str::from_utf8(&file[l + 1..nul]).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deflate_raw(input: &[u8]) -> Vec<u8> {
        let config = zlib_rs::DeflateConfig {
            window_bits: -15,
            ..Default::default()
        };
        let mut out = vec![0u8; input.len() + 64];
        let (written, err) = zlib_rs::compress_slice(&mut out, input, config);
        assert_eq!(err, zlib_rs::ReturnCode::Ok);
        written.to_vec()
    }

    fn make_record(name: &str, kind: u8, payload: &[u8]) -> Vec<u8> {
        let packed = deflate_raw(payload);
        let n = (12 + packed.len()) as u32;
        let mut buf = Vec::new();
        buf.push((name.len() + 1) as u8);
        buf.extend_from_slice(name.as_bytes());
        buf.push(0);
        buf.push(kind);
        buf.extend_from_slice(&n.to_le_bytes());
        buf.extend_from_slice(&MARKER);
        buf.extend_from_slice(&n.to_le_bytes());
        buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        buf.extend_from_slice(&packed);
        buf
    }

    #[test]
    fn finds_and_unpacks_short_and_long_named_records() {
        let mut file = b"SGD5\0\0\0\0".to_vec();
        let short_name = "PS_short_1234";
        // >= 32 characters so the length byte is itself printable ASCII.
        let long_name = "CS_very_long_shader_record_name_exceeding_32_bytes_Wrapped";
        file.extend(make_record(short_name, 0x32, b"hello shader container"));
        file.extend(make_record(long_name, 0x3c, &vec![0xAB; 8192]));
        file.extend(make_record("VS_empty", 0x41, b""));

        assert!(is_sgd5(&file));
        let found: Vec<_> = records(&file).collect();
        assert_eq!(found.len(), 3);

        assert_eq!(found[0].name, Some(short_name));
        assert_eq!(found[0].kind, 0x32);
        assert_eq!(found[0].unpack().as_deref(), Some(b"hello shader container".as_slice()));

        assert_eq!(found[1].name, Some(long_name));
        assert_eq!(found[1].kind, 0x3c);
        assert_eq!(found[1].unpack(), Some(vec![0xAB; 8192]));

        assert_eq!(found[2].name, Some("VS_empty"));
        assert_eq!(found[2].kind, 0x41);
        assert_eq!(found[2].unpack().as_deref(), Some(b"".as_slice()));
    }

    #[test]
    fn rejects_corrupt_mismatched_and_oversized_records() {
        assert!(!is_sgd5(b"not an sgd5 archive"));

        // Mismatched length fields around the marker.
        let mut bad_len = make_record("PS_bad", 0x32, b"payload");
        let marker_pos = memchr::memmem::find(&bad_len, &MARKER).unwrap();
        bad_len[marker_pos + 4] ^= 1;
        assert_eq!(records(&bad_len).count(), 0);

        // Unpacked size above MAX_UNPACKED.
        let mut huge = make_record("PS_huge", 0x32, b"payload");
        let marker_pos = memchr::memmem::find(&huge, &MARKER).unwrap();
        huge[marker_pos + 8..marker_pos + 12]
            .copy_from_slice(&((MAX_UNPACKED as u32) + 1).to_le_bytes());
        assert_eq!(records(&huge).count(), 0);

        // Corrupt deflate payload fails to unpack cleanly.
        let mut corrupt = make_record("PS_corrupt", 0x32, b"some real bytes here");
        *corrupt.last_mut().unwrap() ^= 0xFF;
        let rec = records(&corrupt).next().unwrap();
        assert_eq!(rec.unpack(), None);
    }
}
