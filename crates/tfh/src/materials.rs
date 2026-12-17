//! the materials the player holds, and what the outfits they want still need, from the game's own lists and memory,
//! in a room the teammates' too, each player's counts going out in their room note

use std::collections::BTreeSet;
use std::path::PathBuf;

use zakuro::egui::{self, Color32, RichText};
use zakuro::{Memory, System};

use crate::{byml, lms, sarc::Sarc, yaz0};

const ARCHIVE: &str = "Archive/US/RegionBoot.szs";
/// the names in the order of romfs::LANGUAGES
const MATERIAL_NAMES: [&str; 3] = ["USen/MaterialName.msbt", "USfr/MaterialName.msbt", "USes/MaterialName.msbt"];
const OUTFIT_NAMES: [&str; 3] = ["USen/CostumeName.msbt", "USfr/CostumeName.msbt", "USes/CostumeName.msbt"];
const RECIPES: &str = "/Costume.byaml";
/// a material's number in recipes is its message's plus this
const FIRST_MATERIAL: i32 = 20;
const FILE: &str = "wishlist.txt";
/// the counts' part of a room note, `mats=` then `material:count` for each material held, by its place in the counts
const NOTE_KEY: &str = "mats";
/// longer than every material at 255, so not a note of ours
const NOTE_MOST: usize = 1024;

/// the page's words in the order of romfs::LANGUAGES, {} where a name or number goes
const HEADING: [&str; 3] = ["Materials", "Matériaux", "Materiales"];
const LOADING: [&str; 3] = ["Shows once the game has loaded your file.", "S'affiche une fois votre fichier chargé.", "Se muestra al cargar tu archivo."];
const UNREAD: [&str; 3] = ["The game's lists couldn't be read.", "Les listes du jeu n'ont pas pu être lues.", "No se pudieron leer las listas del juego."];
const NONE_YET: [&str; 3] = ["None yet.", "Aucun pour l'instant.", "Ninguno por ahora."];
const WANTED: [&str; 3] = ["Outfits you want", "Tenues que vous voulez", "Trajes que quieres"];
const PRICE: [&str; 3] = ["{} rupees", "{} rubis", "{} rupias"];
const READY: [&str; 3] = ["You have all it takes for the {} now", "Vous avez tout ce qu'il faut pour : {}", "Ya tienes todo lo necesario para: {}"];
const TEAM: [&str; 3] = ["Your team's materials", "Les matériaux de votre équipe", "Los materiales de tu equipo"];
const MISSING_HELD: [&str; 3] = ["held by {}", "chez {}", "en manos de {}"];

/// the console's language codes for the two besides English the game has
const FRENCH: u8 = 2;
const SPANISH: u8 = 5;

/// the player's store: *(*0x7006CC + 0x3C), then rupees, a count per material and a byte per outfit owned
const PLAYER: u32 = 0x7006CC;
const STORE: u32 = 0x3C;
const RUPEES: u32 = 0x4;
const COUNTS: u32 = 0x8;
const MATERIALS: usize = 70;
const OWNED: u32 = 0x4E;
const OUTFITS: usize = 42;

struct Outfit {
    /// its place in the recipes, and in the bytes saying which outfits the player owns
    index: usize,
    label: String,
    name: String,
    rupees: u32,
    /// each material it takes, by its place in the counts, and how many
    needs: Vec<(usize, u8)>,
}

/// what the player has now
#[derive(Default, Clone, PartialEq)]
struct Held {
    rupees: u32,
    counts: Vec<u8>,
    owned: Vec<bool>,
}

/// someone else in the room and what they hold
struct Teammate {
    nickname: String,
    counts: Vec<u8>,
}

#[derive(Default)]
pub struct Materials {
    /// the player's language, in the order of romfs::LANGUAGES
    language: usize,
    names: Vec<String>,
    outfits: Vec<Outfit>,
    held: Option<Held>,
    /// the counts last read, kept while the game has no file loaded so the room note stays put
    shared: Option<Vec<u8>>,
    team: Vec<Teammate>,
    wanted: BTreeSet<String>,
    /// wanted outfits the player could have made the last time we looked
    ready: BTreeSet<String>,
    file: Option<PathBuf>,
    tried: bool,
}

