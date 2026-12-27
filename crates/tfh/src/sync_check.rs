//! a check, once a second while in a team, that every console plays the same part of the game: each tells the others
//! the course and stage it's on and the team's hearts, and a teammate that stays on others for several checks in a row is out of step,
//! which the player is told on the page and in a notice
//! each also tells the game's update and recompiled code it runs on, a teammate on other code is told of at once,
//! as the room only checks the program's version and two consoles on different code fall out of step later

use std::collections::HashMap;

use zakuro::egui::{self, RichText};
use zakuro::room::Mac;
use zakuro::{Memory, System};

/// the course manager, its course and stage, the frames the stage has run and its byte set while a course loads
const COURSE: u32 = 0x6FE0D0;
const COURSE_ID: u32 = 0x14;
const STAGE: u32 = 0x18;
const STAGE_FRAMES: u32 = 0x30;
const LOADING: u32 = 0x34;
/// the game's state, its team health at +0x34 (the record each hero points to too), the hearts left in quarters at +4
pub const GAME: u32 = 0x7006CC;
const HEALTH: u32 = 0x34;
const HEARTS: u32 = 0x4;
/// a stage counts once it has run this many frames, so a teammate a moment behind on loading isn't taken for one elsewhere
const SETTLED: u32 = 120;

/// frames between checks
const EVERY: u32 = 60;
/// checks in a row that miss before a teammate counts as out of step, a stage change passes sooner
const MISSES: u32 = 5;
/// the first byte of what's sent, so other words between the programs aren't taken for it
const TAG: u8 = b'S';
/// the first byte of the game's code told to the others
const CODE_TAG: u8 = b'M';

const OUT_OF_STEP: &str = "Your team is out of step: this game and {name}'s disagree on the stage or the team's hearts. \
Everyone in the team needs the same version of Tri-Force-Madness. If you all have it, recompile the game from the library \
and make the team again.";

const OTHER_CODE: &str = "{name}'s game runs on other recompiled code than this one: theirs has {theirs}, this one {ours}. \
Everyone in the team needs the same, or the games fall out of step. Recompile the game from the library on every console, \
then make the team again.";

/// where a console is: the course, the stage, the frames that stage has run there and the team's hearts
#[derive(Debug, Clone, PartialEq)]
struct Sight {
    course: u32,
    stage: u32,
    frames: u32,
    hearts: u8,
}

impl Sight {
    fn told(&self) -> Vec<u8> {
        let mut body = vec![TAG];
        for word in [self.course, self.stage, self.frames] {
            body.extend_from_slice(&word.to_le_bytes());
        }
        body.push(self.hearts);
        body
    }

    fn heard(body: &[u8]) -> Option<Sight> {
        let (&TAG, rest) = body.split_first()? else { return None };
        let (&hearts, words) = rest.split_last().filter(|_| rest.len() == 13)?;
        let word = |at: usize| u32::from_le_bytes(words[at..at + 4].try_into().unwrap());
        Some(Sight { course: word(0), stage: word(4), frames: word(8), hearts })
    }

    /// a hit reaches the other consoles a moment later, so hearts can differ for a check, only MISSES in a row count
    fn agrees(&self, other: &Sight) -> bool {
        (self.course, self.stage, self.hearts) == (other.course, other.stage, other.hearts)
    }
}

/// the game's update and the recompiled code it runs on, every console in a team needs the same
fn game_code(system: &System) -> String {
    let update = system.title.as_ref().and_then(|title| title.update()).map(|update| update.version);
    let update = update.map_or("no update".to_owned(), |version| format!("update {}.{}", version >> 10, version >> 4 & 0x3F));
    let code = system.recompiled.as_ref().map_or("no recompiled code".to_owned(), |code| code.mark());
    format!("{update}, {code}")
}

fn told_code(code: &str) -> Vec<u8> {
    [&[CODE_TAG], code.as_bytes()].concat()
}

fn heard_code(body: &[u8]) -> Option<&str> {
    body.strip_prefix(&[CODE_TAG]).and_then(|code| std::str::from_utf8(code).ok())
}

