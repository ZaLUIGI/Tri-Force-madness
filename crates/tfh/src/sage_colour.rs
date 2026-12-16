//! a "Change colour" answer for the sage at the castle, where a team meets far from the costume shop: his line for it
//! opens the colour palette, w/o the outfits, and once it closes he has a last word before the talk ends

use zakuro::Memory;

use crate::talk;

/// his words in each language, in the order of romfs::LANGUAGES
pub const WORDS: [Words; 3] = [
    Words {
        answer: "Change colour",
        line: "A new colour? Hm, very well.\nTake your time. I have kept this\ndoor for a century. I can wait.",
        after: "Hm! Most dashing. In my day a hero\nhad one colour, and was glad of it.",
    },
    Words {
        answer: "Changer de couleur",
        line: "Une autre couleur? Hm, soit.\nPrenez votre temps. Je garde cette\nporte depuis un siècle. J'attendrai.",
        after: "Hm! Fort élégant. De mon temps, un\nhéros n'avait qu'une couleur, et\nil s'en contentait.",
    },
    Words {
        answer: "Cambiar de color",
        line: "¿Otro color? Mmm, muy bien.\nTómate tu tiempo. Llevo un siglo\nguardando esta puerta. Sé esperar.",
        after: "¡Mmm! Muy elegante. En mis tiempos,\nun héroe tenía un solo color, y\nno se quejaba.",
    },
];

pub struct Words {
    /// what the player picks
    pub answer: &'static str,
    /// what he says as the palette opens
    pub line: &'static str,
    /// what he says once it's closed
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
