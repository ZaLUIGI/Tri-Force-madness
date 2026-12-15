//! fast travel from the soldier at the town's south exit: his question gets a third answer, "Show me the way",
//! which asks where to and answers w/ a line of ours; seeing that line, the program asks the game to travel there
//!
//! his question is a message ending in how many answers follow, the answers being the messages after it,
//! and his flow branches on the one picked; the change adds a copy of the question w/ three answers, the
//! where-to question w/ its four and the lines at the end of his text, and points his flow at them

use zakuro::Memory;

use crate::lms::{self, Flow, Msbt, Node, BRANCH, CHOICE_QUERY, MESSAGE};
use crate::romfs::{self, Change};

/// what he says in each language, in the order of romfs::LANGUAGES
const LANGUAGES: [Language; 3] = [
    Language {
        answer: "Show me the way",
        question: "Where would you like to go?",
        places: ["Town square", "Costume shop", "Castle", "Never mind"],
        lines: ["To the town square, then!", "To the costume shop, then!", "To the castle, then!"],
    },
    Language {
        answer: "Montrez-moi le chemin",
        question: "Où voulez-vous aller ?",
        places: ["Place du village", "Boutique", "Château", "Rien"],
        lines: ["En route pour la place !", "En route pour la boutique !", "En route pour le château !"],
    },
    Language {
        answer: "Muéstrame el camino",
        question: "¿Adónde quieres ir?",
        places: ["La plaza", "La tienda", "El castillo", "Nada"],
        lines: ["¡A la plaza, entonces!", "¡A la tienda, entonces!", "¡Al castillo, entonces!"],
    },
];
/// the places of travel::PLACES his lines take the hero to, in their order
const TAKES_TO: [usize; 3] = [0, 1, 2];
const TEXT: &str = "/NpcSoldier.msbt";
const FLOW: &str = "/NpcSoldier.msbf";
/// his question at the south exit, w/ two answers: leave, then stay, which B picks
const QUESTION: &str = "npc_msg_12_select";
/// where ours goes among his answers, before stay
const OURS: usize = 1;
/// the flow's end, where a talk closes
const END: u16 = 0xFFFF;

