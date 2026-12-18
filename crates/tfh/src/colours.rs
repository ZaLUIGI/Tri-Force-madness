//! the heroes' colours, chosen by the room's host and wished for by each player
//! the game keeps every outfit in green, blue and red copies, the GPU draws them in the chosen colours instead,
//! so nothing in the game changes and the consoles stay in step
//!
//! each player's choice lives in hero-colours.txt in the data folder, set from the pause menu's page or by hand,
//! in a room each player's choice goes out as their note, and every PC works out the same colours from the notes
//! on their own, a player wears their own colour

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use zakuro::egui::{self, RichText};
use zakuro::recolor::{Recolor, Shape};
use zakuro::System;

use crate::{art, bch, romfs, sarc::Sarc, yaz0};

/// the game's colours in the order it numbers them
pub const SLOTS: [&str; 3] = ["green", "blue", "red"];
/// roughly the game's own, where the menu's pickers start
pub const GAME_COLORS: [Color; 3] = [[0x3C, 0xA0, 0x3C], [0x3C, 0x6E, 0xD2], [0xD2, 0x3C, 0x3C]];
/// the copies of each outfit's picture, in the same order, then the look a hero has on their own
const COPIES: [&str; 4] = ["main.1", "main.2", "main.3", "main.0"];
const OUTFITS: &str = "Common/Costume";
/// the bones that move the heroes' hair, by how their names start
const HAIR_BONES: [&str; 2] = ["hair_jnt", "sideburns"];
const LAYOUTS: &str = "Archive/Common/Lyt_Game.arc";
/// the players' icons in the menus, by colour in the same order, then the look a player has on their own
const ICONS: [&str; 4] = ["IconPlayer_green_00", "IconPlayer_blue_00", "IconPlayer_red_00", "IconPlayer_nomal_00"];
const BIG_ICONS: [&str; 3] = ["IconPlayer_green_L00", "IconPlayer_blue_L00", "IconPlayer_red_L00"];
/// the three icons side by side in one picture, each this many texels across
const ICON_STRIP: &str = "IconPlayerSummary";
const ICON_SIZE: u32 = 32;
const LOADING: &str = "Archive/Common/Lyt_Load.arc";
/// the loading screens' running heroes, each frame a picture in green, blue and red, named by its colour's letter
const LOADING_HEROES: [(&str, &str); 5] = [("LoadingLink_", "1"), ("LoadingLink_", "2"), ("LoadingLink_", "3"), ("LoadingMane_", "1"), ("LoadingMane_", "2")];
/// the stickers players send, in packs shared by every language and in each language's own
const STICKER_PACKS: [&str; 2] = ["Common/Icon/SealCommon.ctpk", "Common/Icon/billboardCommon.ctpk"];
const LANGUAGE_STICKERS: [&str; 2] = ["Seal", "billboard"];
/// a hero sticker's name starts so, then its colour's letter and its number
const STICKER: &str = "seal_link_";
const LETTERS: [&str; 3] = ["g", "b", "r"];
const FILE: &str = "hero-colours.txt";
const HEADER: &str = "\
# the heroes' colours in Tri-Force-Madness, as #RRGGBB, also set from the pause menu's Hero colours page
# a colour left empty keeps the game's own
# green, blue, red: the team's colours when you host, they count for everyone in the room; on your own blue and red are the Doppels'
# mine: your own hero's colour, then a team colour older versions put it in place of, like: #FF8800 blue
#   your hero wears it on your own and in a team, whichever colour the game gives you, unless the host decides
# host decides: yes keeps your colours over the players' wishes when you host
";
/// how often the file and the room are looked at
const LOOK_EVERY: Duration = Duration::from_millis(500);

pub type Color = [u8; 3];

/// what one player chose
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    pub colors: [Option<Color>; 3],
    pub mine: Option<(usize, Color)>,
    pub host_decides: bool,
    /// the colour the game gave the player in the team they're in, only ever in a room note
    pub team: Option<usize>,
}