fn file_in(archive: &Sarc, suffix: &str) -> Option<Vec<u8>> {
    archive.find(suffix).map(|(_, bytes)| bytes.to_vec())
}

fn texts(bytes: &[u8]) -> Vec<String> {
    let Some(msbt) = lms::Msbt::read(bytes) else { return Vec::new() };
    (0..msbt.len()).map(|index| msbt.text(index).map(lms::plain).unwrap_or_default()).collect()
}

/// the counts' part of a room note, held materials only
pub fn note(counts: &[u8]) -> String {
    let held: Vec<String> = counts.iter().enumerate().filter(|(_, &count)| count > 0).map(|(at, count)| format!("{at}:{count}")).collect();
    format!("{NOTE_KEY}={}", held.join(","))
}

/// the counts in a room note, none when it has no part for them or it isn't one we'd send
pub fn from_note(note: &str) -> Option<Vec<u8>> {
    if note.len() > NOTE_MOST {
        return None;
    }
    let part = note.split(';').find_map(|part| part.strip_prefix(NOTE_KEY)?.strip_prefix('='))?;
    let mut counts = vec![0; MATERIALS];
    for pair in part.split(',').filter(|pair| !pair.is_empty()) {
        let (at, count) = pair.split_once(':')?;
        let at: usize = at.parse().ok().filter(|&at| at < MATERIALS)?;
        let count: u8 = count.parse().ok().filter(|&count| count > 0)?;
        if std::mem::replace(&mut counts[at], count) != 0 {
            return None;
        }
    }
    Some(counts)
}

pub fn language(code: u8) -> usize {
    match code {
        FRENCH => 1,
        SPANISH => 2,
        _ => 0,
    }
}

