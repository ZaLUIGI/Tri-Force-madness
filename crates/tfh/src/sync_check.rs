//! a check, once a second while in a team, that every console plays the same part of the game: each tells the others
//! the course and stage it's on, and a teammate that stays on another for several checks in a row is out of step,
//! which the player is told on the page and in a notice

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
/// a stage counts once it has run this many frames, so a teammate a moment behind on loading isn't taken for one elsewhere
const SETTLED: u32 = 120;

/// frames between checks
const EVERY: u32 = 60;
/// checks in a row that miss before a teammate counts as out of step, a stage change passes sooner
const MISSES: u32 = 5;
/// the first byte of what's sent, so other words between the programs aren't taken for it
const TAG: u8 = b'S';

const OUT_OF_STEP: &str = "Your team is out of step: this game and {name}'s are on different stages. \
Everyone in the team needs the same version of Tri-Force-Madness. If you all have it, recompile the game from the library \
and make the team again.";

/// where a console is: the course, the stage, and the frames that stage has run there
#[derive(Debug, Clone, PartialEq)]
struct Sight {
    course: u32,
    stage: u32,
    frames: u32,
}

impl Sight {
    fn told(&self) -> Vec<u8> {
        let mut body = vec![TAG];
        for word in [self.course, self.stage, self.frames] {
            body.extend_from_slice(&word.to_le_bytes());
        }
        body
    }

    fn heard(body: &[u8]) -> Option<Sight> {
        let (&tag, rest) = body.split_first()?;
        let words: Vec<u32> = rest.chunks_exact(4).map(|chunk| u32::from_le_bytes(chunk.try_into().unwrap())).collect();
        match (tag, &words[..]) {
            (TAG, &[course, stage, frames]) if rest.len() == 12 => Some(Sight { course, stage, frames }),
            _ => None,
        }
    }

    fn agrees(&self, other: &Sight) -> bool {
        (self.course, self.stage) == (other.course, other.stage)
    }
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
    Some(Sight { course: word(memory, course + COURSE_ID), stage: word(memory, course + STAGE), frames })
}

#[derive(Default)]
pub struct SyncCheck {
    frames: u32,
    due: Option<Sight>,
    misses: HashMap<Mac, u32>,
    /// who the team is out of step with, kept for the page till the team ends
    out_of_step: Option<String>,
    notice: Option<String>,
}

impl SyncCheck {
    pub fn look(&mut self, memory: &mut Memory) {
        self.frames += 1;
        if self.frames % EVERY == 0 {
            self.due = look(memory);
        }
    }

    /// tells the others in the team where this console is, and weighs what they told
    pub fn update(&mut self, system: &mut System) {
        let heard = zakuro::take_heard(system);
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

    pub fn notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    pub fn page(&self, ui: &mut egui::Ui) {
        let Some(name) = &self.out_of_step else { return };
        ui.separator();
        ui.label(RichText::new(OUT_OF_STEP.replace("{name}", name)).color(egui::Color32::from_rgb(0xE0, 0x9A, 0x3A)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_told_is_heard_back() {
        let told = Sight { course: 3, stage: 1, frames: 900 };
        assert_eq!(Sight::heard(&told.told()), Some(told));
        assert_eq!(Sight::heard(b"other words"), None);
        assert_eq!(Sight::heard(&[TAG, 1, 2]), None);
    }

    #[test]
    fn the_same_stage_agrees_whatever_its_frames() {
        let ours = Sight { course: 3, stage: 1, frames: 900 };
        assert!(ours.agrees(&Sight { frames: 1200, ..ours.clone() }));
        assert!(!ours.agrees(&Sight { stage: 2, ..ours.clone() }));
        assert!(!ours.agrees(&Sight { course: 4, ..ours.clone() }));
    }
}
