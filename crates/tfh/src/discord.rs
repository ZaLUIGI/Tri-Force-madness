//! Discord: friends there see where the player is, and while the player's in a room they can be invited or ask to join,
//! which starts or brings up the game on their side and takes it to the room
//! the room's code travels only in the join secret, which Discord gives only to a friend who was invited or let in
//! the choice lives in discord.txt in the data folder, set from the pause menu's page or by hand

mod launch;
mod link;
mod names;
mod pipe;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use zakuro::egui::{self, RichText};
use zakuro::{Memory, RoomInvite, System};

use crate::colours::{Color, GAME_COLORS};
use link::{Heard, Link};
use names::Names;

/// the application on Discord's Developer Portal the presence shows as, given when the program is built
const APP: Option<&str> = option_env!("TFM_DISCORD_APP");
const FILE: &str = "discord.txt";
/// the name of the picture uploaded to the application's Rich Presence art
const ICON: &str = "icon";
/// heroes on a team, a room holds more but only three play
const TEAM: usize = 3;
/// the longest join secret Discord takes, past it the room can't be joined from there
const LONGEST_SECRET: usize = 128;
/// the longest line Discord shows
const LONGEST_LINE: usize = 128;

/// the course manager and its course, 1 to 9 in Hytopia, the Drablands' world times ten plus the level
const COURSE: u32 = 0x6FE0D0;
const COURSE_ID: u32 = 0x14;
const STAGE: u32 = 0x18;
const HYTOPIA: std::ops::RangeInclusive<u32> = 1..=9;
const DRABLANDS: std::ops::Range<u32> = 10..90;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub on: bool,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice { on: true }
    }
}

impl Choice {
    pub fn parse(text: &str) -> Choice {
        let mut choice = Choice::default();
        for line in text.lines().map(|line| line.split('#').next().unwrap_or("").trim()) {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            if key.trim() == "discord" {
                choice.on = value != "off";
            }
        }
        choice
    }

    pub fn file(&self) -> String {
        format!(
            "# Tri-Force-Madness on Discord, also set from the pause menu\n\
             # discord: on shows your friends there where you are, and lets them join your room; off shows nothing\n\
             discord = {}\n",
            if self.on { "on" } else { "off" },
        )
    }
}

/// where the player is: the course, and the stage in it, counted from 1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Place {
    course: u32,
    stage: u16,
}

impl Place {
    fn read(memory: &mut Memory) -> Place {
        let mut bytes = [0; 4];
        memory.read_bytes(COURSE, &mut bytes);
        let course = u32::from_le_bytes(bytes);
        if course == 0 {
            return Place::default();
        }
        memory.read_bytes(course + COURSE_ID, &mut bytes);
        let id = u32::from_le_bytes(bytes);
        let mut stage = [0; 2];
        memory.read_bytes(course + STAGE, &mut stage);
        Place { course: id, stage: u16::from_le_bytes(stage) }
    }

    /// the place as Discord's first line has it, and the area and level for the picture's hover, by the game's names when it has them
    fn shown(self, names: Option<&Names>) -> (String, Option<String>) {
        let Place { course, stage } = self;
        match course {
            0 => ("Getting ready".into(), None),
            course if HYTOPIA.contains(&course) => (names.and_then(|names| names.town(course)).unwrap_or("In Hytopia").to_owned(), None),
            course if DRABLANDS.contains(&course) => {
                let (world, level) = (course / 10, course % 10);
                let place = match (names.and_then(|names| names.level(world, level)), stage) {
                    (Some(name), 0) => name.to_owned(),
                    (Some(name), stage) => format!("{name}, stage {stage}"),
                    (None, _) => "In the Drablands".to_owned(),
                };
                let area = names.and_then(|names| names.area(world)).map(|area| format!("{area} {world}-{}", level + 1));
                (place, area)
            }
            _ => ("In a stage".into(), None),
        }
    }
}

/// what the player's hero wears: the outfit's name, then its colour's
fn look(outfit: Option<&str>, colour: Option<&str>) -> Option<String> {
    let parts: Vec<&str> = [outfit, colour].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// a colour by the palette's name for it in the language, or as #RRGGBB
fn colour_shown(color: Color, language: usize) -> String {
    match crate::palette::colour_name(color, language) {
        Some(name) => name.to_owned(),
        None => format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2]),
    }
}

fn clipped(text: &str) -> String {
    text.chars().take(LONGEST_LINE).collect()
}

/// the room the player's in, as Discord sees it
struct Room {
    invite: RoomInvite,
    /// the same for everyone who came thru Discord, so Discord counts them as one party
    party: String,
}