struct Language {
    answer: &'static str,
    question: &'static str,
    places: [&'static str; 4],
    lines: [&'static str; 3],
}

/// where the added messages went in his text, the same in every language
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Added {
    question: u16,
    copy: u16,
    where_to: u16,
    first_line: u16,
}

/// a message's text w/o its closing zero
fn bare(text: &str) -> Vec<u8> {
    let mut bytes = lms::utf16(text);
    bytes.truncate(bytes.len() - 2);
    bytes
}

/// his text in every language and his flow, w/ the travel added
pub fn change(title: &zakuro::Title) -> Result<Change, String> {
    let mut texts = Vec::new();
    let mut added: Option<Added> = None;
    for (path, language) in romfs::LANGUAGES.iter().zip(&LANGUAGES) {
        let (_, _, text) = romfs::open(title, path, TEXT)?;
        let mut msbt = Msbt::read(&text).ok_or("the soldier's text is laid out another way")?;
        let here = add_messages(&mut msbt, language)?;
        if *added.get_or_insert(here) != here {
            return Err(format!("{path} numbers the soldier's messages differently"));
        }
        texts.push(msbt.bytes());
    }
    let added = added.ok_or("no text archives")?;
    let (_, _, flow) = romfs::open(title, romfs::FLOWS, FLOW)?;
    let mut flow = Flow::read(&flow).ok_or("the soldier's flow is laid out another way")?;
    branch_to_ours(&mut flow, added)?;
    Ok(Change { name: "the soldier at the south exit", text: TEXT, texts, flow: FLOW, flow_bytes: flow.bytes() })
}

fn add_messages(msbt: &mut Msbt, language: &Language) -> Result<Added, String> {
    let question = msbt.index(QUESTION).ok_or(format!("no {QUESTION}"))?;
    let mut text = msbt.text(question).ok_or(format!("no text for {QUESTION}"))?.to_vec();
    let at = match lms::choices(&text) {
        Some((2, at)) => at,
        _ => return Err(format!("{QUESTION} doesn't offer two answers")),
    };
    // the tag that ends his question, w/ its count and the byte after it, for ours to end the same way
    let mut tag = text.get(at - 8..at + 2).ok_or("his question's tag is cut short")?.to_vec();
    text[at] = 3;
    let mut answers: Vec<Vec<u8>> = (1..=2).map(|after| msbt.text(question + after).map(<[u8]>::to_vec)).collect::<Option<_>>().ok_or("an answer is missing")?;
    answers.insert(OURS, lms::utf16(language.answer));
    let copy = msbt.push(&format!("{QUESTION}_tfm"), text) as u16;
    for (index, answer) in answers.into_iter().enumerate() {
        msbt.push(&format!("{QUESTION}_tfm_{index:02}"), answer);
    }
    tag[8] = 4;
    let mut where_to_text = bare(language.question);
    where_to_text.extend_from_slice(&tag);
    where_to_text.extend_from_slice(&[0, 0]);
    let where_to = msbt.push("tfm_travel_where", where_to_text) as u16;
    for (index, place) in language.places.iter().enumerate() {
        msbt.push(&format!("tfm_travel_where_{index:02}"), lms::utf16(place));
    }
    let mut first_line = None;
    for (index, line) in language.lines.iter().enumerate() {
        let at = msbt.push(&format!("tfm_travel_line_{index:02}"), lms::utf16(line)) as u16;
        first_line.get_or_insert(at);
    }
    Ok(Added { question: question as u16, copy, where_to, first_line: first_line.ok_or("no lines")? })
}

/// points his question at its copy and its two-way branch at three ways, the new one leading to where-to and its lines
fn branch_to_ours(flow: &mut Flow, added: Added) -> Result<(), String> {
    let found: Vec<usize> = (0..flow.nodes.len()).filter(|&index| flow.nodes[index].kind == MESSAGE && flow.nodes[index].a == added.question).collect();
    let [shown] = found[..] else { return Err(format!("{} places show message {}", found.len(), added.question)) };
    let question = flow.nodes[shown];
    let branch_at = question.next as usize;
    let branch = *flow.nodes.get(branch_at).ok_or("his question leads nowhere")?;
    if branch.kind != BRANCH || branch.id != CHOICE_QUERY[0] || branch.a != 2 {
        return Err("his question isn't followed by its two-way branch".into());
    }
    let ways: Vec<u16> = flow.branches.get(branch.c as usize..branch.c as usize + 2).ok_or("the branch table is short")?.to_vec();
    let stay = ways[1];
    let mut places: Vec<u16> = (0..TAKES_TO.len() as u16).map(|index| flow.push(Node { a: added.first_line + index, next: END, ..question })).collect();
    places.push(stay);
    let start = flow.push_branches(&places);
    let pick = flow.push(Node { id: CHOICE_QUERY[2], a: 4, c: start, ..branch });
    let where_to = flow.push(Node { a: added.where_to, next: pick, ..question });
    let mut new_ways = ways;
    new_ways.insert(OURS, where_to);
    let start = flow.push_branches(&new_ways);
    flow.nodes[shown].a = added.copy;
    flow.nodes[branch_at] = Node { id: CHOICE_QUERY[1], a: 3, c: start, ..branch };
    Ok(())
}

/// the talk window's text: *(*UI + 0x34) is the window, its text object at +0x68, the text it shows at +0x8
const UI: u32 = 0x7019A4;
const TALK_WINDOW: u32 = 0x34;
const TALK_TEXT: u32 = 0x68;
const SHOWN: u32 = 0x8;

/// watches for one of his lines
#[derive(Default)]
pub struct Gate {
    /// one of his lines was up last frame
    showing: bool,
}

fn word(memory: &mut Memory, at: u32) -> u32 {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

/// which of his lines the window shows, as its place in travel::PLACES; the text stays after the window closes, so only while it's up
fn shown(memory: &mut Memory) -> Option<usize> {
    if !crate::travel::talking(memory) {
        return None;
    }
    let mut at = word(memory, UI);
    for step in [TALK_WINDOW, TALK_TEXT, SHOWN] {
        if at == 0 {
            return None;
        }
        at = word(memory, at + step);
    }
    if at == 0 {
        return None;
    }
    let mut text = [0; 64];
    memory.read_bytes(at, &mut text);
    LANGUAGES.iter().find_map(|language| language.lines.iter().position(|line| text.starts_with(&bare(line)))).map(|line| TAKES_TO[line])
}

impl Gate {
    /// after each frame, the place to travel to once his line comes up
    pub fn look(&mut self, memory: &mut Memory) -> Option<usize> {
        let place = shown(memory);
        let new = !self.showing;
        self.showing = place.is_some();
        place.filter(|_| new)
    }
}
