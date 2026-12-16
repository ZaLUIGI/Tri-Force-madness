//! the project's releases on GitHub: which one is newest, what its game library needs, and its program,
//! fetched over HTTPS from GitHub alone and checked against the release's SHA-256 file

use std::collections::HashMap;
use std::time::Duration;

use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// the newest release, as GitHub's API gives it
pub const LATEST: &str = "https://api.github.com/repos/ZaLUIGI/Tri-Force-madness/releases/latest";
/// the end of the name of the release's zip for this program
pub const ZIP_END: &str = "-windows-x64.zip";
/// each of the release's files w/ its SHA-256, as sha256sum writes them
pub const SUMS: &str = "SHA256SUMS.txt";
/// what the release's game library needs, see Needs
pub const LIBRARY: &str = "library.txt";
/// the program inside the zip
pub const EXE: &str = "Tri-Force-Madness.exe";

/// where a request or any of its redirects may go: GitHub's API, its pages, and where it keeps release files
const HOSTS: [&str; 4] = ["api.github.com", "github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];
const REDIRECTS: usize = 5;
/// the API's answer and the small text files are far under this
const SMALL: u64 = 1 << 20;
/// the same for everyone, so a request says nothing about who sent it
const AGENT: &str = "Tri-Force-Madness";

/// gets a whole file, failing past limit bytes
pub trait Fetch {
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>, String>;
}

/// what a program's recompiled game library has to be built with: 3dsrecomp's generation and the mark of its own C
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Needs {
    pub generation: u32,
    pub overrides: String,
}

impl Needs {
    pub fn this_build() -> Needs {
        Needs { generation: zakuro::GENERATION, overrides: crate::overrides().mark() }
    }

    pub fn parse(text: &str) -> Option<Needs> {
        let (mut generation, mut overrides) = (None, None);
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            match key.trim() {
                "generation" => generation = value.trim().parse().ok(),
                "overrides" => overrides = Some(value.trim().to_owned()),
                _ => {}
            }
        }
        Some(Needs { generation: generation?, overrides: overrides? })
    }

    pub fn file(&self) -> String {
        format!("generation = {}\noverrides = {}\n", self.generation, self.overrides)
    }
}

#[derive(Debug, Clone)]
struct Asset {
    name: String,
    url: String,
    size: u64,
}

/// a release newer than this build
#[derive(Debug, Clone)]
pub struct Release {
    pub version: Version,
    pub notes: String,
    /// what its game library needs, when it says
    pub needs: Option<Needs>,
    zip: Asset,
    /// each file's SHA-256 in hex, by name
    sums: HashMap<String, String>,
}

impl Release {
    /// its game library has to be built otherwise than this build's
    pub fn needs_recompile(&self) -> bool {
        self.needs.as_ref().is_some_and(|needs| *needs != Needs::this_build())
    }
}

/// the newest release, when it's newer than current
pub fn check(fetch: &dyn Fetch, current: &Version) -> Result<Option<Release>, String> {
    let answer: Value = serde_json::from_slice(&fetch.get(LATEST, SMALL)?).map_err(|error| format!("GitHub's answer didn't read, {error}"))?;
    let tag = answer["tag_name"].as_str().ok_or("the release has no tag")?;
    let version = Version::parse(tag.trim_start_matches('v')).map_err(|error| format!("the release's tag {tag} isn't a version, {error}"))?;
    if version <= *current {
        return Ok(None);
    }
    let assets: Vec<Asset> = answer["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|asset| {
            Some(Asset {
                name: asset["name"].as_str()?.to_owned(),
                url: asset["browser_download_url"].as_str()?.to_owned(),
                size: asset["size"].as_u64()?,
            })
        })
        .collect();
    let named = |wanted: &dyn Fn(&str) -> bool| assets.iter().find(|asset| wanted(&asset.name)).cloned();
    let zip = named(&|name| name.ends_with(ZIP_END)).ok_or("the release has no zip for Windows")?;
    let sums_file = named(&|name| name == SUMS).ok_or("the release has no SHA-256 file")?;
    let sums = sums(&fetch.get(&sums_file.url, SMALL)?);
    let needs = match named(&|name| name == LIBRARY) {
        Some(library) => {
            let text = fetch.get(&library.url, SMALL)?;
            verify(&sums, LIBRARY, &text)?;
            Needs::parse(&String::from_utf8_lossy(&text))
        }
        None => None,
    };
    let notes = answer["body"].as_str().unwrap_or_default().replace("\r\n", "\n");
    Ok(Some(Release { version, notes, needs, zip, sums }))
}

