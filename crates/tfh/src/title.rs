//! the title screen as this program calls the game: Heroes struck out in the logo, Madness under it,
//! and the team that made it under the copyright lines, drawn on the player's own copy as the game loads

use crate::{art::Font, bch, lms::{self, Msbt}, romfs, sarc::Sarc, yaz0};

/// the model file the title logo is a texture of
pub const PICTURES: &str = "US/Demo/PictureStory_US.bch";
const LOGO: &str = "Title_USen";
/// the PICA number of RGBA4, the logo's format
const RGBA4: u32 = 4;
/// each language's title texts, in the order of romfs::LANGUAGES
pub const TEXTS: [&str; 3] = ["US/Message/USen/LayoutTitle.msbt", "US/Message/USfr/LayoutTitle.msbt", "US/Message/USes/LayoutTitle.msbt"];
/// the second copyright line, the credit goes under it
const LAST_LINE: &str = "codevelope";
const CREDIT: &str = "\nby TeamNG3A";

/// the title screen's layouts, a plain archive
pub const LAYOUTS: &str = "Archive/Common/Lyt_Title.arc";
const TOP: &str = "blyt/Mn_Title_T.bflyt";
/// the copyright lines' boxes and how high each goes, so three lines sit where two did
const BOXES: [(&str, f32); 2] = [("T_TextBox_00", -76.0), ("T_TextBox_01", -103.0)];
/// the box the credit joins, w/ room for its line and the credit in UTF-16 bytes
const CREDITED_BOX: &str = "T_TextBox_01";
const ROOM: u16 = 128;
/// where a text box keeps its height on screen and its room for text, from its section's start
const BOX_HEIGHT: usize = 0x30;
const BOX_ROOM: usize = 0x54;

/// the game's own message font, Madness is written in it
const FONT: &str = "MessageFont.bffnt";
const WORD: &str = "Madness";
/// where Madness and the strike go in the logo texture, in its pixels from the top left
const WORD_CENTRE: (f32, f32) = (420.0, 230.0);
/// how many texture pixels a font texel takes, to stand as tall as Heroes
const WORD_SCALE: f32 = 2.0;
/// the strike's top, bottom and ends, across the middle of Heroes
const STRIKE: (usize, usize, usize, usize) = (178, 184, 332, 508);
/// Heroes' white at its top and grey at its foot, and the brown edge round it, as the logo has them
const LIGHT: [f32; 3] = [255.0, 255.0, 255.0];
const SHADE: [f32; 3] = [204.0, 204.0, 204.0];
const EDGE: [f32; 3] = [51.0, 17.0, 0.0];
const EDGE_WIDTH: i32 = 3;

/// the logo's model file w/ Madness drawn in, none when the font or the logo isn't there
pub fn logo(title: &zakuro::Title) -> Result<Vec<u8>, String> {
    let boot = romfs::read(title, romfs::FLOWS).ok().and_then(yaz0::decompress).and_then(|bytes| Sarc::read(&bytes)).ok_or(format!("{} can't be read", romfs::FLOWS))?;
    let font = boot.find(FONT).and_then(|(_, file)| Font::read(file)).ok_or(format!("no {FONT}"))?;
    let mut file = romfs::read(title, PICTURES)?.to_vec();
    let texture = bch::textures(&file).into_iter().find(|texture| texture.name == LOGO).ok_or(format!("{PICTURES} has no {LOGO}"))?;
    if texture.format != RGBA4 || texture.width % 8 != 0 {
        return Err(format!("{LOGO} isn't the logo this knows"));
    }
    let mut logo = Logo { bytes: &mut file, start: texture.offset, width: texture.width as usize, height: texture.height as usize };
    logo.check()?;
    logo.strike();
    logo.word(&font);
    Ok(file)
}

/// the title texts of one language w/ the credit under the copyright lines
pub fn credited(text: &[u8]) -> Result<Vec<u8>, String> {
    let mut msbt = Msbt::read(text).ok_or("the title texts can't be read")?;
    let line = msbt.index(LAST_LINE).ok_or(format!("no {LAST_LINE} line"))?;
    let words = lms::plain(msbt.text(line).unwrap_or_default());
    msbt.set(line, lms::utf16(&format!("{words}{CREDIT}")));
    Ok(msbt.bytes())
}

