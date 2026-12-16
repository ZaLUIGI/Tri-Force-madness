//! the game's outfits by number, the one the player's hero wears, and an outfit's picture from the shop's icons in any colour
//! an outfit's model keeps its texture in green, blue and red copies, the hues found where the copies differ
//! are the ones that take the colour in the picture too

use zakuro::texture::TextureFormat;
use zakuro::Memory;

use crate::art::{self, Picture};
use crate::bch::{self, Texture};
use crate::colours::Color;
use crate::romfs;

/// each hero is *(*0x7006CC + 0x20 + 4 * hero), the player's first, and its look at +0x8 holds its outfit's number
const PLAYER: u32 = 0x7006CC;
const HEROES: u32 = 0x20;
const LOOK: u32 = 0x8;
const OUTFIT: u32 = 0x64;
/// the game's outfit names by number, eight bytes each w/ the name's address second
const NAMES: u32 = 0x72AC1C;
const NAME_SIZE: u32 = 8;
const NAME_AT: u32 = 4;
const OUTFITS: u8 = 40;
const LONGEST_NAME: usize = 32;
/// the course manager, its byte at +0x34 set while a course loads
const COURSE: u32 = 0x6FE0D0;
const LOADING: u32 = 0x34;
/// frames the shop runs w/ the outfit tried on before the worn one goes back, past the hero's setting up
const SETTLE: u32 = 30;
/// past this many frames the worn one goes back whatever the load is doing
const PATIENCE: u32 = 1200;
/// the Hero's Tunic, which an outfit w/o a picture of its own falls back to
pub const PLAIN: &str = "link";

const ICONS: &str = "Common/Icon/Costume.ctpk";
const MODELS: &str = "Common/Costume";
/// the model's texture on one's own, then its green, blue and red copies
const OWN: &str = "main.0";
const COPIES: [&str; 3] = ["main.1", "main.2", "main.3"];
/// copies closer than this in every channel count as the same, as the GPU's recolour has it
const SAME: u8 = 24;
const HUES: usize = 24;
/// greys and near blacks have no hue to speak of
const CHROMA: f32 = 0.13;
/// a hue is the team's when most texels of it, or of it and its neighbours, change between copies
const MOSTLY: f32 = 0.6;
const FEWEST: u32 = 4;
/// below this share of the picture the colour wouldn't be seen in it
const SHOWS: f32 = 0.01;

/// an outfit's picture in each colour asked for
pub struct Dressed {
    pub name: String,
    pub pictures: Vec<Picture>,
    /// false where the team's colour sits on parts the picture doesn't show
    pub shows_colour: bool,
}