/// the release's program, out of its zip once the zip matches its SHA-256
pub fn download(fetch: &dyn Fetch, release: &Release) -> Result<Vec<u8>, String> {
    let zip = fetch.get(&release.zip.url, release.zip.size)?;
    verify(&release.sums, &release.zip.name, &zip)?;
    super::zip::read(&zip, EXE)
}

/// a SHA-256 file's lines, a hash then the file's name, maybe marked binary w/ a star
fn sums(text: &[u8]) -> HashMap<String, String> {
    String::from_utf8_lossy(text)
        .lines()
        .filter_map(|line| {
            let (hash, name) = line.trim().split_once(char::is_whitespace)?;
            Some((name.trim().trim_start_matches('*').to_owned(), hash.to_ascii_lowercase()))
        })
        .collect()
}

fn verify(sums: &HashMap<String, String>, name: &str, bytes: &[u8]) -> Result<(), String> {
    let wanted = sums.get(name).ok_or_else(|| format!("the SHA-256 file doesn't list {name}"))?;
    let hash: String = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    if hash == *wanted {
        Ok(())
    } else {
        Err(format!("{name} didn't match its SHA-256, it may have been cut short or changed"))
    }
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

/// https and one of GitHub's own hosts, nothing else
pub fn on_github(url: &str) -> bool {
    url.starts_with("https://") && HOSTS.iter().any(|allowed| host(url).eq_ignore_ascii_case(allowed))
}

/// the real thing, Windows' own TLS, following redirects by hand so each one is checked
pub struct Https {
    agent: ureq::Agent,
}

impl Https {
    pub fn new() -> Https {
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(AGENT)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(20)))
            .build();
        Https { agent: config.into() }
    }
}

impl Fetch for Https {
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        let mut url = url.to_owned();
        for _ in 0..=REDIRECTS {
            if !on_github(&url) {
                return Err(format!("{} isn't on GitHub over HTTPS", host(&url)));
            }
            let mut request = self.agent.get(&url);
            if url.starts_with("https://api.github.com/") {
                request = request.header("Accept", "application/vnd.github+json");
            }
            let mut response = request.call().map_err(|error| format!("{}: {error}", host(&url)))?;
            let status = response.status();
            if status.is_redirection() {
                let to = response.headers().get("location").and_then(|to| to.to_str().ok()).ok_or_else(|| format!("{} redirected nowhere", host(&url)))?;
                url = to.to_owned();
                continue;
            }
            if !status.is_success() {
                return Err(format!("{} answered {status}", host(&url)));
            }
            return response.body_mut().with_config().limit(limit).read_to_vec().map_err(|error| format!("{}: {error}", host(&url)));
        }
        Err("too many redirects".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_on_github_is_fetched() {
        assert!(on_github(LATEST));
        assert!(on_github("https://github.com/ZaLUIGI/Tri-Force-madness/releases/download/v0.2.0/x.zip"));
        assert!(on_github("https://release-assets.githubusercontent.com/github-production-release-asset/1?sp=r"));
        assert!(!on_github("http://github.com/ZaLUIGI/Tri-Force-madness"));
        assert!(!on_github("https://github.com.example.net/x"));
        assert!(!on_github("https://github.com@example.net/x"));
        assert!(!on_github("https://github.com:8443/x"));
        assert!(!on_github("https://example.net/github.com"));
    }

    #[test]
    fn sums_read_as_sha256sum_writes_them() {
        let sums = sums(b"ABCD  Tri-Force-Madness-0.2.0-windows-x64.zip\r\nef01 *library.txt\n\n");
        assert_eq!(sums.get("Tri-Force-Madness-0.2.0-windows-x64.zip").map(String::as_str), Some("abcd"));
        assert_eq!(sums.get(LIBRARY).map(String::as_str), Some("ef01"));
    }

    #[test]
    fn needs_read_back_what_they_wrote() {
        let needs = Needs { generation: 6, overrides: "0123456789abcdef".into() };
        assert_eq!(Needs::parse(&needs.file()), Some(needs));
        assert_eq!(Needs::parse("generation = 6\n"), None);
    }
}
