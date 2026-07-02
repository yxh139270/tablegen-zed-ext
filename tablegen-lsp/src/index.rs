use anyhow::Result;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolKind {
    Def,
    Class,
    Multiclass,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolLocation {
    pub kind: SymbolKind,
    pub path: PathBuf,
    pub line: u32,
    pub character: u32,
}

pub type SymbolIndex = HashMap<String, Vec<SymbolLocation>>;

pub fn index_workspace(root: &Path) -> Result<SymbolIndex> {
    let root = root.canonicalize()?;
    let mut index = SymbolIndex::new();

    for entry in WalkDir::new(&root) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let path = entry.path();
        let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        if ext != "td" && ext != "tdinc" {
            continue;
        }

        let source = fs::read_to_string(path)?;
        for (line_number, line) in source.lines().enumerate() {
            if let Some((kind, name, character)) = parse_symbol_line(line) {
                index.entry(name).or_default().push(SymbolLocation {
                    kind,
                    path: path.canonicalize()?,
                    line: line_number as u32,
                    character,
                });
            }
        }
    }

    Ok(index)
}

fn parse_symbol_line(line: &str) -> Option<(SymbolKind, String, u32)> {
    for (prefix, kind) in [
        ("def ", SymbolKind::Def),
        ("class ", SymbolKind::Class),
        ("multiclass ", SymbolKind::Multiclass),
    ] {
        if let Some(rest) = line.trim_start().strip_prefix(prefix) {
            let name: String = rest
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                .collect();
            if !name.is_empty() {
                let character = line.find(&name).unwrap_or(0) as u32;
                return Some((kind, name, character));
            }
        }
    }

    None
}
