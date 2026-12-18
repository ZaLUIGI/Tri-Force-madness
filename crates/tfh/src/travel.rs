//! going straight to a place in Hytopia, made by the game's own travel function thru the override in overrides/travel.c

use zakuro::{Memory, System};

/// shared w/ overrides/travel.c: past the end of the game's .bss, a state and then where to go
const MAILBOX: u32 = 0x7DBF00;
const EMPTY: u32 = 0;
const WAITING: u32 = 1;
const TAKEN: u32 = 2;
const REFUSED: u32 = 3;

const COURSE: u32 = 0x6FE0D0;
const COURSE_ID: u32 = 0x14;
const STAGE: u32 = 0x18;
/// Hytopia's courses, the Drablands' start at 10
const HYTOPIA: std::ops::RangeInclusive<u32> = 1..=9;
/// the castle's course and its hall's stage, and the town square's course: there the bottom screen shows Hytopia's crest
const CASTLE: u32 = 1;
const HALL: u16 = 1;
const TOWN_SQUARE: u32 = 2;
/// how long a request may wait for the game to be free, not counting talks, past it the library has no override or the game stays busy
const PATIENCE: u32 = 600;

/// course, stage and entrance of the town square, the costume shop and the castle's hall, each seen in the game going there itself,
/// then the costume shop by its fitting room, where the game puts the hero after changing
const PLACES: [(u32, u16, u16); 4] = [(2, 1, 1), (3, 2, 0), (1, 1, 0), (3, 2, 1)];
pub const FITTING_ROOM: usize = 3;

#[derive(Default)]
pub struct Travel {
    in_room: bool,
    in_hytopia: bool,
    /// the course and stage the game is in
    place: (u32, u16),
    /// the place picked on the page, not yet handed to the game
    picked: Option<usize>,
    /// frames a request has waited
    waited: Option<u32>,
    /// the game took the last request
    taken: bool,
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

    /// the game can travel for the player now: on their own, in Hytopia
    pub fn free(&self) -> bool {
        !self.in_room && self.in_hytopia
    }

    /// on their own in the castle's hall or the town square, where the bottom screen shows Hytopia's crest
    pub fn crest(&self) -> bool {
        self.free() && matches!(self.place, (CASTLE, HALL) | (TOWN_SQUARE, _))
    }

    /// whether the game took a request since the last time this was asked
    pub fn taken(&mut self) -> bool {
        std::mem::take(&mut self.taken)
    }

    pub fn update(&mut self, system: &System) {
        self.in_room = system.room.as_ref().is_some_and(|room| room.open());
    }

    /// after each frame, hands a picked place to the game and says how it went
    pub fn look(&mut self, memory: &mut Memory) -> Option<String> {
        let course = word(memory, COURSE);
        self.place = if course == 0 { (0, 0) } else { (word(memory, course + COURSE_ID), word(memory, course + STAGE) as u16) };
        self.in_hytopia = HYTOPIA.contains(&self.place.0);
        if let Some(index) = self.picked.take() {
            if self.in_room || !self.in_hytopia {
                return Some("Travel is for playing on your own in Hytopia".to_owned());
            }
            let (course, stage, entrance) = PLACES[index];
            let mut place = [0; 8];
            place[..4].copy_from_slice(&course.to_le_bytes());
            place[4..6].copy_from_slice(&stage.to_le_bytes());
            place[6..].copy_from_slice(&entrance.to_le_bytes());
            memory.write_bytes(MAILBOX + 4, &place);
            memory.write_bytes(MAILBOX, &WAITING.to_le_bytes());
            self.waited = Some(0);
        }
        // the soldier's line is still up as he's asked
        let talking = crate::talk::up(memory);
        let waited = self.waited.as_mut()?;
        if !talking {
            *waited += 1;
        }
        let told = match word(memory, MAILBOX) {
            TAKEN => {
                self.taken = true;
                None
            }
            REFUSED => Some("The game can't go there from here"),
            WAITING if *waited > PATIENCE => Some("Couldn't travel: finish what's going on, or recompile the game so this version's travel is in it"),
            WAITING => return None,
            _ => None,
        };
        memory.write_bytes(MAILBOX, &EMPTY.to_le_bytes());
        self.waited = None;
        told.map(str::to_owned)
    }
}