impl Choice {
    /// reads the file's lines, leaving out what it can't make sense of
    pub fn parse(text: &str) -> Choice {
        let mut choice = Choice::default();
        for line in text.lines().map(str::trim).filter(|line| !line.starts_with('#')) {
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim().to_ascii_lowercase(), value.trim());
            if let Some(slot) = SLOTS.iter().position(|slot| *slot == key) {
                choice.colors[slot] = color(value);
            } else if key == "mine" {
                choice.mine = value.split_once(char::is_whitespace).and_then(|(value, slot)| {
                    let slot = SLOTS.iter().position(|name| name.eq_ignore_ascii_case(slot.trim()))?;
                    Some((slot, color(value.trim())?))
                });
            } else if key == "team" {
                choice.team = SLOTS.iter().position(|slot| slot.eq_ignore_ascii_case(value));
            } else if key == "host decides" {
                choice.host_decides = matches!(value.to_ascii_lowercase().as_str(), "yes" | "true" | "on" | "1");
            }
        }
        choice
    }

    /// the choice as a room note, one line
    pub fn note(&self) -> String {
        let mut parts: Vec<String> = SLOTS.iter().zip(&self.colors).filter_map(|(slot, color)| Some(format!("{slot}={}", hex((*color)?)))).collect();
        if let Some((slot, color)) = self.mine {
            parts.push(format!("mine={} {}", hex(color), SLOTS[slot]));
        }
        if self.host_decides {
            parts.push("host decides=yes".into());
        }
        if let Some(team) = self.team {
            parts.push(format!("team={}", SLOTS[team]));
        }
        parts.join(";")
    }

    pub fn from_note(note: &str) -> Choice {
        Choice::parse(&note.replace(';', "\n"))
    }

    /// the choice as the file has it
    pub fn file(&self) -> String {
        let mut text = HEADER.to_owned();
        for (slot, color) in SLOTS.iter().zip(&self.colors) {
            text += &format!("{slot} = {}\n", color.map(hex).unwrap_or_default());
        }
        text += &format!("mine = {}\n", self.mine.map(|(slot, color)| format!("{} {}", hex(color), SLOTS[slot])).unwrap_or_default());
        text += &format!("host decides = {}\n", if self.host_decides { "yes" } else { "no" });
        text
    }
}

