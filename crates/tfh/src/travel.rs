//! going straight to a place in Hytopia, made by the game's own travel function thru the override in overrides/travel.c

use zakuro::egui::{self, RichText};
use zakuro::{Memory, System};

/// shared w/ overrides/travel.c: past the end of the game's .bss, a state and then where to go
const MAILBOX: u32 = 0x7DBF00;
const EMPTY: u32 = 0;
const WAITING: u32 = 1;
const TAKEN: u32 = 2;
const REFUSED: u32 = 3;

const COURSE: u32 = 0x6FE0D0;
const COURSE_ID: u32 = 0x14;
/// Hytopia's courses, the Drablands' start at 10
const HYTOPIA: std::ops::RangeInclusive<u32> = 1..=9;
/// how long a request may wait for the game to be free, past it the library has no override or the game stays busy
const PATIENCE: u32 = 600;

/// course, stage and entrance, each seen in the game going there itself
const PLACES: [(&str, u32, u16, u16); 4] = [
    ("Town square", 2, 1, 1),
    ("Costume shop", 3, 2, 0),
    ("Castle hall", 1, 1, 0),
    ("Castle counter", 1, 3, 3),
];

#[derive(Default)]
pub struct Travel {
    in_room: bool,
    in_hytopia: bool,
    /// the place picked on the page, not yet handed to the game
    picked: Option<usize>,
    /// frames a request has waited
    waited: Option<u32>,
}

fn word(memory: &mut Memory, at: u32) -> u32 {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

impl Travel {
    /// asks for the place at index in the list, taken after the next frame
    pub fn pick(&mut self, index: usize) {
        if index < PLACES.len() {
            self.picked = Some(index);
        }
    }

    pub fn update(&mut self, system: &System) {
        self.in_room = system.room.as_ref().is_some_and(|room| room.open());
    }

    /// after each frame, hands a picked place to the game and says how it went
    pub fn look(&mut self, memory: &mut Memory) -> Option<String> {
        let course = word(memory, COURSE);
        self.in_hytopia = course != 0 && HYTOPIA.contains(&word(memory, course + COURSE_ID));
        if let Some(index) = self.picked.take() {
            let (_, course, stage, entrance) = PLACES[index];
            let mut place = [0; 8];
            place[..4].copy_from_slice(&course.to_le_bytes());
            place[4..6].copy_from_slice(&stage.to_le_bytes());
            place[6..].copy_from_slice(&entrance.to_le_bytes());
            memory.write_bytes(MAILBOX + 4, &place);
            memory.write_bytes(MAILBOX, &WAITING.to_le_bytes());
            self.waited = Some(0);
        }
        let waited = self.waited.as_mut()?;
        *waited += 1;
        let told = match word(memory, MAILBOX) {
            TAKEN => None,
            REFUSED => Some("The game can't go there from here"),
            WAITING if *waited > PATIENCE => Some("Couldn't travel: finish what's going on, or recompile the game so this version's travel is in it"),
            WAITING => return None,
            _ => None,
        };
        memory.write_bytes(MAILBOX, &EMPTY.to_le_bytes());
        self.waited = None;
        told.map(str::to_owned)
    }

    pub fn page(&mut self, ui: &mut egui::Ui) {
        ui.heading("Travel");
        let why_not = if self.in_room {
            Some("On your own only, the team's consoles would part ways.")
        } else if !self.in_hytopia {
            Some("From anywhere in Hytopia.")
        } else if self.waited.is_some() {
            Some("On the way…")
        } else {
            None
        };
        ui.add_enabled_ui(why_not.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (index, (name, ..)) in PLACES.iter().enumerate() {
                    if ui.button(*name).clicked() {
                        self.pick(index);
                    }
                }
            });
        });
        if let Some(why_not) = why_not {
            ui.label(RichText::new(why_not).weak());
        }
    }
}
