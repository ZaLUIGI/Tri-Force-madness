//! the sage at the castle's Drablands door asks where to seek allies; on a PC only rooms work, and they go thru Local Play,
//! so his question offers the game's own Online Play answer, leading where Local Play does, Change colour (sage_colour),
//! and Never mind
//!
//! his question is a message ending in how many answers follow, the answers being the messages after it, and his flow
//! branches on the one picked; the change adds a copy of the question w/ Change colour among its answers and points his flow at it.
//! Local Play's own sage then talks of playing online, asks a player in a team whether to give up or change colour,
//! and the lobby's board shows his teams as playing online; on your own, the sage who lends the Doppels offers
//! Change colour in both his questions

use crate::lms::{self, Flow, Msbt, Node, BRANCH, CHOICE_QUERY, MESSAGE};
use crate::romfs::{self, Change};
use crate::sage_rooms;
use crate::sage_colour::{Words, WORDS};
use crate::talk;

const TEXT: &str = "/NpcMatchingMulti.msbt";
const FLOW: &str = "/NpcMatchingMulti.msbf";
/// his question, w/ Local Play, Online Play, Download Play and Never mind, which B picks: Online Play's words are kept
/// w/ Local Play's way, and Never mind
const SEEK: Asked = Asked { label: "npc_msg_00_select", answers: 4, kept: &[1, 3], ways: &[0, 3] };
/// Local Play's sage asking a player in a team whether they give up, w/ I give up. and Never give up!
const GIVE_UP: Asked = Asked { label: "npc_msg_01_select", answers: 2, kept: &[0, 1], ways: &[0, 1] };
/// a flow's next for none, which ends the talk
const END: u16 = 0xFFFF;
/// Local Play's own sage
const LOCAL_TEXT: &str = "/NpcMatchingLocal.msbt";
const LOCAL_FLOW: &str = "/NpcMatchingLocal.msbf";
/// the sage on your own, who lends the Doppels: Let's do this!, Can you explain? and I'm not ready.
const SOLO_TEXT: &str = "/NpcMatchingPuppet.msbt";
const SOLO_FLOW: &str = "/NpcMatchingPuppet.msbf";
const READY: Asked = Asked { label: "npc_msg_00_select", answers: 3, kept: &[0, 1, 2], ways: &[0, 1, 2] };
/// asked again once the Doppels are lent, w/ I need to disband. too; a menu holds four, so Can you explain? goes,
/// as his first question still has it
const AGAIN: Asked = Asked { label: "npc_msg_01_select", answers: 4, kept: &[0, 1, 3], ways: &[0, 1, 3] };

/// a question of his that gets Change colour before its last answer, which B picks: how many answers it has, the ones
/// kept by their place, and the ways they lead by their place
struct Asked {
    label: &'static str,
    answers: usize,
    kept: &'static [usize],
    ways: &'static [usize],
}

/// where a question's copy and his line for Change colour went in his text
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Added {
    question: u16,
    copy: u16,
    /// his line as the palette opens, his last word after it
    line: u16,
}

/// his text in every language and his flow, w/ three answers
pub fn change(title: &zakuro::Title) -> Result<Change, String> {
    let mut texts = Vec::new();
    let mut added: Option<Added> = None;
    for (path, words) in romfs::LANGUAGES.iter().zip(&WORDS) {
        let (_, _, text) = romfs::open(title, path, TEXT)?;
        let mut msbt = Msbt::read(&text).ok_or("the sage's text is laid out another way")?;
        let here = add_question(&mut msbt, &SEEK, words)?;
        if *added.get_or_insert(here) != here {
            return Err(format!("{path} numbers the sage's messages differently"));
        }
        texts.push(msbt.bytes());
    }
    let added = added.ok_or("no text archives")?;
    let (_, _, flow) = romfs::open(title, romfs::FLOWS, FLOW)?;
    let mut flow = Flow::read(&flow).ok_or("the sage's flow is laid out another way")?;
    branch_ways(&mut flow, &SEEK, added)?;
    Ok(Change { name: "the sage at the Drablands door", text: TEXT, texts, flow: FLOW, flow_bytes: flow.bytes() })
}

/// the sage on your own w/ Change colour in both his questions
pub fn solo_change(title: &zakuro::Title) -> Result<Change, String> {
    let mut texts = Vec::new();
    let mut added = None;
    for (path, words) in romfs::LANGUAGES.iter().zip(&WORDS) {
        let (_, _, text) = romfs::open(title, path, SOLO_TEXT)?;
        let mut msbt = Msbt::read(&text).ok_or("the solo sage's text is laid out another way")?;
        let here = (add_question(&mut msbt, &READY, words)?, add_question(&mut msbt, &AGAIN, words)?);
        if *added.get_or_insert(here) != here {
            return Err(format!("{path} numbers the solo sage's messages differently"));
        }
        texts.push(msbt.bytes());
    }
    let (ready, again) = added.ok_or("no text archives")?;
    let (_, _, flow) = romfs::open(title, romfs::FLOWS, SOLO_FLOW)?;
    let mut flow = Flow::read(&flow).ok_or("the solo sage's flow is laid out another way")?;
    branch_ways(&mut flow, &READY, ready)?;
    branch_ways(&mut flow, &AGAIN, again)?;
    Ok(Change { name: "the sage on your own", text: SOLO_TEXT, texts, flow: SOLO_FLOW, flow_bytes: flow.bytes() })
}

