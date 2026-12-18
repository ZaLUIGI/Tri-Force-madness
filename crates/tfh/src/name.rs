//! the hero's name, the one on the team plates and in the lobby, and the player's name in rooms
//! a new save takes the console's name, after that the save's own copy is the name: the game fills its three player records from it at boot,
//! so a new name goes into that copy and the records, and the game's own save writes it, asked for thru autosave.rs

use zakuro::egui::{self, RichText};
use zakuro::{BottomScreen, InputState, Memory, System};

use crate::plate::{self, Plate};

/// the save manager, its buffer of SaveData.bin and its state, 1 or less while it's idle
const SAVES: u32 = 0x700CB4;
const SAVE_BUFFER: u32 = 0x14;
const SAVE_STATE: u32 = 0x40;
const IDLE: u32 = 1;
/// the name in the buffer, UTF-16 w/ room for this many units, its end included
const NAME_IN_SAVE: u32 = 0x330;
const SAVE_ROOM: usize = 16;
/// the player records, one pointer each, w/ the name twice: UTF-16 and a byte per unit, each a pointer to its text then the text's room
const PLAYERS: u32 = 0x7006CC;
const RECORDS: u32 = 0x20;
const WIDE: u32 = 0x10;
const NARROW: u32 = 0x9C;

/// the console's name is at most this long, in UTF-16 units, and so is a room nickname
pub const LONGEST: usize = 10;

const TITLE: [&str; 3] = ["Your name", "Votre nom", "Tu nombre"];
const CHANGE_NAME: [&str; 3] = ["Change name", "Changer de nom", "Cambiar nombre"];
/// the plate's right edge and top, in the crest's lower right corner
const PLATE_CORNER: [f32; 2] = [312.0, 200.0];
const CHANGE: [&str; 3] = ["Change", "Changer", "Cambiar"];
const SEEN: [&str; 3] = [
    "Your teammates see it over your hero, and it's your name in rooms. Two players in one room can't share a name.",
    "Vos coéquipiers le voient au-dessus de votre héros, et c'est votre nom dans les salons. Deux joueurs d'un même salon ne peuvent pas avoir le même nom.",
    "Tus compañeros lo ven sobre tu héroe, y es tu nombre en las salas. Dos jugadores de una misma sala no pueden tener el mismo nombre.",
];
const NO_SAVE: [&str; 3] = ["Load your save to change it.", "Chargez votre sauvegarde pour le changer.", "Carga tu partida para cambiarlo."];
const IN_ROOM: [&str; 3] = ["Leave the room to change it.", "Quittez le salon pour le changer.", "Sal de la sala para cambiarlo."];
const NOT_FREE: [&str; 3] = [
    "It can be changed in town, on your own.",
    "Vous pouvez le changer en ville, en jouant seul.",
    "Puedes cambiarlo en la ciudad, jugando solo.",
];
const BLANK: [&str; 3] = ["Type a name.", "Tapez un nom.", "Escribe un nombre."];
const TOO_LONG: [&str; 3] = ["10 characters at most.", "10 caractères au plus.", "10 caracteres como máximo."];
const UNUSABLE: [&str; 3] = ["That character can't be used.", "Ce caractère ne peut pas être utilisé.", "Ese carácter no se puede usar."];
const NAME_TAKEN: [&str; 3] = [
    "Someone in that team already has your name. Change yours on the Tri-Force-Madness page, then try again.",
    "Quelqu'un dans cette équipe porte déjà votre nom. Changez le vôtre dans la page Tri-Force-Madness, puis réessayez.",
    "Alguien de ese equipo ya tiene tu nombre. Cambia el tuyo en la página de Tri-Force-Madness y vuelve a intentarlo.",
];
const RENAMED: [&str; 3] = ["You're {} now", "Vous vous appelez {} maintenant", "Ahora te llamas {}"];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Problem {
    Blank,
    TooLong,
    Unusable,
}

