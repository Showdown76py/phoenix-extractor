use anyhow::Result;
use memmap2::Mmap;
use regex::bytes::Regex;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    path::Path,
};

pub struct Scan {
    pub package_versions: Vec<String>,
    pub rust_libraries: BTreeMap<String, Vec<String>>,
}

pub fn scan(binary: &Path) -> Result<Scan> {
    let map = unsafe { Mmap::map(&File::open(binary)?)? };
    let texts = |pattern: &str| -> Result<BTreeSet<String>> {
        Ok(Regex::new(pattern)?
            .captures_iter(&map)
            .map(|c| String::from_utf8_lossy(&c[1]).into_owned())
            .collect())
    };
    let mut rust_libraries: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for text in texts(r"(?-u)_crates__([a-zA-Z0-9_-]+-[0-9]+\.[0-9]+\.[0-9]+[a-zA-Z0-9.+-]*)/")? {
        let split = text.match_indices('-').map(|(i, _)| i).find(|&i| {
            text[i + 1..].starts_with(|c: char| c.is_ascii_digit()) && text[i + 1..].contains('.')
        });
        if let Some(i) = split {
            rust_libraries
                .entry(text[..i].into())
                .or_default()
                .push(text[i + 1..].into());
        }
    }
    Ok(Scan {
        package_versions: texts(r"(?-u)([0-9]+\.[0-9]+\.[0-9]+-dev\.[0-9]{14}\.g[0-9a-f]{7})")?
            .into_iter()
            .collect(),
        rust_libraries,
    })
}