fn color(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    let value = u32::from_str_radix(digits, 16).ok().filter(|_| digits.len() == 6)?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

fn hex([r, g, b]: Color) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// the colours everyone draws, from the players' choices: the host's three, then each player's own colour for the one
/// the game gave them, unless the host decides; the host is the one the game made green, or before a team the first
/// in the list, and a player w/o a team colour, as older versions sent, wishes for the colour their choice names,
/// the first to wish for one getting it
pub fn resolve(players: &[Choice]) -> [Option<Color>; 3] {
    let Some(host) = players.iter().find(|player| player.team == Some(0)).or(players.first()) else { return [None; 3] };
    let mut colors = host.colors;
    if !host.host_decides {
        let mut wished = [false; 3];
        let wishes = players.iter().filter_map(|player| player.mine.map(|(slot, color)| (player.team.unwrap_or(slot), color)));
        for (slot, color) in wishes {
            if !std::mem::replace(&mut wished[slot], true) {
                colors[slot] = Some(color);
            }
        }
    }
    colors
}

/// keeps the GPU drawing the heroes in the colours the file and the room ask for
#[derive(Default)]
pub struct Heroes {
    file: Option<PathBuf>,
    read: Option<SystemTime>,
    mine: Choice,
    recolor: Option<Recolor>,
    drawn: Option<[Option<Color>; 4]>,
    looked: Option<Instant>,
    /// the hero the palette colours: 0 the player's own, 1 or 2 a Doppel on their own, in the team colour's place
    dressing: usize,
}

impl Heroes {
    /// once a frame, but only looks around every LOOK_EVERY
    pub fn update(&mut self, system: &mut System) {
        if self.looked.is_some_and(|looked| looked.elapsed() < LOOK_EVERY) {
            return;
        }
        self.looked = Some(Instant::now());
        if self.recolor.is_none() {
            let Some(recolor) = learn(system) else { return };
            log::info!("hero colours: {} outfit pictures known", recolor.known());
            self.recolor = Some(recolor);
        }
        if self.file.is_none() {
            self.file = system.config.data_dir.as_deref().map(|dir| dir.join(FILE));
            if let Some(file) = self.file.as_deref().filter(|file| !file.exists()) {
                let _ = std::fs::write(file, Choice::default().file());
            }
        }
        self.read_file();

        let colors = match &system.room {
            Some(room) if room.open() => {
                let mut members = room.members();
                members.sort_by_key(|member| member.mac);
                let players: Vec<Choice> = members.iter().map(|member| Choice::from_note(&member.note)).collect();
                resolve(&players)
            }
            _ => resolve(std::slice::from_ref(&self.mine)),
        };
        let [green, blue, red] = colors;
        let colors = [green, blue, red, self.mine.mine.map(|(_, color)| color)];
        if self.drawn != Some(colors) {
            let Some(recolor) = self.recolor.as_mut() else { return };
            recolor.set_colors(colors.to_vec());
            system.gpu.set_recolor(colors.iter().any(Option::is_some).then(|| Arc::new(recolor.clone())));
            let named = SLOTS.iter().chain(&["on your own"]).zip(&colors);
            log::info!("hero colours: {}", named.map(|(slot, color)| format!("{slot} {}", color.map_or("as the game has it".into(), hex))).collect::<Vec<_>>().join(", "));
            self.drawn = Some(colors);
        }
    }

    /// the pause menu page's part for it: the player's own colour and, for when they host, the team's
    pub fn page(&mut self, ui: &mut egui::Ui) {
        let mut choice = self.mine.clone();
        {
            ui.label(RichText::new("Your hero").strong());
            let (slot, mut color) = choice.mine.unwrap_or((0, GAME_COLORS[0]));
            let mut wearing = choice.mine.is_some();
            ui.checkbox(&mut wearing, "Wear my own colour");
            ui.add_enabled_ui(wearing, |ui| {
                egui::color_picker::color_edit_button_srgb(ui, &mut color);
            });
            ui.label(RichText::new("Your hero wears it on your own and in a team, whichever colour the game gives you. A host can keep their colours instead.").weak());
            choice.mine = wearing.then_some((slot, color));

            ui.separator();
            ui.label(RichText::new("The team's colours, when you host, and the Doppels'").strong());
            for (index, name) in SLOTS.iter().enumerate() {
                ui.horizontal(|ui| {
                    let mut chosen = choice.colors[index].is_some();
                    let mut color = choice.colors[index].unwrap_or(GAME_COLORS[index]);
                    ui.checkbox(&mut chosen, format!("{name} hero"));
                    ui.add_enabled_ui(chosen, |ui| egui::color_picker::color_edit_button_srgb(ui, &mut color));
                    choice.colors[index] = chosen.then_some(color);
                });
            }
            ui.checkbox(&mut choice.host_decides, "Keep my colours over the players' wishes");
        }
        if choice != self.mine {
            self.choose(choice);
        }
    }

    /// this player's choice as their part of the room note, their colour put in place of the one the game gave them,
    /// which older versions read too
    pub fn note(&self, team: Option<usize>) -> String {
        let mine = self.mine.mine.map(|(slot, color)| (team.unwrap_or(slot), color));
        Choice { mine, team, ..self.mine.clone() }.note()
    }

    /// the colour the player wears on their own, none for the game's
    pub fn worn(&self) -> Option<Color> {
        self.mine.mine.map(|(_, color)| color)
    }

    /// picks the hero the palette colours from now on
    pub fn dress(&mut self, hero: usize) {
        self.dressing = hero.min(SLOTS.len() - 1);
    }

    /// the colour of the hero the palette colours, none for the game's
    pub fn dressed(&self) -> Option<Color> {
        match self.dressing {
            0 => self.worn(),
            doppel => self.mine.colors[doppel],
        }
    }

    /// puts a colour, none for the game's, on the hero the palette colours, the player's own in place of the same team
    /// colour as before, and shows it at once
    pub fn wear(&mut self, color: Option<Color>) {
        let mut choice = self.mine.clone();
        match self.dressing {
            0 => choice.mine = color.map(|color| (self.mine.mine.map_or(0, |(slot, _)| slot), color)),
            doppel => choice.colors[doppel] = color,
        }
        if choice != self.mine {
            self.choose(choice);
            self.looked = None;
        }
    }

    /// takes the choice now and writes it to the file
    fn choose(&mut self, choice: Choice) {
        if let Some(file) = self.file.as_deref() {
            if std::fs::write(file, choice.file()).is_ok() {
                self.read = std::fs::metadata(file).and_then(|meta| meta.modified()).ok();
            }
        }
        self.mine = choice;
    }

    fn read_file(&mut self) {
        let Some(file) = self.file.as_deref() else { return };
        let changed = std::fs::metadata(file).and_then(|meta| meta.modified()).ok();
        if changed == self.read {
            return;
        }
        self.read = changed;
        self.mine = std::fs::read_to_string(file).map(|text| Choice::parse(&text)).unwrap_or_default();
    }
}

/// every outfit's colour copies and the players' icons, from the game's RomFS, once a game is running
fn learn(system: &System) -> Option<Recolor> {
    let title = system.title.as_ref()?;
    let mut recolor = Recolor::default();
    outfits(&mut recolor, title)?;
    for (pictures, learnt) in [("player icons", icons(&mut recolor, title)), ("loading heroes", loading(&mut recolor, title)), ("stickers", stickers(&mut recolor, title))] {
        if let Err(reason) = learnt {
            log::warn!("hero colours: the {pictures} left as made, {reason}");
        }
    }
    Some(recolor)
}

/// each outfit model's copies, its hair shaded apart from its cloth, the hair being brighter
fn outfits(recolor: &mut Recolor, title: &zakuro::Title) -> Option<()> {
    let romfs = title.romfs.as_ref()?;
    let mut dir = romfs.root().ok()?;
    for name in OUTFITS.split('/') {
        dir = romfs.subdirs(&dir).into_iter().map(|(_, dir)| dir).find(|dir| dir.name == name)?;
    }
    for (_, entry) in romfs.files(&dir).into_iter().filter(|(_, entry)| Path::new(&entry.name).extension().is_some_and(|ext| ext == "bch")) {
        let Some(file) = title.read_romfs(&entry, 0, entry.data_size as usize) else { continue };
        let textures = bch::textures(file);
        let found = |name: &&str| textures.iter().find(|texture| texture.name == *name);
        let Some(mut copies) = COPIES[..3].iter().map(found).collect::<Option<Vec<_>>>() else { continue };
        // the look on one's own is left out where an outfit has none of the same size
        copies.extend(found(&COPIES[3]));
        let first = copies[0];
        copies.retain(|copy| (copy.format, copy.width, copy.height) == (first.format, first.width, first.height));
        if copies.len() < 3 {
            continue;
        }
        let bytes: Option<Vec<&[u8]>> = copies.iter().map(|copy| file.get(copy.offset..)).collect();
        let Some(bytes) = bytes else { continue };
        let hair = bch::triangles(file, "main", |bone| HAIR_BONES.iter().any(|hair| bone.starts_with(hair)));
        let shape = Shape { format: first.format, width: first.width, height: first.height, levels: first.levels };
        recolor.learn(&bytes, shape, 0, &hair);
    }
    Some(())
}

/// the players' icons in green, blue and red, small and large, and the three side by side
fn icons(recolor: &mut Recolor, title: &zakuro::Title) -> Result<(), String> {
    let layouts = Sarc::read(romfs::read(title, LAYOUTS)?).ok_or(format!("{LAYOUTS} isn't an archive"))?;
    for names in [&ICONS[..], &BIG_ICONS[..]] {
        let pictures = names.iter().map(|name| layout_picture(&layouts, name)).collect::<Result<Vec<_>, _>>()?;
        let copies: Vec<&[u8]> = pictures.iter().map(|(file, _)| *file).collect();
        recolor.learn(&copies, pictures[0].1, 0, &[]);
    }
    // on its side, the picture's columns are the texture's rows
    let (file, shape) = layout_picture(&layouts, ICON_STRIP)?;
    recolor.learn_strip(file, shape, ICON_SIZE, SLOTS.len(), 0);
    Ok(())
}

/// a layout picture's bytes and shape, from an archive of them
fn layout_picture<'a>(layouts: &'a Sarc, name: &str) -> Result<(&'a [u8], Shape), String> {
    let (_, file) = layouts.find(&format!("/{name}.bflim")).ok_or(format!("no {name}"))?;
    let (format, width, height) = art::layout_texture(file).ok_or(format!("{name} can't be read"))?;
    Ok((file, Shape { format, width: width as u32, height: height as u32, levels: 1 }))
}

