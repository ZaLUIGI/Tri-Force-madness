//! the sage at the castle's Drablands door asks where to seek allies; on a PC only rooms work, and they go thru Local Play,
//! so his question offers the game's own Online Play answer, leading where Local Play does, and Never mind
//!
//! his question is a message ending in how many answers follow, the answers being the messages after it, and his flow
//! branches on the one picked; the change adds a copy of the question w/ two answers and points his flow at it.
//! Local Play's own sage then says the game's Online Play words where his line names Local Play

use crate::lms::{self, Flow, Msbt, Node, BRANCH, CHOICE_QUERY, MESSAGE};
use crate::romfs::{self, Change};

const TEXT: &str = "/NpcMatchingMulti.msbt";
const FLOW: &str = "/NpcMatchingMulti.msbf";
/// his question, w/ Local Play, Online Play, Download Play and Never mind, which B picks
const QUESTION: &str = "npc_msg_00_select";
/// the answers kept, by their place among his four: Online Play's words, then Never mind
const KEPT: [usize; 2] = [1, 3];
/// the way each kept answer leads, by its place: Local Play's, then Never mind's
const WAYS: [usize; 2] = [0, 3];
/// Local Play's own question, whose line names what was picked
const LOCAL_TEXT: &str = "/NpcMatchingLocal.msbt";
const LOCAL_FLOW: &str = "/NpcMatchingLocal.msbf";
const LOCAL_QUESTION: &str = "npc_msg_00_select";

/// his text in every language and his flow, w/ two answers
pub fn change(title: &zakuro::Title) -> Result<Change, String> {
    let mut texts = Vec::new();
    let mut added: Option<(u16, u16)> = None;
    for path in romfs::LANGUAGES {
        let (_, _, text) = romfs::open(title, path, TEXT)?;
        let mut msbt = Msbt::read(&text).ok_or("the sage's text is laid out another way")?;
        let here = add_question(&mut msbt)?;
        if *added.get_or_insert(here) != here {
            return Err(format!("{path} numbers the sage's messages differently"));
        }
        texts.push(msbt.bytes());
    }
    let (question, copy) = added.ok_or("no text archives")?;
    let (_, _, flow) = romfs::open(title, romfs::FLOWS, FLOW)?;
    let mut flow = Flow::read(&flow).ok_or("the sage's flow is laid out another way")?;
    two_ways(&mut flow, question, copy)?;
    Ok(Change { name: "the sage at the Drablands door", text: TEXT, texts, flow: FLOW, flow_bytes: flow.bytes() })
}

fn add_question(msbt: &mut Msbt) -> Result<(u16, u16), String> {
    let question = msbt.index(QUESTION).ok_or(format!("no {QUESTION}"))?;
    let mut text = msbt.text(question).ok_or(format!("no text for {QUESTION}"))?.to_vec();
    let at = match lms::choices(&text) {
        Some((4, at)) => at,
        _ => return Err(format!("{QUESTION} doesn't offer four answers")),
    };
    text[at] = KEPT.len() as u8;
    let answers: Vec<Vec<u8>> = KEPT.iter().map(|&kept| msbt.text(question + 1 + kept).map(<[u8]>::to_vec)).collect::<Option<_>>().ok_or("an answer is missing")?;
    let copy = msbt.push(&format!("{QUESTION}_tfm"), text) as u16;
    for (index, answer) in answers.into_iter().enumerate() {
        msbt.push(&format!("{QUESTION}_tfm_{index:02}"), answer);
    }
    Ok((question as u16, copy))
}

/// points his question at its copy and its four-way branch at two ways, Local Play's and Never mind's
fn two_ways(flow: &mut Flow, question: u16, copy: u16) -> Result<(), String> {
    let found: Vec<usize> = (0..flow.nodes.len()).filter(|&index| flow.nodes[index].kind == MESSAGE && flow.nodes[index].a == question).collect();
    let [shown] = found[..] else { return Err(format!("{} places show message {question}", found.len())) };
    let branch_at = flow.nodes[shown].next as usize;
    let branch = *flow.nodes.get(branch_at).ok_or("his question leads nowhere")?;
    if branch.kind != BRANCH || branch.id != CHOICE_QUERY[2] || branch.a != 4 {
        return Err("his question isn't followed by its four-way branch".into());
    }
    let ways = flow.branches.get(branch.c as usize..branch.c as usize + 4).ok_or("the branch table is short")?.to_vec();
    let kept: Vec<u16> = WAYS.iter().map(|&way| ways[way]).collect();
    let start = flow.push_branches(&kept);
    flow.nodes[shown].a = copy;
    flow.nodes[branch_at] = Node { id: CHOICE_QUERY[0], a: 2, c: start, ..branch };
    Ok(())
}

/// Local Play's sage w/ his line naming Online Play, in the languages where his line uses the menu's own words
pub fn local_change(title: &zakuro::Title) -> Result<Change, String> {
    let mut texts = Vec::new();
    for path in romfs::LANGUAGES {
        let (_, _, menu) = romfs::open(title, path, TEXT)?;
        let menu = Msbt::read(&menu).ok_or("the sage's text is laid out another way")?;
        let question = menu.index(QUESTION).ok_or(format!("no {QUESTION}"))?;
        let words = |kept: usize| menu.text(question + 1 + kept).map(|text| text.strip_suffix(&[0, 0]).unwrap_or(text).to_vec());
        let (local, online) = words(0).zip(words(1)).ok_or("an answer is missing")?;
        let (_, _, text) = romfs::open(title, path, LOCAL_TEXT)?;
        let mut msbt = Msbt::read(&text).ok_or("Local Play's text is laid out another way")?;
        let line = msbt.index(LOCAL_QUESTION).ok_or(format!("no {LOCAL_QUESTION} for Local Play"))?;
        let said = msbt.text(line).ok_or("Local Play's question has no text")?.to_vec();
        match replaced(&said, &local, &online) {
            Some(said) => msbt.set(line, said),
            None => log::info!("{path}: Local Play's line doesn't use the menu's words, left as made"),
        }
        texts.push(msbt.bytes());
    }
    let (_, _, flow) = romfs::open(title, romfs::FLOWS, LOCAL_FLOW)?;
    Ok(Change { name: "Local Play's sage", text: LOCAL_TEXT, texts, flow: LOCAL_FLOW, flow_bytes: flow })
}

/// text w/ the first whole UTF-16 run of from replaced by to
fn replaced(text: &[u8], from: &[u8], to: &[u8]) -> Option<Vec<u8>> {
    let at = (0..text.len().saturating_sub(from.len()) + 1).step_by(2).find(|&at| text[at..].starts_with(from))?;
    Some([&text[..at], to, &text[at + from.len()..]].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_replaced_on_whole_units() {
        let text = lms::utf16("xAB yAB");
        let from = &lms::utf16("AB")[..4];
        let to = &lms::utf16("CDE")[..6];
        assert_eq!(replaced(&text, from, to), Some(lms::utf16("xCDE yAB")));
        assert_eq!(replaced(&text, &lms::utf16("Z")[..2], to), None);
    }
}
