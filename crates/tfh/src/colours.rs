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
use zakuro::recolor::Recolor;
use zakuro::System;

use crate::bch;

/// the game's colours in the order it numbers them
pub const SLOTS: [&str; 3] = ["green", "blue", "red"];
/// roughly the game's own, where the menu's pickers start
const GAME_COLORS: [Color; 3] = [[0x3C, 0xA0, 0x3C], [0x3C, 0x6E, 0xD2], [0xD2, 0x3C, 0x3C]];
/// the copies of each outfit's picture, in the same order, then the look a hero has on their own
const COPIES: [&str; 4] = ["main.1", "main.2", "main.3", "main.0"];
const OUTFITS: &str = "Common/Costume";
const FILE: &str = "hero-colours.txt";
const HEADER: &str = "\
# the heroes' colours in Tri-Force-Madness, as #RRGGBB, also set from the pause menu's Hero colours page
# a colour left empty keeps the game's own
# green, blue, red: the team's colours when you host, they count for everyone in the room
# mine: your own hero's colour, then the colour the game gives you in a team, like: #FF8800 blue
#   on your own you wear it, in a team it's a wish the host's colours can overrule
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

/// the colours everyone draws, from the players' choices in the order they joined, the host first:
/// the host's three, then each player's wish for the colour the game gave them, the first to wish for a colour getting it,
/// unless the host decides
pub fn resolve(players: &[Choice]) -> [Option<Color>; 3] {
    let Some(host) = players.first() else { return [None; 3] };
    let mut colors = host.colors;
    if !host.host_decides {
        let mut wished = [false; 3];
        for (slot, color) in players.iter().filter_map(|player| player.mine) {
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
    noted: Option<String>,
    recolor: Option<Recolor>,
    drawn: Option<[Option<Color>; 4]>,
    looked: Option<Instant>,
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
                let note = self.mine.note();
                if self.noted.as_ref() != Some(&note) {
                    room.note(&note);
                    self.noted = Some(note);
                }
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
            let (mut slot, mut color) = choice.mine.unwrap_or((0, GAME_COLORS[0]));
            let mut wearing = choice.mine.is_some();
            ui.checkbox(&mut wearing, "Wear my own colour");
            ui.add_enabled_ui(wearing, |ui| {
                ui.horizontal(|ui| {
                    egui::color_picker::color_edit_button_srgb(ui, &mut color);
                    ui.label("in a team, in place of");
                    egui::ComboBox::from_id_salt("hero colours slot").selected_text(SLOTS[slot]).show_ui(ui, |ui| {
                        for (index, name) in SLOTS.iter().enumerate() {
                            ui.selectable_value(&mut slot, index, *name);
                        }
                    });
                });
            });
            ui.label(RichText::new("On your own you wear it. In a team it's a wish, the host can keep their colours instead.").weak());
            choice.mine = wearing.then_some((slot, color));

            ui.separator();
            ui.label(RichText::new("The team's colours, when you host").strong());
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

    /// the colour the player wears on their own, none for the game's
    pub fn worn(&self) -> Option<Color> {
        self.mine.mine.map(|(_, color)| color)
    }

    /// wears a colour, none for the game's, in place of the same team colour as before, and shows it at once
    pub fn wear(&mut self, color: Option<Color>) {
        let slot = self.mine.mine.map_or(0, |(slot, _)| slot);
        let choice = Choice { mine: color.map(|color| (slot, color)), ..self.mine.clone() };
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

/// every outfit's colour copies, from the game's RomFS, once a game is running
fn learn(system: &System) -> Option<Recolor> {
    let title = system.title.as_ref()?;
    let romfs = title.romfs.as_ref()?;
    let mut dir = romfs.root().ok()?;
    for name in OUTFITS.split('/') {
        dir = romfs.subdirs(&dir).into_iter().map(|(_, dir)| dir).find(|dir| dir.name == name)?;
    }
    let mut recolor = Recolor::default();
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
        recolor.learn(&bytes, first.format, first.width, first.height, first.levels, 0);
    }
    Some(recolor)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORANGE: Color = [0xFF, 0x88, 0x00];
    const PINK: Color = [0xFF, 0x66, 0xCC];

    #[test]
    fn the_file_reads_back_as_written() {
        let choice = Choice::parse("green = #ff8800\nblue =\nred = nonsense\nmine = #FF66CC Blue\nhost decides = yes\n");
        assert_eq!(choice, Choice { colors: [Some(ORANGE), None, None], mine: Some((1, PINK)), host_decides: true });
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
}
