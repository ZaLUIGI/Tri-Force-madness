//! a "Change colour" choice at the costume shop: the outfit changer's greetings get a fourth choice, whose line opens the hero colours page
//!
//! her greeting is a message ending in how many choices follow, the choices being the messages after it,
//! and her flow branches on the one picked; the patch adds a copy of each greeting w/ four choices at the end of her text,
//! points the flow at the copies, and sends the new choice to a line of ours, then on to her goodbye;
//! her lines for the palette (shop_talk) follow ours

use crate::lms::{self, Flow, Msbt, Node, BRANCH, CHOICE_QUERY, MESSAGE};
use zakuro::Memory;

use crate::romfs::{self, Change};
use crate::{shop_talk, talk};

/// what she says in each language, in the order of romfs::LANGUAGES
const LANGUAGES: [Language; 3] = [
    Language { choice: "Change colour", line: "Let's find your colour!" },
    Language { choice: "Changer de couleur", line: "Trouvons ta couleur !" },
    Language { choice: "Cambiar de color", line: "¡Busquemos tu color!" },
];
const TEXT: &str = "/NpcDressWoman.msbt";
const FLOW: &str = "/NpcDressWoman.msbf";
/// her greetings w/ three choices: the first time in, and after changing
const GREETINGS: [&str; 2] = ["npc_msg_01_select", "npc_msg_47_select"];
/// where ours goes among the choices, before the last one, which B picks
const OURS: usize = 2;
const LINE_LABEL: &str = "tfm_colour_line";

struct Language {
    choice: &'static str,
    line: &'static str,
}

/// where a greeting's copy and the line went in her text
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Added {
    greeting: u16,
    copy: u16,
    line: u16,
}

/// her text in every language and her flow, w/ the choice added
pub fn change(title: &zakuro::Title) -> Result<Change, String> {
    let mut texts = Vec::new();
    let mut added: Option<Vec<Added>> = None;
    for ((path, language), lines) in romfs::LANGUAGES.iter().zip(&LANGUAGES).zip(&shop_talk::LINES) {
        let (_, _, text) = romfs::open(title, path, TEXT)?;
        let mut msbt = Msbt::read(&text).ok_or("her text is laid out another way")?;
        let here = add_choice(&mut msbt, language)?;
        for (index, line) in lines.iter().enumerate() {
            msbt.push(&format!("{LINE_LABEL}_{index:02}"), lms::marked(line));
        }
        // the flow is shared, so every language's copies have to be at the same numbers
        if added.get_or_insert_with(|| here.clone()) != &here {
            return Err(format!("{path} numbers her messages differently"));
        }
        texts.push(msbt.bytes());
    }
    let added = added.ok_or("no text archives")?;
    let (_, _, flow) = romfs::open(title, romfs::FLOWS, FLOW)?;
    let mut flow = Flow::read(&flow).ok_or("her flow is laid out another way")?;
    for greeting in &added {
        branch_to_ours(&mut flow, *greeting)?;
    }
    Ok(Change { name: "the costume shop", text: TEXT, texts, flow: FLOW, flow_bytes: flow.bytes() })
}

/// adds a four-choice copy of each greeting and the line ours leads to
fn add_choice(msbt: &mut Msbt, language: &Language) -> Result<Vec<Added>, String> {
    let mut added = Vec::new();
    let line = msbt.len() as u16 + GREETINGS.len() as u16 * 5;
    for label in GREETINGS {
        let greeting = msbt.index(label).ok_or(format!("no {label}"))?;
        let mut text = msbt.text(greeting).ok_or(format!("no text for {label}"))?.to_vec();
        match lms::choices(&text) {
            Some((3, at)) => text[at] = 4,
            _ => return Err(format!("{label} doesn't offer three choices")),
        }
        let theirs: Vec<Vec<u8>> = (1..=3).map(|after| msbt.text(greeting + after).map(<[u8]>::to_vec)).collect::<Option<_>>().ok_or("a choice is missing")?;
        let copy = msbt.push(&format!("{label}_tfm"), text) as u16;
        let mut choices = theirs;
        choices.insert(OURS, lms::utf16(language.choice));
        for (index, choice) in choices.into_iter().enumerate() {
            msbt.push(&format!("{label}_tfm_{index:02}"), choice);
        }
        added.push(Added { greeting: greeting as u16, copy, line });
    }
    if msbt.push(LINE_LABEL, lms::utf16(language.line)) as u16 != line {
        return Err("her text grew unexpectedly".into());
    }
    Ok(added)
}

/// points the flow's greeting at its copy, and its three-way branch at four ways, the new one leading to our line, then her goodbye
fn branch_to_ours(flow: &mut Flow, added: Added) -> Result<(), String> {
    let found: Vec<usize> = (0..flow.nodes.len()).filter(|&index| flow.nodes[index].kind == MESSAGE && flow.nodes[index].a == added.greeting).collect();
    let [shown] = found[..] else { return Err(format!("{} places show message {}", found.len(), added.greeting)) };
    let greeting = flow.nodes[shown];
    let branch_at = greeting.next as usize;
    let branch = *flow.nodes.get(branch_at).ok_or("the greeting leads nowhere")?;
    if branch.kind != BRANCH || branch.id != CHOICE_QUERY[1] || branch.a != 3 {
        return Err("the greeting isn't followed by its three-way branch".into());
    }
    let ways: Vec<u16> = flow.branches.get(branch.c as usize..branch.c as usize + 3).ok_or("the branch table is short")?.to_vec();
    let goodbye = ways[2];
    let line = flow.push(Node { a: added.line, next: goodbye, ..greeting });
    let mut new_ways = ways;
    new_ways.insert(OURS, line);
    let start = flow.push_branches(&new_ways);
    flow.nodes[shown].a = added.copy;
    flow.nodes[branch_at] = Node { id: CHOICE_QUERY[2], a: 4, c: start, ..branch };
    Ok(())
}

/// watches for her line
#[derive(Default)]
pub struct Shop {
    /// her line was up last frame
    showing: bool,
}

impl Shop {
    /// after each frame, the language of her line once it comes up
    pub fn look(&mut self, memory: &mut Memory) -> Option<usize> {
        let up = talk::shown(memory).and_then(|text| LANGUAGES.iter().position(|language| text.starts_with(&talk::bare(language.line))));
        let new = !self.showing;
        self.showing = up.is_some();
        up.filter(|_| new)
    }
}
