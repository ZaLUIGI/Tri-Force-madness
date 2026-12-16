use std::collections::HashMap;

use sha2::{Digest, Sha256};

use super::feed::{self, Fetch, Needs};
use super::*;

const DOWNLOADS: &str = "https://github.com/ZaLUIGI/Tri-Force-madness/releases/download";

/// a release feed held in memory; a file it lacks fails as a request would w/ no connection
#[derive(Default)]
struct Feed {
    files: HashMap<String, Vec<u8>>,
}

impl Fetch for Feed {
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        assert!(feed::on_github(url), "{url} isn't on GitHub");
        let file = self.files.get(url).ok_or("no connection")?;
        if file.len() as u64 > limit {
            return Err("too big".into());
        }
        Ok(file.clone())
    }
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// a feed whose newest release is version, its zip holding program, w/ its library needs when given
fn release(version: &str, program: &[u8], needs: Option<&Needs>) -> Feed {
    let zip_name = format!("Tri-Force-Madness-{version}{}", feed::ZIP_END);
    let zip = zip::make(&[("LICENSE", b"MIT"), (feed::EXE, program)]);
    let mut sums = format!("{}  {zip_name}\n", hex(&zip));
    let url = |name: &str| format!("{DOWNLOADS}/v{version}/{name}");
    let mut assets = vec![
        serde_json::json!({ "name": zip_name, "browser_download_url": url(&zip_name), "size": zip.len() }),
        serde_json::json!({ "name": feed::SUMS, "browser_download_url": url(feed::SUMS), "size": 0 }),
    ];
    let mut files = HashMap::new();
    if let Some(needs) = needs {
        let text = needs.file();
        sums += &format!("{}  {}\n", hex(text.as_bytes()), feed::LIBRARY);
        assets.push(serde_json::json!({ "name": feed::LIBRARY, "browser_download_url": url(feed::LIBRARY), "size": text.len() }));
        files.insert(url(feed::LIBRARY), text.into_bytes());
    }
    let answer = serde_json::json!({ "tag_name": format!("v{version}"), "body": "Faster loading.\r\nFixed the shop.", "assets": assets });
    files.insert(feed::LATEST.to_owned(), answer.to_string().into_bytes());
    files.insert(url(&zip_name), zip);
    files.insert(url(feed::SUMS), sums.into_bytes());
    Feed { files }
}

fn bumped() -> String {
    let mut version = this_version();
    version.minor += 1;
    version.patch = 0;
    version.to_string()
}

fn temp_exe(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("tfm-update-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(feed::EXE);
    std::fs::write(&exe, b"the running program").unwrap();
    (dir, exe)
}

#[test]
fn a_newer_release_is_offered_and_put_in_place() {
    let feed = release(&bumped(), b"MZ the new program", Some(&Needs::this_build()));
    let found = newer(&feed).expect("a newer release");
    assert_eq!(found.version.to_string(), bumped());
    assert_eq!(found.notes, "Faster loading.\nFixed the shop.");
    assert!(!found.needs_recompile());
    let (dir, exe) = temp_exe("newer");
    install(&feed, &found, &exe).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"MZ the new program");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_same_or_an_older_version_finds_nothing() {
    assert!(newer(&release(env!("CARGO_PKG_VERSION"), b"MZ", None)).is_none());
    assert!(newer(&release("0.0.1", b"MZ", None)).is_none());
}

#[test]
fn a_zip_that_doesnt_match_its_checksum_changes_nothing() {
    let version = bumped();
    let mut feed = release(&version, b"MZ the new program", None);
    let found = newer(&feed).expect("a newer release");
    let zip_url = format!("{DOWNLOADS}/v{version}/Tri-Force-Madness-{version}{}", feed::ZIP_END);
    feed.files.insert(zip_url, zip::make(&[(feed::EXE, b"MZ something else")]));
    let (dir, exe) = temp_exe("mismatch");
    let error = install(&feed, &found, &exe).unwrap_err();
    assert!(error.contains("SHA-256"), "{error}");
    assert_eq!(std::fs::read(&exe).unwrap(), b"the running program");
    assert!(std::fs::read_dir(&dir).unwrap().count() == 1, "only the program is left");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_download_cut_short_changes_nothing() {
    let version = bumped();
    let mut feed = release(&version, b"MZ the new program", None);
    let found = newer(&feed).expect("a newer release");
    let zip_url = format!("{DOWNLOADS}/v{version}/Tri-Force-Madness-{version}{}", feed::ZIP_END);
    feed.files.remove(&zip_url);
    let (dir, exe) = temp_exe("cut");
    assert!(install(&feed, &found, &exe).is_err());
    assert_eq!(std::fs::read(&exe).unwrap(), b"the running program");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn offline_or_without_releases_finds_nothing_quietly() {
    assert!(newer(&Feed::default()).is_none());
    let mut no_zip = release(&bumped(), b"MZ", None);
    no_zip.files.insert(feed::LATEST.to_owned(), br#"{"tag_name":"v99.0.0","assets":[]}"#.to_vec());
    assert!(newer(&no_zip).is_none());
}

#[test]
fn a_release_whose_library_differs_says_to_recompile() {
    let needs = Needs { generation: zakuro::GENERATION + 1, ..Needs::this_build() };
    let found = newer(&release(&bumped(), b"MZ", Some(&needs))).expect("a newer release");
    assert!(found.needs_recompile());
}

#[test]
fn choices_read_back_what_they_wrote() {
    let choice = Choice { at_start: false, skipped: Some(Version::new(0, 3, 1)) };
    assert_eq!(Choice::parse(&choice.file()), choice);
    assert_eq!(Choice::parse(&Choice::default().file()), Choice::default());
}
