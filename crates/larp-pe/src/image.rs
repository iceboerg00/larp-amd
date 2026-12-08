use object::LittleEndian as LE;
use object::Object;
use object::pe::{self, ImageNtHeaders64};
use object::read::pe::{
    ExportTarget, ImageNtHeaders, ImageOptionalHeader, Import, ImportTable, ImportThunkList,
    PeFile64,
};

use crate::layout::{self, dir};
use crate::{MACHINE_AMD64, PeError};

/// Everything we need to know about a PE32+ image, extracted in one pass.
#[derive(Debug, Clone)]
pub struct ImageInfo {
    pub machine: u16,
    /// `IMAGE_FILE_HEADER::Characteristics`.
    pub characteristics: u16,
    pub timestamp: u32,
    pub subsystem: u16,
    /// `IMAGE_OPTIONAL_HEADER64::DllCharacteristics`.
    pub dll_characteristics: u16,
    pub image_base: u64,
    pub size_of_image: u32,
    pub entry_rva: u32,
    pub stack_reserve: u64,
    pub stack_commit: u64,
    pub sections: Vec<SectionInfo>,
    pub imports: Vec<ImportModule>,
    pub delay_imports: Vec<ImportModule>,
    pub exports: Vec<ExportInfo>,
    pub tls: Option<TlsInfo>,
    pub has_relocations: bool,
    pub has_exception_table: bool,
    pub has_load_config: bool,
    pub codeview: Option<CodeViewInfo>,
}

#[derive(Debug, Clone)]
pub struct SectionInfo {
    pub name: String,
    pub rva: u32,
    pub virtual_size: u32,
    pub file_offset: u32,
    pub file_size: u32,
    pub characteristics: u32,
}

/// One imported DLL and the functions taken from it.
#[derive(Debug, Clone)]
pub struct ImportModule {
    /// DLL name exactly as written in the image (case preserved).
    pub dll: String,
    pub entries: Vec<ImportEntry>,
}

