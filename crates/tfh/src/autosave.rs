//! the game saving by itself in Hytopia, w/ its own save thru the override in overrides/autosave.c
//! asked for as each place in Hytopia settles after a load, when what the player holds changes, and every few minutes there, on their own only;
//! the game gathers its progress and writes only when something changed, so asking often costs nothing, and the quill shows only for a write

use zakuro::Memory;

/// shared w/ overrides/autosave.c: after travel's place in the mailbox, a state
const REQUEST: u32 = 0x7DBF10;
const EMPTY: u32 = 0;
const WAITING: u32 = 1;
const TAKEN: u32 = 2;

/// the course manager: the course, the stage in it, frames since that stage loaded, and whether one is loading
const COURSE: u32 = 0x6FE0D0;
const COURSE_ID: u32 = 0x14;
const STAGE: u32 = 0x18;
const STAGE_FRAMES: u32 = 0x30;
const LOADING: u32 = 0x34;
/// Hytopia's courses, the Drablands' start at 10
const HYTOPIA: std::ops::RangeInclusive<u32> = 1..=9;
/// the event manager, and the event it plays, none in free play
const EVENTS: u32 = 0x6FEDD0;
const EVENT_PLAYING: u32 = 0x60;
/// the save manager, its task and whether it's ready, which the game's save wants, and its state, 1 or less while it's idle
const SAVES: u32 = 0x700CB4;
const SAVE_TASK: u32 = 0x10;
const SAVE_READY: u32 = 0x32;
const SAVE_STATE: u32 = 0x40;
const IDLE: u32 = 1;
/// the player's store: rupees, a count per material and a byte per outfit owned
const PLAYER: u32 = 0x7006CC;
const STORE: u32 = 0x3C;
const STORE_SIZE: usize = 0x78;

/// past the fade-in, so a place is settled before it's saved
const SETTLED: u32 = 60;
/// five minutes of staying in Hytopia
const EVERY: u32 = 5 * 60 * 60;
/// how long a request may wait for the game, past it the library has no override
const PATIENCE: u32 = 600;
/// frames after the game takes a request by which a write it starts shows in the save manager
const STARTING: u32 = 30;

/// where a save the program asks for is
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Step {
    #[default]
    Ready,
    /// asked for, frames waited for the game to take it
    Asked(u32),
    /// taken, frames since
    Taken(u32),
    /// the game writes it
    Writing,
}

#[derive(Default)]
pub struct Autosave {
    /// the place last saved in, course and stage
    saved_in: Option<(u32, u16)>,
    /// what the player held when last saved
    held: Option<Vec<u8>>,
    /// frames in Hytopia since the last save
    since: u32,
    step: Step,
    /// something the program changed waits for a save, a new name
    owed: bool,
}

fn word(memory: &mut Memory, at: u32) -> u32 {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

fn byte(memory: &mut Memory, at: u32) -> u8 {
    let mut byte = [0];
    memory.read_bytes(at, &mut byte);
    byte[0]
}

/// where the player is, when it's a place in Hytopia that's done loading
fn settled_place(memory: &mut Memory) -> Option<(u32, u16)> {
    let course = Some(word(memory, COURSE)).filter(|&course| course != 0)?;
    let id = word(memory, course + COURSE_ID);
    let stage = word(memory, course + STAGE) as u16;
    let settled = byte(memory, course + LOADING) == 0 && word(memory, course + STAGE_FRAMES) >= SETTLED;
    (HYTOPIA.contains(&id) && settled).then_some((id, stage))
}

/// what the player holds, none before the game has a store
fn held(memory: &mut Memory) -> Option<Vec<u8>> {
    let player = Some(word(memory, PLAYER)).filter(|&player| player != 0)?;
    let store = Some(word(memory, player + STORE)).filter(|&store| store != 0)?;
    let mut bytes = vec![0; STORE_SIZE];
    memory.read_bytes(store, &mut bytes);
    Some(bytes)
}

/// the save manager is busy, writing a save or more
fn writing(memory: &mut Memory) -> bool {
    let saves = word(memory, SAVES);
    saves != 0 && word(memory, saves + SAVE_STATE) > IDLE
}

/// nothing is moving the game: no talk, no event, and the save manager idle
fn free(memory: &mut Memory) -> bool {
    let event = word(memory, EVENTS);
    let playing = event != 0 && word(memory, event + EVENT_PLAYING) != 0;
    let saves = word(memory, SAVES);
    let ready = saves != 0 && word(memory, saves + SAVE_TASK) != 0 && byte(memory, saves + SAVE_READY) != 0;
    !crate::talk::up(memory) && !playing && ready && !writing(memory)
}

impl Autosave {
    /// asks for a save at the next settled place, even w/ saving by itself switched off
    pub fn owe(&mut self) {
        self.owed = true;
    }

    pub fn owed(&self) -> bool {
        self.owed
    }

    /// once a frame, w/ whether saving by itself is wanted now (switched on, not in a room); true while the game writes a save it was asked for
    pub fn look(&mut self, memory: &mut Memory, wanted: bool) -> bool {
        let taken = word(memory, REQUEST) == TAKEN;
        self.step = match self.step {
            Step::Ready => self.ask(memory, wanted),
            Step::Asked(_) if taken => Step::Taken(0),
            Step::Asked(waited) if waited < PATIENCE && wanted => Step::Asked(waited + 1),
            Step::Taken(_) if writing(memory) => Step::Writing,
            Step::Taken(frames) if frames < STARTING => Step::Taken(frames + 1),
            Step::Writing if writing(memory) => Step::Writing,
            Step::Asked(_) | Step::Taken(_) | Step::Writing => {
                memory.write_bytes(REQUEST, &EMPTY.to_le_bytes());
                Step::Ready
            }
        };
        self.step == Step::Writing
    }

    /// asks for a save when the place, what the player holds or the time calls for one and nothing is moving the game
    fn ask(&mut self, memory: &mut Memory, wanted: bool) -> Step {
        // any load forgets the place, so coming back to the one last saved in asks again
        let Some(place) = settled_place(memory) else {
            self.saved_in = None;
            return Step::Ready;
        };
        self.since += 1;
        let held = held(memory);
        let due = self.owed || self.saved_in != Some(place) || held != self.held || self.since >= EVERY;
        if !(wanted && due && free(memory)) {
            return Step::Ready;
        }
        self.saved_in = Some(place);
        self.held = held;
        self.since = 0;
        self.owed = false;
        memory.write_bytes(REQUEST, &WAITING.to_le_bytes());
        Step::Asked(0)
    }
}