impl Problem {
    fn words(self) -> [&'static str; 3] {
        match self {
            Problem::Blank => BLANK,
            Problem::TooLong => TOO_LONG,
            Problem::Unusable => UNUSABLE,
        }
    }
}

/// the game keeps a copy w/ one byte a character, so a name holds what Latin-1 prints
fn fits_bytes(character: char) -> bool {
    matches!(character, ' '..='~' | '\u{A0}'..='\u{FF}')
}

/// the name as the game would take it, w/o the spaces around it
fn checked(typed: &str) -> Result<String, Problem> {
    let name = typed.trim();
    if name.is_empty() {
        Err(Problem::Blank)
    } else if name.encode_utf16().count() > LONGEST {
        Err(Problem::TooLong)
    } else if !name.chars().all(fits_bytes) {
        Err(Problem::Unusable)
    } else {
        Ok(name.to_owned())
    }
}

fn word(memory: &mut Memory, at: u32) -> u32 {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

/// UTF-16 text up to its end, none when it has no end within room units
fn wide_text(bytes: &[u8]) -> Option<String> {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
    let end = units.iter().position(|&unit| unit == 0)?;
    String::from_utf16(&units[..end]).ok()
}

/// text in room units of `unit` bytes each, cut at the room and ended w/ zeros
fn padded(text: &[u8], room: usize, unit: usize) -> Vec<u8> {
    let mut bytes = vec![0; room * unit];
    let kept = text.len().min((room - 1) * unit);
    bytes[..kept].copy_from_slice(&text[..kept]);
    bytes
}

fn wide_bytes(name: &str) -> Vec<u8> {
    name.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// the game keeps each unit's low byte, so é is 0xE9 as in Latin-1
fn narrow_bytes(name: &str) -> Vec<u8> {
    name.encode_utf16().map(|unit| unit as u8).collect()
}

/// the save's buffer, once the save is loaded and the manager is idle
fn idle_buffer(memory: &mut Memory) -> Option<u32> {
    let saves = Some(word(memory, SAVES)).filter(|&saves| saves != 0)?;
    let buffer = Some(word(memory, saves + SAVE_BUFFER)).filter(|&buffer| buffer != 0)?;
    (word(memory, saves + SAVE_STATE) <= IDLE).then_some(buffer)
}

/// the name in the save, none before one is loaded
fn saved(memory: &mut Memory) -> Option<String> {
    let saves = Some(word(memory, SAVES)).filter(|&saves| saves != 0)?;
    let buffer = Some(word(memory, saves + SAVE_BUFFER)).filter(|&buffer| buffer != 0)?;
    let mut bytes = [0; SAVE_ROOM * 2];
    memory.read_bytes(buffer + NAME_IN_SAVE, &mut bytes);
    wide_text(&bytes).filter(|name| !name.is_empty())
}

/// writes one of a record's texts thru its pointer, cut to the room it says it has
fn write_text(memory: &mut Memory, string: u32, text: &[u8], unit: usize) {
    let (at, room) = (word(memory, string), word(memory, string + 4) as usize);
    if at != 0 && room > 1 {
        memory.write_bytes(at, &padded(text, room, unit));
    }
}

/// puts name in the save's buffer and in every player record
fn write(memory: &mut Memory, buffer: u32, name: &str) {
    let wide = wide_bytes(name);
    memory.write_bytes(buffer + NAME_IN_SAVE, &padded(&wide, SAVE_ROOM, 2));
    let players = word(memory, PLAYERS);
    if players == 0 {
        return;
    }
    for slot in 0..3 {
        let record = word(memory, players + RECORDS + slot * 4);
        if record != 0 {
            write_text(memory, record + WIDE, &wide, 2);
            write_text(memory, record + NARROW, &narrow_bytes(name), 1);
        }
    }
}

#[derive(Default)]
pub struct Name {
    /// the name in the save, read each frame
    shown: Option<String>,
    /// what the page's box holds, and the name it was last filled with
    typed: String,
    filled: Option<String>,
    /// picked on the page, written on the next frame
    wanted: Option<String>,
    /// in the order of romfs::LANGUAGES
    language: usize,
    in_room: bool,
    /// why the room wouldn't take this name, to tell the player once
    taken: bool,
    /// the plate on the crest's bottom screen, none until its pieces are read, and whether they can't be
    plate: Option<Plate>,
    no_plate: bool,
    crest: bool,
    /// what's typed in the plate's box while it's open
    typing: Option<String>,
}

impl Name {
    /// the hero's name, once a save is loaded
    pub fn shown(&self) -> Option<&str> {
        self.shown.as_deref()
    }

    /// a name typed for the hero, written on the next frame the game can take it; false when the game wouldn't take it
    pub fn pick(&mut self, typed: &str) -> bool {
        self.wanted = checked(typed).ok();
        self.wanted.is_some()
    }

    /// the game's menus couldn't open or enter a room, which matters here when another member has this name
    pub fn room_failed(&mut self, reason: &str) {
        self.taken |= reason == zakuro::NICKNAME_TAKEN;
    }

    /// what to tell the player once about a room that wouldn't take their name
    pub fn notice(&mut self) -> Option<String> {
        std::mem::take(&mut self.taken).then(|| NAME_TAKEN[self.language].to_owned())
    }

    pub fn update(&mut self, system: &System) {
        self.in_room = system.room.as_ref().is_some_and(|room| room.open());
        self.language = crate::materials::language(system.config.language);
        if self.crest && self.plate.is_none() && !self.no_plate {
            match system.title.as_ref().ok_or("no game".to_owned()).and_then(plate::read) {
                Ok(pieces) => {
                    let mut plate = Plate::new(false, PLATE_CORNER);
                    plate.give(pieces);
                    self.plate = Some(plate);
                }
                Err(reason) => {
                    log::warn!("the name's plate can't be drawn: {reason}");
                    self.no_plate = true;
                }
            }
        }
    }

    /// once a frame, w/ whether the player can be renamed now (on their own, in Hytopia) and whether the crest is on the
    /// bottom screen; the words to show when the name changed
    pub fn look(&mut self, memory: &mut Memory, free: bool, crest: bool) -> Option<String> {
        self.crest = crest;
        // a name picked as a room was coming in is dropped, so it can't land after the player leaves
        if !free || self.in_room {
            self.wanted = None;
        }
        if !self.plate_up() {
            self.typing = None;
        }
        // while the game writes a save the name waits for the next frame
        let buffer = self.wanted.as_ref().and_then(|_| idle_buffer(memory));
        let renamed = buffer.zip(self.wanted.take()).map(|(buffer, name)| {
            write(memory, buffer, &name);
            RENAMED[self.language].replace("{}", &name)
        });
        self.shown = saved(memory);
        renamed
    }

    fn plate_up(&self) -> bool {
        self.crest && !self.in_room && self.shown.is_some() && self.plate.is_some()
    }

    pub fn typing(&self) -> bool {
        self.typing.is_some()
    }

    /// a touch on the plate opens the box; while it's open the game gets nothing
    pub fn input(&mut self, mut input: InputState) -> InputState {
        if self.typing.is_some() {
            return InputState::default();
        }
        let up = self.plate_up();
        let Some(plate) = self.plate.as_mut() else { return input };
        if !up {
            plate.hide();
        }
        if plate.input(&mut input) {
            self.typing = self.shown.clone();
        }
        input
    }

    /// the plate, or the box a name's typed in over the bottom screen: Enter changes the name, Escape leaves it
    pub fn bottom_screen(&mut self, ctx: &egui::Context, screen: &BottomScreen) {
        if !self.plate_up() {
            return;
        }
        let language = self.language;
        let Some(typed) = self.typing.as_mut() else {
            if let Some(plate) = self.plate.as_mut() {
                plate.draw(ctx, screen, CHANGE_NAME[language]);
            }
            return;
        };
        let (mut done, mut picked) = (false, None);
        egui::Area::new(egui::Id::new("name box")).fixed_pos(screen.at(60.0, 90.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let width = screen.at(260.0, 0.0).x - screen.at(60.0, 0.0).x - 16.0;
                let field = ui.add(egui::TextEdit::singleline(typed).char_limit(LONGEST).font(egui::FontId::proportional(18.0)).desired_width(width));
                if !field.has_focus() && !field.lost_focus() {
                    field.request_focus();
                }
                let problem = checked(typed).err();
                ui.label(RichText::new(problem.map_or(TITLE[language], |problem| problem.words()[language])).weak());
                let (enter, escape) = ui.input(|input| (input.key_pressed(egui::Key::Enter), input.key_pressed(egui::Key::Escape)));
                if escape {
                    done = true;
                } else if enter && field.lost_focus() && problem.is_none() {
                    picked = Some(typed.clone());
                    done = true;
                }
            });
        });
        if let Some(name) = picked.filter(|name| Some(name.trim()) != self.shown.as_deref()) {
            self.pick(&name);
        }
        if done {
            self.typing = None;
        }
    }

    pub fn page(&mut self, ui: &mut egui::Ui, free: bool) {
        let language = self.language;
        ui.label(RichText::new(TITLE[language]).strong());
        let Some(shown) = self.shown.clone() else {
            ui.label(RichText::new(NO_SAVE[language]).weak());
            return;
        };
        if self.filled.as_ref() != Some(&shown) {
            self.typed = shown.clone();
            self.filled = Some(shown.clone());
        }
        let open = free && !self.in_room;
        let picked = checked(&self.typed);
        ui.horizontal(|ui| {
            ui.add_enabled(open, egui::TextEdit::singleline(&mut self.typed).char_limit(LONGEST).desired_width(120.0));
            let new = picked.as_ref().is_ok_and(|name| *name != shown);
            if ui.add_enabled(open && new, egui::Button::new(CHANGE[language])).clicked() {
                let typed = self.typed.clone();
                self.pick(&typed);
            }
        });
        let why = match (&picked, self.in_room, free) {
            (_, true, _) => IN_ROOM[language],
            (_, false, false) => NOT_FREE[language],
            (Err(problem), _, _) => problem.words()[language],
            (Ok(_), _, _) => SEEN[language],
        };
        ui.label(RichText::new(why).weak());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed_and_kept_to_the_consoles_length() {
        assert_eq!(checked("  Link "), Ok("Link".to_owned()));
        assert_eq!(checked("Zoé Ñúñez"), Ok("Zoé Ñúñez".to_owned()));
        assert_eq!(checked("0123456789"), Ok("0123456789".to_owned()));
        assert_eq!(checked("0123456789A"), Err(Problem::TooLong));
        assert_eq!(checked("   "), Err(Problem::Blank));
        assert_eq!(checked("a\tb"), Err(Problem::Unusable));
        assert_eq!(checked("Łukasz"), Err(Problem::Unusable));
        assert_eq!(checked("Link 😀"), Err(Problem::Unusable));
    }

    #[test]
    fn texts_are_cut_to_their_room_and_ended() {
        assert_eq!(padded(b"abc", 5, 1), b"abc\0\0");
        assert_eq!(padded(b"abcdef", 4, 1), b"abc\0");
        let wide = padded(&wide_bytes("Zoé"), SAVE_ROOM, 2);
        assert_eq!(wide.len(), SAVE_ROOM * 2);
        assert_eq!(wide_text(&wide).as_deref(), Some("Zoé"));
        assert_eq!(wide_text(&wide_bytes("no end")), None);
        assert_eq!(narrow_bytes("Zoé Ñ"), [0x5A, 0x6F, 0xE9, 0x20, 0xD1]);
    }
}