/// the title layouts w/ the copyright lines raised and room for the credit
pub fn layouts(title: &zakuro::Title) -> Result<Vec<u8>, String> {
    let mut archive = Sarc::read(romfs::read(title, LAYOUTS)?).ok_or(format!("{LAYOUTS} isn't an archive"))?;
    let (name, layout) = archive.find(TOP).ok_or(format!("{LAYOUTS} has no {TOP}"))?;
    let (name, mut layout) = (name.to_owned(), layout.to_vec());
    for (pane, height) in BOXES {
        let at = text_box(&layout, pane).ok_or(format!("{TOP} has no {pane}"))?;
        layout[at + BOX_HEIGHT..at + BOX_HEIGHT + 4].copy_from_slice(&height.to_le_bytes());
        if pane == CREDITED_BOX {
            layout[at + BOX_ROOM..at + BOX_ROOM + 2].copy_from_slice(&ROOM.to_le_bytes());
        }
    }
    archive.replace(&name, layout);
    Ok(archive.bytes())
}

/// where the named text box's section starts in a layout, its sections follow the header one after another
fn text_box(layout: &[u8], pane: &str) -> Option<usize> {
    let word = |at: usize| Some(u32::from_le_bytes(layout.get(at..at + 4)?.try_into().ok()?) as usize);
    let mut at = u16::from_le_bytes(layout.get(6..8)?.try_into().ok()?) as usize;
    while at + 8 <= layout.len() {
        let name = layout.get(at + 0x0C..at + 0x24)?.split(|&byte| byte == 0).next()?;
        if layout.get(at..at + 4)? == b"txt1" && name == pane.as_bytes() && at + BOX_ROOM + 2 <= layout.len() {
            return Some(at);
        }
        at += word(at + 4)?.max(8);
    }
    None
}

/// the logo texture inside the file, RGBA4 in the GPU's 8 by 8 tiles
struct Logo<'a> {
    bytes: &'a mut Vec<u8>,
    start: usize,
    width: usize,
    height: usize,
}

