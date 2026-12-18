//! checks the project's releases for a newer Tri-Force-Madness and puts it in place of this one;
//! it changes the program alone, never the game, its files or its recompiled library;
//! the choices live in updates.txt in the data folder, set from the Settings window or by hand

mod feed;
mod swap;
mod zip;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use semver::Version;
use zakuro::egui::{self, RichText};
use zakuro::{BottomScreen, InputState, System};

pub use feed::Needs;
use feed::{Fetch, Release};

use crate::plate;

const FILE: &str = "updates.txt";
/// the plate's words in each language, in the order of romfs::LANGUAGES
const OFFER: [&str; 3] = ["Update", "Mise à jour", "Actualizar"];
const BUSY: [&str; 3] = ["Updating...", "Mise à jour...", "Actualizando..."];
/// the plate's right edge and top, in the corner across from the help button
const PLATE_CORNER: [f32; 2] = [300.0, 14.0];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub at_start: bool,
    /// a version the player said to skip, the start-up check passes over it
    pub skipped: Option<Version>,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice { at_start: true, skipped: None }
    }
}

impl Choice {
    pub fn parse(text: &str) -> Choice {
        let mut choice = Choice::default();
        for line in text.lines().map(|line| line.split('#').next().unwrap_or("").trim()) {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "check at start" => choice.at_start = value != "off",
                "skip" => choice.skipped = Version::parse(value).ok(),
                _ => {}
            }
        }
        choice
    }

    pub fn file(&self) -> String {
        format!(
            "# Tri-Force-Madness's updates, also set from the Settings window\n\
             # check at start: on looks for a newer version on GitHub each time the program starts; off only when asked\n\
             check at start = {}\n\
             # skip: a version not to be offered at start\n\
             skip = {}\n",
            if self.at_start { "on" } else { "off" },
            self.skipped.as_ref().map(Version::to_string).unwrap_or_default(),
        )
    }
}

enum State {
    Idle,
    /// asked says the player asked, and hears even of finding nothing
    Checking { asked: bool, answer: Receiver<Option<Release>> },
    NothingFound,
    Offered(Release),
    Downloading(Version, Receiver<Result<(), String>>),
    /// problem says why restarting failed
    Installed { version: Version, problem: Option<String> },
    Failed(String),
}

pub struct Updater {
    file: Option<PathBuf>,
    choice: Choice,
    /// the running program, taken before an update moves it aside
    exe: Option<PathBuf>,
    started: bool,
    state: State,
    plate: plate::Plate,
    /// the plate's pieces couldn't be read, so the window offers the update instead
    no_plate: bool,
    /// the game is at its title, before a save is open
    at_title: bool,
    language: usize,
    /// the update was asked for from the plate, so it restarts the program once in place
    restart: bool,
}

impl Default for Updater {
    fn default() -> Updater {
        Updater {
            file: None,
            choice: Choice::default(),
            exe: None,
            started: false,
            state: State::Idle,
            plate: plate::Plate::new(true, PLATE_CORNER),
            no_plate: false,
            at_title: false,
            language: 0,
            restart: false,
        }
    }
}

fn this_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("the crate's version is a version")
}

/// the newest release when it's newer than this build, finding nothing for any failure, as w/ no releases yet or no way to reach them
fn newer(fetch: &dyn Fetch) -> Option<Release> {
    feed::check(fetch, &this_version()).unwrap_or_else(|error| {
        log::info!("no update found, {error}");
        None
    })
}

/// fetches and checks the release's program and puts it in place of exe
fn install(fetch: &dyn Fetch, release: &Release, exe: &Path) -> Result<(), String> {
    let program = feed::download(fetch, release)?;
    swap::install(exe, &program)
}

impl Updater {
    fn start(&mut self, data_dir: Option<&Path>) {
        self.started = true;
        self.exe = std::env::current_exe().ok();
        if let Some(exe) = &self.exe {
            swap::tidy(exe);
        }
        self.file = data_dir.map(|dir| dir.join(FILE));
        if let Some(file) = &self.file {
            match std::fs::read_to_string(file) {
                Ok(text) => self.choice = Choice::parse(&text),
                Err(_) => drop(std::fs::write(file, self.choice.file())),
            }
        }
        if self.choice.at_start {
            self.check(false);
        }
    }

    fn check(&mut self, asked: bool) {
        let (send, answer) = channel();
        std::thread::spawn(move || {
            let _ = send.send(newer(&feed::Https::new()));
        });
        self.state = State::Checking { asked, answer };
    }