/// the loading screens' heroes, frame by frame
fn loading(recolor: &mut Recolor, title: &zakuro::Title) -> Result<(), String> {
    let layouts = Sarc::read(romfs::read(title, LOADING)?).ok_or(format!("{LOADING} isn't an archive"))?;
    for (name, frame) in LOADING_HEROES {
        let pictures = LETTERS.iter().map(|letter| layout_picture(&layouts, &format!("{name}{letter}{frame}"))).collect::<Result<Vec<_>, _>>()?;
        let copies: Vec<&[u8]> = pictures.iter().map(|(file, _)| *file).collect();
        recolor.learn(&copies, pictures[0].1, 0, &[]);
    }
    Ok(())
}

/// every hero sticker, from the shared packs and each language's in the flows archive
fn stickers(recolor: &mut Recolor, title: &zakuro::Title) -> Result<(), String> {
    for pack in STICKER_PACKS {
        sticker_pack(recolor, romfs::read(title, pack)?);
    }
    let flows = yaz0::decompress(romfs::read(title, romfs::FLOWS)?).and_then(|bytes| Sarc::read(&bytes)).ok_or(format!("{} isn't an archive", romfs::FLOWS))?;
    for language in romfs::LANGUAGES.iter().filter_map(|path| path.split('/').nth(2)) {
        for pack in LANGUAGE_STICKERS {
            let (_, file) = flows.find(&format!("/{pack}{language}.ctpk")).ok_or(format!("no {pack}{language}.ctpk"))?;
            sticker_pack(recolor, file);
        }
    }
    Ok(())
}

