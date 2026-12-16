//! the textures in a BCH, the 3D model files of the game's heroes and their outfits
//! a BCH holds its parts as offsets from the start of each section, a table at its end says which words to turn into file offsets

/// the content's lists of models and of textures
const MODELS: usize = 0;
const TEXTURES: usize = 3;
/// the relocation that marks an index list of 16 bit numbers, the other kind holds bytes
const WIDE_INDICES: u32 = 0x27;
/// the GPU registers a mesh's commands set: where its vertices are and how they're laid out, where its indices are and how many
const ATTRIBUTE_FORMATS: u32 = 0x201;
const ATTRIBUTE_COUNT: u32 = 0x202;
const BUFFER_OFFSET: u32 = 0x203;
const BUFFER_ORDER: u32 = 0x204;
const BUFFER_LAYOUT: u32 = 0x205;
const SHADER_INPUTS: u32 = 0x2BB;
const INDICES: u32 = 0x227;
const INDEX_COUNT: u32 = 0x228;
/// the shader inputs the models feed their texture coordinates, bone numbers and bone weights to
const TEXTURE_INPUT: u32 = 4;
const BONE_INPUT: u32 = 7;
const WEIGHT_INPUT: u32 = 8;

/// a triangle in texture coordinates, 0 to 1 across, 0 at the bottom to 1 at the top
pub type Triangle = [[f32; 2]; 3];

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

/// a BCH w/ its offsets turned into file offsets, and the index lists w/ 16 bit numbers
struct Relocated {
    bytes: Vec<u8>,
    content: usize,
    wide_indices: Vec<u32>,
}

fn relocated(file: &[u8]) -> Option<Relocated> {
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
    let wide_indices = relocate(&mut bytes, &sections)?;
    Some(Relocated { bytes, content: sections.content, wide_indices })
}

/// the content starts w/ 15 lists of what the file holds (models, materials, shaders, textures...), each an offset, count and name tree
fn list(file: &Relocated, kind: usize) -> Option<Vec<usize>> {
    let (list, count) = (word(&file.bytes, file.content + kind * 12)? as usize, word(&file.bytes, file.content + kind * 12 + 4)? as usize);
    (0..count).map(|index| word(&file.bytes, list + index * 4).map(|at| at as usize)).collect()
}

fn read(file: &[u8]) -> Option<Vec<Texture>> {
    let file = relocated(file)?;
    list(&file, TEXTURES)?.into_iter().map(|at| texture(&file.bytes, at)).collect()
}

/// the texture coordinates of every model's triangles drawn w/ the material named that a bone picked moves,
/// none when the file isn't one this can read
pub fn triangles(file: &[u8], material: &str, picked: impl Fn(&str) -> bool) -> Vec<Triangle> {
    let Some(file) = relocated(file) else { return Vec::new() };
    let models = list(&file, MODELS).unwrap_or_default();
    models.into_iter().flat_map(|model| model_triangles(&file, model, material, &picked).unwrap_or_default()).collect()
}

/// a model starts w/ its flags and place, then its materials and meshes, then past 0x28 bytes its bones, each an offset, count and name tree
fn model_triangles(file: &Relocated, model: usize, material: &str, picked: &impl Fn(&str) -> bool) -> Option<Vec<Triangle>> {
    let bytes = &file.bytes;
    let at = |offset: usize| word(bytes, model + offset).map(|value| value as usize);
    let materials = names(bytes, at(0x3C)?, at(0x38)?)?;
    let bones: Vec<bool> = names(bytes, at(0x78)?, at(0x74)?)?.iter().map(|name| picked(name)).collect();
    let mut found = Vec::new();
    for mesh in (0..at(0x44)?).map(|index| at(0x40).map(|meshes| meshes + index * 0x38)) {
        let mesh = mesh?;
        let used = u16::from_le_bytes(bytes.get(mesh..mesh + 2)?.try_into().ok()?) as usize;
        if materials.get(used).map(String::as_str) == Some(material) {
            found.extend(mesh_triangles(file, mesh, &bones)?);
        }
    }
    Some(found)
}

/// the names in a name tree, in the order of what they name, the tree's first entry being its root
fn names(bytes: &[u8], tree: usize, count: usize) -> Option<Vec<String>> {
    (1..=count)
        .map(|entry| {
            let name = word(bytes, tree + entry * 12 + 8)? as usize;
            Some(String::from_utf8_lossy(bytes.get(name..)?.split(|&byte| byte == 0).next()?).into_owned())
        })
        .collect()
}

/// where an attribute sits in a vertex, and how many bytes each of its values takes
#[derive(Clone, Copy)]
struct Attribute {
    offset: usize,
    size: usize,
}

