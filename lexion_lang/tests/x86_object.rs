use iced_x86::{Decoder, DecoderOptions, Formatter, IntelFormatter};
use lexion_lang::compiler::{EmitTarget, LexionCompiler, LexionCompilerOptions};
use lexion_lang::generators::x86::X86ElfObject;
use lexion_lib::miette::NamedSource;
use std::fmt::Write;
use std::sync::Arc;

const SHT_SYMTAB: u32 = 2;
const SHT_RELA: u32 = 4;

fn compile_object(fixture: &str) -> X86ElfObject {
    let path = format!("tests/fixtures/{fixture}");
    let source_code = Arc::new(std::fs::read_to_string(&path).expect("fixture not found"));
    let options = LexionCompilerOptions {
        emit: EmitTarget::X86Object,
        ..LexionCompilerOptions::default()
    };
    let output = LexionCompiler::new(options)
        .exec(NamedSource::new(&path, source_code))
        .unwrap_or_else(|diagnostics| panic!("{:?}", diagnostics.list));
    assert!(output.diagnostics.is_empty());
    assert!(output.executable.is_none());
    output.object.expect("missing object output")
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

struct SectionHeader {
    name: String,
    kind: u32,
    flags: u64,
    offset: usize,
    size: usize,
    link: u32,
    info: u32,
    align: u64,
    entry_size: u64,
}

fn c_string(bytes: &[u8], offset: usize) -> String {
    let end = bytes[offset..].iter().position(|byte| *byte == 0).unwrap();
    String::from_utf8(bytes[offset..offset + end].to_vec()).unwrap()
}

fn section_headers(bytes: &[u8]) -> Vec<SectionHeader> {
    let table = read_u64(bytes, 40) as usize;
    let entry_size = read_u16(bytes, 58) as usize;
    let count = read_u16(bytes, 60) as usize;
    let names_index = read_u16(bytes, 62) as usize;
    let names_offset = read_u64(bytes, table + names_index * entry_size + 24) as usize;
    (0..count)
        .map(|index| {
            let header = table + index * entry_size;
            SectionHeader {
                name: c_string(bytes, names_offset + read_u32(bytes, header) as usize),
                kind: read_u32(bytes, header + 4),
                flags: read_u64(bytes, header + 8),
                offset: read_u64(bytes, header + 24) as usize,
                size: read_u64(bytes, header + 32) as usize,
                link: read_u32(bytes, header + 40),
                info: read_u32(bytes, header + 44),
                align: read_u64(bytes, header + 48),
                entry_size: read_u64(bytes, header + 56),
            }
        })
        .collect()
}

/// A `readelf`-style listing of the header, sections, symbols and relocations.
fn describe_object(object: &X86ElfObject) -> String {
    let bytes = object.as_bytes();
    let sections = section_headers(bytes);
    let mut out = String::new();
    writeln!(
        out,
        "type={} machine={} entry={} phnum={} shnum={} shstrndx={}",
        read_u16(bytes, 16),
        read_u16(bytes, 18),
        read_u64(bytes, 24),
        read_u16(bytes, 56),
        read_u16(bytes, 60),
        read_u16(bytes, 62)
    )
    .unwrap();
    writeln!(out, "\nsections:").unwrap();
    for (index, section) in sections.iter().enumerate() {
        writeln!(
            out,
            "  [{index}] {:<16} type={} flags={:#x} size={} link={} info={} align={} entsize={}",
            section.name,
            section.kind,
            section.flags,
            section.size,
            section.link,
            section.info,
            section.align,
            section.entry_size
        )
        .unwrap();
    }

    let symtab = sections.iter().find(|s| s.kind == SHT_SYMTAB).unwrap();
    let strtab = &sections[symtab.link as usize];
    let mut symbol_names = Vec::new();
    writeln!(out, "\nsymbols:").unwrap();
    for index in 0..symtab.size / 24 {
        let symbol = symtab.offset + index * 24;
        let name = c_string(bytes, strtab.offset + read_u32(bytes, symbol) as usize);
        let info = bytes[symbol + 4];
        writeln!(
            out,
            "  [{index}] {:<16} bind={} type={} shndx={} value={:#x} size={}",
            name,
            info >> 4,
            info & 0xF,
            read_u16(bytes, symbol + 6),
            read_u64(bytes, symbol + 8),
            read_u64(bytes, symbol + 16)
        )
        .unwrap();
        symbol_names.push(name);
    }

    let rela = sections.iter().find(|s| s.kind == SHT_RELA).unwrap();
    writeln!(out, "\nrelocations ({}):", rela.name).unwrap();
    for index in 0..rela.size / 24 {
        let entry = rela.offset + index * 24;
        let info = read_u64(bytes, entry + 8);
        writeln!(
            out,
            "  offset={:#x} type={} symbol={} addend={}",
            read_u64(bytes, entry),
            info & 0xFFFF_FFFF,
            symbol_names[(info >> 32) as usize],
            read_u64(bytes, entry + 16) as i64
        )
        .unwrap();
    }
    out
}

fn disassemble_text(object: &X86ElfObject) -> String {
    let text = &object.as_bytes()[object.text_offset()..object.text_offset() + object.text_size()];
    let mut decoder = Decoder::with_ip(64, text, 0, DecoderOptions::NONE);
    let mut formatter = IntelFormatter::new();
    let mut lines = Vec::new();
    while decoder.can_decode() {
        let instruction = decoder.decode();
        let mut formatted = String::new();
        formatter.format(&instruction, &mut formatted);
        lines.push(format!("{:08X}: {formatted}", instruction.ip()));
    }
    lines.join("\n")
}

#[test]
fn x86_object_has_relocatable_sections_symbols_and_call_relocations() {
    let object = compile_object("run/multi_function_exit_code.lex");

    assert_eq!(object.relocation_count(), 3);
    insta::assert_snapshot!(describe_object(&object));
}

#[test]
fn x86_object_leaves_call_relocation_fields_zero() {
    let object = compile_object("backend/x86_function_call.lex");
    let bytes = object.as_bytes();
    let sections = section_headers(bytes);
    let rela = sections.iter().find(|s| s.kind == SHT_RELA).unwrap();
    let text = &sections[rela.info as usize];

    assert_eq!(text.name, ".text");
    assert_eq!(rela.size, 24);
    let site = text.offset + read_u64(bytes, rela.offset) as usize;
    assert_eq!(
        bytes[site - 1],
        0xE8,
        "relocation must follow a call opcode"
    );
    assert_eq!(read_u32(bytes, site), 0);
}

#[test]
fn x86_object_unit_main_returns_zero_to_c_runtime() {
    let object = compile_object("run/unit_main.lex");

    insta::assert_snapshot!(disassemble_text(&object));
}

#[test]
fn x86_object_does_not_require_main() {
    let object = compile_object("backend/x86_object_without_main.lex");

    assert_eq!(
        object.symbols().keys().collect::<Vec<_>>(),
        vec![&String::from("helper")]
    );
}
