//! SARC, the archives the game keeps its message files in, little endian only
//! written back w/ the files in the order and under the name hashes they came w/, each starting as aligned as it did,
//! since the game uses some files (effects, textures) in place and their insides count on it

/// one file and how the archive knows it
#[derive(Debug, Clone, PartialEq, Eq)]
struct File {
    hash: u32,
    /// the top byte of the name's attributes, which tells files w/ the same hash apart
    attribute: u8,
    name: Option<String>,
    data: Vec<u8>,
    /// what the file's start in the archive was a multiple of
    align: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sarc {
    files: Vec<File>,
    multiplier: u32,
    version: u16,
    /// what the data's start was a multiple of
    align: usize,
}

/// the largest power of two, up to 0x2000, that at is a multiple of
fn alignment(at: usize) -> usize {
    let mut align = 0x2000;
    while align > 4 && !at.is_multiple_of(align) {
        align /= 2;
    }
    align
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

impl Sarc {
    pub fn read(bytes: &[u8]) -> Option<Sarc> {
        if bytes.get(..4)? != b"SARC" || bytes.get(6..8)? != [0xFF, 0xFE] {
            return None;
        }
        let (header, data_start, version) = (u16_at(bytes, 4)? as usize, u32_at(bytes, 0x0C)? as usize, u16_at(bytes, 0x10)?);
        if bytes.get(header..header + 4)? != b"SFAT" {
            return None;
        }
        let (count, multiplier) = (u16_at(bytes, header + 6)? as usize, u32_at(bytes, header + 8)?);
        let names = header + 0x0C + count * 16;
        if bytes.get(names..names + 4)? != b"SFNT" {
            return None;
        }
        let names = names + 8;
        let mut files = Vec::with_capacity(count);
        for index in 0..count {
            let node = header + 0x0C + index * 16;
            let (hash, attributes, start, end) = (u32_at(bytes, node)?, u32_at(bytes, node + 4)?, u32_at(bytes, node + 8)?, u32_at(bytes, node + 12)?);
            let name = match attributes >> 24 {
                0 => None,
                _ => {
                    let at = names + (attributes & 0xFF_FFFF) as usize * 4;
                    let name = bytes.get(at..)?.split(|&byte| byte == 0).next()?;
                    Some(String::from_utf8(name.to_vec()).ok()?)
                }
            };
            let data = bytes.get(data_start + start as usize..data_start + end as usize)?.to_vec();
            let align = alignment(data_start + start as usize);
            files.push(File { hash, attribute: (attributes >> 24) as u8, name, data, align });
        }
        Some(Sarc { files, multiplier, version, align: alignment(data_start) })
    }

    /// the file whose name ends w/ suffix, its name and bytes
    pub fn find(&self, suffix: &str) -> Option<(&str, &[u8])> {
        let file = self.files.iter().find(|file| file.name.as_deref().is_some_and(|name| name.ends_with(suffix)))?;
        Some((file.name.as_deref()?, &file.data))
    }

    /// puts data in place of the named file's, false when there's no such file
    pub fn replace(&mut self, name: &str, data: Vec<u8>) -> bool {
        match self.files.iter_mut().find(|file| file.name.as_deref() == Some(name)) {
            Some(file) => {
                file.data = data;
                true
            }
            None => false,
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut names = Vec::new();
        let mut nodes = Vec::new();
        let mut data: Vec<u8> = Vec::new();
        for file in &self.files {
            let attributes = match &file.name {
                Some(name) => {
                    let at = names.len() / 4;
                    names.extend_from_slice(name.as_bytes());
                    names.push(0);
                    names.resize(names.len().next_multiple_of(4), 0);
                    (file.attribute as u32) << 24 | at as u32
                }
                None => 0,
            };
            // the data starts at a multiple of every file's alignment, so a start within it keeps the file's
            data.resize(data.len().next_multiple_of(file.align), 0);
            let start = data.len() as u32;
            data.extend_from_slice(&file.data);
            nodes.extend([file.hash, attributes, start, data.len() as u32].iter().flat_map(|word| word.to_le_bytes()));
        }
        let tables = 0x14 + 0x0C + nodes.len() + 8 + names.len();
        let data_align = self.files.iter().map(|file| file.align).fold(self.align, usize::max);
        let data_start = tables.next_multiple_of(data_align);
        let mut out = Vec::with_capacity(data_start + data.len());
        out.extend_from_slice(b"SARC");
        out.extend_from_slice(&0x14u16.to_le_bytes());
        out.extend_from_slice(&[0xFF, 0xFE]);
        out.extend_from_slice(&((data_start + data.len()) as u32).to_le_bytes());
        out.extend_from_slice(&(data_start as u32).to_le_bytes());
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(b"SFAT");
        out.extend_from_slice(&0x0Cu16.to_le_bytes());
        out.extend_from_slice(&(self.files.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.multiplier.to_le_bytes());
        out.extend_from_slice(&nodes);
        out.extend_from_slice(b"SFNT");
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&names);
        out.resize(data_start, 0);
        out.extend_from_slice(&data);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Sarc {
        let file = |hash, name: &str, data: &[u8], align| File { hash, attribute: 1, name: Some(name.to_owned()), data: data.to_vec(), align };
        Sarc {
            files: vec![file(1, "a/first.msbt", b"one", 16), file(2, "a/second.ptcl", b"second file", 128)],
            multiplier: 0x65,
            version: 0x100,
            align: 16,
        }
    }

    #[test]
    fn an_archive_reads_back_as_written() {
        let archive = sample();
        let bytes = archive.bytes();
        let read = Sarc::read(&bytes).unwrap();
        assert_eq!(read.files.iter().map(|file| &file.data).collect::<Vec<_>>(), archive.files.iter().map(|file| &file.data).collect::<Vec<_>>());
        assert!(read.files.iter().zip(&archive.files).all(|(read, written)| read.align >= written.align));
        assert_eq!(bytes.len() % 128, 11, "the last file ends where it ends");
    }

    #[test]
    fn a_replaced_file_moves_the_rest_and_keeps_alignment() {
        let mut archive = sample();
        assert!(archive.replace("a/first.msbt", vec![7; 21]));
        assert!(!archive.replace("a/third.msbt", Vec::new()));
        let read = Sarc::read(&archive.bytes()).unwrap();
        assert_eq!(read.find("first.msbt"), Some(("a/first.msbt", [7u8; 21].as_slice())));
        assert_eq!(read.find("second.ptcl").map(|(_, data)| data), Some(b"second file".as_slice()));
        let second = &read.files[1];
        assert!(second.align >= 128, "the file that started on 128 still does");
    }
}
