//! Local Play's sage asks whether a new team is open to all or kept to friends w/ its code, and whether to find a team or
//! join one by its code; the program learns the answer from the line he says next, see Rooms
//!
//! his Create a team and Join a team each lead to a question of ours, then back into his own way; a team kept to friends
//! and a team joined by its code each get a copy of his way w/ their own last line

use std::collections::HashMap;

use crate::lms::{self, Flow, Msbt, Node, BRANCH, CHOICE_QUERY, MESSAGE};
use crate::talk;

/// what he says in each language, in the order of romfs::LANGUAGES
const LANGUAGES: [Words; 3] = [
    Words {
        create: "Shall your team be open to all heroes,\nor only to friends who know its code?",
        kinds: ["Open to all", "Friends only"],
        open: "Very well. All shall see your team.",
        kept: "Very well. I shall keep it secret.",
        made_kept: "Your secret team has been created.\nShare its code with your friends:\n ",
        join: "Shall I seek out a team for you,\nor do you know a team's code?",
        ways: ["Find a team", "I have a code"],
        ask_code: "Then tell me the code, if you would.",
        no_team: "Hm... No team answers to that code.\nPlease check it and try again.",
    },
    Words {
        create: "Votre équipe sera-t-elle ouverte\nà tous, ou aux amis qui ont son code?",
        kinds: ["Ouverte à tous", "Amis seulement"],
        open: "Fort bien. Tous verront votre équipe.",
        kept: "Fort bien. Elle restera secrète.",
        made_kept: "Votre équipe secrète est prête.\nDonnez ce code à vos amis:\n ",
        join: "Dois-je chercher une équipe pour\nvous, ou connaissez-vous son code?",
        ways: ["Chercher une équipe", "J'ai un code"],
        ask_code: "Alors dites-moi ce code, je vous prie.",
        no_team: "Hum... Aucune équipe n'a ce code.\nVérifiez-le, puis réessayez.",
    },
    Words {
        create: "¿Tu equipo estará abierto a todos,\no solo a los amigos con su código?",
        kinds: ["Abierto a todos", "Solo amigos"],
        open: "Muy bien. Todos verán tu equipo.",
        kept: "Muy bien. Tu equipo será secreto.",
        made_kept: "Tu equipo secreto está listo.\nDales este código a tus amigos:\n ",
        join: "¿Busco un equipo para ti,\no ya conoces su código?",
        ways: ["Buscar un equipo", "Tengo un código"],
        ask_code: "Entonces dime el código, por favor.",
        no_team: "Mmm... Ningún equipo tiene ese código.\nRevísalo e inténtalo de nuevo.",
    },
];
/// his question at Local Play, w/ Create a team, Join a team, Can you explain? and Never mind
const QUESTION: &str = "npc_msg_00_select";
/// his line once a team's made, and once none was found
const MADE: &str = "npc_msg_06";
const NONE_FOUND: &str = "npc_msg_02";
/// the flow's end, where a talk closes
const END: u16 = 0xFFFF;

