use crate::ast::types::TypeCollection;
use crate::diagnostic::DiagnosticConsumer;
use crate::generators::tac::instructions::ControlFlowGraph;
use crate::generators::x86::elf::{elf_error, push_u16, push_u32, push_u64, ElfOutputSupport};
use crate::generators::x86::{
    CodeGeneratorX86Machine, X86MachineCode, X86MachineCodeOptions, X86RelocationKind,
};
use crate::pipeline::PipelineStage;
use crate::symbol_table::SymbolTableGraph;
use std::collections::BTreeMap;

const ELF_HEADER_SIZE: u16 = 64;
const SECTION_HEADER_SIZE: u16 = 64;
const SYMBOL_SIZE: u64 = 24;
const RELA_SIZE: u64 = 24;
const TEXT_ALIGN: u64 = 16;

const ET_REL: u16 = 1;
const EM_X86_64: u16 = 62;

const SHT_PROGBITS: u32 = 1;
const SHT_SYMTAB: u32 = 2;
const SHT_STRTAB: u32 = 3;
const SHT_RELA: u32 = 4;
const SHF_ALLOC: u64 = 0x2;
const SHF_EXECINSTR: u64 = 0x4;
const SHF_INFO_LINK: u64 = 0x40;

const STB_GLOBAL: u8 = 1;
const STT_FUNC: u8 = 2;

const R_X86_64_PLT32: u32 = 4;

/// Section header indexes, in file order.
const TEXT_SECTION: u32 = 1;
const RELA_TEXT_SECTION: u32 = 2;
const SYMTAB_SECTION: u32 = 3;
const STRTAB_SECTION: u32 = 4;
const SHSTRTAB_SECTION: u32 = 6;
const SECTION_COUNT: u16 = 7;

/// An ELF64 relocatable object (`ET_REL`) holding one Lexion compilation unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X86ElfObject {
    bytes: Vec<u8>,
    text_offset: usize,
    text_size: usize,
    symbols: BTreeMap<String, u64>,
    relocations: usize,
}

impl X86ElfObject {
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.as_slice()
    }

    /// File offset of the `.text` section.
    pub fn text_offset(&self) -> usize {
        self.text_offset
    }

    pub fn text_size(&self) -> usize {
        self.text_size
    }

    /// Defined functions and their offsets within `.text`.
    pub fn symbols(&self) -> &BTreeMap<String, u64> {
        &self.symbols
    }

    /// Number of entries in `.rela.text`.
    pub fn relocation_count(&self) -> usize {
        self.relocations
    }
}

/// Emits an ELF64 relocatable object for the system linker.
///
/// `.text` holds every function followed by the string literal data. Each
/// defined function is a global `STT_FUNC` symbol, and each direct call is an
/// `R_X86_64_PLT32` relocation against its callee, so `main` is an ordinary
/// function the C runtime calls.
pub struct CodeGeneratorX86Object<'a> {
    cfg: &'a ControlFlowGraph,
    types: &'a TypeCollection,
    symbols: &'a SymbolTableGraph,
}

impl CodeGeneratorX86Object<'_> {
    fn emit(&self, diag: &mut dyn DiagnosticConsumer) -> Option<X86ElfObject> {
        let supported = ElfOutputSupport {
            cfg: self.cfg,
            types: self.types,
            symbols: self.symbols,
            output: "x86 ELF object output",
        }
        .validate(diag);
        if !supported {
            return None;
        }

        let code = CodeGeneratorX86Machine::new((self.cfg, self.types, self.symbols)).exec(
            diag,
            X86MachineCodeOptions {
                base_address: 0,
                c_runtime_main: true,
            },
        )?;
        match build_object(&code) {
            Ok(object) => Some(object),
            Err(message) => {
                diag.error(elf_error(message));
                None
            }
        }
    }
}

impl<'a> PipelineStage for CodeGeneratorX86Object<'a> {
    type Input = (
        &'a ControlFlowGraph,
        &'a TypeCollection,
        &'a SymbolTableGraph,
    );
    type Options = ();
    type Output = X86ElfObject;

    fn new((cfg, types, symbols): Self::Input) -> Self {
        Self {
            cfg,
            types,
            symbols,
        }
    }