#[derive(Debug, Clone)]
pub struct ImportEntry {
    pub symbol: ImportSymbol,
    /// RVA of the 8-byte IAT slot the loader must fill in.
    pub iat_slot_rva: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ImportSymbol {
    Name { hint: u16, name: String },
    Ordinal(u16),
}

impl std::fmt::Display for ImportSymbol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportSymbol::Name { name, .. } => f.write_str(name),
            ImportSymbol::Ordinal(o) => write!(f, "#{o}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportInfo {
    pub name: Option<String>,
    pub ordinal: u16,
    /// `None` for forwarded exports.
    pub rva: Option<u32>,
    /// `"dll.name"` or `"dll.#ordinal"` for forwarded exports.
    pub forward: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TlsInfo {
    /// RVA of `IMAGE_TLS_DIRECTORY64`.
    pub directory_rva: u32,
    /// VA (at the preferred base) of the callback array, 0 if none.
    pub callbacks_va: u64,
    /// Callback RVAs, in call order.
    pub callback_rvas: Vec<u32>,
}

/// CodeView (RSDS) record: identifies the exact build that produced an image.
#[derive(Debug, Clone)]
pub struct CodeViewInfo {
    pub pdb_path: String,
    pub guid: [u8; 16],
    pub age: u32,
}

impl CodeViewInfo {
    /// The key symbol servers use: GUID (Windows byte order) + age.
    pub fn symbol_key(&self) -> String {
        let g = &self.guid;
        let d1 = u32::from_le_bytes([g[0], g[1], g[2], g[3]]);
        let d2 = u16::from_le_bytes([g[4], g[5]]);
        let d3 = u16::from_le_bytes([g[6], g[7]]);
        let mut s = format!("{d1:08X}{d2:04X}{d3:04X}");
        for b in &g[8..] {
            s.push_str(&format!("{b:02X}"));
        }
        s.push_str(&format!("{:X}", self.age));
        s
    }
}

/// Upper bound on TLS callbacks we are willing to walk (defends against garbage).
const MAX_TLS_CALLBACKS: usize = 1024;

impl ImageInfo {
    /// Parses a complete PE32+ x86-64 image from its file bytes.
    pub fn parse(data: &[u8]) -> Result<Self, PeError> {
        let kind = object::FileKind::parse(data)?;
        if kind != object::FileKind::Pe64 {
            return Err(PeError::Unsupported(format!(
                "expected PE32+, found {kind:?}"
            )));
        }
        let file = PeFile64::parse(data)?;
        let nt = file.nt_headers();
        let fh = nt.file_header();
        let opt = nt.optional_header();

        let machine = fh.machine.get(LE).0;
        if machine != MACHINE_AMD64 {
            return Err(PeError::Unsupported(format!(
                "machine 0x{machine:04x} is not AMD64"
            )));
        }

        let sections = file
            .section_table()
            .iter()
            .map(|s| SectionInfo {
                name: String::from_utf8_lossy(s.raw_name()).into_owned(),
                rva: s.virtual_address.get(LE),
                virtual_size: s.virtual_size.get(LE),
                file_offset: s.pointer_to_raw_data.get(LE),
                file_size: s.size_of_raw_data.get(LE),
                characteristics: s.characteristics.get(LE).0,
            })
            .collect();

        let dir_present = |index: usize| {
            file.data_directory(index)
                .is_some_and(|d| d.virtual_address.get(LE) != 0 && d.size.get(LE) != 0)
        };

        let imports = match file.import_table()? {
            Some(table) => parse_imports(&table, opt.size_of_image())?,
            None => Vec::new(),
        };
        let delay_imports = parse_delay_imports(&file, opt.size_of_image())?;
        let exports = parse_exports(&file)?;
        let tls = parse_tls(&file, data, opt.image_base())?;
        let codeview = file.pdb_info()?.map(|cv| CodeViewInfo {
            pdb_path: String::from_utf8_lossy(cv.path()).into_owned(),
            guid: cv.guid(),
            age: cv.age(),
        });

        Ok(ImageInfo {
            machine,
            characteristics: fh.characteristics.get(LE).0,
            timestamp: fh.time_date_stamp.get(LE),
            subsystem: opt.subsystem().0,
            dll_characteristics: opt.dll_characteristics().0,
            image_base: opt.image_base(),
            size_of_image: opt.size_of_image(),
            entry_rva: opt.address_of_entry_point(),
            stack_reserve: opt.size_of_stack_reserve(),
            stack_commit: opt.size_of_stack_commit(),
            sections,
            imports,
            delay_imports,
            exports,
            tls,
            has_relocations: dir_present(dir::BASERELOC)
                && !has_flag(
                    fh.characteristics.get(LE).0,
                    layout::file_flags::RELOCS_STRIPPED,
                ),
            has_exception_table: dir_present(dir::EXCEPTION),
            has_load_config: dir_present(dir::LOAD_CONFIG),
            codeview,
        })
    }

    pub fn is_dll(&self) -> bool {
        has_flag(self.characteristics, layout::file_flags::DLL)
    }

    /// Maps an RVA to an offset in the file, if it is backed by file data.
    pub fn rva_to_file_offset(&self, rva: u32) -> Option<u32> {
        self.sections.iter().find_map(|s| {
            let delta = rva.checked_sub(s.rva)?;
            // Raw data may be padded past the virtual size; that padding is
            // not part of the section in memory.
            let backed = match s.virtual_size {
                0 => s.file_size,
                vs => vs.min(s.file_size),
            };
            // Header values are untrusted: an offset near 4 GiB overflows.
            (delta < backed).then(|| s.file_offset.checked_add(delta))?
        })
    }

    pub fn import_count(&self) -> usize {
        self.imports.iter().map(|m| m.entries.len()).sum()
    }

    pub fn subsystem_name(&self) -> &'static str {
        use layout::subsystem::*;
        match self.subsystem {
            WINDOWS_GUI => "windows-gui",
            WINDOWS_CUI => "windows-cui",
            XBOX => "xbox",
            XBOX_CODE_CATALOG => "xbox-code-catalog",
            _ => "other",
        }
    }
}

fn has_flag(value: u16, flag: u16) -> bool {
    value & flag != 0
}

fn utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn convert_import(import: Import<'_>) -> ImportSymbol {
    match import {
        Import::Ordinal(o) => ImportSymbol::Ordinal(o),
        Import::Name(hint, name) => ImportSymbol::Name {
            hint,
            name: utf8(name),
        },
    }
}

fn parse_imports(
    table: &ImportTable<'_>,
    size_of_image: u32,
) -> Result<Vec<ImportModule>, PeError> {
    let mut modules = Vec::new();
    let mut descriptors = table.descriptors()?;
    while let Some(desc) = descriptors.next()? {
        let iat_rva = desc.first_thunk.get(LE);
        // Prefer the unbound name table; fall back to the IAT for old linkers.
        let int_rva = match desc.original_first_thunk.get(LE) {
            0 => iat_rva,
            rva => rva,
        };
        modules.push(ImportModule {
            dll: utf8(table.name(desc.name.get(LE))?),
            entries: entries(table.thunks(int_rva)?, iat_rva, size_of_image, |t| {
                table.import::<ImageNtHeaders64>(t)
            })?,
        });
    }
    Ok(modules)
}

fn parse_delay_imports(
    file: &PeFile64<'_>,
    size_of_image: u32,
) -> Result<Vec<ImportModule>, PeError> {
    let Some(table) = file.delay_load_import_table()? else {
        return Ok(Vec::new());
    };
    let mut modules = Vec::new();
    let mut descriptors = table.descriptors()?;
    while let Some(desc) = descriptors.next()? {
        modules.push(ImportModule {
            dll: utf8(table.name(desc.dll_name_rva.get(LE))?),
            entries: entries(
                table.thunks(desc.import_name_table_rva.get(LE))?,
                desc.import_address_table_rva.get(LE),
                size_of_image,
                |t| table.import::<ImageNtHeaders64>(t),
            )?,
        });
    }
    Ok(modules)
}

/// Pairs each name-table entry with its IAT slot. The IAT RVA is not checked
/// by `object`, so every slot is checked to lie inside the image here.
fn entries<'data>(
    mut thunks: ImportThunkList<'data>,
    iat_rva: u32,
    size_of_image: u32,
    import: impl Fn(pe::ImageThunkData64) -> object::read::Result<Import<'data>>,
) -> Result<Vec<ImportEntry>, PeError> {
    let mut entries = Vec::new();
    while let Some(thunk) = thunks.next::<ImageNtHeaders64>()? {
        let iat_slot_rva = u32::try_from(entries.len() * 8)
            .ok()
            .and_then(|offset| iat_rva.checked_add(offset))
            .filter(|&rva| rva.checked_add(8).is_some_and(|end| end <= size_of_image))
            .ok_or_else(|| {
                PeError::Malformed(format!("IAT at {iat_rva:#x} runs outside the image"))
            })?;
        entries.push(ImportEntry {
            symbol: convert_import(import(thunk)?),
            iat_slot_rva,
        });
    }
    Ok(entries)
}