impl Logo<'_> {
    fn check(&self) -> Result<(), String> {
        let end = self.start + self.width * self.height * 2;
        if end > self.bytes.len() { Err(format!("{LOGO} runs past its file")) } else { Ok(()) }
    }

    /// a pixel's place in the file: tiles go row by row, the pixels in a tile in Morton order
    fn at(&self, x: usize, y: usize) -> usize {
        let tile = (y / 8) * (self.width / 8) + x / 8;
        let (x, y) = (x % 8, y % 8);
        let morton = (x & 1) | (y & 1) << 1 | (x & 2) << 1 | (y & 2) << 2 | (x & 4) << 2 | (y & 4) << 3;
        self.start + (tile * 64 + morton) * 2
    }

    /// lays colour over the pixel, cover is how much of it the shape covers
    fn paint(&mut self, x: usize, y: usize, colour: [f32; 3], cover: f32) {
        if x >= self.width || y >= self.height || cover <= 0.0 {
            return;
        }
        let at = self.at(x, y);
        let old = u16::from_le_bytes([self.bytes[at], self.bytes[at + 1]]);
        let channel = |shift: u32| ((old >> shift) & 15) as f32 * 17.0;
        let cover = cover.min(1.0);
        let mix = |index: usize, shift: u32| channel(shift) + (colour[index] - channel(shift)) * cover;
        let alpha = channel(0).max(cover * 255.0);
        let four = |value: f32| (value / 17.0).round().clamp(0.0, 15.0) as u16;
        let new = four(mix(0, 12)) << 12 | four(mix(1, 8)) << 8 | four(mix(2, 4)) << 4 | four(alpha);
        self.bytes[at..at + 2].copy_from_slice(&new.to_le_bytes());
    }

    fn strike(&mut self) {
        let (top, bottom, left, right) = STRIKE;
        for y in top - 2..bottom + 2 {
            for x in left - 2..right + 2 {
                let inside = (top..bottom).contains(&y) && (left..right).contains(&x);
                self.paint(x, y, if inside { LIGHT } else { EDGE }, 1.0);
            }
        }
    }

    /// Madness in the game's font, white fading to grey downward, w/ a brown edge like Heroes has
    fn word(&mut self, font: &Font) {
        let width = self.width;
        let (cell_width, cell_height) = (font.cell.0 as f32, font.cell.1 as f32);
        let left = WORD_CENTRE.0 - font.width(WORD) * WORD_SCALE / 2.0;
        let top = WORD_CENTRE.1 - cell_height * WORD_SCALE / 2.0;
        // each pixel takes the letters' alpha at its middle, between the four texels round it
        let alpha = |x: f32, y: f32| {
            let texel = |x: f32, y: f32| {
                let (x, y) = (x as usize, y as usize);
                font.fill.texels.get(y * font.fill.width + x).map_or(0.0, |texel| texel[3] as f32 / 255.0)
            };
            let (x0, y0) = (x.floor(), y.floor());
            let (fx, fy) = (x - x0, y - y0);
            let row = |y: f32| texel(x0, y) * (1.0 - fx) + texel(x0 + 1.0, y) * fx;
            row(y0) * (1.0 - fy) + row(y0 + 1.0) * fy
        };
        let mut cover = vec![0.0f32; width * self.height];
        let mut pen = left;
        for c in WORD.chars() {
            let ((corner_x, corner_y), place) = font.glyph(c);
            let start = pen + place.left * WORD_SCALE;
            let (from_x, to_x) = (start.floor().max(0.0) as usize, ((start + cell_width * WORD_SCALE).ceil() as usize).min(width));
            let (from_y, to_y) = (top.floor().max(0.0) as usize, ((top + cell_height * WORD_SCALE).ceil() as usize).min(self.height));
            for y in from_y..to_y {
                for x in from_x..to_x {
                    let (u, v) = ((x as f32 + 0.5 - start) / WORD_SCALE - 0.5, (y as f32 + 0.5 - top) / WORD_SCALE - 0.5);
                    if (0.0..cell_width - 1.0).contains(&u) && (0.0..cell_height - 1.0).contains(&v) {
                        let cell = &mut cover[y * width + x];
                        *cell = cell.max(alpha(corner_x as f32 + u, corner_y as f32 + v));
                    }
                }
            }
            pen += place.advance * WORD_SCALE;
        }
        let (top, bottom) = (top + font.ascent * WORD_SCALE * 0.25, top + font.ascent * WORD_SCALE);
        let around = |x: usize, y: usize| {
            let mut most: f32 = 0.0;
            for dy in -EDGE_WIDTH..=EDGE_WIDTH {
                for dx in -EDGE_WIDTH..=EDGE_WIDTH {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if dx * dx + dy * dy <= EDGE_WIDTH * EDGE_WIDTH && nx >= 0 && ny >= 0 && (nx as usize) < width {
                        most = most.max(cover.get(ny as usize * width + nx as usize).copied().unwrap_or(0.0));
                    }
                }
            }
            most
        };
        for y in 0..self.height {
            for x in 0..width {
                let edge = around(x, y);
                if edge <= 0.0 {
                    continue;
                }
                self.paint(x, y, EDGE, edge);
                let down = ((y as f32 - top) / (bottom - top)).clamp(0.0, 1.0);
                let fill = [0, 1, 2].map(|i| LIGHT[i] + (SHADE[i] - LIGHT[i]) * down);
                self.paint(x, y, fill, cover[y * width + x]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_sit_in_morton_order_inside_tiles() {
        let mut bytes = vec![0; 16 * 8 * 2];
        let logo = Logo { bytes: &mut bytes, start: 0, width: 16, height: 8 };
        assert_eq!(logo.at(0, 0), 0);
        assert_eq!(logo.at(1, 0), 2);
        assert_eq!(logo.at(0, 1), 4);
        assert_eq!(logo.at(7, 7), 63 * 2);
        assert_eq!(logo.at(8, 0), 64 * 2, "the next tile along");
    }

    #[test]
    fn painting_fully_takes_the_colour() {
        let mut bytes = vec![0; 8 * 8 * 2];
        let mut logo = Logo { bytes: &mut bytes, start: 0, width: 8, height: 8 };
        logo.paint(3, 2, EDGE, 1.0);
        let at = logo.at(3, 2);
        assert_eq!(u16::from_le_bytes([bytes[at], bytes[at + 1]]), 0x310F);
    }
}
