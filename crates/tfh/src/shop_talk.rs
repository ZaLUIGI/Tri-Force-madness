//! what she says while the colour palette shows: a line for the colour under the cursor, one for the outfits page,
//! and one as it closes, each typed in her own talk window
//!
//! her lines follow ours in her text (shop.rs), so they're numbered from it; for each, the flow's node for our line
//! is pointed at the line wanted and at itself, and an A pressed for the player makes the game show it, as her next
//! line in the same talk; once it shows, the node gets its own line and way on to her goodbye back, so a state saved
//! then, or the palette closing, leaves her flow as made

use zakuro::{InputState, Memory, PadState};

use crate::lms::MESSAGE;
use crate::talk;

/// her lines in each language, in the order of romfs::LANGUAGES: one for each of the palette's colours in its order,
/// then the outfits page, keeping the colour, going back to the one worn, and trying an outfit on;
/// a word between stars shows in the game's red
pub const LINES: [[&str; SAYINGS]; 3] = [
    [
        "*As made*! Just the way Madame sewed\nit. She'll be thrilled, trust me.",
        "*Green*, like the hero in all the old\nstories. No pressure, cupcake!",
        "*Blue*! You look like a little\nbluebird. Go on, give us a tweet!",
        "Ooh, *red*! You look like a ripe\ntomato that's ready for trouble.",
        "*Purple*, how mysterious! Are you\ngoing to read my fortune now?",
        "*Yellow*! Like a fluffy little chick.\nCan I call you Peep?",
        "Hmm, *orange*... Why do you look so\nvibecoded? Like Clau— Oh.\nSo it IS true!",
        "*Pink*! Sweet as strawberry cake.\nI could just eat you up. Kidding!",
        "*Sky blue*! Light as a cloud.\nDon't float off without me, OK?",
        "*Teal*! Like a duck's shiny head.\nQuack quack, handsome!",
        "*Lime*! So zingy it makes my lips\npucker. In a good way!",
        "*Brown*, cosy as a cinnamon bun.\nI want to wrap you in a blanket!",
        "*White*! Is that you, grandpa?\nDon't forget your walking stick!",
        "*Grey*? You look like one of the\nstatues in town. Smile, sweetie!",
        "*Black*! Mysterious stranger, hm?\nThat brooding face is adorable.",
        "*Navy*! Very smart, captain.\nShould I salute? I'll salute.",
        "Window shopping? Look all you like,\nsweetie. I won't tell Madame.",
        "Perfect! Now go out there and\nshow it off, sweet pea.",
        "Changed your mind? That's fine,\nyou looked lovely already.",
        "Hold still, cupcake! I'll have\nyou dressed in a jiffy.",
    ],
    [
        "*D'origine* ! Pile comme Madame\nl'a cousue. Elle va adorer !",
        "*Vert*, comme le héros des vieilles\nhistoires. Pas trop de pression ?",
        "*Bleu* ! On dirait un petit oiseau.\nAllez, fais-moi cui-cui !",
        "Oh, du *rouge* ! Une vraie tomate\nbien mûre, prête pour les bêtises.",
        "*Violet*, que c'est mystérieux !\nTu vas me prédire l'avenir ?",
        "*Jaune* ! Un vrai petit poussin.\nJe peux t'appeler Piou-Piou ?",
        "Hmm, *orange*... Pourquoi t'as l'air\nsi vibecodé ? Comme Clau— Oh.\nAlors c'est VRAI !",
        "*Rose* ! Doux comme un fraisier.\nJe vais te croquer ! Je rigole.",
        "*Bleu ciel* ! Léger comme un nuage.\nNe t'envole pas sans moi, hein !",
        "*Turquoise* ! Comme la tête d'un\ncanard tout brillant. Coin coin !",
        "*Vert pomme* ! Si acidulé que\nj'en fais la grimace. En bien !",
        "*Marron*, douillet comme une brioche\nà la cannelle. Un câlin ?",
        "*Blanc* ! C'est toi, papy ?\nN'oublie pas ta canne !",
        "*Gris* ? On dirait une des statues\nde la ville. Souris, mon chou !",
        "*Noir* ! Le bel inconnu mystérieux...\nCette moue boudeuse, trop mignon !",
        "*Marine* ! Très chic, capitaine.\nJe te fais le salut ? Allez, hop !",
        "Du lèche-vitrine ? Regarde tout,\nmon chou. Motus pour Madame.",
        "Parfait ! Va vite te montrer,\nma petite brioche.",
        "Tu as changé d'avis ? Pas grave,\ntu étais déjà très mignon.",
        "Bouge pas, mon chou ! Je t'habille\nen un clin d'œil.",
    ],
    [
        "¡*Original*! Tal y como lo cosió\nMadame. ¡Le va a encantar!",
        "*Verde*, como el héroe de los cuentos\nde siempre. Sin presión, ¿eh?",
        "¡*Azul*! Pareces un pajarito.\nVenga, ¡pía para mí!",
        "¡Uy, *rojo*! Pareces un tomate bien\nmaduro con ganas de travesuras.",
        "*Morado*, qué misterioso. ¿Ahora\nme vas a leer el futuro?",
        "¡*Amarillo*! Como un pollito.\n¿Te puedo llamar Pío?",
        "Mmm, *naranja*... ¿Por qué te ves\ntan vibecodeado? Como Clau— Oh.\n¡O sea que es VERDAD!",
        "¡*Rosa*! Dulce como tarta de fresa.\nTe comería a besos. ¡Es broma!",
        "¡*Celeste*! Ligero como una nube.\nNo te vayas volando sin mí, ¿eh?",
        "¡*Turquesa*! Como la cabecita de un\npato. ¡Cuac, cuac, guapo!",
        "¡*Lima*! Tan ácido que se me\narruga la boca. ¡Pero en bueno!",
        "*Marrón*, calentito como un bollo\nde canela. ¡Te tapo con una manta!",
        "¡*Blanco*! ¿Eres tú, abuelito?\n¡No te olvides del bastón!",
        "¿*Gris*? Pareces una de las estatuas\ndel pueblo. ¡Sonríe, cielo!",
        "¡*Negro*! Un forastero misterioso...\nEsa cara enfurruñada, ¡qué mono!",
        "¡*Marino*! Muy elegante, capitán.\n¿Te hago el saludo? ¡A sus órdenes!",
        "¿Mirando escaparates? Mira todo,\ncielo. Madame no sabrá nada.",
        "¡Perfecto! Ahora sal a lucirlo,\nbizcochito.",
        "¿Cambiaste de idea? No pasa nada,\nya estabas guapísimo.",
        "¡Quieto, bizcochito! Te visto\nen un periquete.",
    ],
];
pub const SAYINGS: usize = COLOURS + 4;
const COLOURS: usize = 16;