fn word(memory: &mut Memory, at: u32) -> u32 {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

/// where the player's hero keeps its outfit's number
fn outfit_at(memory: &mut Memory) -> Option<u32> {
    let player = Some(word(memory, PLAYER)).filter(|&at| at != 0)?;
    let hero = Some(word(memory, player + HEROES)).filter(|&at| at != 0)?;
    let look = Some(word(memory, hero + LOOK)).filter(|&at| at != 0)?;
    Some(look + OUTFIT)
}

fn byte(memory: &mut Memory, at: u32) -> u8 {
    let mut byte = [0];
    memory.read_bytes(at, &mut byte);
    byte[0]
}

/// the name of the outfit the player's hero wears, as the game's model and icon files are named
pub fn worn(memory: &mut Memory) -> Option<String> {
    let at = outfit_at(memory)?;
    let number = byte(memory, at);
    name(memory, number)
}

/// an outfit tried on: the game loads the hero's model w/ each course, so its number goes over the worn one
/// while the shop loads again, then the worn one goes back for the save and the next place
#[derive(Default)]
pub struct TryOn {
    asked: Option<u8>,
    over: Option<Over>,
}

/// the tried outfit is over the worn one
struct Over {
    worn: u8,
    frames: u32,
    loaded: bool,
    settled: u32,
}

impl TryOn {
    /// the outfit to put on once the game takes the travel back into the shop
    pub fn ask(&mut self, number: usize) {
        self.asked = u8::try_from(number).ok().filter(|&number| number < OUTFITS);
    }

    /// the travel didn't happen
    pub fn cancel(&mut self) {
        self.asked = None;
    }

    /// once the game has taken the travel, before the shop loads, puts the outfit asked for over the worn one
    pub fn start(&mut self, memory: &mut Memory) {
        let (Some(number), Some(at)) = (self.asked.take(), outfit_at(memory)) else { return };
        let worn = self.over.take().map_or_else(|| byte(memory, at), |over| over.worn);
        memory.write_bytes(at, &[number]);
        self.over = Some(Over { worn, frames: 0, loaded: false, settled: 0 });
    }

    /// after each frame, puts the worn outfit back once the shop has loaded and settled w/ the tried one
    pub fn look(&mut self, memory: &mut Memory) {
        let Some(over) = self.over.as_mut() else { return };
        let course = word(memory, COURSE);
        let loading = course != 0 && byte(memory, course + LOADING) != 0;
        over.frames += 1;
        over.loaded |= loading;
        over.settled = if over.loaded && !loading { over.settled + 1 } else { 0 };
        if over.settled < SETTLE && over.frames < PATIENCE {
            return;
        }
        let worn = over.worn;
        self.over = None;
        if let Some(at) = outfit_at(memory) {
            memory.write_bytes(at, &[worn]);
        }
    }
}

/// every outfit's name by its number, which is also its place in the game's outfit names and recipes
pub fn names(memory: &mut Memory) -> Vec<Option<String>> {
    (0..OUTFITS).map(|number| name(memory, number)).collect()
}

fn name(memory: &mut Memory, number: u8) -> Option<String> {
    if number >= OUTFITS {
        return None;
    }
    let name_at = Some(word(memory, NAMES + u32::from(number) * NAME_SIZE + NAME_AT)).filter(|&at| at != 0)?;
    let mut name = [0; LONGEST_NAME];
    memory.read_bytes(name_at, &mut name);
    let name = &name[..name.iter().position(|&byte| byte == 0)?];
    let fits = !name.is_empty() && name.iter().all(|&byte| byte.is_ascii_alphanumeric() || byte == b'_');
    fits.then(|| String::from_utf8_lossy(name).into_owned())
}

/// the outfit's picture in each colour, none leaving it as made, the Hero's Tunic's when it has none
pub fn dress(title: &zakuro::Title, name: &str, colours: &[Option<Color>]) -> Result<Dressed, String> {
    let icons = romfs::read(title, ICONS)?;
    let icon = |name: &str| art::icon(icons, &format!("{name}.tga"));
    let (name, picture) = match icon(name) {
        Some(picture) => (name, picture),
        None => (PLAIN, icon(PLAIN).ok_or(format!("{ICONS} has no {PLAIN}"))?),
    };
    let hues = romfs::read(title, &format!("{MODELS}/{name}.bch")).ok().and_then(team_hues).unwrap_or([false; HUES]);
    let marked = marked(&picture, &hues);
    let visible = picture.texels.iter().filter(|texel| texel[3] > 0).count();
    let shows_colour = marked.iter().filter(|&&marked| marked).count() as f32 >= SHOWS * visible as f32;
    let pictures = colours.iter().map(|colour| colour.map_or_else(|| picture.clone(), |colour| recolour(&picture, &marked, colour))).collect();
    Ok(Dressed { name: name.to_owned(), pictures, shows_colour })
}

/// a colour's place among the hues, none when it's too grey to have one
fn hue([r, g, b, _]: [u8; 4]) -> Option<usize> {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let chroma = f32::from(max - min);
    if chroma / 255.0 <= CHROMA {
        return None;
    }
    let (red, green, blue) = (f32::from(r), f32::from(g), f32::from(b));
    let sixths = if max == r {
        ((green - blue) / chroma).rem_euclid(6.0)
    } else if max == g {
        (blue - red) / chroma + 2.0
    } else {
        (red - green) / chroma + 4.0
    };
    Some((sixths / 6.0 * HUES as f32) as usize % HUES)
}

fn level_one(file: &[u8], texture: &Texture) -> Option<Picture> {
    let format = TextureFormat::from_raw(texture.format);
    Some(art::decode(file.get(texture.offset..)?, format, texture.width as usize, texture.height as usize))
}

/// which hues the team's colour is, from where the model's copies differ
fn team_hues(model: &[u8]) -> Option<[bool; HUES]> {
    let textures = bch::textures(model);
    let find = |name: &str| textures.iter().find(|texture| texture.name == name);
    let green = find(COPIES[0])?;
    let size = |texture: &&Texture| (texture.format, texture.width, texture.height) == (green.format, green.width, green.height);
    let copies: Vec<Picture> = COPIES.iter().map(|name| find(name).filter(size).and_then(|texture| level_one(model, texture))).collect::<Option<_>>()?;
    let own = find(OWN).filter(size).and_then(|texture| level_one(model, texture)).unwrap_or_else(|| copies[0].clone());

    let (mut team, mut rest) = ([0u32; HUES], [0u32; HUES]);
    for (at, &texel) in own.texels.iter().enumerate() {
        let Some(hue) = hue(texel).filter(|_| texel[3] > 0) else { continue };
        let first = copies[0].texels[at];
        let differs = copies[1..].iter().any(|copy| copy.texels[at].iter().zip(&first).take(3).any(|(a, b)| a.abs_diff(*b) > SAME));
        if differs {
            team[hue] += 1;
        } else {
            rest[hue] += 1;
        }
    }
    let around = |counts: &[u32; HUES], hue: usize| counts[(hue + HUES - 1) % HUES] + counts[hue] + counts[(hue + 1) % HUES];
    let mostly = |team: u32, rest: u32| team >= FEWEST && team as f32 > MOSTLY * (team + rest) as f32;
    Some(std::array::from_fn(|hue| mostly(team[hue], rest[hue]) || mostly(around(&team, hue), around(&rest, hue))))
}

/// the picture's pixels in the team's hues, leaving out lone ones, which are the picture's noise
fn marked(picture: &Picture, hues: &[bool; HUES]) -> Vec<bool> {
    let (width, height) = (picture.width as isize, picture.height as isize);
    let raw: Vec<bool> = picture.texels.iter().map(|&texel| texel[3] > 0 && hue(texel).is_some_and(|hue| hues[hue])).collect();
    let at = |x: isize, y: isize| x >= 0 && y >= 0 && x < width && y < height && raw[(y * width + x) as usize];
    (0..raw.len())
        .map(|index| {
            let (x, y) = (index as isize % width, index as isize / width);
            let near = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).filter(|&(dx, dy)| at(x + dx, y + dy)).count();
            raw[index] && near >= 4
        })
        .collect()
}

