//! the materials the player holds, and what the outfits they want still need, from the game's own lists and memory

use std::collections::BTreeSet;
use std::path::PathBuf;

use zakuro::egui::{self, Color32, RichText};
use zakuro::{Memory, System};

use crate::{byml, lms, sarc::Sarc, yaz0};

const ARCHIVE: &str = "Archive/US/RegionBoot.szs";
const MATERIAL_NAMES: &str = "USen/MaterialName.msbt";
const OUTFIT_NAMES: &str = "USen/CostumeName.msbt";
const RECIPES: &str = "/Costume.byaml";
/// a material's number in recipes is its message's plus this
const FIRST_MATERIAL: i32 = 20;
const FILE: &str = "wishlist.txt";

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

#[derive(Default)]
pub struct Materials {
    names: Vec<String>,
    outfits: Vec<Outfit>,
    held: Option<Held>,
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
        self.names = texts(&file_in(&archive, MATERIAL_NAMES).ok_or("no material names")?);
        let outfit_names = file_in(&archive, OUTFIT_NAMES).ok_or("no outfit names")?;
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
            // the clothes the hero starts in, and outfits that only come w/ downloads, aren't made at the shop
            if !needs.is_empty() {
                self.outfits.push(Outfit { index, label: label.to_owned(), name, rupees, needs });
            }
        }
        Ok(())
    }

    pub fn update(&mut self, system: &System) {
        if !self.tried {
            self.tried = true;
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
    }

    /// after each frame, a notice when a wanted outfit can be made now
    pub fn look(&mut self, memory: &mut Memory) -> Option<String> {
        self.held = held(memory);
        let held = self.held.as_ref()?;
        let ready: BTreeSet<String> = self
            .outfits
            .iter()
            .filter(|outfit| self.wanted.contains(&outfit.label) && !outfit.owned(held) && outfit.ready(held))
            .map(|outfit| outfit.label.clone())
            .collect();
        let new = ready.difference(&self.ready).next().cloned();
        self.ready = ready;
        let outfit = self.outfits.iter().find(|outfit| Some(&outfit.label) == new.as_ref())?;
        Some(format!("You have all it takes for the {} now", outfit.name))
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
        ui.heading("Materials");
        let Some(held) = self.held.clone() else {
            ui.label(RichText::new("Shows once the game has loaded your file.").weak());
            return;
        };
        if self.outfits.is_empty() {
            ui.label(RichText::new("The game's lists couldn't be read.").weak());
            return;
        }
        let have: Vec<String> = held.counts.iter().enumerate().filter(|(_, &count)| count > 0).map(|(at, count)| format!("{} ×{count}", self.name(at))).collect();
        ui.label(if have.is_empty() { "None yet.".to_owned() } else { have.join(" · ") });
        ui.add_space(6.0);
        ui.label("Outfits you want");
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
                    ui.label(RichText::new(format!("{}/{} rupees", held.rupees.min(outfit.rupees), outfit.rupees)).color(colour(held.rupees >= outfit.rupees)));
                    for &(material, count) in &outfit.needs {
                        let have = held.counts.get(material).copied().unwrap_or(0);
                        ui.label(RichText::new(format!("{} {}/{count}", self.name(material), have.min(count))).color(colour(have >= count)));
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

    fn name(&self, material: usize) -> &str {
        self.names.get(material).map_or("?", String::as_str)
    }
}
