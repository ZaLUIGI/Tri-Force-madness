//! the game's talk window, read to see when a line of ours comes up

use zakuro::Memory;

/// *(*UI + 0x34) is the window, the byte at +0x8C its step, not 0 while it's up, and its text object at +0x68 holds the text shown at +0x8
/// and the message's number at +0x1C
const UI: u32 = 0x7019A4;
const WINDOW: u32 = 0x34;
const STEP: u32 = 0x8C;
const TEXT: u32 = 0x68;
const SHOWN: u32 = 0x8;
const MESSAGE: u32 = 0x1C;

fn word(memory: &mut Memory, at: u32) -> u32 {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

fn window(memory: &mut Memory) -> u32 {
    let ui = word(memory, UI);
    if ui == 0 { 0 } else { word(memory, ui + WINDOW) }
}

/// a talk window is up
pub fn up(memory: &mut Memory) -> bool {
    let window = window(memory);
    let mut step = [0];
    if window != 0 {
        memory.read_bytes(window + STEP, &mut step);
    }
    step[0] != 0
}

/// the start of the text the window shows while it's up; the text stays after the window closes, so none then
pub fn shown(memory: &mut Memory) -> Option<[u8; 64]> {
    if !up(memory) {
        return None;
    }
    let mut at = window(memory);
    for step in [TEXT, SHOWN] {
        at = word(memory, at + step);
        if at == 0 {
            return None;
        }
    }
    let mut text = [0; 64];
    memory.read_bytes(at, &mut text);
    Some(text)
}

/// the number of the message the window shows, in its speaker's text, while it's up
pub fn message(memory: &mut Memory) -> Option<u16> {
    if !up(memory) {
        return None;
    }
    let window = window(memory);
    let text = word(memory, window + TEXT);
    (text != 0).then(|| word(memory, text + MESSAGE) as u16)
}

/// a line as the window holds it, UTF-16 w/o its closing zero
pub fn bare(line: &str) -> Vec<u8> {
    line.encode_utf16().flat_map(u16::to_le_bytes).collect()
}