/// a mesh: its vertices' layout, then its groups of triangles, each w/ the bones its vertices name
fn mesh_triangles(file: &Relocated, mesh: usize, picked_bones: &[bool]) -> Option<Vec<Triangle>> {
    let bytes = &file.bytes;
    let setup = registers(bytes, word(bytes, mesh + 8)? as usize, word(bytes, mesh + 12)? as usize)?;
    let register = |number: u32| setup.iter().rev().find(|(register, _)| *register == number).map(|(_, value)| *value);
    let layout = register(BUFFER_LAYOUT)?;
    let (buffer, stride) = (register(BUFFER_OFFSET)? as usize, ((layout >> 16) & 0xFF) as usize);
    let attributes = attributes(register(ATTRIBUTE_FORMATS)? as u64 | (register(ATTRIBUTE_COUNT)? as u64) << 32, register(BUFFER_ORDER)?, layout >> 28);
    let inputs = register(SHADER_INPUTS)?;
    let input = |wanted: u32| (0..attributes.len()).find(|&index| (inputs >> (index * 4)) & 0xF == wanted).and_then(|index| attributes[index]);
    let (texture, bone, weight) = (input(TEXTURE_INPUT)?, input(BONE_INPUT), input(WEIGHT_INPUT));
    if texture.size != 4 {
        return None;
    }
    let float = |at: usize| Some(f32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));

    let (groups, count) = (word(bytes, mesh + 0x10)? as usize, word(bytes, mesh + 0x14)? as usize);
    let mut found = Vec::new();
    for group in (0..count).map(|index| groups + index * 0x34) {
        let nodes = u16::from_le_bytes(bytes.get(group + 2..group + 4)?.try_into().ok()?) as usize;
        let nodes: Vec<bool> = (0..nodes).map(|node| Some(*picked_bones.get(u16::from_le_bytes(bytes.get(group + 4 + node * 2..group + 6 + node * 2)?.try_into().ok()?) as usize)?)).collect::<Option<_>>()?;
        // one bone moves the whole group, its vertices' bone numbers mean nothing
        let moved = |vertex: usize| match (nodes.as_slice(), bone, weight) {
            ([only], ..) => *only,
            (_, Some(bone), Some(weight)) if bone.size == 1 && weight.size == 1 => (0..2).any(|pair| {
                let (number, share) = (bytes.get(vertex + bone.offset + pair), bytes.get(vertex + weight.offset + pair));
                share.is_some_and(|&share| share > 0) && number.and_then(|&number| nodes.get(number as usize)).is_some_and(|&picked| picked)
            }),
            _ => false,
        };
        let commands = registers(bytes, word(bytes, group + 0x2C)? as usize, word(bytes, group + 0x30)? as usize)?;
        let face = |number: u32| commands.iter().find(|(register, _)| *register == number).map(|(_, value)| *value);
        let (indices, total) = ((face(INDICES)? & 0x7FFF_FFFF) as usize, face(INDEX_COUNT)? as usize);
        let wide = file.wide_indices.contains(&(indices as u32));
        let index = |at: usize| if wide { bytes.get(indices + at * 2..indices + at * 2 + 2).map(|pair| u16::from_le_bytes([pair[0], pair[1]]) as usize) } else { bytes.get(indices + at).map(|&byte| byte as usize) };
        for first in (0..total / 3).map(|triangle| triangle * 3) {
            let corners: [usize; 3] = [index(first)?, index(first + 1)?, index(first + 2)?].map(|vertex| buffer + vertex * stride);
            if corners.iter().any(|&vertex| moved(vertex)) {
                let at = |vertex: usize| Some([float(vertex + texture.offset)?, float(vertex + texture.offset + 4)?]);
                found.push([at(corners[0])?, at(corners[1])?, at(corners[2])?]);
            }
        }
    }
    Some(found)
}

/// each attribute's place in a vertex, from the formats (a type and count per 4 bits) and the order they're laid out in,
/// none for one this doesn't read
fn attributes(formats: u64, order: u32, count: u32) -> Vec<Option<Attribute>> {
    let mut attributes = vec![None; count as usize];
    let mut offset: usize = 0;
    for slot in 0..count {
        let index = ((order >> (slot * 4)) & 0xF) as usize;
        let format = (formats >> (index * 4)) & 0xF;
        let size = [1, 1, 2, 4][(format & 3) as usize];
        let values = ((format >> 2) & 3) as usize + 1;
        offset = offset.next_multiple_of(size);
        if let Some(attribute) = attributes.get_mut(index) {
            *attribute = Some(Attribute { offset, size });
        }
        offset += size * values;
    }
    attributes
}

/// turns the words the relocation table names into offsets from the file's start,
/// giving the index lists whose numbers are 16 bit, which only the kind of their entry tells
fn relocate(bytes: &mut [u8], sections: &Sections) -> Option<Vec<u32>> {
    let mut wide = Vec::new();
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
        let new = word(bytes, word_at)?.wrapping_add(base as u32);
        bytes.get_mut(word_at..word_at + 4)?.copy_from_slice(&new.to_le_bytes());
        if kind == WIDE_INDICES {
            wide.push(new & 0x7FFF_FFFF);
        }
    }
    Some(wide)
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

    /// the hero models' vertices: 3 floats, 2 floats, 3 signed bytes, 2 bytes and 2 bytes, laid out in order
    #[test]
    fn attributes_sit_one_after_another_each_on_its_own_size() {
        let places: Vec<Option<(usize, usize)>> = attributes(0x5587B, 0x43210, 5).into_iter().map(|attribute| attribute.map(|at| (at.offset, at.size))).collect();
        assert_eq!(places, vec![Some((0, 4)), Some((12, 4)), Some((20, 1)), Some((23, 1)), Some((25, 1))]);
        // a short after a single byte starts on the next even byte
        assert_eq!(attributes(0x60, 0x10, 2)[1].map(|at| at.offset), Some(2));
    }
}
