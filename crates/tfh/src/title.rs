//! the title screen as this program calls the game: Heroes slashed out in the logo, Madness under it,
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
const WORD_END: f32 = 498.0;
const WORD_BASELINE: f32 = 242.0;
const WORD_SIZE: f32 = 46.0;
/// Tri Force's gold, from its pale top to its orange foot, as the logo has it
const GOLD: [[f32; 3]; 4] = [[255.0, 238.0, 85.0], [255.0, 221.0, 0.0], [255.0, 153.0, 34.0], [238.0, 119.0, 17.0]];
/// the dark plate the logo's words sit on and the white rim round it, and how far each reaches past the letters
const PLATE: [f32; 3] = [51.0, 17.0, 0.0];
const RIM: [f32; 3] = [255.0, 255.0, 255.0];
const PLATE_REACH: f32 = 6.0;
const RIM_REACH: f32 = 2.0;
/// the slash across Heroes: its two ends, half its thickness, and ZELDA's red from its top to its foot
const SLASH: ((f32, f32), (f32, f32)) = ((334.0, 191.0), (500.0, 175.0));
const SLASH_HALF: f32 = 3.5;
const SLASH_EDGE: f32 = 2.0;
const RED: [[f32; 3]; 2] = [[255.0, 68.0, 34.0], [170.0, 17.0, 17.0]];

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
    logo.word(&font);
    logo.slash();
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

    /// how much of each pixel the letters of Madness cover
    fn letters(&self, font: &FontRef) -> Vec<f32> {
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
        cover
    }

    /// the cover grown by reach pixels all round, soft at its new edge
    fn grown(&self, cover: &[f32], reach: f32) -> Vec<f32> {
        let (width, height, steps) = (self.width as i32, self.height as i32, reach.ceil() as i32 + 1);
        let mut out = vec![0.0f32; cover.len()];
        for (at, &amount) in cover.iter().enumerate().filter(|(_, amount)| **amount > 0.0) {
            let (x, y) = ((at % self.width) as i32, (at / self.width) as i32);
            for dy in -steps..=steps {
                for dx in -steps..=steps {
                    let (nx, ny) = (x + dx, y + dy);
                    if (0..width).contains(&nx) && (0..height).contains(&ny) {
                        let reached = (reach + 1.0 - ((dx * dx + dy * dy) as f32).sqrt()).clamp(0.0, 1.0) * amount;
                        let cell = &mut out[(ny * width + nx) as usize];
                        *cell = cell.max(reached);
                    }
                }
            }
        }
        out
    }

    /// Madness in Tri Force's gold on the logo's dark plate, the plate joining the one under Heroes and rimmed in white like the rest
    fn word(&mut self, font: &FontRef) {
        let letters = self.letters(font);
        let plate = self.grown(&letters, PLATE_REACH);
        let rim = self.grown(&plate, RIM_REACH);
        let (top, bottom) = (WORD_BASELINE - WORD_SIZE * 0.72, WORD_BASELINE);
        for y in 0..self.height {
            for x in 0..self.width {
                let at = y * self.width + x;
                if rim[at] <= 0.0 {
                    continue;
                }
                // the rim only goes where the logo is clear, so the plate under Heroes keeps its own
                if plate[at] < 1.0 && self.alpha(x, y) < 0.5 {
                    self.paint(x, y, RIM, rim[at]);
                }
                self.paint(x, y, PLATE, plate[at]);
                self.paint(x, y, along(&GOLD, (y as f32 - top) / (bottom - top)), letters[at]);
            }
        }
    }

    /// a slash in ZELDA's red across Heroes, edged in the plate's brown
    fn slash(&mut self) {
        let ((x0, y0), (x1, y1)) = SLASH;
        let (dx, dy) = (x1 - x0, y1 - y0);
        let length = (dx * dx + dy * dy).sqrt();
        let reach = SLASH_HALF + SLASH_EDGE;
        for y in (y1.min(y0) - reach - 1.0) as usize..(y1.max(y0) + reach + 2.0) as usize {
            for x in (x0 - reach) as usize..(x1 + reach + 1.0) as usize {
                let (px, py) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
                let along_line = (px * dx + py * dy) / length;
                let across = (px * dy - py * dx) / length;
                let ends = (along_line + reach).min(length + reach - along_line).clamp(0.0, 1.0);
                let cover = |half: f32| (half + 0.5 - across.abs()).clamp(0.0, 1.0) * ends;
                self.paint(x, y, PLATE, cover(reach));
                self.paint(x, y, along(&RED, (across + SLASH_HALF) / (2.0 * SLASH_HALF)), cover(SLASH_HALF));
            }
        }
    }

    fn alpha(&self, x: usize, y: usize) -> f32 {
        (self.bytes[self.at(x, y)] & 15) as f32 / 15.0
    }
}

/// the colour a share of the way down a run of colours, from the first to the last
fn along<const N: usize>(colours: &[[f32; 3]; N], share: f32) -> [f32; 3] {
    let place = share.clamp(0.0, 1.0) * (N - 1) as f32;
    let (from, part) = ((place as usize).min(N - 2), place - (place as usize).min(N - 2) as f32);
    [0, 1, 2].map(|i| colours[from][i] + (colours[from + 1][i] - colours[from][i]) * part)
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
        logo.paint(3, 2, PLATE, 1.0);
        let at = logo.at(3, 2);
        assert_eq!(u16::from_le_bytes([bytes[at], bytes[at + 1]]), 0x310F);
    }
}