/// a whole picture in the colour, keeping its shading
pub fn tinted(picture: &Picture, colour: Color) -> Picture {
    let visible: Vec<bool> = picture.texels.iter().map(|texel| texel[3] > 0).collect();
    recolour(picture, &visible, colour)
}

fn luma([r, g, b, _]: [u8; 4]) -> f32 {
    (77.0 * f32::from(r) + 150.0 * f32::from(g) + 29.0 * f32::from(b)) / 256.0
}

/// the marked pixels in the colour, keeping their shading, as the GPU recolours the outfit itself
fn recolour(picture: &Picture, marked: &[bool], colour: Color) -> Picture {
    let lumas: Vec<f32> = picture.texels.iter().zip(marked).filter(|(_, &marked)| marked).map(|(&texel, _)| luma(texel)).collect();
    let brightness = (lumas.iter().sum::<f32>() / lumas.len().max(1) as f32).max(1.0);
    let texels = picture
        .texels
        .iter()
        .zip(marked)
        .map(|(&texel, &marked)| {
            if !marked {
                return texel;
            }
            let shade = luma(texel) / brightness;
            let channel = |c: u8| {
                let c = f32::from(c);
                let lit = if shade <= 1.0 { c * shade } else { c + (255.0 - c) * (shade - 1.0).min(1.0) };
                lit.round().clamp(0.0, 255.0) as u8
            };
            [channel(colour[0]), channel(colour[1]), channel(colour[2]), texel[3]]
        })
        .collect();
    Picture { texels, ..picture.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greys_have_no_hue() {
        assert_eq!(hue([128, 128, 128, 255]), None);
        assert_eq!(hue([20, 10, 15, 255]), None, "a near black's tint is noise");
        assert_eq!(hue([255, 0, 0, 255]), Some(0));
        assert_eq!(hue([0, 255, 0, 255]), Some(HUES / 3));
    }

    #[test]
    fn only_the_teams_hues_take_the_colour() {
        let (g, b) = ([60, 160, 60, 255], [120, 80, 40, 255]);
        let picture = Picture { width: 4, height: 3, texels: vec![g, g, g, b, g, g, g, b, b, b, b, g] };
        let mut hues = [false; HUES];
        hues[hue(g).unwrap()] = true;
        let marked = marked(&picture, &hues);
        assert!(marked[0] && marked[5]);
        assert!(!marked[3], "the belt stays brown");
        assert!(!marked[11], "a green pixel w/ too few green around it is noise");
        let red = recolour(&picture, &marked, [210, 60, 60]);
        assert_eq!(red.texels[5], [210, 60, 60, 255], "the green's own shade gives the colour as is");
        assert_eq!(red.texels[3], b);
    }
}