/// what she's to say
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    /// the palette's colour by its place
    Colour(usize),
    Outfits,
    Kept,
    Back,
    TryOn,
}

impl Say {
    /// its line's place among hers, which follow the palette's own line
    fn place(self) -> u16 {
        let place = match self {
            Say::Colour(at) => at.min(COLOURS - 1),
            Say::Outfits => COLOURS,
            Say::Kept => COLOURS + 1,
            Say::Back => COLOURS + 2,
            Say::TryOn => COLOURS + 3,
        };
        1 + place as u16
    }
}

/// where the game keeps every flow once loaded
const FLOWS: std::ops::Range<u32> = 0x3000_0000..0x3800_0000;
const CHUNK: u32 = 0x10_0000;
/// a flow's nodes, when its first section is FLW3, 16 bytes each
const NODES: u32 = 0x40;
const NODE: u32 = 16;
const NEXT: u32 = 8;
const LINE: u32 = 12;
/// frames the cursor stays on a colour before she talks about it, so holding a direction doesn't start every line
const SETTLE: u32 = 12;
/// frames between the A that finishes her line, typed out or not, and the one that goes on
const AGAIN: u32 = 16;
/// frames an A is held, as the game reads the buttons every other frame
const HOLD: u32 = 2;
/// frames her last line gets before her goodbye is put back anyway
const PATIENCE: u32 = 120;

/// her flow's two nodes for the palette's line, one after each greeting, and where they lead
struct Nodes {
    at: [u32; 2],
    numbers: [u16; 2],
    next: [u16; 2],
    line: u16,
}

/// her lines while the palette shows
#[derive(Default)]
pub struct ShopTalk {
    /// her flow, which stays where the game loaded it
    flow: Option<u32>,
    nodes: Option<Nodes>,
    want: Option<Say>,
    /// frames the line wanted has stayed the same
    settled: u32,
    /// frames since the last A
    since_press: u32,
    /// frames left to hold A for her
    press: u32,
    /// the nodes point at a line of hers, not their own
    aimed: bool,
    /// what the palette opened on, which the palette's own line already answers
    opened_on: Option<Say>,
    closing: Option<u32>,
}

impl ShopTalk {
    /// as the palette opens on her line, finds the flow's nodes for it
    pub fn begin(&mut self, memory: &mut Memory) {
        self.end(memory);
        let Some(line) = talk::message(memory) else { return };
        let flow = self.flow.filter(|&flow| nodes(memory, flow, line).is_some()).or_else(|| find(memory, line));
        self.flow = flow;
        self.nodes = flow.and_then(|flow| nodes(memory, flow, line));
        self.since_press = AGAIN;
        self.opened_on = None;
    }

