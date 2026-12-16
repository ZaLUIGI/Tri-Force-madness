//! the game's own pictures and font, read from the player's dump as the game runs, for the screens this program draws

use std::collections::HashMap;

use zakuro::texture::{sample_texel, TextureFormat};

/// straight RGBA texels, upright, row by row
#[derive(Clone)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub texels: Vec<[u8; 4]>,
}

impl Picture {
    /// the texels as bytes, for a texture
    pub fn bytes(&self) -> Vec<u8> {
        self.texels.iter().flatten().copied().collect()
    }
}

/// a layout picture's format numbers, as the PICA numbers them
const LAYOUT_FORMATS: [u32; 14] = [7, 8, 9, 5, 6, 3, 1, 2, 4, 0, 12, 13, 10, 11];

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// a texture of the PICA's, width by height texels in its tiled order
pub fn decode(data: &[u8], format: TextureFormat, width: usize, height: usize) -> Picture {
    let texels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| sample_texel(data, format, width as u32, x as u32, y as u32)).collect();
    Picture { width, height, texels }
}

/// a layout picture's texture as the GPU reads it, from the file's start: its PICA format number and its width and height,
/// kept on its side, each stored row a column of the picture
pub fn layout_texture(file: &[u8]) -> Option<(u32, usize, usize)> {
    let image = file.len().checked_sub(0x14)?;
    if file.get(image..image + 4)? != b"imag" {
        return None;
    }
    let (width, height) = (u16_at(file, image + 8)? as usize, u16_at(file, image + 10)? as usize);
    let format = *LAYOUT_FORMATS.get(*file.get(image + 14)? as usize)?;
    let padded = |size: usize| size.next_power_of_two().max(8);
    Some((format, padded(height), padded(width)))
}

/// a layout picture, a BFLIM: its texels, then a header and the image block closing the file
pub fn layout_picture(file: &[u8]) -> Option<Picture> {
    let image = file.len().checked_sub(0x14)?;
    let (width, height) = (u16_at(file, image + 8)? as usize, u16_at(file, image + 10)? as usize);
    let (format, stored_width, stored_height) = layout_texture(file)?;
    let stored = decode(file, TextureFormat::from_raw(format), stored_width, stored_height);
    // most are kept transposed; one turned a quarter is also upside down, its stored columns running from the bottom
    let turned = file.get(image + 15)? & 0xC == 4;
    let row = |y: usize| if turned { stored.width - 1 - y } else { y };
    let texels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| stored.texels[x * stored.width + row(y)]).collect();
    Some(Picture { width, height, texels })
}

/// a picture in a CTPK as the GPU reads it: its bytes, every size, and its PICA format number, size and how many sizes
pub struct PackedTexture<'a> {
    pub name: String,
    pub data: &'a [u8],
    pub format: u32,
    pub width: usize,
    pub height: usize,
    pub levels: u32,
}

/// every picture of a CTPK, the game's icon packs, none when it isn't one
pub fn packed_textures(file: &[u8]) -> Vec<PackedTexture<'_>> {
    if file.get(..4) != Some(b"CTPK") {
        return Vec::new();
    }
    let (Some(count), Some(textures)) = (u16_at(file, 6), u32_at(file, 8)) else { return Vec::new() };
    (0..count as usize)
        .filter_map(|index| {
            let entry = 0x20 + index * 0x20;
            let at = u32_at(file, entry)? as usize;
            let end = at + file.get(at..)?.iter().position(|&byte| byte == 0)?;
            let (size, offset) = (u32_at(file, entry + 4)? as usize, u32_at(file, entry + 8)? as usize);
            Some(PackedTexture {
                name: String::from_utf8_lossy(file.get(at..end)?).into_owned(),
                data: file.get(textures as usize + offset..textures as usize + offset + size)?,
                format: u32_at(file, entry + 12)?,
                width: u16_at(file, entry + 16)? as usize,
                height: u16_at(file, entry + 18)? as usize,
                levels: (*file.get(entry + 20)? as u32).max(1),
            })
        })
        .collect()
}

/// one picture of a CTPK by its name
pub fn icon(file: &[u8], name: &str) -> Option<Picture> {
    let texture = packed_textures(file).into_iter().find(|texture| texture.name == name)?;
    Some(decode(texture.data, TextureFormat::from_raw(texture.format), texture.width, texture.height))
}

/// how a glyph sits on the line, in the font's texels
#[derive(Clone, Copy, Default)]
pub struct Width {
    /// space before the glyph's picture
    pub left: f32,
    /// how far the pen moves after it
    pub advance: f32,
}