/// a copy of his question w/ the answers kept and Change colour, then his lines for it
fn add_question(msbt: &mut Msbt, asked: &Asked, words: &Words) -> Result<Added, String> {
    let label = asked.label;
    let question = msbt.index(label).ok_or(format!("no {label}"))?;
    let mut text = msbt.text(question).ok_or(format!("no text for {label}"))?.to_vec();
    let at = match lms::choices(&text) {
        Some((count, at)) if count as usize == asked.answers => at,
        _ => return Err(format!("{label} doesn't offer {} answers", asked.answers)),
    };
    text[at] = asked.kept.len() as u8 + 1;
    let mut answers: Vec<Vec<u8>> = asked.kept.iter().map(|&kept| msbt.text(question + 1 + kept).map(<[u8]>::to_vec)).collect::<Option<_>>().ok_or("an answer is missing")?;
    answers.insert(asked.kept.len() - 1, lms::utf16(words.answer));
    let copy = msbt.push(&format!("{label}_tfm"), text) as u16;
    for (index, answer) in answers.into_iter().enumerate() {
        msbt.push(&format!("{label}_tfm_{index:02}"), answer);
    }
    let line = msbt.push(&format!("{label}_tfm_colour"), lms::utf16(words.line)) as u16;
    msbt.push(&format!("{label}_tfm_colour_after"), lms::utf16(words.after));
    Ok(Added { question: question as u16, copy, line })
}

/// points his question at its copy and its branch at the kept answers' ways, w/ his line for Change colour and his
/// last word, which ends the talk, before the last
fn branch_ways(flow: &mut Flow, asked: &Asked, added: Added) -> Result<(), String> {
    let question = added.question;
    let found: Vec<usize> = (0..flow.nodes.len()).filter(|&index| flow.nodes[index].kind == MESSAGE && flow.nodes[index].a == question).collect();
    let [shown] = found[..] else { return Err(format!("{} places show message {question}", found.len())) };
    let branch_at = flow.nodes[shown].next as usize;
    let branch = *flow.nodes.get(branch_at).ok_or("his question leads nowhere")?;
    if branch.kind != BRANCH || branch.id != CHOICE_QUERY[asked.answers - 2] || branch.a as usize != asked.answers {
        return Err(format!("{} isn't followed by its branch", asked.label));
    }
    let ways = flow.branches.get(branch.c as usize..branch.c as usize + asked.answers).ok_or("the branch table is short")?.to_vec();
    let mut kept: Vec<u16> = asked.ways.iter().map(|&way| ways[way]).collect();
    let said = flow.nodes[shown];
    let after = flow.push(Node { a: added.line + 1, next: END, ..said });
    kept.insert(kept.len() - 1, flow.push(Node { a: added.line, next: after, ..said }));
    let start = flow.push_branches(&kept);
    flow.nodes[shown].a = added.copy;
    flow.nodes[branch_at] = Node { id: CHOICE_QUERY[kept.len() - 2], a: kept.len() as u16, c: start, ..branch };
    Ok(())
}

/// Local Play's sage, whom Online Play leads to, saying online where he says local wireless: each line by its label,
/// in the order of romfs::LANGUAGES, {…} in the game's colour for a way to play and <…> in its colour for a place
const SAID: [(&str, [&str; 3]); 4] = [
    (
        "npc_msg_00_select",
        [
            "So you'd play {online}? Very well.\nHow shall we begin?",
            "Jouer {en ligne}? Fort bien.\nPar quoi commençons-nous?",
            "¿Quieres jugar {en línea}? Muy bien.\n¿Por dónde empezamos?",
        ],
    ),
    (
        "npc_msg_01_select",
        [
            "Beg pardon? You no longer wish to\nseek allies {online}?",
            "Pardon? Vous renoncez à chercher\ndes compagnons {en ligne}?",
            "¿Cómo? ¿Ya no quieres buscar\ncompañeros {en línea}?",
        ],
    ),
    (
        "npc_msg_08",
        [
            "To play {online}, one hero creates\na team and leads it. Your friends,\nwherever they are, then join it.\nOnce three heroes stand together,\nthe way to the <Drablands> opens.",
            "Pour jouer {en ligne}, un héros crée\nune équipe et la mène. Vos amis,\noù qu'ils soient, la rejoignent.\nQuand trois héros sont réunis, la\nroute des <contrées maléfiques>\ns'ouvre à vous.",
            "Para jugar {en línea}, un héroe crea\nun equipo y lo dirige. Tus amigos,\nestén donde estén, se unen a él.\nCuando haya tres héroes reunidos,\nse abrirá el camino a <Harapia>.",
        ],
    ),
    (
        "npc_msg_15",
        [
            "Hm, you don't seem to be {online}.\nCheck your {connection}, then\ncome speak with me again.",
            "Hum, vous ne semblez pas {en ligne}.\nVérifiez votre {connexion},\npuis revenez me voir.",
            "Mmm, parece que no estás {en línea}.\nRevisa tu {conexión} y vuelve\na hablar conmigo.",
        ],
    ),
];
/// the lobby's board names the way its team plays by these
const BOARD_ONLINE: &str = "bulletin_board_internet";
const BOARD_LOCAL: &str = "bulletin_board_local";
/// the lobby's board in each language, in the flows archive
pub const BOARDS: [&str; 3] = ["US/Message/USen/LayoutBulletinBoard.msbt", "US/Message/USfr/LayoutBulletinBoard.msbt", "US/Message/USes/LayoutBulletinBoard.msbt"];

