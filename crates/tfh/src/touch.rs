//! when the game waits for a touch, so with only the top screen showing the bottom one comes up over it
//! the game's screens are forms in its UI manager, each w/ a byte saying whether it shows; a form not known to stay up asks for a touch

use zakuro::Memory;

const UI: u32 = 0x7019A4;
/// the UI manager's form slots
const FORMS: std::ops::Range<u32> = 0x14..0x90;
/// a form's state: 0 hidden, 1 and 2 coming up, 3 shown, 4 going
const FORM_STATE: u32 = 0x19;
/// forms, by their vtables, that show w/o waiting for a touch: the talk window, the HUD, the top screen's layer,
/// the place's name, the team's comms panels, the solo Doppel panels, the loading cover and the stage's own
const ALWAYS_UP: [u32; 10] = [0x6D3214, 0x6DA524, 0x6DE4A4, 0x6D7BB0, 0x6DA4CC, 0x6DA41C, 0x6DCFE4, 0x6DFF00, 0x6D7A50, 0x6DA474];

fn word(memory: &mut Memory, at: u32) -> u32 {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

pub fn wanted(memory: &mut Memory) -> bool {
    let ui = word(memory, UI);
    if ui == 0 {
        return false;
    }
    FORMS.step_by(4).any(|slot| {
        let form = word(memory, ui + slot);
        if form == 0 {
            return false;
        }
        let mut state = [0];
        memory.read_bytes(form + FORM_STATE, &mut state);
        state[0] != 0 && !ALWAYS_UP.contains(&word(memory, form))
    })
}