/// a glyph's alpha around its letters
const EDGE: f32 = 7.0 / 15.0;

/// a BFFNT: one sheet of glyphs w/ their widths, and which glyph each character is
pub struct Font {
    /// white, the glyphs' letters in the alpha
    pub fill: Picture,
    /// white, the glyphs' letters and the edge around them in the alpha
    pub edge: Picture,
    pub cell: (usize, usize),
    columns: usize,
    /// from the top of a cell down to the line
    pub ascent: f32,
    glyphs: HashMap<char, usize>,
    widths: HashMap<usize, Width>,
    fallback: Width,
}

impl Font {
    pub fn read(file: &[u8]) -> Option<Font> {
        let info = u16_at(file, 6)? as usize;
        let ascent = *file.get(info + 11)? as f32;
        let fallback = Width { left: *file.get(info + 0x10)? as i8 as f32, advance: *file.get(info + 0x12)? as f32 };
        let (glyph_pages, width_pages, map_pages) = (u32_at(file, info + 0x14)? as usize, u32_at(file, info + 0x18)? as usize, u32_at(file, info + 0x1C)? as usize);

        let pages = glyph_pages.checked_sub(8)?;
        let cell = (*file.get(pages + 8)? as usize, *file.get(pages + 9)? as usize);
        let size = u32_at(file, pages + 12)? as usize;
        let format = TextureFormat::from_raw(u16_at(file, pages + 18)? as u32);
        let columns = u16_at(file, pages + 20)? as usize;
        let (width, height) = (u16_at(file, pages + 24)? as usize, u16_at(file, pages + 26)? as usize);
        let data = u32_at(file, pages + 28)? as usize;
        let sheet = decode(file.get(data..data + size)?, format, width, height);
        // the edge is kept at just under half, the letters above it
        let split = |weight: fn(f32) -> f32| Picture {
            texels: sheet.texels.iter().map(|texel| [255, 255, 255, (weight(texel[3] as f32 / 255.0) * 255.0).round() as u8]).collect(),
            ..sheet.clone()
        };
        let fill = split(|alpha| ((alpha - EDGE) / (1.0 - EDGE)).clamp(0.0, 1.0));
        let edge = split(|alpha| (alpha / EDGE).min(1.0));

        let mut widths = HashMap::new();
        let mut at = width_pages;
        while at >= 8 {
            let block = at - 8;
            let (first, last) = (u16_at(file, block + 8)? as usize, u16_at(file, block + 10)? as usize);
            for index in first..=last {
                let entry = block + 16 + (index - first) * 3;
                widths.insert(index, Width { left: *file.get(entry)? as i8 as f32, advance: *file.get(entry + 2)? as f32 });
            }
            at = u32_at(file, block + 12)? as usize;
        }

        let mut glyphs = HashMap::new();
        let mut at = map_pages;
        while at >= 8 {
            let block = at - 8;
            let (first, last, method) = (u16_at(file, block + 8)? as u32, u16_at(file, block + 10)? as u32, u16_at(file, block + 12)?);
            let entries = block + 20;
            let mut map = |code: u32, index: u16| {
                if let (Some(c), false) = (char::from_u32(code), index == u16::MAX) {
                    glyphs.insert(c, index as usize);
                }
            };
            match method {
                0 => {
                    let start = u16_at(file, entries)?;
                    for code in first..=last {
                        map(code, start + (code - first) as u16);
                    }
                }
                1 => {
                    for code in first..=last {
                        map(code, u16_at(file, entries + (code - first) as usize * 2)?);
                    }
                }
                _ => {
                    for pair in 0..u16_at(file, entries)? as usize {
                        map(u16_at(file, entries + 2 + pair * 4)? as u32, u16_at(file, entries + 4 + pair * 4)?);
                    }
                }
            }
            at = u32_at(file, block + 16)? as usize;
        }
        Some(Font { fill, edge, cell, columns, ascent, glyphs, widths, fallback })
    }

    /// where a character's glyph is on the sheet, its corner in texels, and how it sits on the line
    pub fn glyph(&self, c: char) -> ((usize, usize), Width) {
        let index = self.glyphs.get(&c).or(self.glyphs.get(&'?')).copied().unwrap_or(0);
        // cells keep a texel's gap around them
        let corner = ((index % self.columns) * (self.cell.0 + 1) + 1, (index / self.columns) * (self.cell.1 + 1) + 1);
        (corner, self.widths.get(&index).copied().unwrap_or(self.fallback))
    }

    /// how long a line of text is, in the font's texels
    pub fn width(&self, text: &str) -> f32 {
        text.chars().map(|c| self.glyph(c).1.advance).sum()
    }
}