    fn update(&mut self, release: Release, restart: bool) {
        self.restart = restart;
        let Some(exe) = self.exe.clone() else {
            self.state = State::Failed("couldn't tell where the program is".into());
            return;
        };
        let (send, answer) = channel();
        let version = release.version.clone();
        std::thread::spawn(move || {
            let _ = send.send(install(&feed::Https::new(), &release, &exe));
        });
        self.state = State::Downloading(version, answer);
    }

    fn save(&mut self, choice: Choice) {
        if let Some(file) = &self.file {
            if let Err(error) = std::fs::write(file, choice.file()) {
                log::warn!("couldn't save {}, {error}", file.display());
            }
        }
        self.choice = choice;
    }

    fn poll(&mut self) {
        self.state = match std::mem::replace(&mut self.state, State::Idle) {
            State::Checking { asked, answer } => match answer.try_recv() {
                Ok(Some(release)) if asked || self.choice.skipped.as_ref() != Some(&release.version) => State::Offered(release),
                Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) if asked => State::NothingFound,
                Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => State::Idle,
                Err(std::sync::mpsc::TryRecvError::Empty) => State::Checking { asked, answer },
            },
            State::Downloading(version, answer) => match answer.try_recv() {
                Ok(Ok(())) => {
                    // the plate's update starts right away while still at the title, where no save is open to lose
                    let restarted = (self.restart && self.at_title).then(|| self.exe.as_deref().map(swap::restart));
                    State::Installed { version, problem: restarted.flatten() }
                }
                Ok(Err(error)) => State::Failed(error),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => State::Failed("the download stopped".into()),
                Err(std::sync::mpsc::TryRecvError::Empty) => State::Downloading(version, answer),
            },
            state => state,
        };
    }

    /// once a frame, w/ or w/o a game, the update's window when there's one to show
    pub fn windows(&mut self, ctx: &egui::Context, data_dir: Option<&Path>, playing: bool) {
        if !self.started {
            self.start(data_dir);
        }
        if !playing {
            self.at_title = false;
        }
        self.poll();
        if matches!(self.state, State::Checking { .. } | State::Downloading(..)) {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        let mut next = None;
        let mut open = true;
        let window = egui::Window::new("Update").id(egui::Id::new("tfm update")).collapsible(false).resizable(false).default_width(420.0);
        let plate = self.plate_up();
        match &self.state {
            State::Offered(_) | State::Downloading(..) if plate => {}
            State::Offered(release) => {
                window.open(&mut open).show(ctx, |ui| next = offer(ui, release));
                if !open {
                    next = Some(Answer::Later);
                }
            }
            State::Downloading(version, _) => {
                window.show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(format!("Downloading Tri-Force-Madness {version}…"));
                    });
                });
            }
            State::Installed { version, problem } => {
                window.open(&mut open).show(ctx, |ui| next = installed(ui, version, problem.as_deref(), playing));
                if !open {
                    next = Some(Answer::Later);
                }
            }
            State::Failed(error) => {
                window.open(&mut open).show(ctx, |ui| {
                    ui.label(format!("The update couldn't be finished: {error}."));
                    ui.label(RichText::new("Nothing was changed, this version stays as it is.").weak());
                    if ui.button("Close").clicked() {
                        next = Some(Answer::Later);
                    }
                });
                if !open {
                    next = Some(Answer::Later);
                }
            }
            State::Idle | State::Checking { .. } | State::NothingFound => {}
        }
        match next {
            Some(Answer::Update) => {
                if let State::Offered(release) = std::mem::replace(&mut self.state, State::Idle) {
                    self.update(release, false);
                }
            }
            Some(Answer::Skip) => {
                if let State::Offered(release) = std::mem::replace(&mut self.state, State::Idle) {
                    self.save(Choice { skipped: Some(release.version), ..self.choice.clone() });
                }
            }
            Some(Answer::Restart) => {
                if let (Some(exe), State::Installed { problem, .. }) = (&self.exe, &mut self.state) {
                    *problem = Some(swap::restart(exe));
                }
            }
            Some(Answer::Later) => self.state = State::Idle,
            None => {}
        }
    }

    /// the plate offers the update at the title while it has its pieces;
    /// an update that needs the game recompiled keeps the window, which says how
    pub fn plate_up(&self) -> bool {
        let offered = match &self.state {
            State::Offered(release) => !release.needs_recompile(),
            State::Downloading(..) => self.restart,
            _ => false,
        };
        offered && self.at_title && self.plate.has_pieces()
    }

    /// once a frame while a game runs: whether it's at the title, and the plate's pieces once there's an update to offer there
    pub fn look(&mut self, system: &mut System) {
        let mut game = [0; 4];
        system.memory.read_bytes(crate::sync_check::GAME, &mut game);
        let at_title = u32::from_le_bytes(game) == 0;
        // going on into the game passes the offer by, as Later does
        if !at_title && self.plate_up() && matches!(self.state, State::Offered(_)) {
            self.state = State::Idle;
        }
        self.at_title = at_title;
        self.language = crate::materials::language(system.config.language);
        if at_title && matches!(self.state, State::Offered(_)) && !self.plate.has_pieces() && !self.no_plate {
            match system.title.as_ref().ok_or("no game".to_owned()).and_then(plate::read) {
                Ok(pieces) => self.plate.give(pieces),
                Err(reason) => {
                    log::warn!("the update's plate can't be drawn: {reason}");
                    self.no_plate = true;
                }
            }
        }
    }

    /// a touch on the plate starts the update; it and the rest of that touch never reach the game
    pub fn input(&mut self, mut input: InputState) -> InputState {
        if !self.plate_up() {
            self.plate.hide();
        }
        if self.plate.input(&mut input) {
            if let State::Offered(release) = std::mem::replace(&mut self.state, State::Idle) {
                self.update(release, true);
            }
        }
        input
    }

    pub fn bottom_screen(&mut self, ctx: &egui::Context, screen: &BottomScreen) {
        if self.plate_up() {
            let words = if matches!(self.state, State::Downloading(..)) { BUSY } else { OFFER };
            self.plate.draw(ctx, screen, words[self.language.min(2)]);
        }
    }

    /// the program's part of the Settings window
    pub fn settings(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Updates");
        let mut choice = self.choice.clone();
        ui.checkbox(&mut choice.at_start, "Look for a newer Tri-Force-Madness at start");
        if choice != self.choice {
            self.save(choice);
        }
        ui.horizontal(|ui| {
            let busy = matches!(self.state, State::Checking { .. } | State::Downloading(..));
            if ui.add_enabled(!busy, egui::Button::new("Check now")).clicked() {
                self.check(true);
            }
            match self.state {
                State::Checking { asked: true, .. } => {
                    ui.spinner();
                }
                State::NothingFound => {
                    ui.label("No update found.");
                }
                _ => {}
            }
        });
        ui.label(RichText::new(format!("This is version {}. Updates change the program alone; the game stays as you recompiled it.", this_version())).weak());
    }
}

