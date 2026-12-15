//! the game's cameras made as wide as the top screen shows, so a wide window gets more of the scene instead of a stretched one

use zakuro::Memory;

/// the camera manager, its two perspectives, and each one's width over height, worked out from the 400x240 viewport
const CAMERAS: u32 = 0x6FDF74;
const PERSPECTIVES: [u32; 2] = [0x120, 0x1D8];
const ASPECT: u32 = 0xAC;
const CONSOLE_WIDTH: f32 = 400.0;

#[derive(Default)]
pub struct Wide {
    width: f32,
}

impl Wide {
    pub fn set(&mut self, width: f32) {
        self.width = width;
    }

    /// after each frame, the cameras' aspect for the next one; the console's shape leaves the game's own
    pub fn look(&self, memory: &mut Memory) {
        if self.width <= CONSOLE_WIDTH {
            return;
        }
        let mut cameras = [0; 4];
        memory.read_bytes(CAMERAS, &mut cameras);
        let cameras = u32::from_le_bytes(cameras);
        if cameras == 0 {
            return;
        }
        let aspect = (self.width / 240.0).to_le_bytes();
        for perspective in PERSPECTIVES {
            memory.write_bytes(cameras + perspective + ASPECT, &aspect);
        }
    }
}
