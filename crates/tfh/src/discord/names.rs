//! the names the game gives its places and outfits, read once from its own files in the player's language,
//! so the program carries none of the game's text

use crate::{lms, sarc::Sarc, yaz0};

const ARCHIVE: &str = "Archive/US/RegionBoot.szs";
/// the message folders in the order of romfs::LANGUAGES
const FOLDERS: [&str; 3] = ["USen", "USfr", "USes"];
/// the Drablands' areas in the order of their worlds, each labelled so, then the area's word
const AREAS: &str = "FieldName.msbt";
const AREA_LABEL: &str = "sys_field_";
/// every place by its course's label; a level's label starts w/ its area's word, the levels in their order
const PLACES: &str = "LocationName.msbt";
/// the outfits by number
const OUTFITS: &str = "CostumeName.msbt";

/// Hytopia's courses by number and the label of the place each is in, indoors counting as the town
const TOWN: [(u32, &str); 4] = [(1, "StartCastle"), (2, "StartVillage"), (3, "StartVillage"), (4, "Colosseum")];

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Names {
    /// each area's name and its levels' names, in the order of the worlds
    areas: Vec<(String, Vec<String>)>,
    /// Hytopia's places, by course number
    town: Vec<(u32, String)>,
    outfits: Vec<String>,
}

fn texts(bytes: &[u8]) -> Option<Vec<(String, String)>> {
    let msbt = lms::Msbt::read(bytes)?;
    Some((0..msbt.len()).map(|index| (msbt.label(index).unwrap_or("").to_owned(), msbt.text(index).map(lms::plain).unwrap_or_default())).collect())
}

impl Names {
    pub fn read(title: &zakuro::Title, language: usize) -> Result<Names, String> {
        let romfs = title.romfs.as_ref().ok_or("the game has no RomFS")?;
        let entry = romfs.lookup(ARCHIVE).map_err(|_| format!("no {ARCHIVE}"))?;
        let packed = title.read_romfs(&entry, 0, entry.data_size as usize).ok_or("its archive can't be read")?;
        let archive = yaz0::decompress(packed).and_then(|bytes| Sarc::read(&bytes)).ok_or("its archive is laid out another way")?;
        let folder = FOLDERS.get(language).copied().unwrap_or(FOLDERS[0]);
        let file = |name: &str| archive.find(&format!("{folder}/{name}")).and_then(|(_, bytes)| texts(bytes)).ok_or(format!("no {name}"));
        Ok(Names::from_texts(&file(AREAS)?, &file(PLACES)?, &file(OUTFITS)?))
    }

    /// from the messages, each its label and text
    fn from_texts(areas: &[(String, String)], places: &[(String, String)], outfits: &[(String, String)]) -> Names {
        let areas = areas
            .iter()
            .filter_map(|(label, name)| {
                let word = label.strip_prefix(AREA_LABEL)?;
                let levels = places
                    .iter()
                    .filter(|(label, _)| label.get(..word.len()).is_some_and(|start| start.eq_ignore_ascii_case(word)))
                    .map(|(_, name)| name.clone())
                    .collect();
                Some((name.clone(), levels))
            })
            .collect();
        let town = TOWN.iter().filter_map(|&(course, label)| Some((course, places.iter().find(|(place, _)| place == label)?.1.clone()))).collect();
        Names { areas, town, outfits: outfits.iter().map(|(_, name)| name.clone()).collect() }
    }

    /// a Drablands area's name, by world from 1
    pub fn area(&self, world: u32) -> Option<&str> {
        let (name, _) = self.areas.get(usize::try_from(world).ok()?.checked_sub(1)?)?;
        Some(name).filter(|name| !name.is_empty()).map(String::as_str)
    }

    /// a level's name, by world from 1 and level from 0
    pub fn level(&self, world: u32, level: u32) -> Option<&str> {
        let (_, levels) = self.areas.get(usize::try_from(world).ok()?.checked_sub(1)?)?;
        levels.get(usize::try_from(level).ok()?).filter(|name| !name.is_empty()).map(String::as_str)
    }

    /// a place in Hytopia, by its course
    pub fn town(&self, course: u32) -> Option<&str> {
        self.town.iter().find(|(number, _)| *number == course).map(|(_, name)| name.as_str()).filter(|name| !name.is_empty())
    }

    pub fn outfit(&self, number: usize) -> Option<&str> {
        self.outfits.get(number).filter(|name| !name.is_empty()).map(String::as_str)
    }
}

#[cfg(test)]
pub fn made_up() -> Names {
    let pairs = |pairs: &[(&str, &str)]| pairs.iter().map(|&(label, text)| (label.to_owned(), text.to_owned())).collect::<Vec<_>>();
    Names::from_texts(
        &pairs(&[("sys_field_moss", "Mossland"), ("sys_field_tide", "Tideland")]),
        &pairs(&[("StartVillage", "Townton"), ("StartCastle", "Keep"), ("MossOne", "Moss Hollow"), ("TideOne", "Tide Pool"), ("MossTwo", "Moss Peak"), ("XMossOne", "Not a level")]),
        &pairs(&[("sys_costume_a", "Plain Coat"), ("sys_costume_b", "")]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_go_w_the_area_whose_word_starts_their_label() {
        let names = made_up();
        assert_eq!(names.area(1), Some("Mossland"));
        assert_eq!(names.level(1, 0), Some("Moss Hollow"));
        assert_eq!(names.level(1, 1), Some("Moss Peak"));
        assert_eq!(names.level(1, 2), None);
        assert_eq!(names.level(2, 0), Some("Tide Pool"));
        assert_eq!(names.area(0), None);
        assert_eq!(names.area(3), None);
    }

    #[test]
    fn the_town_and_outfits_are_found_by_number() {
        let names = made_up();
        assert_eq!(names.town(1), Some("Keep"));
        assert_eq!(names.town(3), Some("Townton"));
        assert_eq!(names.town(4), None);
        assert_eq!(names.outfit(0), Some("Plain Coat"));
        assert_eq!(names.outfit(1), None, "an outfit w/o a name in the language has none");
    }
}