fn word(memory: &mut Memory, at: u32) -> u32 {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

/// the course and stage once the stage has settled, none while it loads or before it runs
fn look(memory: &mut Memory) -> Option<Sight> {
    let course = Some(word(memory, COURSE)).filter(|&course| course != 0)?;
    let frames = word(memory, course + STAGE_FRAMES);
    let mut loading = [0];
    memory.read_bytes(course + LOADING, &mut loading);
    if loading[0] != 0 || frames < SETTLED {
        return None;
    }
    let health = Some(word(memory, GAME)).filter(|&game| game != 0).map(|game| word(memory, game + HEALTH));
    let mut hearts = [0];
    if let Some(health) = health.filter(|&health| health != 0) {
        memory.read_bytes(health + HEARTS, &mut hearts);
    }
    Some(Sight { course: word(memory, course + COURSE_ID), stage: word(memory, course + STAGE), frames, hearts: hearts[0] })
}

#[derive(Default)]
pub struct SyncCheck {
    frames: u32,
    due: Option<Sight>,
    misses: HashMap<Mac, u32>,
    /// who the team is out of step with, kept for the page till the team ends
    out_of_step: Option<String>,
    /// due to tell the others the game's code
    code_due: bool,
    /// teammates on other code, each w/ their name and code, and this console's, kept for the page while in the room
    other_code: HashMap<Mac, (String, String)>,
    our_code: String,
    notice: Option<String>,
}

impl SyncCheck {
    pub fn look(&mut self, memory: &mut Memory) {
        self.frames += 1;
        if self.frames.is_multiple_of(EVERY) {
            self.due = look(memory);
            self.code_due = true;
        }
    }

    /// tells the others in the team where this console is, and weighs what they told
    pub fn update(&mut self, system: &mut System) {
        let heard = zakuro::take_heard(system);
        self.compare_code(system, &heard);
        if zakuro::own_node(system).is_none() {
            self.misses.clear();
            self.out_of_step = None;
            return;
        }
        if let Some(sight) = self.due.take() {
            zakuro::tell_room(system, sight.told());
        }
        if heard.is_empty() {
            return;
        }
        // looked at now, so only the room's delay stands between what they told and where this console is
        let Some(ours) = look(&mut system.memory) else { return };
        for (from, body) in heard {
            let Some(theirs) = Sight::heard(&body) else { continue };
            if theirs.agrees(&ours) {
                self.misses.remove(&from);
                continue;
            }
            let misses = self.misses.entry(from).or_default();
            *misses += 1;
            if *misses != MISSES {
                continue;
            }
            let name = system.room.as_ref().and_then(|room| room.members().into_iter().find(|member| member.mac == from)).map(|member| member.nickname);
            let name = name.unwrap_or_else(|| "a teammate".to_owned());
            log::warn!("sync: out of step w/ {name} for {MISSES} checks, they're on {theirs:?} and this console on {ours:?}");
            self.notice = Some(format!("The team is out of step with {name}, see the Tri-Force-Madness page"));
            self.out_of_step = Some(name);
        }
    }

    /// tells the game's code to the room, from before the team forms, and weighs a teammate's
    fn compare_code(&mut self, system: &System, heard: &[(Mac, Vec<u8>)]) {
        let Some(room) = &system.room else {
            self.other_code.clear();
            return;
        };
        let due = std::mem::take(&mut self.code_due);
        if !due && heard.is_empty() {
            return;
        }
        let ours = game_code(system);
        if due {
            zakuro::tell_room(system, told_code(&ours));
        }
        for (from, body) in heard {
            let Some(theirs) = heard_code(body).filter(|&theirs| theirs != ours) else { continue };
            let name = room.members().into_iter().find(|member| member.mac == *from).map(|member| member.nickname);
            let name = name.unwrap_or_else(|| "a teammate".to_owned());
            if self.other_code.get(from).is_some_and(|(_, told)| told == theirs) {
                continue;
            }
            log::warn!("sync: {name}'s game runs on {theirs}, this one on {ours}");
            self.notice = Some(format!("{name}'s game runs on other recompiled code, see the Tri-Force-Madness page"));
            self.other_code.insert(*from, (name, theirs.to_owned()));
            self.our_code = ours.clone();
        }
    }

    pub fn notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    pub fn page(&self, ui: &mut egui::Ui) {
        let warning = |ui: &mut egui::Ui, text: String| ui.label(RichText::new(text).color(egui::Color32::from_rgb(0xE0, 0x9A, 0x3A)));
        for (name, theirs) in self.other_code.values() {
            ui.separator();
            warning(ui, OTHER_CODE.replace("{name}", name).replace("{theirs}", theirs).replace("{ours}", &self.our_code));
        }
        if let Some(name) = &self.out_of_step {
            ui.separator();
            warning(ui, OUT_OF_STEP.replace("{name}", name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_told_is_heard_back() {
        let told = Sight { course: 3, stage: 1, frames: 900, hearts: 36 };
        assert_eq!(Sight::heard(&told.told()), Some(told));
        assert_eq!(Sight::heard(b"other words"), None);
        assert_eq!(Sight::heard(&[TAG, 1, 2]), None);
    }

    #[test]
    fn the_code_told_is_heard_back_and_not_taken_for_a_stage() {
        let told = told_code("update 1.2, gen 6, program ca2d3783");
        assert_eq!(heard_code(&told), Some("update 1.2, gen 6, program ca2d3783"));
        assert_eq!(Sight::heard(&told), None);
        assert_eq!(heard_code(&Sight { course: 3, stage: 1, frames: 900, hearts: 36 }.told()), None);
    }

    #[test]
    fn the_same_stage_agrees_whatever_its_frames() {
        let ours = Sight { course: 3, stage: 1, frames: 900, hearts: 36 };
        assert!(ours.agrees(&Sight { frames: 1200, ..ours.clone() }));
        assert!(!ours.agrees(&Sight { stage: 2, ..ours.clone() }));
        assert!(!ours.agrees(&Sight { course: 4, ..ours.clone() }));
        assert!(!ours.agrees(&Sight { hearts: 32, ..ours.clone() }));
    }
}
