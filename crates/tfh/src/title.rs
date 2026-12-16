//! the title screen as this program calls the game: Heroes struck out in the logo, Madness under it,
//! and the team that made it under the copyright lines, drawn on the player's own copy as the game loads

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

use crate::{bch, lms::{self, Msbt}, romfs, sarc::Sarc};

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
/// where the copyright lines' boxes go on the screen from its middle: the first on the left, the second w/ the credit under it on the right,
/// so all three fit below Madness
const BOXES: [(&str, (f32, f32)); 2] = [("T_TextBox_00", (-88.0, -94.0)), ("T_TextBox_01", (45.0, -102.0))];
/// the copyright lines a little smaller than the game's 0.75
const BOX_SCALE: f32 = 0.6;
/// the box the credit joins, w/ room for its line and the credit in UTF-16 bytes
const CREDITED_BOX: &str = "T_TextBox_01";
const ROOM: u16 = 128;
/// where a text box keeps its place on screen, its size and its room for text, from its section's start
const BOX_PLACE: usize = 0x2C;
const BOX_SIZE: usize = 0x44;
const BOX_ROOM: usize = 0x54;

/// a bold serif close to Heroes, under the SIL Open Font License (assets/fonts/OFL.txt)
const FONT: &[u8] = include_bytes!("../assets/fonts/Quattrocento-Bold.ttf");
const WORD: &str = "Madness";
/// where Madness ends on the right and sits on its line, in the logo texture's pixels from the top left, under Heroes' end
const WORD_END: f32 = 504.0;
const WORD_BASELINE: f32 = 248.0;
/// tall enough that its capital stands as high as Heroes' H
const WORD_SIZE: f32 = 50.0;
/// the strike's top, bottom and ends, across the middle of Heroes
const STRIKE: (usize, usize, usize, usize) = (178, 184, 332, 508);
/// Heroes' white at its top and its light grey at its foot, and the brown edge round it, as the logo has them
const LIGHT: [f32; 3] = [255.0, 255.0, 255.0];
const SHADE: [f32; 3] = [221.0, 221.0, 221.0];
const EDGE: [f32; 3] = [51.0, 17.0, 0.0];
const EDGE_WIDTH: i32 = 3;

/// the logo's model file w/ Madness drawn in, none when the font or the logo isn't there
pub fn logo(title: &zakuro::Title) -> Result<Vec<u8>, String> {
    let font = FontRef::try_from_slice(FONT).map_err(|_| "the font can't be read")?;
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

/// the title layouts w/ the copyright lines moved and smaller, and room for the credit
pub fn layouts(title: &zakuro::Title) -> Result<Vec<u8>, String> {
    let mut archive = Sarc::read(romfs::read(title, LAYOUTS)?).ok_or(format!("{LAYOUTS} isn't an archive"))?;
    let (name, layout) = archive.find(TOP).ok_or(format!("{LAYOUTS} has no {TOP}"))?;
    let (name, mut layout) = (name.to_owned(), layout.to_vec());
    for (pane, (x, y)) in BOXES {
        let at = text_box(&layout, pane).ok_or(format!("{TOP} has no {pane}"))?;
        layout[at + BOX_PLACE..at + BOX_PLACE + 8].copy_from_slice(&[x.to_le_bytes(), y.to_le_bytes()].concat());
        layout[at + BOX_SIZE..at + BOX_SIZE + 8].copy_from_slice(&[BOX_SCALE.to_le_bytes(), BOX_SCALE.to_le_bytes()].concat());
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

    /// Madness in the font, white fading to light grey downward, w/ a brown edge like Heroes has
    fn word(&mut self, font: &FontRef) {
        let width = self.width;
        let scaled = font.as_scaled(PxScale::from(WORD_SIZE));
        let wide: f32 = WORD.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum();
        let mut cover = vec![0.0f32; width * self.height];
        let mut pen = WORD_END - wide;
        for c in WORD.chars() {
            let glyph = font.glyph_id(c).with_scale_and_position(WORD_SIZE, ab_glyph::point(pen, WORD_BASELINE));
            pen += scaled.h_advance(font.glyph_id(c));
            let Some(outline) = font.outline_glyph(glyph) else { continue };
            let bounds = outline.px_bounds();
            outline.draw(|x, y, amount| {
                let (x, y) = (bounds.min.x as i32 + x as i32, bounds.min.y as i32 + y as i32);
                if let Some(cell) = (x >= 0 && y >= 0 && (x as usize) < width).then(|| y as usize * width + x as usize).and_then(|at| cover.get_mut(at)) {
                    *cell = (*cell + amount).min(1.0);
                }
            });
        }
        let (top, bottom) = (WORD_BASELINE - scaled.ascent(), WORD_BASELINE);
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