/// the secret a friend joins w/: the party, then the room's code
fn secret(party: &str, code: &str) -> String {
    format!("{party} {code}")
}

fn read_secret(secret: &str) -> Option<(String, RoomInvite)> {
    let (party, code) = secret.split_once(' ')?;
    let (party, code) = (party.trim(), code.trim());
    (!party.is_empty() && !code.is_empty()).then(|| (party.to_owned(), RoomInvite { code: code.to_owned(), hosting: false }))
}

fn new_party() -> String {
    use std::hash::BuildHasher;
    format!("{:016x}", std::collections::hash_map::RandomState::new().hash_one(SystemTime::now()))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// what Discord shows: the place and the party, solo or how full the team is, then what the hero wears;
/// the area and level go in the picture's hover; in a room, the secret while there's a free spot
fn activity((place, area): (&str, Option<&str>), look: Option<&str>, since: u64, room: Option<(&str, String)>, members: usize) -> Value {
    let members = members.clamp(1, TEAM);
    let party = if room.is_some() { format!("{members} of {TEAM}") } else { "Solo".to_owned() };
    let state = look.unwrap_or(if room.is_some() { "In a room" } else { "Playing on their own" });
    let mut activity = json!({
        "details": clipped(&format!("{place} · {party}")),
        "state": clipped(state),
        "timestamps": { "start": since },
        "assets": { "large_image": ICON, "large_text": clipped(area.unwrap_or("Tri-Force-Madness")) },
        "instance": false,
    });
    if let Some((party, secret)) = room {
        activity["party"] = json!({ "id": party, "size": [members, TEAM] });
        if members < TEAM && secret.len() <= LONGEST_SECRET {
            activity["secrets"] = json!({ "join": secret });
        }
    }
    activity
}

#[derive(Default)]
pub struct Discord {
    choice: Choice,
    file: Option<PathBuf>,
    read: Option<SystemTime>,
    link: Option<Link>,
    game: Option<PathBuf>,
    since: u64,
    place: Place,
    /// the game's names in the player's language, once read
    names: Option<Names>,
    names_tried: bool,
    language: usize,
    /// the outfit the hero wears, by its file name and its number
    worn: Option<(String, Option<usize>)>,
    room: Option<Room>,
    /// the party of the room a secret takes the player to, and its code, for when it's joined
    joining_party: Option<(String, String)>,
    join: Option<RoomInvite>,
    /// friends asking to join, their Discord id and name
    asking: Vec<(String, String)>,
    shown: Option<Value>,
    notice: Option<String>,
}

impl Discord {
    pub fn game_file(&mut self, path: &std::path::Path) {
        self.game = Some(path.to_owned());
        self.since = now();
        self.register();
    }

    /// tells Windows how Discord starts this game, on a thread of its own as it runs reg.exe
    fn register(&self) {
        let (Some(app), Some(_), Some(game)) = (APP, &self.link, &self.game) else { return };
        if let Some(command) = launch::command(game) {
            let _ = std::thread::Builder::new().name("discord launch".into()).spawn(move || launch::register(app, &command));
        }
    }

    /// once a frame, after it ran, w/ the game's memory
    pub fn look(&mut self, memory: &mut Memory) {
        self.place = Place::read(memory);
        let worn = crate::outfit::worn(memory);
        if self.worn.as_ref().map(|(name, _)| name) != worn.as_ref() {
            self.worn = worn.map(|name| {
                let number = crate::outfit::names(memory).iter().position(|known| known.as_ref() == Some(&name));
                (name, number)
            });
        }
    }

    /// once a frame, w/ the console, for the file, the room and Discord; colour is the one the player chose, none for the game's
    pub fn update(&mut self, system: &System, colour: Option<Color>) {
        if self.file.is_none() {
            self.file = system.config.data_dir.as_deref().map(|dir| dir.join(FILE));
            if let Some(file) = self.file.as_deref().filter(|file| !file.exists()) {
                let _ = std::fs::write(file, Choice::default().file());
            }
        }
        if let Some(file) = self.file.as_deref() {
            let changed = std::fs::metadata(file).and_then(|meta| meta.modified()).ok();
            if changed != self.read {
                self.read = changed;
                self.choice = std::fs::read_to_string(file).map(|text| Choice::parse(&text)).unwrap_or_default();
            }
        }
        match (APP, self.choice.on, self.link.is_some()) {
            (Some(app), true, false) => {
                self.link = Some(Link::start(app.to_owned()));
                self.shown = None;
                self.register();
            }
            (_, false, true) => {
                self.link = None;
                self.asking.clear();
            }
            _ => {}
        }
        self.listen();
        if self.link.is_some() && !self.names_tried {
            self.names_tried = true;
            self.language = crate::materials::language(system.config.language);
            match system.title.as_ref().map(|title| Names::read(title, self.language)) {
                Some(Ok(names)) => self.names = Some(names),
                Some(Err(error)) => log::warn!("Discord shows no place or outfit names, {error}"),
                None => {}
            }
        }
        let Some(link) = &self.link else { return };
        let members = system.room.as_ref().map_or(1, |room| room.members().len());
        let room = self.room.as_ref().map(|room| (room.party.as_str(), secret(&room.party, &room.invite.code)));
        let (place, area) = self.place.shown(self.names.as_ref());
        // w/o a colour of their own, the hero wears the one the game gives: the team's slot, green on their own
        let slot = zakuro::own_node(system).map_or(0, |node| usize::from(node).saturating_sub(1)).min(GAME_COLORS.len() - 1);
        let colour = colour_shown(colour.unwrap_or(GAME_COLORS[slot]), self.language);
        let outfit = self.worn.as_ref().and_then(|(_, number)| self.names.as_ref()?.outfit((*number)?));
        let look = look(outfit, Some(&colour));
        let wanted = activity((&place, area.as_deref()), look.as_deref(), self.since, room, members);
        if self.shown.as_ref() != Some(&wanted) {
            link.show(Some(wanted.clone()));
            self.shown = Some(wanted);
        }
    }

    /// what Discord said since last asked
    fn listen(&mut self) {
        let Some(link) = &self.link else { return };
        while let Some(heard) = link.heard() {
            match heard {
                Heard::Join(secret) => match read_secret(&secret) {
                    Some((party, invite)) => {
                        self.joining_party = Some((party, invite.code.clone()));
                        self.join = Some(invite);
                        self.notice = Some("Joining your friend's room from Discord".into());
                    }
                    None => self.notice = Some("That Discord invite isn't for this game's rooms".into()),
                },
                Heard::Request { user, name } => {
                    self.notice = Some(format!("{name} asks on Discord to join you, answer on the Tri-Force-Madness page"));
                    self.asking.retain(|(asking, _)| *asking != user);
                    self.asking.push((user, name));
                }
            }
        }
    }

    /// the room left on the way to the one an invite gives keeps the invite's party waiting
    pub fn room_joined(&mut self, invite: Option<RoomInvite>) {
        let Some(invite) = invite else {
            self.room = None;
            self.asking.clear();
            return;
        };
        let party = self.joining_party.take().filter(|(_, code)| *code == invite.code).map(|(party, _)| party);
        self.room = Some(Room { invite, party: party.unwrap_or_else(new_party) });
    }

    /// the room a Discord invite takes the player to, once; asked between frames, so it's heard while the game waits too
    pub fn join_room(&mut self) -> Option<RoomInvite> {
        self.listen();
        self.join.take()
    }

    pub fn notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    /// the pause menu page's part for it
    pub fn page(&mut self, ui: &mut egui::Ui) {
        let mut choice = self.choice.clone();
        ui.label(RichText::new("Discord").strong());
        if APP.is_none() {
            ui.label(RichText::new("This build has no Discord application to show as.").weak());
            return;
        }
        ui.checkbox(&mut choice.on, "Show where you are on Discord");
        ui.label(RichText::new("In a room, friends there can be invited or ask to join. Only those you invite or let in get the room's code.").weak());
        let mut answered = None;
        for (at, (_, name)) in self.asking.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{name} asks to join"));
                if ui.button("Let in").clicked() {
                    answered = Some((at, true));
                }
                if ui.button("Not now").clicked() {
                    answered = Some((at, false));
                }
            });
        }
        if let Some((at, yes)) = answered {
            let (user, _) = self.asking.remove(at);
            if let Some(link) = &self.link {
                link.answer(user, yes);
            }
        }
        if choice != self.choice {
            if let Some(file) = self.file.as_deref() {
                if std::fs::write(file, choice.file()).is_ok() {
                    self.read = std::fs::metadata(file).and_then(|meta| meta.modified()).ok();
                }
            }
            self.choice = choice;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_reads_back_as_written() {
        for choice in [Choice::default(), Choice { on: false }] {
            assert_eq!(Choice::parse(&choice.file()), choice);
        }
        assert_eq!(Choice::parse(""), Choice::default());
    }

    #[test]
    fn a_secret_carries_the_room_code() {
        let (party, invite) = read_secret(&secret("00ab", "ARROW-RUBY-APPLE-07")).unwrap();
        assert_eq!(party, "00ab");
        assert_eq!(invite, RoomInvite { code: "ARROW-RUBY-APPLE-07".into(), hosting: false });
        assert_eq!(read_secret("nothing"), None);
        assert_eq!(read_secret("00ab "), None);
    }

    #[test]
    fn a_friend_leaving_their_own_room_for_an_invite_keeps_its_party() {
        let mut discord = Discord::default();
        let (party, invite) = read_secret(&secret("00ab", "ARROW-RUBY-APPLE-07")).unwrap();
        discord.joining_party = Some((party, invite.code.clone()));
        discord.room_joined(None);
        discord.room_joined(Some(invite.clone()));
        assert_eq!(discord.room.as_ref().map(|room| room.party.as_str()), Some("00ab"));
        let elsewhere = RoomInvite { code: "ACORN-RUBY-APPLE-08".into(), ..invite };
        discord.joining_party = Some(("00ab".into(), "ARROW-RUBY-APPLE-07".into()));
        discord.room_joined(Some(elsewhere));
        assert_ne!(discord.room.as_ref().map(|room| room.party.as_str()), Some("00ab"), "a room joined by hand isn't the invite's");
    }

    #[test]
    fn the_code_shows_only_in_the_secret_and_not_once_the_team_is_full() {
        let room = Some(("00ab", secret("00ab", "ARROW-RUBY-APPLE-07")));
        let open = activity(("Townton", None), None, 0, room.clone(), 2);
        assert_eq!(open["party"]["size"], json!([2, 3]));
        assert_eq!(open["secrets"]["join"], "00ab ARROW-RUBY-APPLE-07");
        let mut public = open.clone();
        public.as_object_mut().unwrap().remove("secrets");
        assert!(!public.to_string().contains("ARROW"));
        assert!(activity(("Townton", None), None, 0, room, 3).get("secrets").is_none());
        let long = secret("00ab", &"x".repeat(LONGEST_SECRET));
        assert!(activity(("Townton", None), None, 0, Some(("00ab", long)), 1).get("secrets").is_none());
    }

    #[test]
    fn solo_shows_the_level_stage_outfit_and_colour() {
        let names = names::made_up();
        let (place, area) = Place { course: 11, stage: 2 }.shown(Some(&names));
        let solo = activity((&place, area.as_deref()), look(names.outfit(0), Some("White")).as_deref(), 0, None, 1);
        assert_eq!(solo["details"], "Moss Peak, stage 2 · Solo");
        assert_eq!(solo["state"], "Plain Coat · White");
        assert_eq!(solo["assets"]["large_text"], "Mossland 1-2");
        assert!(solo.get("party").is_none() && solo.get("secrets").is_none());
    }

    #[test]
    fn a_team_shows_how_full_it_is() {
        let names = names::made_up();
        let (place, area) = Place { course: 2, stage: 1 }.shown(Some(&names));
        let room = Some(("00ab", secret("00ab", "ARROW-RUBY-APPLE-07")));
        let team = activity((&place, area.as_deref()), look(None, Some("#123456")).as_deref(), 0, room, 2);
        assert_eq!(team["details"], "Townton · 2 of 3");
        assert_eq!(team["state"], "#123456");
        assert_eq!(team["assets"]["large_text"], "Tri-Force-Madness");
        assert_eq!(team["party"]["size"], json!([2, 3]));
    }

    #[test]
    fn w_o_the_games_names_the_place_is_said_plainly() {
        assert_eq!(Place { course: 11, stage: 2 }.shown(None), ("In the Drablands".to_owned(), None));
        assert_eq!(Place { course: 2, stage: 1 }.shown(None).0, "In Hytopia");
        assert_eq!(Place::default().shown(None).0, "Getting ready");
        let quiet = activity(("In Hytopia", None), None, 0, None, 1);
        assert_eq!(quiet["state"], "Playing on their own");
    }

    #[test]
    fn lines_stay_within_what_discord_shows() {
        let long = "x".repeat(300);
        let shown = activity((&long, Some(&long)), Some(&long), 0, None, 1);
        for line in [&shown["details"], &shown["state"], &shown["assets"]["large_text"]] {
            assert_eq!(line.as_str().unwrap().chars().count(), LONGEST_LINE);
        }
    }

    #[test]
    fn a_colour_goes_by_the_palettes_name_or_its_hex() {
        assert_eq!(colour_shown(GAME_COLORS[2], 0), "Red");
        assert_eq!(colour_shown([1, 2, 3], 0), "#010203");
    }
}