/// a pack's hero stickers, each one in green, blue and red
fn sticker_pack(recolor: &mut Recolor, file: &[u8]) {
    let textures = art::packed_textures(file);
    let named = |name: &str| textures.iter().find(|texture| texture.name == name);
    for green in textures.iter().filter(|texture| texture.name.starts_with(&format!("{STICKER}{}", LETTERS[0]))) {
        let number = &green.name[STICKER.len() + 1..];
        let Some(copies) = LETTERS.iter().map(|letter| named(&format!("{STICKER}{letter}{number}"))).collect::<Option<Vec<_>>>() else { continue };
        let shape = Shape { format: green.format, width: green.width as u32, height: green.height as u32, levels: green.levels };
        let bytes: Vec<&[u8]> = copies.iter().map(|copy| copy.data).collect();
        recolor.learn(&bytes, shape, 0, &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORANGE: Color = [0xFF, 0x88, 0x00];
    const PINK: Color = [0xFF, 0x66, 0xCC];

    #[test]
    fn the_file_reads_back_as_written() {
        let choice = Choice::parse("green = #ff8800\nblue =\nred = nonsense\nmine = #FF66CC Blue\nhost decides = yes\n");
        assert_eq!(choice, Choice { colors: [Some(ORANGE), None, None], mine: Some((1, PINK)), host_decides: true, team: None });
        assert_eq!(Choice::from_note(&choice.note()), choice);
        assert_eq!(Choice::parse(&choice.file()), choice);
        assert_eq!(Choice::parse(&Choice::default().file()), Choice::default());
    }

    #[test]
    fn players_wish_and_the_host_can_overrule() {
        let host = Choice { colors: [Some(ORANGE), None, None], ..Choice::default() };
        let blue = Choice { mine: Some((1, PINK)), ..Choice::default() };
        let late = Choice { mine: Some((1, ORANGE)), ..Choice::default() };
        assert_eq!(resolve(&[host.clone(), blue.clone(), late.clone()]), [Some(ORANGE), Some(PINK), None], "the first wish for blue wins");
        let deciding = Choice { host_decides: true, ..host };
        assert_eq!(resolve(&[deciding, blue, late]), [Some(ORANGE), None, None]);
        assert_eq!(resolve(&[]), [None; 3]);
    }

    #[test]
    fn each_player_wears_their_colour_on_the_hero_the_game_gave_them() {
        // both chose alone, w/ green as their file's team colour
        let host = Choice { colors: [None, None, Some(ORANGE)], mine: Some((0, ORANGE)), team: Some(0), ..Choice::default() };
        let white = [0xE6; 3];
        let joined = Choice { mine: Some((0, white)), team: Some(1), ..Choice::default() };
        assert_eq!(resolve(&[joined.clone(), host.clone()]), [Some(ORANGE), Some(white), Some(ORANGE)], "the green one hosts, wherever they're listed");
        let deciding = Choice { host_decides: true, ..host };
        assert_eq!(resolve(&[joined, deciding]), [None, None, Some(ORANGE)]);
        let noted = Heroes { mine: Choice { mine: Some((0, white)), ..Choice::default() }, ..Heroes::default() }.note(Some(2));
        assert_eq!(Choice::from_note(&noted), Choice { mine: Some((2, white)), team: Some(2), ..Choice::default() }, "an older version reads it as a wish for red");
    }

    #[test]
    fn the_team_rides_in_the_note_beside_the_materials() {
        let heroes = Heroes { mine: Choice { mine: Some((0, PINK)), ..Choice::default() }, ..Heroes::default() };
        let mut counts = vec![0; 70];
        counts[3] = 2;
        let note = [heroes.note(Some(1)), crate::materials::note(&counts)].join(";");
        assert_eq!(Choice::from_note(&note), Choice { mine: Some((1, PINK)), team: Some(1), ..Choice::default() });
        assert_eq!(crate::materials::from_note(&note), Some(counts));
    }
}
