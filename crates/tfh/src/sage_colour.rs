//! a "Change colour" answer for the sage at the castle, where a team meets far from the costume shop: his line for it
//! opens the colour palette, w/o the outfits, and once it closes he has a last word before the talk ends;
//! on your own it colours the hero you steer, yours or a Doppel

use zakuro::Memory;

use crate::talk;

/// the Doppels' keeper, and in it which hero the player steers on their own: 0 theirs, 1 and 2 the Doppels
const DOPPELS: u32 = 0x6FDF74;
const STEERED: u32 = 0x3C0;

/// his words in each language, in the order of romfs::LANGUAGES
pub const WORDS: [Words; 3] = [
    Words {
        answer: "Change colour",
        line: "A new colour? Hm, very well.\nTake your time. I have kept this\ndoor for a century. I can wait.",
        after: "Hm. In my day a hero had one colour,\nand was glad of it. Off you go.",
    },
    Words {
        answer: "Changer de couleur",
        line: "Une autre couleur? Hm, soit.\nPrenez votre temps. Je garde cette\nporte depuis un siècle. J'attendrai.",
        after: "Hm. De mon temps, un héros n'avait\nqu'une couleur, et s'en contentait.",
    },
    Words {
        answer: "Cambiar de color",
        line: "¿Otro color? Mmm, muy bien.\nTómate tu tiempo. Llevo un siglo\nguardando esta puerta. Sé esperar.",
        after: "Mmm. En mis tiempos, un héroe tenía\nun solo color, y no se quejaba.",
    },
];

pub struct Words {
    /// what the player picks
    pub answer: &'static str,
    /// what he says as the palette opens
    pub line: &'static str,
    /// what he says once it's closed, whether a colour was kept or not
    pub after: &'static str,
}

/// watches for his line
#[derive(Default)]
pub struct SageColour {
    /// his line was up last frame
    showing: bool,
}

impl SageColour {
    /// after each frame, the language of his line once it comes up
    pub fn look(&mut self, memory: &mut Memory) -> Option<usize> {
        let shown = talk::shown(memory);
        let up = shown.and_then(|text| WORDS.iter().position(|words| text.starts_with(&talk::bare(first_row(words.line)))));
        let new = !self.showing;
        self.showing = up.is_some();
        up.filter(|_| new)
    }
}

/// the hero the player steers on their own, 0 for theirs
pub fn steered(memory: &mut Memory) -> usize {
    let mut word = [0u8; 4];
    memory.read_bytes(DOPPELS, &mut word);
    let keeper = u32::from_le_bytes(word);
    if keeper == 0 {
        return 0;
    }
    memory.read_bytes(keeper + STEERED, &mut word);
    Some(u32::from_le_bytes(word) as usize).filter(|&hero| hero < 3).unwrap_or(0)
}

/// a line's first row, which the start of the window's text always holds
fn first_row(line: &str) -> &str {
    line.split('\n').next().unwrap_or(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn his_lines_fit_his_window_and_are_told_apart_by_their_first_row() {
        for words in &WORDS {
            for line in [words.line, words.after] {
                let rows: Vec<&str> = line.split('\n').collect();
                assert!(rows.len() <= 3, "{line}");
                assert!(rows.iter().all(|row| row.chars().count() <= 36), "{line}");
            }
            // the window's text is read 32 units at a time
            assert!(first_row(words.line).encode_utf16().count() <= 32);
        }
    }
}
