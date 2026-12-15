//! a "Change colour" choice at the costume shop: the owner's greetings get a fourth choice, which opens the hero colours page
//! made as the game loads, from the player's own copy of its message files, laid over them in memory,
//! so the game's text never leaves their dump and nothing is written to their mods folder
//!
//! her greeting is a message ending in how many choices follow, the choices being the messages after it,
//! and her flow branches on the one picked; the patch adds a copy of each greeting w/ four choices at the end of her text,
//! points the flow at the copies, and sends the new choice to a line of ours, then on to her goodbye

use crate::lms::{self, Flow, Msbt, Node, BRANCH, CHOICE_QUERY, MESSAGE};
use crate::{sarc::Sarc, yaz0};

/// her messages, in each language's text archive, and the flow they share
const TEXT_ARCHIVES: [(&str, Language); 3] = [
    ("Archive/US/USen/LanguageGame.szs", Language { choice: "Change colour", line: "Let's find your colour!" }),
    ("Archive/US/USfr/LanguageGame.szs", Language { choice: "Changer de couleur", line: "Trouvons ta couleur !" }),
    ("Archive/US/USes/LanguageGame.szs", Language { choice: "Cambiar de color", line: "¡Busquemos tu color!" }),
];
const TEXT: &str = "/NpcDressWoman.msbt";
const FLOW_ARCHIVE: &str = "Archive/US/RegionBoot.szs";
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

/// the files to lay over the game's, none when its files aren't laid out as expected
pub fn files(title: &zakuro::Title) -> Vec<(String, Vec<u8>)> {
    match patch(title) {
        Ok(files) => {
            log::info!("costume shop: a Change colour choice added");
            files
        }
        Err(reason) => {
            log::warn!("costume shop: no Change colour choice, {reason}");
            Vec::new()
        }
    }
}

/// where a greeting's copy and the line went in her text
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Added {
    greeting: u16,
    copy: u16,
    line: u16,
}

fn patch(title: &zakuro::Title) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = Vec::new();
    let mut added: Option<Vec<Added>> = None;
    for (path, language) in &TEXT_ARCHIVES {
        let (mut archive, name, text) = open(title, path, TEXT)?;
        let mut msbt = Msbt::read(&text).ok_or("her text is laid out another way")?;
        let here = add_choice(&mut msbt, language)?;
        // the flow is shared, so every language's copies have to be at the same numbers
        if added.get_or_insert_with(|| here.clone()) != &here {
            return Err(format!("{path} numbers her messages differently"));
        }
        archive.replace(&name, msbt.bytes());
        files.push((path.to_string(), yaz0::store(&archive.bytes())));
    }
    let added = added.ok_or("no text archives")?;
    let (mut archive, name, flow) = open(title, FLOW_ARCHIVE, FLOW)?;
    let mut flow = Flow::read(&flow).ok_or("her flow is laid out another way")?;
    for greeting in &added {
        branch_to_ours(&mut flow, *greeting)?;
    }
    archive.replace(&name, flow.bytes());
    files.push((FLOW_ARCHIVE.to_owned(), yaz0::store(&archive.bytes())));
    Ok(files)
}

/// an archive in the game's RomFS, the name of the file in it ending w/ suffix, and that file
fn open(title: &zakuro::Title, path: &str, suffix: &str) -> Result<(Sarc, String, Vec<u8>), String> {
    let romfs = title.romfs.as_ref().ok_or("the game has no RomFS")?;
    let entry = romfs.lookup(path).map_err(|_| format!("no {path}"))?;
    let packed = title.read_romfs(&entry, 0, entry.data_size as usize).ok_or(format!("{path} can't be read"))?;
    let archive = yaz0::decompress(packed).and_then(|bytes| Sarc::read(&bytes)).ok_or(format!("{path} isn't an archive"))?;
    let (name, file) = archive.find(suffix).ok_or(format!("{path} has no {suffix}"))?;
    let (name, file) = (name.to_owned(), file.to_vec());
    Ok((archive, name, file))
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