struct Words {
    create: &'static str,
    kinds: [&'static str; 2],
    open: &'static str,
    kept: &'static str,
    made_kept: &'static str,
    join: &'static str,
    ways: [&'static str; 2],
    ask_code: &'static str,
    no_team: &'static str,
}

/// where the added messages went in his text, the same in every language
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Added {
    question: u16,
    made: u16,
    none_found: u16,
    create: u16,
    open: u16,
    kept: u16,
    made_kept: u16,
    join: u16,
    ask_code: u16,
    no_team: u16,
}

/// adds his questions and lines to his text in a language
pub fn add_messages(msbt: &mut Msbt, language: usize) -> Result<Added, String> {
    let words = &LANGUAGES[language];
    let question = msbt.index(QUESTION).ok_or(format!("no {QUESTION}"))?;
    let text = msbt.text(question).ok_or(format!("no text for {QUESTION}"))?.to_vec();
    let at = match lms::choices(&text) {
        Some((4, at)) => at,
        _ => return Err(format!("{QUESTION} doesn't offer four answers")),
    };
    // our questions end like his, w/ three answers
    let mut tag = text.get(at - 8..at + 2).ok_or("his question's tag is cut short")?.to_vec();
    tag[8] = 3;
    let never_mind = msbt.text(question + 4).ok_or("his Never mind is missing")?.to_vec();
    let ask = |msbt: &mut Msbt, label: &str, line: &str, answers: [&str; 2]| {
        let mut text = talk::bare(line);
        text.extend_from_slice(&tag);
        text.extend_from_slice(&[0, 0]);
        let at = msbt.push(label, text) as u16;
        for (index, answer) in answers.iter().enumerate() {
            msbt.push(&format!("{label}_{index:02}"), lms::utf16(answer));
        }
        msbt.push(&format!("{label}_02"), never_mind.clone());
        at
    };
    let create = ask(msbt, "tfm_room_create", words.create, words.kinds);
    let join = ask(msbt, "tfm_room_join", words.join, words.ways);
    let mut line = |label: &str, line: &str| msbt.push(label, lms::utf16(line)) as u16;
    let open = line("tfm_room_open", words.open);
    let kept = line("tfm_room_kept", words.kept);
    let made_kept = line("tfm_room_made_kept", words.made_kept);
    let ask_code = line("tfm_room_ask_code", words.ask_code);
    let no_team = line("tfm_room_no_team", words.no_team);
    let made = msbt.index(MADE).ok_or(format!("no {MADE}"))? as u16;
    let none_found = msbt.index(NONE_FOUND).ok_or(format!("no {NONE_FOUND}"))? as u16;
    Ok(Added { question: question as u16, made, none_found, create, open, kept, made_kept, join, ask_code, no_team })
}

/// puts his questions after Create a team and Join a team, where wireless is on
pub fn change_flow(flow: &mut Flow, added: Added) -> Result<(), String> {
    let found: Vec<usize> = (0..flow.nodes.len()).filter(|&index| flow.nodes[index].kind == MESSAGE && flow.nodes[index].a == added.question).collect();
    let [shown] = found[..] else { return Err(format!("{} places show message {}", found.len(), added.question)) };
    let question = flow.nodes[shown];
    let branch = *flow.nodes.get(question.next as usize).ok_or("his question leads nowhere")?;
    if branch.kind != BRANCH || branch.id != CHOICE_QUERY[2] || branch.a != 4 {
        return Err("his question isn't followed by its four-way branch".into());
    }
    let ways = flow.branches.get(branch.c as usize..branch.c as usize + 4).ok_or("the branch table is short")?.to_vec();
    let (create_at, join_at, never_mind) = (ways[0], ways[1], ways[3]);
    let line = |flow: &mut Flow, message: u16, next: u16| flow.push(Node { a: message, next, ..question });
    let ask = |flow: &mut Flow, message: u16, ways: [u16; 3]| {
        let start = flow.push_branches(&ways);
        let pick = flow.push(Node { id: CHOICE_QUERY[1], a: 3, c: start, ..branch });
        flow.push(Node { a: message, next: pick, ..question })
    };

    let create = wireless_on(flow, create_at)?;
    let made_kept = copy_way(flow, create, added.made, added.made_kept)?;
    let open = line(flow, added.open, create);
    let kept = line(flow, added.kept, made_kept);
    let asked = ask(flow, added.create, [open, kept, never_mind]);
    lead_on(flow, create_at, asked);

    let join = wireless_on(flow, join_at)?;
    let by_code = copy_way(flow, join, added.none_found, added.no_team)?;
    let ask_code = line(flow, added.ask_code, by_code);
    let asked = ask(flow, added.join, [join, ask_code, never_mind]);
    lead_on(flow, join_at, asked);
    Ok(())
}

/// the way a check of the wireless switch takes when it's on
fn wireless_on(flow: &Flow, check: u16) -> Result<u16, String> {
    let node = flow.nodes.get(check as usize).ok_or("a way leads nowhere")?;
    if node.kind != BRANCH || node.a != 2 {
        return Err(format!("node {check} doesn't check the wireless switch"));
    }
    Ok(flow.branches[node.c as usize])
}

/// the check at node goes on to next when wireless is on, its other way kept
fn lead_on(flow: &mut Flow, check: u16, next: u16) {
    let node = flow.nodes[check as usize];
    let off = flow.branches[node.c as usize + 1];
    let start = flow.push_branches(&[next, off]);
    flow.nodes[check as usize].c = start;
}

/// a copy of everything from start on, where message from is shown as to instead, returns where the copy starts
fn copy_way(flow: &mut Flow, start: u16, from: u16, to: u16) -> Result<u16, String> {
    let mut copies: HashMap<u16, u16> = HashMap::new();
    let mut waiting = vec![start];
    let mut order = Vec::new();
    while let Some(at) = waiting.pop() {
        if at == END || copies.contains_key(&at) {
            continue;
        }
        let node = *flow.nodes.get(at as usize).ok_or(format!("a way leads to node {at}, past the end"))?;
        copies.insert(at, flow.push(node));
        order.push(at);
        if node.kind == BRANCH {
            waiting.extend_from_slice(flow.branches.get(node.c as usize..(node.c + node.a) as usize).ok_or("the branch table is short")?);
        } else {
            waiting.push(node.next);
        }
    }
    let copied = |at: u16| if at == END { END } else { copies[&at] };
    let mut changed = false;
    for at in order {
        let mut node = flow.nodes[at as usize];
        if node.kind == BRANCH {
            let ways: Vec<u16> = flow.branches[node.c as usize..(node.c + node.a) as usize].iter().map(|&way| copied(way)).collect();
            node.c = flow.push_branches(&ways);
        } else {
            node.next = copied(node.next);
        }
        if node.kind == MESSAGE && node.a == from {
            node.a = to;
            changed = true;
        }
        flow.nodes[copied(at) as usize] = node;
    }
    if !changed {
        return Err(format!("the way from node {start} never shows message {from}"));
    }
    Ok(copied(start))
}

/// which of his lines of ours the talk window shows
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// the team will be open to all, or kept to friends w/ its code
    Open,
    Kept,
    /// the kept team's made, its code goes under his line
    MadeKept,
    /// he waits for a code
    AskCode,
}

fn said(memory: &mut zakuro::Memory) -> Option<Said> {
    let text = talk::shown(memory)?;
    // the window gives the start of the text, so a long line is matched by its start
    let starts = |line: &str| {
        let line = talk::bare(line);
        text.starts_with(&line[..line.len().min(text.len())])
    };
    LANGUAGES.iter().find_map(|words| {
        [(words.open, Said::Open), (words.kept, Said::Kept), (words.made_kept, Said::MadeKept), (words.ask_code, Said::AskCode)]
            .into_iter()
            .find_map(|(line, said)| starts(line).then_some(said))
    })
}

/// watches for his lines of ours
#[derive(Default)]
pub struct Rooms {
    showing: Option<Said>,
}

impl Rooms {
    /// after each frame, the line of ours that just came up
    pub fn look(&mut self, memory: &mut zakuro::Memory) -> Option<Said> {
        let now = said(memory);
        let new = now != self.showing;
        self.showing = now;
        now.filter(|_| new)
    }

    /// the line of ours up now
    pub fn showing(&self) -> Option<Said> {
        self.showing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_lines_that_tell_apart() {
        for words in &LANGUAGES {
            let starts: Vec<Vec<u8>> = [words.open, words.kept, words.made_kept, words.ask_code].iter().map(|line| talk::bare(line)[..64.min(talk::bare(line).len())].to_vec()).collect();
            for (index, start) in starts.iter().enumerate() {
                assert!(starts.iter().enumerate().all(|(other, line)| other == index || !line.starts_with(start) && !start.starts_with(line)));
            }
        }
    }
}