enum Answer {
    Update,
    Later,
    Skip,
    Restart,
}

fn offer(ui: &mut egui::Ui, release: &Release) -> Option<Answer> {
    let mut answer = None;
    ui.label(RichText::new(format!("Tri-Force-Madness {} is out", release.version)).strong());
    ui.label(RichText::new(format!("This is version {}.", this_version())).weak());
    if !release.notes.trim().is_empty() {
        ui.add_space(4.0);
        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| ui.label(release.notes.trim()));
    }
    if release.needs_recompile() {
        ui.add_space(4.0);
        ui.label(
            "This version changes what the game's recompiled code needs. Once it has restarted, recompile the game with \
             Recompile outdated in the game list, which takes around ten minutes.",
        );
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Update").clicked() {
            answer = Some(Answer::Update);
        }
        if ui.button("Later").clicked() {
            answer = Some(Answer::Later);
        }
        if ui.button("Skip this version").clicked() {
            answer = Some(Answer::Skip);
        }
    });
    answer
}

fn installed(ui: &mut egui::Ui, version: &Version, problem: Option<&str>, playing: bool) -> Option<Answer> {
    let mut answer = None;
    ui.label(format!("Tri-Force-Madness {version} is in place. It starts the next time the program does."));
    if let Some(problem) = problem {
        ui.label(RichText::new(problem).weak());
    }
    ui.horizontal(|ui| {
        let restart = ui.add_enabled(!playing, egui::Button::new("Restart now"));
        if restart.on_disabled_hover_text("Close the game first, so nothing it hasn't saved is lost.").clicked() {
            answer = Some(Answer::Restart);
        }
        if ui.button("Later").clicked() {
            answer = Some(Answer::Later);
        }
    });
    answer
}

#[cfg(test)]
mod tests;
