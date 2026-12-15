//! the game's BYAML data files, read only: arrays, dictionaries, strings and numbers

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Array(Vec<Value>),
    Dict(BTreeMap<String, Value>),
    Text(String),
    Bool(bool),
    Int(i32),
    Float(f32),
    Null,
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Dict(dict) => dict.get(key),
            _ => None,
        }
    }

    pub fn items(&self) -> &[Value] {
        match self {
            Value::Array(items) => items,
            _ => &[],
        }
    }

    pub fn int(&self) -> Option<i32> {
        match self {
            Value::Int(number) => Some(*number),
            _ => None,
        }
    }
}

const ARRAY: u8 = 0xC0;
const DICT: u8 = 0xC1;
/// how deep containers may nest, so a broken file can't loop
const DEEPEST: usize = 32;

struct File<'a> {
    bytes: &'a [u8],
    keys: Vec<String>,
    texts: Vec<String>,
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// a table of strings: its count in the header's upper 24 bits, then where each starts
fn strings(bytes: &[u8], at: usize) -> Option<Vec<String>> {
    if at == 0 {
        return Some(Vec::new());
    }
    let count = (u32_at(bytes, at)? >> 8) as usize;
    (0..count)
        .map(|index| {
            let start = at + u32_at(bytes, at + 4 + index * 4)? as usize;
            let end = start + bytes.get(start..)?.iter().position(|&byte| byte == 0)?;
            Some(String::from_utf8_lossy(&bytes[start..end]).into_owned())
        })
        .collect()
}

impl File<'_> {
    fn value(&self, kind: u8, raw: u32, depth: usize) -> Option<Value> {
        Some(match kind {
            0xA0 => Value::Text(self.texts.get(raw as usize)?.clone()),
            ARRAY | DICT => self.node(raw as usize, depth + 1)?,
            0xD0 => Value::Bool(raw != 0),
            0xD1 | 0xD3 => Value::Int(raw as i32),
            0xD2 => Value::Float(f32::from_bits(raw)),
            0xFF => Value::Null,
            _ => return None,
        })
    }

    fn node(&self, at: usize, depth: usize) -> Option<Value> {
        if depth > DEEPEST {
            return None;
        }
        let header = u32_at(self.bytes, at)?;
        let (kind, count) = (header as u8, (header >> 8) as usize);
        match kind {
            ARRAY => {
                let kinds = self.bytes.get(at + 4..at + 4 + count)?;
                let values = at + 4 + count.next_multiple_of(4);
                let items = kinds.iter().enumerate().map(|(index, &kind)| self.value(kind, u32_at(self.bytes, values + index * 4)?, depth));
                Some(Value::Array(items.collect::<Option<_>>()?))
            }
            DICT => {
                let entries = (0..count).map(|index| {
                    let entry = at + 4 + index * 8;
                    let word = u32_at(self.bytes, entry)?;
                    let key = self.keys.get((word & 0xFF_FFFF) as usize)?.clone();
                    Some((key, self.value((word >> 24) as u8, u32_at(self.bytes, entry + 4)?, depth)?))
                });
                Some(Value::Dict(entries.collect::<Option<_>>()?))
            }
            _ => None,
        }
    }
}

/// none for a file that isn't a little-endian BYAML or is broken
pub fn read(bytes: &[u8]) -> Option<Value> {
    if bytes.get(..2)? != b"YB" {
        return None;
    }
    let file = File { bytes, keys: strings(bytes, u32_at(bytes, 4)? as usize)?, texts: strings(bytes, u32_at(bytes, 8)? as usize)? };
    match u32_at(bytes, 12)? {
        0 => Some(Value::Null),
        root => file.node(root as usize, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a dictionary {"n": 7, "list": [1, 2]}, keys sorted as the format wants
    fn sample() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"YB");
        bytes.extend_from_slice(&1u16.to_le_bytes());
        for word in [16u32, 0, 36] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        // keys at 16: "list", "n"
        bytes.extend_from_slice(&(0xC2u32 | 2 << 8).to_le_bytes());
        bytes.extend_from_slice(&12u32.to_le_bytes());
        bytes.extend_from_slice(&17u32.to_le_bytes());
        bytes.extend_from_slice(b"list\0n\0\0");
        assert_eq!(bytes.len(), 36);
        // the dictionary at 36, its array at 56
        bytes.extend_from_slice(&(DICT as u32 | 2 << 8).to_le_bytes());
        bytes.extend_from_slice(&(0xC0u32 << 24).to_le_bytes());
        bytes.extend_from_slice(&56u32.to_le_bytes());
        bytes.extend_from_slice(&(1 | 0xD1u32 << 24).to_le_bytes());
        bytes.extend_from_slice(&7u32.to_le_bytes());
        bytes.extend_from_slice(&(ARRAY as u32 | 2 << 8).to_le_bytes());
        bytes.extend_from_slice(&[0xD1, 0xD1, 0, 0]);
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes
    }

    #[test]
    fn reads_a_dictionary_holding_an_array() {
        let value = read(&sample()).unwrap();
        assert_eq!(value.get("n").and_then(Value::int), Some(7));
        let list: Vec<i32> = value.get("list").unwrap().items().iter().filter_map(Value::int).collect();
        assert_eq!(list, [1, 2]);
    }

    #[test]
    fn a_broken_file_reads_as_none() {
        let mut bytes = sample();
        bytes.truncate(60);
        assert_eq!(read(&bytes), None);
        assert_eq!(read(b"no"), None);
    }
}