    /// after each frame, w/ what the palette shows and what it closed with, brings up her line for it
    pub fn follow(&mut self, memory: &mut Memory, topic: Option<Say>, farewell: Option<Say>) {
        let Some(nodes) = &self.nodes else { return };
        if !talk::up(memory) || (topic.is_none() && farewell.is_none() && self.closing.is_none()) {
            self.end(memory);
            return;
        }
        if self.want.is_none() && self.opened_on.is_none() {
            self.opened_on = topic;
        }
        if topic != self.opened_on || farewell.is_some() {
            self.opened_on = None;
        }
        if self.opened_on.is_some() {
            return;
        }
        let wanted = farewell.or(topic).or(self.want);
        if farewell.is_some() {
            self.closing = Some(0);
        }
        if wanted == self.want {
            self.settled += 1;
        } else {
            self.want = wanted;
            self.settled = 0;
        }
        self.since_press += 1;
        let Some(want) = self.want else { return };
        let target = nodes.line + want.place();
        let shown = talk::message(memory);
        if shown == Some(target) && std::mem::take(&mut self.aimed) {
            rest(memory, nodes);
        }
        if let Some(frames) = self.closing.as_mut() {
            *frames += 1;
            if shown == Some(target) || *frames > PATIENCE {
                self.end(memory);
                return;
            }
        }
        let ready = self.settled >= SETTLE || self.closing.is_some();
        // the window takes the first A to finish her line, so it takes another to go on
        if shown != Some(target) && ready && self.since_press >= AGAIN {
            for (at, number) in nodes.at.into_iter().zip(nodes.numbers) {
                memory.write_bytes(at + LINE, &target.to_le_bytes());
                memory.write_bytes(at + NEXT, &number.to_le_bytes());
            }
            self.aimed = true;
            self.press = HOLD;
            self.since_press = 0;
        }
    }

    /// the game's buttons, w/ the A that brings her next line up
    pub fn press(&mut self, mut input: InputState) -> InputState {
        if self.press > 0 {
            self.press -= 1;
            input.buttons |= PadState::A;
        }
        input
    }

    /// puts her line and the way on to her goodbye back
    fn end(&mut self, memory: &mut Memory) {
        if let Some(nodes) = self.nodes.take() {
            rest(memory, &nodes);
        }
        self.aimed = false;
        self.want = None;
        self.closing = None;
        self.press = 0;
    }
}

/// gives the nodes their own line and way on to her goodbye back
fn rest(memory: &mut Memory, nodes: &Nodes) {
    for (at, next) in nodes.at.into_iter().zip(nodes.next) {
        memory.write_bytes(at + LINE, &nodes.line.to_le_bytes());
        memory.write_bytes(at + NEXT, &next.to_le_bytes());
    }
}

fn read<const N: usize>(memory: &mut Memory, at: u32) -> [u8; N] {
    let mut bytes = [0; N];
    memory.read_bytes(at, &mut bytes);
    bytes
}

/// the flow at `flow` if it ends in the two nodes the change added for her line
fn nodes(memory: &mut Memory, flow: u32, line: u16) -> Option<Nodes> {
    let head: [u8; 0x34] = read(memory, flow);
    if &head[..8] != b"MsgFlwBn" || &head[0x20..0x24] != b"FLW3" {
        return None;
    }
    let count = u16::from_le_bytes([head[0x30], head[0x31]]);
    let numbers = [count.checked_sub(2)?, count - 1];
    let at = numbers.map(|number| flow + NODES + u32::from(number) * NODE);
    let mut next = [0; 2];
    for (index, &node) in at.iter().enumerate() {
        let bytes: [u8; 16] = read(memory, node);
        let half = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        if bytes[0] != MESSAGE || half(LINE as usize) != line || half(NEXT as usize) >= count {
            return None;
        }
        next[index] = half(NEXT as usize);
    }
    Some(Nodes { at, numbers, next, line })
}

/// looks thru the game's memory for her flow, the first time the palette opens
fn find(memory: &mut Memory, line: u16) -> Option<u32> {
    let mut chunk = vec![0; CHUNK as usize];
    for start in FLOWS.step_by(CHUNK as usize) {
        if !memory.is_readable(start, CHUNK) {
            continue;
        }
        memory.read_bytes(start, &mut chunk);
        let found = (0..chunk.len() - 8).step_by(4).filter(|&at| &chunk[at..at + 8] == b"MsgFlwBn").map(|at| start + at as u32).find(|&flow| nodes(memory, flow, line).is_some());
        if found.is_some() {
            return found;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// what fits her window: three rows of about as many characters as her own longest
    const ROWS: usize = 3;
    const ROW: usize = 36;

    #[test]
    fn every_line_fits_her_window() {
        for line in LINES.iter().flatten() {
            let rows: Vec<&str> = line.split('\n').collect();
            assert!(rows.len() <= ROWS, "{line}");
            for row in rows {
                assert!(row.replace('*', "").chars().count() <= ROW, "{row}");
            }
            assert_eq!(line.matches('*').count() % 2, 0, "{line}");
        }
    }

    #[test]
    fn her_lines_follow_the_palettes_own() {
        assert_eq!(Say::Colour(0).place(), 1);
        assert_eq!(Say::Colour(COLOURS - 1).place(), COLOURS as u16);
        assert_eq!(Say::TryOn.place(), SAYINGS as u16);
    }
}