fn parse_exports(file: &PeFile64<'_>) -> Result<Vec<ExportInfo>, PeError> {
    let Some(table) = file.export_table()? else {
        return Ok(Vec::new());
    };
    Ok(table
        .exports()?
        .into_iter()
        // An address of 0 marks an unused slot in the address table (a gap
        // in the ordinals), not an export at the image base.
        .filter(|e| !matches!(e.target, ExportTarget::Address(0)))
        .map(|e| {
            let (rva, forward) = match e.target {
                ExportTarget::Address(rva) => (Some(rva), None),
                ExportTarget::ForwardByName(d, n) => {
                    (None, Some(format!("{}.{}", utf8(d), utf8(n))))
                }
                ExportTarget::ForwardByOrdinal(d, o) => {
                    (None, Some(format!("{}.#{}", utf8(d), o.0)))
                }
            };
            ExportInfo {
                name: e.name.map(utf8),
                ordinal: e.ordinal.0,
                rva,
                forward,
            }
        })
        .collect())
}

fn parse_tls(
    file: &PeFile64<'_>,
    data: &[u8],
    image_base: u64,
) -> Result<Option<TlsInfo>, PeError> {
    let Some(dd) = file.data_directory(pe::IMAGE_DIRECTORY_ENTRY_TLS) else {
        return Ok(None);
    };
    let directory_rva = dd.virtual_address.get(LE);
    if directory_rva == 0 {
        return Ok(None);
    }
    let sections = file.section_table();
    let tls = sections
        .pe_data_at(data, directory_rva)
        .ok_or_else(|| PeError::Malformed("TLS directory outside of sections".into()))?;
    let callbacks_va = layout::read_u64(tls, layout::TLS64_ADDRESS_OF_CALLBACKS)
        .ok_or_else(|| PeError::Malformed("truncated TLS directory".into()))?;

    let mut callback_rvas = Vec::new();
    if callbacks_va != 0 {
        let array_rva = va_to_rva(callbacks_va, image_base)?;
        let array = sections
            .pe_data_at(data, array_rva)
            .ok_or_else(|| PeError::Malformed("TLS callback array outside of sections".into()))?;
        for slot in array.as_chunks::<8>().0.iter().take(MAX_TLS_CALLBACKS) {
            let va = u64::from_le_bytes(*slot);
            if va == 0 {
                break;
            }
            callback_rvas.push(va_to_rva(va, image_base)?);
        }
    }
    Ok(Some(TlsInfo {
        directory_rva,
        callbacks_va,
        callback_rvas,
    }))
}

