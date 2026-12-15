//! the textures in a BCH, the 3D model files of the game's heroes and their outfits
//! a BCH holds its parts as offsets from the start of each section, a table at its end says which words to turn into file offsets

/// one texture: its name, where its bytes start, its PICA format number and size, and how many sizes it has
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    pub name: String,
    pub offset: usize,
    pub format: u32,
    pub width: u32,
    pub height: u32,
    pub levels: u32,
}

struct Sections {
    content: usize,
    strings: usize,
    commands: usize,
    raw: usize,
    raw_ext: usize,
    relocations: usize,
    relocations_len: usize,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// the BCH's textures, none when it isn't one this can read
pub fn textures(file: &[u8]) -> Vec<Texture> {
    read(file).unwrap_or_default()
}

fn read(file: &[u8]) -> Option<Vec<Texture>> {
    if file.get(..4)? != b"BCH\0" {
        return None;
    }
    let section = |index: usize| word(file, 8 + index * 4).map(|offset| offset as usize);
    let sections = Sections {
        content: section(0)?,
        strings: section(1)?,
        commands: section(2)?,
        raw: section(3)?,
        raw_ext: section(4)?,
        relocations: section(5)?,
        relocations_len: section(11)?,
    };
    let mut bytes = file.to_vec();
    relocate(&mut bytes, &sections)?;

    // the content starts w/ 15 lists of what the file holds (models, materials, shaders, textures...), each an offset, count and name tree
    let (list, count) = (word(&bytes, sections.content + 3 * 12)? as usize, word(&bytes, sections.content + 3 * 12 + 4)? as usize);
    (0..count).map(|index| texture(&bytes, word(&bytes, list + index * 4)? as usize)).collect()
}

/// turns the words the relocation table names into offsets from the file's start
fn relocate(bytes: &mut [u8], sections: &Sections) -> Option<()> {
    for entry in (0..sections.relocations_len).step_by(4) {
        let value = word(bytes, sections.relocations + entry)?;
        let (at, kind) = ((value & 0x01FF_FFFF) as usize, value >> 25);
        let (word_at, base) = match kind {
            1 => (sections.content + at, sections.strings),
            0 => (sections.content + at * 4, sections.content),
            2 => (sections.content + at * 4, sections.commands),
            4 => (sections.content + at * 4, sections.raw),
            9 => (sections.content + at * 4, sections.raw_ext),
            5..=8 | 0x25..=0x28 => (sections.commands + at * 4, sections.raw),
            0x0A..=0x0D | 0x2A..=0x2E => (sections.commands + at * 4, sections.raw_ext),
            _ => continue,
        };
        let old = word(bytes, word_at)?;
        bytes.get_mut(word_at..word_at + 4)?.copy_from_slice(&old.wrapping_add(base as u32).to_le_bytes());
    }
    Some(())
}

/// a texture's entry: its GPU commands, then its format, size count and name
fn texture(bytes: &[u8], at: usize) -> Option<Texture> {
    let (commands, words) = (word(bytes, at)? as usize, word(bytes, at + 4)? as usize);
    let levels = *bytes.get(at + 0x19)? as u32;
    let name_at = word(bytes, at + 0x1C)? as usize;
    let name = bytes.get(name_at..)?.split(|&byte| byte == 0).next()?;
    let registers = registers(bytes, commands, words)?;
    let size = registers.iter().find(|(register, _)| *register == 0x82)?.1;
    let offset = registers.iter().find(|(register, _)| *register == 0x85)?.1 as usize;
    let format = registers.iter().find(|(register, _)| *register == 0x8E)?.1 & 0xF;
    Some(Texture {
        name: String::from_utf8_lossy(name).into_owned(),
        offset,
        format,
        width: size >> 16,
        height: size & 0xFFFF,
        levels: levels.max(1),
    })
}

/// the register writes in a list of PICA commands, as register and value
fn registers(bytes: &[u8], at: usize, words: usize) -> Option<Vec<(u32, u32)>> {
    let words: Vec<u32> = (0..words).map(|index| word(bytes, at + index * 4)).collect::<Option<_>>()?;
    let mut writes = Vec::new();
    let mut index = 0;
    while index + 1 < words.len() {
        let (value, header) = (words[index], words[index + 1]);
        index += 2;
        let (register, extra, consecutive) = (header & 0xFFFF, (header >> 20) & 0x7FF, header >> 31 == 1);
        writes.push((register, value));
        for more in 0..extra {
            let register = if consecutive { register + more + 1 } else { register };
            writes.push((register, *words.get(index)?));
            index += 1;
        }
        // each command starts on an 8 byte boundary
        index += index % 2;
    }
    Some(writes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_isnt_a_bch_has_no_textures() {
        assert!(textures(b"").is_empty());
        assert!(textures(b"SARC and more").is_empty());
    }

    /// consecutive writes go to the next registers, others all to the one named
    #[test]
    fn commands_give_their_register_writes() {
        let commands: Vec<u8> = [0x10, 0x8000_0082 | (1 << 20), 0x20, 0, 0x30, 0x0000_0085]
            .iter()
            .flat_map(|word: &u32| word.to_le_bytes())
            .collect();
        assert_eq!(registers(&commands, 0, 6), Some(vec![(0x82, 0x10), (0x83, 0x20), (0x85, 0x30)]));
    }
}