/// Local Play's sage w/ his lines about local wireless said for online play, and his questions about rooms
pub fn local_change(title: &zakuro::Title) -> Result<Change, String> {
    let mut texts = Vec::new();
    let mut added = None;
    for (language, path) in romfs::LANGUAGES.iter().enumerate() {
        let (_, _, text) = romfs::open(title, path, LOCAL_TEXT)?;
        let mut msbt = Msbt::read(&text).ok_or("Local Play's text is laid out another way")?;
        for (label, lines) in SAID {
            let index = msbt.index(label).ok_or(format!("{path}: Local Play has no {label}"))?;
            let made = msbt.text(index).ok_or(format!("no text for {label}"))?;
            msbt.set(index, said(lines[language], made));
        }
        let here = (sage_rooms::add_messages(&mut msbt, language)?, add_question(&mut msbt, &GIVE_UP, &WORDS[language])?);
        if *added.get_or_insert(here) != here {
            return Err(format!("{path} numbers Local Play's messages differently"));
        }
        texts.push(msbt.bytes());
    }
    let (rooms, colour) = added.ok_or("no text archives")?;
    let (_, _, flow) = romfs::open(title, romfs::FLOWS, LOCAL_FLOW)?;
    let mut flow = Flow::read(&flow).ok_or("Local Play's flow is laid out another way")?;
    // before the rooms' copies of his ways, so any copy asks the question w/ Change colour too
    branch_ways(&mut flow, &GIVE_UP, colour)?;
    sage_rooms::change_flow(&mut flow, rooms)?;
    Ok(Change { name: "Local Play's sage", text: LOCAL_TEXT, texts, flow: LOCAL_FLOW, flow_bytes: flow.bytes() })
}

/// a line of ours as a message, ending in the answer count the game's own line ends in, if it asks
fn said(line: &str, made: &[u8]) -> Vec<u8> {
    let colour = |colour: u16| [[0x0E, 0, 0, 0, 3, 0, 2, 0].as_slice(), &colour.to_le_bytes()].concat();
    let mut text = Vec::new();
    for unit in line.chars() {
        match unit {
            '{' => text.extend(colour(0x0001)),
            '<' => text.extend(colour(0x0000)),
            '}' | '>' => text.extend(colour(0xFFFF)),
            _ => text.extend(talk::bare(unit.encode_utf8(&mut [0; 4]))),
        }
    }
    if let Some((_, at)) = lms::choices(made) {
        text.extend_from_slice(&made[at - 8..at + 2]);
    }
    text.extend_from_slice(&[0, 0]);
    text
}

/// the lobby's board w/ a team from Local Play shown as playing online, in the game's own words for it
pub fn online_board(text: &[u8]) -> Result<Vec<u8>, String> {
    let mut msbt = Msbt::read(text).ok_or("the lobby's board can't be read")?;
    let online = msbt.index(BOARD_ONLINE).ok_or(format!("no {BOARD_ONLINE}"))?;
    let local = msbt.index(BOARD_LOCAL).ok_or(format!("no {BOARD_LOCAL}"))?;
    let words = msbt.text(online).ok_or("no words for online play")?.to_vec();
    msbt.set(local, words);
    Ok(msbt.bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_keeps_the_games_answer_count() {
        let mut made = lms::utf16("Local?");
        made.truncate(made.len() - 2);
        made.extend_from_slice(&[0x0E, 0, 2, 0, 4, 0, 2, 0, 4, 0xCD, 0, 0]);
        let line = said("{On}?", &made);
        assert_eq!(lms::choices(&line).map(|(count, _)| count), Some(4));
        assert!(line.starts_with(&[0x0E, 0, 0, 0, 3, 0, 2, 0, 1, 0, b'O', 0, b'n', 0, 0x0E, 0, 0, 0, 3, 0, 2, 0, 0xFF, 0xFF]));
        assert!(line.ends_with(&[4, 0xCD, 0, 0]));
        assert_eq!(said("x", &lms::utf16("y")), lms::utf16("x"));
    }
}