fn va_to_rva(va: u64, image_base: u64) -> Result<u32, PeError> {
    va.checked_sub(image_base)
        .and_then(|rva| u32::try_from(rva).ok())
        .ok_or_else(|| PeError::Malformed(format!("VA 0x{va:x} is outside the image")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout;

    /// Builds a minimal valid PE32+ AMD64 image with one `.text` section
    /// (and optional TLS callbacks in `.rdata`).
    fn build_minimal_pe64(machine: u16, characteristics: u16, tls_callbacks: &[u32]) -> Vec<u8> {
        let pe_off: usize = 0x80;
        let opt_off = pe_off + layout::NT_SIGNATURE_SIZE + layout::FILE_HEADER_SIZE;
        let opt_size: usize = 0xF0; // 112 + 16 * 8
        let sec_off = opt_off + opt_size;
        let num_sections: u16 = if tls_callbacks.is_empty() { 1 } else { 2 };
        let image_base: u64 = 0x0000_0001_4000_0000;
        let size_of_image: u32 = if tls_callbacks.is_empty() { 0x2000 } else { 0x3000 };
        let file_len: usize = if tls_callbacks.is_empty() { 0x400 } else { 0x600 };

        let mut buf = vec![0u8; file_len];
        // DOS header
        buf[0..2].copy_from_slice(b"MZ");
        buf[layout::DOS_E_LFANEW..layout::DOS_E_LFANEW + 4]
            .copy_from_slice(&(pe_off as u32).to_le_bytes());
        // PE\0\0 signature
        buf[pe_off..pe_off + 4].copy_from_slice(b"PE\0\0");
        // COFF file header
        let fh = pe_off + 4;
        buf[fh..fh + 2].copy_from_slice(&machine.to_le_bytes());
        buf[fh + 2..fh + 4].copy_from_slice(&num_sections.to_le_bytes());
        buf[fh + 4..fh + 8].copy_from_slice(&0x6500_0000u32.to_le_bytes()); // timestamp
        buf[fh + 16..fh + 18].copy_from_slice(&(opt_size as u16).to_le_bytes());
        buf[fh + 18..fh + 20].copy_from_slice(&characteristics.to_le_bytes());

        // Optional header (PE32+)
        buf[opt_off..opt_off + 2].copy_from_slice(&0x020Bu16.to_le_bytes()); // PE32+ magic
        buf[opt_off + 16..opt_off + 20].copy_from_slice(&0x1000u32.to_le_bytes()); // entry RVA
        buf[opt_off + 24..opt_off + 32].copy_from_slice(&image_base.to_le_bytes());
        buf[opt_off + 32..opt_off + 36].copy_from_slice(&0x1000u32.to_le_bytes()); // SectionAlignment
        buf[opt_off + 36..opt_off + 40].copy_from_slice(&0x200u32.to_le_bytes()); // FileAlignment
        buf[opt_off + 56..opt_off + 60].copy_from_slice(&size_of_image.to_le_bytes());
        buf[opt_off + 60..opt_off + 64].copy_from_slice(&0x200u32.to_le_bytes()); // SizeOfHeaders
        buf[opt_off + 68..opt_off + 70]
            .copy_from_slice(&layout::subsystem::XBOX.to_le_bytes());
        buf[opt_off + 70..opt_off + 72]
            .copy_from_slice(&layout::dll_flags::DYNAMIC_BASE.to_le_bytes());
        buf[opt_off + 108..opt_off + 112].copy_from_slice(&16u32.to_le_bytes()); // NumberOfRvaAndSizes

        // Section 0: .text (RVA 0x1000, virtual_size 0x100, raw offset 0x200, raw size 0x200)
        buf[sec_off..sec_off + 5].copy_from_slice(b".text");
        buf[sec_off + 8..sec_off + 12].copy_from_slice(&0x100u32.to_le_bytes());
        buf[sec_off + 12..sec_off + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        buf[sec_off + 16..sec_off + 20].copy_from_slice(&0x200u32.to_le_bytes());
        buf[sec_off + 20..sec_off + 24].copy_from_slice(&0x200u32.to_le_bytes());
        buf[sec_off + 36..sec_off + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());

        if !tls_callbacks.is_empty() {
            // TLS directory at RVA 0x2000 (file 0x400), callback array at RVA 0x2040 (file 0x440).
            let dd_tls = opt_off + layout::OPT_DATA_DIRECTORY + 9 * layout::DATA_DIRECTORY_SIZE;
            buf[dd_tls..dd_tls + 4].copy_from_slice(&0x2000u32.to_le_bytes());
            buf[dd_tls + 4..dd_tls + 8].copy_from_slice(&40u32.to_le_bytes());

            let s1 = sec_off + 40;
            buf[s1..s1 + 6].copy_from_slice(b".rdata");
            buf[s1 + 8..s1 + 12].copy_from_slice(&0x200u32.to_le_bytes());
            buf[s1 + 12..s1 + 16].copy_from_slice(&0x2000u32.to_le_bytes());
            buf[s1 + 16..s1 + 20].copy_from_slice(&0x200u32.to_le_bytes());
            buf[s1 + 20..s1 + 24].copy_from_slice(&0x400u32.to_le_bytes());
            buf[s1 + 36..s1 + 40].copy_from_slice(&0x4000_0040u32.to_le_bytes());

            let cb_va = image_base + 0x2040;
            buf[0x400 + layout::TLS64_ADDRESS_OF_CALLBACKS
                ..0x400 + layout::TLS64_ADDRESS_OF_CALLBACKS + 8]
                .copy_from_slice(&cb_va.to_le_bytes());
            for (i, &rva) in tls_callbacks.iter().enumerate() {
                let va = image_base + u64::from(rva);
                buf[0x440 + i * 8..0x440 + (i + 1) * 8].copy_from_slice(&va.to_le_bytes());
            }
        }
        buf
    }

    #[test]
    fn parses_minimal_pe64_and_tls_callbacks() {
        let data = build_minimal_pe64(MACHINE_AMD64, layout::file_flags::DLL, &[0x1010, 0x1040]);
        let info = ImageInfo::parse(&data).unwrap();

        assert_eq!(info.machine, MACHINE_AMD64);
        assert!(info.is_dll());
        assert_eq!(info.subsystem_name(), "xbox");
        assert_eq!(info.entry_rva, 0x1000);
        assert_eq!(info.sections.len(), 2);
        assert_eq!(info.sections[0].name, ".text");
        let tls = info.tls.as_ref().unwrap();
        assert_eq!(tls.directory_rva, 0x2000);
        assert_eq!(tls.callback_rvas, vec![0x1010, 0x1040]);

        // Layout helpers agree with our constructed offsets.
        assert_eq!(layout::file_header_offset(&data), Some(0x84));
        assert_eq!(layout::optional_header_offset(&data), Some(0x98));
        assert_eq!(layout::data_directory_offset(&data, 9), Some(0x98 + 112 + 9 * 8));
        assert_eq!(layout::data_directory_offset(&data, 16), None);
    }

    #[test]
    fn rejects_non_pe_and_non_amd64_images() {
        assert!(ImageInfo::parse(b"not a pe file").is_err());
        let arm64 = build_minimal_pe64(0xAA64, 0, &[]);
        assert!(matches!(ImageInfo::parse(&arm64), Err(PeError::Unsupported(_))));
    }

    #[test]
    fn rva_to_file_offset_respects_virtual_size_and_overflow() {
        let data = build_minimal_pe64(MACHINE_AMD64, 0, &[]);
        let mut info = ImageInfo::parse(&data).unwrap();

        // .text has RVA 0x1000, virtual_size 0x100, file_offset 0x200, file_size 0x200.
        assert_eq!(info.rva_to_file_offset(0x1000), Some(0x200));
        assert_eq!(info.rva_to_file_offset(0x10FF), Some(0x2FF));
        // Raw padding beyond virtual_size is not mapped.
        assert_eq!(info.rva_to_file_offset(0x1100), None);
        assert_eq!(info.rva_to_file_offset(0x0FFF), None);

        // virtual_size == 0 falls back to file_size; overflowing file_offset returns None.
        info.sections[0].virtual_size = 0;
        assert_eq!(info.rva_to_file_offset(0x1150), Some(0x350));
        info.sections[0].file_offset = u32::MAX - 4;
        assert_eq!(info.rva_to_file_offset(0x1010), None);
    }

    #[test]
    fn codeview_symbol_key_uses_windows_guid_byte_order() {
        let cv = CodeViewInfo {
            pdb_path: "title.pdb".into(),
            guid: [
                0x78, 0x56, 0x34, 0x12, // d1 LE -> 12345678
                0xBC, 0x9A, // d2 LE -> 9ABC
                0xF0, 0xDE, // d3 LE -> DEF0
                0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88,
            ],
            age: 0xA,
        };
        assert_eq!(cv.symbol_key(), "123456789ABCDEF01122334455667788A");
    }
}
