//! keeping talks and scenes moving: each page of text shown whole, and scenes the player doesn't steer at fast forward
//! both follow the game's own state; the text by pressing A while a page types, which the game takes as "show it all"
//! the choice lives in comfort.txt in the data folder, set from the pause menu's page or by hand

use std::path::PathBuf;
use std::time::SystemTime;

use zakuro::egui::{self, RichText};
use zakuro::{InputState, Memory, PadState, System};

/// the game's UI manager, and in it the talk window
const UI: u32 = 0x7019A4;
const TALK_WINDOW: u32 = 0x34;
/// the talk window's step: idle, typing, waiting for a press, a choice coming up or being made, closing
const TALK_STEP: u32 = 0x8C;
const TYPING: u8 = 1;
const TALK_TEXT: u32 = 0x68;
/// set on a page the game won't let be hurried
const TEXT_UNHURRIED: u32 = 0x3F;
/// the event manager, and the event it plays, none in free play
const EVENTS: u32 = 0x6FEDD0;
const EVENT_PLAYING: u32 = 0x60;
/// the course manager, and its flag for a course or stage loading
const COURSE: u32 = 0x6FE0D0;
const COURSE_LOADING: u32 = 0x34;

const FILE: &str = "comfort.txt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comfort {
    /// each page of text shown whole
    pub instant_text: bool,
    /// scenes the player doesn't steer at fast forward, on their own only
    pub fast_scenes: bool,
    /// a state saved at each stage door, on their own only
    pub door_states: bool,
    /// the game's own save made by itself in Hytopia, on their own only
    pub autosave: bool,
}

impl Default for Comfort {
    fn default() -> Comfort {
        Comfort { instant_text: true, fast_scenes: false, door_states: true, autosave: true }
    }
}

impl Comfort {
    pub fn parse(text: &str) -> Comfort {
        let mut comfort = Comfort::default();
        for line in text.lines().map(|line| line.split('#').next().unwrap_or("").trim()) {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "text" => comfort.instant_text = value == "instant",
                "scenes" => comfort.fast_scenes = value == "fast",
                "door saves" => comfort.door_states = value == "yes",
                "autosave" => comfort.autosave = value == "yes",
                _ => {}
            }
        }
        comfort
    }

    pub fn file(&self) -> String {
        format!(
            "# Tri-Force-Madness comfort, also set from the pause menu\n\
             # text: instant shows each page whole, as made types it out\n\
             text = {}\n\
             # scenes: fast plays scenes you don't steer at fast forward (on your own, never in a room), as made plays them as they are\n\
             scenes = {}\n\
             # door saves: yes saves a state to the auto slot as each stage of the Drablands starts, on your own\n\
             door saves = {}\n\
             # autosave: yes has the game save by itself in Hytopia, with its quill, on your own\n\
             autosave = {}\n",
            if self.instant_text { "instant" } else { "as made" },
            if self.fast_scenes { "fast" } else { "as made" },
            if self.door_states { "yes" } else { "no" },
            if self.autosave { "yes" } else { "no" },
        )
    }
}

#[derive(Default)]
pub struct Pace {
    comfort: Comfort,
    file: Option<PathBuf>,
    read: Option<SystemTime>,
    /// A was pressed for the player last frame, the game only takes a fresh press
    pressed: bool,
    /// an event plays and nobody talks, last frame
    scene: bool,
    in_room: bool,
}

fn word(memory: &mut Memory, at: u32) -> Option<u32> {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    Some(u32::from_le_bytes(bytes)).filter(|&word| word != 0)
}

fn byte(memory: &mut Memory, at: u32) -> u8 {
    let mut byte = [0];
    memory.read_bytes(at, &mut byte);
    byte[0]
}

/// the talk window's step, none with no window
fn talk_step(memory: &mut Memory) -> Option<(u32, u8)> {
    let ui = word(memory, UI)?;
    let window = word(memory, ui + TALK_WINDOW)?;
    Some((window, byte(memory, window + TALK_STEP)))
}

impl Pace {
    /// once a frame, w/ the console, for the file and the room
    pub fn update(&mut self, system: &System) {
        self.in_room = system.room.as_ref().is_some_and(|room| room.open());
        if self.file.is_none() {
            self.file = system.config.data_dir.as_deref().map(|dir| dir.join(FILE));
            if let Some(file) = self.file.as_deref().filter(|file| !file.exists()) {
                let _ = std::fs::write(file, Comfort::default().file());
            }
        }
        let Some(file) = self.file.as_deref() else { return };
        let changed = std::fs::metadata(file).and_then(|meta| meta.modified()).ok();
        if changed != self.read {
            self.read = changed;
            self.comfort = std::fs::read_to_string(file).map(|text| Comfort::parse(&text)).unwrap_or_default();
        }
    }

    /// once a frame, after it ran, w/ the game's memory
    pub fn look(&mut self, memory: &mut Memory) {
        let talking = talk_step(memory).is_some_and(|(_, step)| step != 0);
        let event = word(memory, EVENTS).is_some_and(|events| word(memory, events + EVENT_PLAYING).is_some());
        let loading = word(memory, COURSE).is_some_and(|course| byte(memory, course + COURSE_LOADING) != 0);
        self.scene = event && !loading && !talking;
    }

    /// the player's buttons, w/ A pressed on every other frame a page types
    pub fn input(&mut self, memory: &mut Memory, mut input: InputState) -> InputState {
        let typing = self.comfort.instant_text
            && talk_step(memory).is_some_and(|(window, step)| {
                step == TYPING && word(memory, window + TALK_TEXT).is_some_and(|text| byte(memory, text + TEXT_UNHURRIED) == 0)
            });
        let press = typing && !self.pressed && !input.buttons.contains(PadState::A);
        if press {
            input.buttons |= PadState::A;
        }
        self.pressed = press;
        input
    }

    pub fn turbo(&self) -> bool {
        self.comfort.fast_scenes && self.scene && !self.in_room
    }

    /// on their own w/ door states wanted
    pub fn door_states(&self) -> bool {
        self.comfort.door_states && !self.in_room
    }

    /// on their own w/ the game's save made by itself
    pub fn autosave(&self) -> bool {
        self.comfort.autosave && !self.in_room
    }

    /// the pause menu page's part for it
    pub fn page(&mut self, ui: &mut egui::Ui) {
        let mut comfort = self.comfort;
        ui.label(RichText::new("Pace").strong());
        ui.checkbox(&mut comfort.instant_text, "Show each page of text whole");
        ui.checkbox(&mut comfort.fast_scenes, "Fast forward scenes you don't steer");
        ui.checkbox(&mut comfort.door_states, "Save a state at each stage door, in the auto slot");
        ui.checkbox(&mut comfort.autosave, "Save the game by itself in Hytopia");
        ui.label(RichText::new("These are for playing on your own, in a room scenes keep their pace and nothing is saved by itself.").weak());
        if comfort != self.comfort {
            if let Some(file) = self.file.as_deref() {
                if std::fs::write(file, comfort.file()).is_ok() {
                    self.read = std::fs::metadata(file).and_then(|meta| meta.modified()).ok();
                }
            }
            self.comfort = comfort;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_reads_back_as_written() {
        for comfort in [Comfort::default(), Comfort { instant_text: false, fast_scenes: true, door_states: false, autosave: false }] {
            assert_eq!(Comfort::parse(&comfort.file()), comfort);
        }
        assert_eq!(Comfort::parse(""), Comfort::default());
    }
}
