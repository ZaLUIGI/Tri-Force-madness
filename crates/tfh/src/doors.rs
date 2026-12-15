//! a state saved to the auto slot at each stage door of the Drablands, on your own only, for when a stage goes wrong

use zakuro::Memory;

/// the course manager: the course, the stage in it, frames since that stage loaded, and whether one is loading
const COURSE: u32 = 0x6FE0D0;
const COURSE_ID: u32 = 0x14;
const STAGE: u32 = 0x18;
const STAGE_FRAMES: u32 = 0x30;
const LOADING: u32 = 0x34;
/// the Drablands' courses, world times ten plus the level, the rest are Hytopia's
const DRABLANDS: std::ops::Range<u32> = 10..90;
/// past the fade-in, the hero standing at the door; a state loaded later in a stage isn't a door
const AT_THE_DOOR: std::ops::Range<u32> = 45..105;

#[derive(Default)]
pub struct Doors {
    /// the stage last saved at, so each is saved once
    saved_at: Option<(u32, u16)>,
}

fn read<const N: usize>(memory: &mut Memory, at: u32) -> [u8; N] {
    let mut bytes = [0; N];
    memory.read_bytes(at, &mut bytes);
    bytes
}

impl Doors {
    /// once a frame, what to tell the player when a stage just began and its state should be saved
    pub fn look(&mut self, memory: &mut Memory, alone: bool) -> Option<String> {
        let course = Some(u32::from_le_bytes(read(memory, COURSE))).filter(|&course| course != 0)?;
        let id = u32::from_le_bytes(read(memory, course + COURSE_ID));
        let stage = u16::from_le_bytes(read(memory, course + STAGE));
        let frames = u32::from_le_bytes(read(memory, course + STAGE_FRAMES));
        let loading = read::<1>(memory, course + LOADING)[0] != 0;
        if !DRABLANDS.contains(&id) {
            self.saved_at = None;
            return None;
        }
        if !alone || loading || !AT_THE_DOOR.contains(&frames) || self.saved_at == Some((id, stage)) {
            return None;
        }
        self.saved_at = Some((id, stage));
        Some(format!("Saved at the door of stage {stage}, it's in the auto slot"))
    }
}
