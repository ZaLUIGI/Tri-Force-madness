//! the game's files this program changes as the game loads, made from the player's own copy of them
//! and laid over them in memory, so the game's text never leaves their dump and nothing goes to their mods folder

use crate::{sarc::Sarc, yaz0};

/// each language's text archive, in the order a change gives its texts
pub const LANGUAGES: [&str; 3] = ["Archive/US/USen/LanguageGame.szs", "Archive/US/USfr/LanguageGame.szs", "Archive/US/USes/LanguageGame.szs"];
/// where every character's flow is
pub const FLOWS: &str = "Archive/US/RegionBoot.szs";

/// one character's text in every language, and their flow, as a change leaves them
pub struct Change {
    pub name: &'static str,
    /// the text's file name in each language's archive, then the flow's in the flows archive
    pub text: &'static str,
    pub texts: Vec<Vec<u8>>,
    pub flow: &'static str,
    pub flow_bytes: Vec<u8>,
}

/// a file in the game's RomFS
pub fn read<'a>(title: &'a zakuro::Title, path: &str) -> Result<&'a [u8], String> {
    let romfs = title.romfs.as_ref().ok_or("the game has no RomFS")?;
    let entry = romfs.lookup(path).map_err(|_| format!("no {path}"))?;
    title.read_romfs(&entry, 0, entry.data_size as usize).ok_or(format!("{path} can't be read"))
}

/// an archive in the game's RomFS, the name of the file in it ending w/ suffix, and that file
pub fn open(title: &zakuro::Title, path: &str, suffix: &str) -> Result<(Sarc, String, Vec<u8>), String> {
    let packed = read(title, path)?;
    let archive = yaz0::decompress(packed).and_then(|bytes| Sarc::read(&bytes)).ok_or(format!("{path} isn't an archive"))?;
    let (name, file) = archive.find(suffix).ok_or(format!("{path} has no {suffix}"))?;
    let (name, file) = (name.to_owned(), file.to_vec());
    Ok((archive, name, file))
}

/// the archives w/ every change that could be made, one that couldn't is left out and the game keeps that character as made
pub fn files(title: &zakuro::Title) -> Vec<(String, Vec<u8>)> {
    let changes: Vec<Change> = [crate::shop::change(title), crate::gate::change(title), crate::sage::change(title), crate::sage::solo_change(title), crate::sage::local_change(title)]
        .into_iter()
        .filter_map(|change| change.map_err(|reason| log::warn!("left as made: {reason}")).ok())
        .collect();
    for change in &changes {
        log::info!("{} changed", change.name);
    }
    let mut files = lay(title, &changes).unwrap_or_else(|reason| {
        log::warn!("no changes, {reason}");
        Vec::new()
    });
    match crate::title::logo(title) {
        Ok(file) => files.push((crate::title::PICTURES.to_owned(), file)),
        Err(reason) => log::warn!("the title logo left as made: {reason}"),
    }
    match crate::title::layouts(title) {
        Ok(file) => files.push((crate::title::LAYOUTS.to_owned(), file)),
        Err(reason) => log::warn!("the title layout left as made: {reason}"),
    }
    files
}

fn lay(title: &zakuro::Title, changes: &[Change]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = Vec::new();
    for (language, path) in LANGUAGES.iter().enumerate().filter(|_| !changes.is_empty()) {
        let (mut archive, ..) = open(title, path, changes[0].text)?;
        for change in changes {
            let (name, _) = archive.find(change.text).ok_or(format!("{path} has no {}", change.text))?;
            let name = name.to_owned();
            archive.replace(&name, change.texts[language].clone());
        }
        files.push((path.to_string(), yaz0::store(&archive.bytes())));
    }
    // the flows and the title texts share one archive
    let (mut archive, ..) = open(title, FLOWS, crate::title::TEXTS[0])?;
    for change in changes {
        let (name, _) = archive.find(change.flow).ok_or(format!("{FLOWS} has no {}", change.flow))?;
        let name = name.to_owned();
        archive.replace(&name, change.flow_bytes.clone());
    }
    for path in crate::title::TEXTS {
        let text = archive.find(path).map(|(_, text)| crate::title::credited(text));
        match text {
            Some(Ok(text)) => {
                archive.replace(path, text);
            }
            Some(Err(reason)) => log::warn!("{path} left as made: {reason}"),
            None => log::warn!("{FLOWS} has no {path}"),
        }
    }
    for path in crate::sage::BOARDS {
        match archive.find(path).map(|(_, text)| crate::sage::online_board(text)) {
            Some(Ok(text)) => {
                archive.replace(path, text);
            }
            Some(Err(reason)) => log::warn!("{path} left as made: {reason}"),
            None => log::warn!("{FLOWS} has no {path}"),
        }
    }
    files.push((FLOWS.to_owned(), yaz0::store(&archive.bytes())));
    Ok(files)
}