fn word(memory: &mut Memory, at: u32) -> u32 {
    let mut bytes = [0; 4];
    memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

fn held(memory: &mut Memory) -> Option<Held> {
    let player = word(memory, PLAYER);
    let store = if player == 0 { 0 } else { word(memory, player + STORE) };
    if store == 0 {
        return None;
    }
    let mut counts = vec![0; MATERIALS];
    memory.read_bytes(store + COUNTS, &mut counts);
    let mut owned = [0; OUTFITS];
    memory.read_bytes(store + OWNED, &mut owned);
    Some(Held { rupees: word(memory, store + RUPEES), counts, owned: owned.iter().map(|&byte| byte != 0).collect() })
}

impl Outfit {
    fn owned(&self, held: &Held) -> bool {
        held.owned.get(self.index).copied().unwrap_or(false)
    }

    fn ready(&self, held: &Held) -> bool {
        held.rupees >= self.rupees && self.needs.iter().all(|&(material, count)| held.counts.get(material).is_some_and(|&have| have >= count))
    }
}

impl Materials {
    /// reads the game's lists once, from its own files
    fn load(&mut self, title: &zakuro::Title) -> Result<(), String> {
        let romfs = title.romfs.as_ref().ok_or("the game has no RomFS")?;
        let entry = romfs.lookup(ARCHIVE).map_err(|_| format!("no {ARCHIVE}"))?;
        let packed = title.read_romfs(&entry, 0, entry.data_size as usize).ok_or("its archive can't be read")?;
        let archive = yaz0::decompress(packed).and_then(|bytes| Sarc::read(&bytes)).ok_or("its archive is laid out another way")?;
        self.names = texts(&file_in(&archive, MATERIAL_NAMES[self.language]).ok_or("no material names")?);
        let outfit_names = file_in(&archive, OUTFIT_NAMES[self.language]).ok_or("no outfit names")?;
        let labels = lms::Msbt::read(&outfit_names).ok_or("the outfit names are laid out another way")?;
        let recipes = byml::read(&file_in(&archive, RECIPES).ok_or("no recipes")?).ok_or("the recipes are laid out another way")?;
        for (index, recipe) in recipes.items().iter().enumerate().take(OUTFITS) {
            let Some((label, name)) = labels.label(index).zip(labels.text(index).map(lms::plain)) else { continue };
            let needs: Vec<(usize, u8)> = recipe
                .get("mtrl")
                .map(byml::Value::items)
                .unwrap_or_default()
                .iter()
                .filter_map(|pair| {
                    let (material, count) = (pair.items().first()?.int()?, pair.items().get(1)?.int()?);
                    Some((usize::try_from(material - FIRST_MATERIAL).ok().filter(|&at| at < MATERIALS)?, u8::try_from(count).ok()?))
                })
                .collect();
            let rupees = recipe.get("rupee").and_then(byml::Value::int).unwrap_or(0).max(0) as u32;
            // the clothes the hero starts in, and outfits that only come w/ downloads, aren't made at the shop,
            // and one w/o a name in the player's language can't be listed
            if !needs.is_empty() && !name.is_empty() {
                self.outfits.push(Outfit { index, label: label.to_owned(), name, rupees, needs });
            }
        }
        Ok(())
    }

    pub fn update(&mut self, system: &System) {
        if !self.tried {
            self.tried = true;
            self.language = language(system.config.language);
            if let Some(title) = system.title.as_ref() {
                if let Err(error) = self.load(title) {
                    log::warn!("no material tracker, {error}");
                }
            }
            self.file = system.config.data_dir.as_deref().map(|dir| dir.join(FILE));
            if let Some(file) = self.file.as_deref() {
                let text = std::fs::read_to_string(file).unwrap_or_default();
                self.wanted = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).map(str::to_owned).collect();
            }
        }
        self.team = match &system.room {
            Some(room) if room.open() => {
                let mut members = room.members();
                members.sort_by_key(|member| member.mac);
                members
                    .into_iter()
                    .filter(|member| member.mac != room.mac())
                    .filter_map(|member| Some(Teammate { counts: from_note(&member.note)?, nickname: member.nickname }))
                    .collect()
            }
            _ => Vec::new(),
        };
    }

    /// the counts' part of this player's room note, once the game has loaded their file
    pub fn note(&self) -> Option<String> {
        self.shared.as_deref().map(note)
    }

    /// after each frame, a notice when a wanted outfit can be made now
    pub fn look(&mut self, memory: &mut Memory) -> Option<String> {
        self.held = held(memory);
        let held = self.held.as_ref()?;
        if self.shared.as_ref() != Some(&held.counts) {
            self.shared = Some(held.counts.clone());
        }
        let ready: BTreeSet<String> = self
            .outfits
            .iter()
            .filter(|outfit| self.wanted.contains(&outfit.label) && !outfit.owned(held) && outfit.ready(held))
            .map(|outfit| outfit.label.clone())
            .collect();
        let new = ready.difference(&self.ready).next().cloned();
        self.ready = ready;
        let outfit = self.outfits.iter().find(|outfit| Some(&outfit.label) == new.as_ref())?;
        Some(READY[self.language].replace("{}", &outfit.name))
    }

    fn save(&self) {
        if let Some(file) = self.file.as_deref() {
            let mut text = String::from("# Tri-Force-Madness: the outfits you want, one a line\n");
            for label in &self.wanted {
                text.push_str(label);
                text.push('\n');
            }
            let _ = std::fs::write(file, text);
        }
    }

    pub fn page(&mut self, ui: &mut egui::Ui) {
        let language = self.language;
        ui.heading(HEADING[language]);
        let Some(held) = self.held.clone() else {
            ui.label(RichText::new(LOADING[language]).weak());
            return;
        };
        if self.outfits.is_empty() {
            ui.label(RichText::new(UNREAD[language]).weak());
            return;
        }
        ui.label(self.list(&held.counts));
        if !self.team.is_empty() {
            ui.add_space(6.0);
            ui.label(TEAM[language]);
            for teammate in &self.team {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&teammate.nickname).strong());
                    ui.label(self.list(&teammate.counts));
                });
            }
        }
        ui.add_space(6.0);
        ui.label(WANTED[language]);
        let mut changed = false;
        for outfit in &self.outfits {
            if outfit.owned(&held) {
                continue;
            }
            let mut wanted = self.wanted.contains(&outfit.label);
            ui.horizontal_wrapped(|ui| {
                if ui.checkbox(&mut wanted, &outfit.name).changed() {
                    changed = true;
                }
                if wanted {
                    let colour = |enough: bool| if enough { Color32::from_rgb(110, 200, 110) } else { Color32::from_rgb(220, 150, 90) };
                    let rupees = PRICE[language].replace("{}", &format!("{}/{}", held.rupees.min(outfit.rupees), outfit.rupees));
                    ui.label(RichText::new(rupees).color(colour(held.rupees >= outfit.rupees)));
                    for &(material, count) in &outfit.needs {
                        let have = held.counts.get(material).copied().unwrap_or(0);
                        ui.label(RichText::new(format!("{} {}/{count}", self.name(material), have.min(count))).color(colour(have >= count)));
                        if let Some(holders) = self.holders(material).filter(|_| have < count) {
                            ui.label(RichText::new(MISSING_HELD[language].replace("{}", &holders)).weak());
                        }
                    }
                }
            });
            if wanted != self.wanted.contains(&outfit.label) {
                if wanted {
                    self.wanted.insert(outfit.label.clone());
                } else {
                    self.wanted.remove(&outfit.label);
                }
            }
        }
        if changed {
            self.save();
        }
    }

    /// the materials held, by name and count
    fn list(&self, counts: &[u8]) -> String {
        let have: Vec<String> = counts.iter().enumerate().filter(|(_, &count)| count > 0).map(|(at, count)| format!("{} ×{count}", self.name(at))).collect();
        if have.is_empty() {
            NONE_YET[self.language].to_owned()
        } else {
            have.join(" · ")
        }
    }

    /// the teammates holding some of a material, w/ how many
    fn holders(&self, material: usize) -> Option<String> {
        let holders: Vec<String> = self
            .team
            .iter()
            .filter_map(|teammate| Some((teammate, *teammate.counts.get(material).filter(|&&count| count > 0)?)))
            .map(|(teammate, count)| format!("{} ×{count}", teammate.nickname))
            .collect();
        (!holders.is_empty()).then(|| holders.join(", "))
    }

    fn name(&self, material: usize) -> &str {
        self.names.get(material).map_or("?", String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_back_from_the_note() {
        let mut counts = vec![0; MATERIALS];
        counts[0] = 3;
        counts[12] = 99;
        counts[MATERIALS - 1] = 255;
        assert_eq!(note(&counts), "mats=0:3,12:99,69:255");
        assert_eq!(from_note(&note(&counts)), Some(counts));
        assert_eq!(from_note(&note(&[0; MATERIALS])), Some(vec![0; MATERIALS]));
    }

    #[test]
    fn the_counts_share_a_note_with_the_colours() {
        let colours = crate::colours::Choice { mine: Some((1, [0xFF, 0x88, 0x00])), ..Default::default() };
        let mut counts = vec![0; MATERIALS];
        counts[5] = 7;
        let shared = format!("{};{}", colours.note(), note(&counts));
        assert_eq!(from_note(&shared), Some(counts));
        assert_eq!(crate::colours::Choice::from_note(&shared), colours);
        assert_eq!(from_note(&colours.note()), None);
    }

    #[test]
    fn notes_we_wouldnt_send_are_left_out() {
        for bad in ["mats=70:1", "mats=1:256", "mats=1:0", "mats=1:2,1:3", "mats=1", "mats=a:b", "mats=-1:2", "mats=1:2 "] {
            assert_eq!(from_note(bad), None, "{bad}");
        }
        let long = format!("{};mats=1:2", "x".repeat(NOTE_MOST));
        assert_eq!(from_note(&long), None);
    }
}