    fn exec(self, diag: &mut dyn DiagnosticConsumer, _opts: Self::Options) -> Option<Self::Output> {
        self.emit(diag)
    }
}

struct StringTable {
    bytes: Vec<u8>,
}

impl StringTable {
    fn new() -> Self {
        Self { bytes: vec![0] }
    }

    fn add(&mut self, name: &str) -> u32 {
        let offset = self.bytes.len() as u32;
        self.bytes.extend_from_slice(name.as_bytes());
        self.bytes.push(0);
        offset
    }
}

struct Section {
    name: u32,
    kind: u32,
    flags: u64,
    offset: u64,
    size: u64,
    link: u32,
    info: u32,
    align: u64,
    entry_size: u64,
}

fn build_object(code: &X86MachineCode) -> Result<X86ElfObject, String> {
    let mut text = code.as_bytes().to_vec();
    let functions = function_symbols(code);
    let symbol_indexes: BTreeMap<&str, u64> = functions
        .iter()
        .enumerate()
        .map(|(index, (name, _, _))| (name.as_str(), index as u64 + 1))
        .collect();

    let mut strtab = StringTable::new();
    let mut symtab = vec![0; SYMBOL_SIZE as usize];
    for (name, value, size) in &functions {
        push_u32(&mut symtab, strtab.add(name));
        symtab.push((STB_GLOBAL << 4) | STT_FUNC);
        symtab.push(0);
        push_u16(&mut symtab, TEXT_SECTION as u16);
        push_u64(&mut symtab, *value);
        push_u64(&mut symtab, *size);
    }

    let mut rela = Vec::new();
    for relocation in code.relocations() {
        let symbol = symbol_indexes
            .get(relocation.symbol.as_str())
            .ok_or_else(|| {
                format!(
                    "x86 ELF object output has a call to undefined function `{}`",
                    relocation.symbol
                )
            })?;
        let kind = match relocation.kind {
            X86RelocationKind::Plt32 => R_X86_64_PLT32,
        };
        // RELA relocations carry the addend, so the field itself is left zero.
        text[relocation.offset..relocation.offset + relocation.size].fill(0);
        push_u64(&mut rela, relocation.offset as u64);
        push_u64(&mut rela, (symbol << 32) | u64::from(kind));
        push_u64(&mut rela, relocation.addend as u64);
    }

    let mut shstrtab = StringTable::new();
    let text_name = shstrtab.add(".text");
    let rela_name = shstrtab.add(".rela.text");
    let symtab_name = shstrtab.add(".symtab");
    let strtab_name = shstrtab.add(".strtab");
    let note_name = shstrtab.add(".note.GNU-stack");
    let shstrtab_name = shstrtab.add(".shstrtab");

    let mut bytes = vec![0; ELF_HEADER_SIZE as usize];
    let text_offset = append_section(&mut bytes, &text, TEXT_ALIGN);
    let rela_offset = append_section(&mut bytes, &rela, 8);
    let symtab_offset = append_section(&mut bytes, &symtab, 8);
    let strtab_offset = append_section(&mut bytes, &strtab.bytes, 1);
    let note_offset = bytes.len() as u64;
    let shstrtab_offset = append_section(&mut bytes, &shstrtab.bytes, 1);
    let section_headers_offset = append_section(&mut bytes, &[], 8);

    let sections = [
        Section {
            name: text_name,
            kind: SHT_PROGBITS,
            flags: SHF_ALLOC | SHF_EXECINSTR,
            offset: text_offset,
            size: text.len() as u64,
            link: 0,
            info: 0,
            align: TEXT_ALIGN,
            entry_size: 0,
        },
        Section {
            name: rela_name,
            kind: SHT_RELA,
            flags: SHF_INFO_LINK,
            offset: rela_offset,
            size: rela.len() as u64,
            link: SYMTAB_SECTION,
            info: TEXT_SECTION,
            align: 8,
            entry_size: RELA_SIZE,
        },
        Section {
            name: symtab_name,
            kind: SHT_SYMTAB,
            flags: 0,
            offset: symtab_offset,
            size: symtab.len() as u64,
            link: STRTAB_SECTION,
            // Index of the first global symbol: only the null symbol is local.
            info: 1,
            align: 8,
            entry_size: SYMBOL_SIZE,
        },
        Section {
            name: strtab_name,
            kind: SHT_STRTAB,
            flags: 0,
            offset: strtab_offset,
            size: strtab.bytes.len() as u64,
            link: 0,
            info: 0,
            align: 1,
            entry_size: 0,
        },
        // An empty `.note.GNU-stack` marks the stack non-executable.
        Section {
            name: note_name,
            kind: SHT_PROGBITS,
            flags: 0,
            offset: note_offset,
            size: 0,
            link: 0,
            info: 0,
            align: 1,
            entry_size: 0,
        },
        Section {
            name: shstrtab_name,
            kind: SHT_STRTAB,
            flags: 0,
            offset: shstrtab_offset,
            size: shstrtab.bytes.len() as u64,
            link: 0,
            info: 0,
            align: 1,
            entry_size: 0,
        },
    ];
    debug_assert_eq!(sections.len() + 1, SECTION_COUNT as usize);
    debug_assert_eq!(sections[RELA_TEXT_SECTION as usize - 1].kind, SHT_RELA);
    debug_assert_eq!(sections[SHSTRTAB_SECTION as usize - 1].kind, SHT_STRTAB);

    bytes.extend_from_slice(&[0; SECTION_HEADER_SIZE as usize]);
    for section in &sections {
        write_section_header(&mut bytes, section);
    }
    write_elf_header(&mut bytes, section_headers_offset);

    Ok(X86ElfObject {
        bytes,
        text_offset: text_offset as usize,
        text_size: text.len(),
        symbols: functions
            .into_iter()
            .map(|(name, value, _)| (name, value))
            .collect(),
        relocations: code.relocations().len(),
    })
}

