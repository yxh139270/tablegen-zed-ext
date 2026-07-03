use crate::index::{SymbolIndex, SymbolLocation};
use lsp_types::{Location, Position, Range, Url};
use std::fs;

pub fn find_definition<'a>(index: &'a SymbolIndex, name: &str) -> Option<&'a SymbolLocation> {
    index.get(name).and_then(|locations| locations.first())
}

pub fn definition_for_name(index: &SymbolIndex, name: &str) -> Option<Location> {
    let definition = find_definition(index, name)?;
    let uri = Url::from_file_path(&definition.path).ok()?;
    Some(Location {
        uri,
        range: Range {
            start: Position::new(definition.line, definition.character),
            end: Position::new(definition.line, definition.character),
        },
    })
}

pub fn symbol_for_position(uri: &Url, position: Position) -> Option<String> {
    let path = uri.to_file_path().ok()?;
    let source = fs::read_to_string(path).ok()?;
    let line = source.lines().nth(position.line as usize)?;
    Some(symbol_at_position(line, position.character as usize)?.to_string())
}

pub fn definition_for_position(index: &SymbolIndex, uri: &Url, position: Position) -> Option<Location> {
    let name = symbol_for_position(uri, position)?;
    definition_for_name(index, &name)
}

fn symbol_at_position(line: &str, character: usize) -> Option<&str> {
    if character > line.len() {
        return None;
    }

    let bytes = line.as_bytes();
    let mut start = character;
    while start > 0 && is_symbol_byte(bytes[start - 1]) {
        start -= 1;
    }

    let mut end = character;
    while end < bytes.len() && is_symbol_byte(bytes[end]) {
        end += 1;
    }

    if start == end {
        return None;
    }

    Some(&line[start..end])
}

fn is_symbol_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}