/// Defined functions in address order with their offset and size. A function
/// ends where the next one starts; the last one ends at the literal data.
fn function_symbols(code: &X86MachineCode) -> Vec<(String, u64, u64)> {
    let mut functions = code
        .symbols()
        .iter()
        .map(|(name, offset)| (name.clone(), *offset as u64))
        .collect::<Vec<_>>();
    functions.sort_by(|(left_name, left), (right_name, right)| {
        left.cmp(right).then_with(|| left_name.cmp(right_name))
    });
    let ends = functions
        .iter()
        .skip(1)
        .map(|(_, offset)| *offset)
        .chain(std::iter::once(code.data_offset() as u64))
        .collect::<Vec<_>>();
    functions
        .into_iter()
        .zip(ends)
        .map(|((name, start), end)| (name, start, end.saturating_sub(start)))
        .collect()
}

fn append_section(bytes: &mut Vec<u8>, content: &[u8], align: u64) -> u64 {
    let offset = (bytes.len() as u64).div_ceil(align) * align;
    bytes.resize(offset as usize, 0);
    bytes.extend_from_slice(content);
    offset
}

fn write_section_header(bytes: &mut Vec<u8>, section: &Section) {
    push_u32(bytes, section.name);
    push_u32(bytes, section.kind);
    push_u64(bytes, section.flags);
    push_u64(bytes, 0);
    push_u64(bytes, section.offset);
    push_u64(bytes, section.size);
    push_u32(bytes, section.link);
    push_u32(bytes, section.info);
    push_u64(bytes, section.align);
    push_u64(bytes, section.entry_size);
}

fn write_elf_header(bytes: &mut [u8], section_headers_offset: u64) {
    let mut header = Vec::with_capacity(ELF_HEADER_SIZE as usize);
    header.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    push_u16(&mut header, ET_REL);
    push_u16(&mut header, EM_X86_64);
    push_u32(&mut header, 1);
    push_u64(&mut header, 0);
    push_u64(&mut header, 0);
    push_u64(&mut header, section_headers_offset);
    push_u32(&mut header, 0);
    push_u16(&mut header, ELF_HEADER_SIZE);
    push_u16(&mut header, 0);
    push_u16(&mut header, 0);
    push_u16(&mut header, SECTION_HEADER_SIZE);
    push_u16(&mut header, SECTION_COUNT);
    push_u16(&mut header, SHSTRTAB_SECTION as u16);
    debug_assert_eq!(header.len(), ELF_HEADER_SIZE as usize);
    bytes[..header.len()].copy_from_slice(&header);
}
