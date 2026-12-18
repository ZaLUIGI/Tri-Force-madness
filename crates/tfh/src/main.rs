mod art;
mod autosave;
mod bch;
mod byml;
mod colours;
mod discord;
mod doors;
mod gate;
mod lms;
mod materials;
mod name;
mod outfit;
mod pace;
mod palette;
mod plate;
mod quill;
mod romfs;
mod sage;
mod sage_colour;
mod sage_rooms;
mod sarc;
mod shop;
mod shop_talk;
mod sync_check;
mod talk;
mod team_code;
mod title;
mod touch;
mod travel;
mod update;
mod wide;
mod yaz0;

/// the game's title, and the C recompiled into its library, see overrides/
const PROGRAM_ID: u64 = 0x0004_0000_0017_6F00;

const OVERRIDES: &[(&str, &str)] = &[("travel.c", include_str!("../overrides/travel.c")), ("autosave.c", include_str!("../overrides/autosave.c"))];

fn overrides() -> zakuro::Overrides {
    zakuro::Overrides { program_id: PROGRAM_ID, files: OVERRIDES }
}

/// what this program adds to Zakuro while the game runs
#[derive(Default)]
struct Game {
    heroes: colours::Heroes,
    pace: pace::Pace,
    doors: doors::Doors,
    autosave: autosave::Autosave,
    quill: quill::Quill,
    /// what to tell the player when a stage door's state gets saved
    door_saved: Option<String>,
    /// the game waits for a touch
    touch: bool,
    wide: wide::Wide,
    materials: materials::Materials,
    name: name::Name,
    travel: travel::Travel,
    gate: gate::Gate,
    shop: shop::Shop,
    palette: palette::Palette,
    shop_talk: shop_talk::ShopTalk,
    sage_colour: sage_colour::SageColour,
    team_code: team_code::TeamCode,
    sync_check: sync_check::SyncCheck,
    try_on: outfit::TryOn,
    update: update::Updater,
    /// the palette couldn't be drawn, so the page opens in its place
    open_page: bool,
    /// each player's ping while in a room, for the corner
    pings: Option<String>,
    discord: discord::Discord,
    /// what the room was last told, the hero colours and the materials in one note
    noted: Option<String>,
}

/// the room's players in the order they joined, each w/ their ping
fn pings(system: &zakuro::System) -> Option<String> {
    let room = system.room.as_ref().filter(|room| room.open())?;
    if room.away() {
        return Some("Lost the room, getting back…".to_owned());
    }
    let mut members = room.members();
    members.sort_by_key(|member| member.mac);
    let shown: Vec<String> = members
        .iter()
        .map(|member| match (member.away, member.ping) {
            (true, _) => format!("{} getting back…", member.nickname),
            (false, Some(ping)) => format!("{} {ping} ms", member.nickname),
            (false, None) => member.nickname.clone(),
        })
        .collect();
    (shown.len() > 1).then(|| shown.join(" · "))
}

impl Game {
    /// a player has one note in a room, so the parts go out together, and only when one changes
    fn note(&mut self, system: &zakuro::System) {
        let Some(room) = system.room.as_ref().filter(|room| room.open()) else {
            self.noted = None;
            return;
        };
        // the game makes its network's host green, the next to join blue, then red
        let team = zakuro::own_node(system).map(|node| node as usize - 1).filter(|&slot| slot < colours::SLOTS.len());
        let parts = [Some(self.heroes.note(team)), self.materials.note()];
        let note = parts.into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(";");
        if self.noted.as_ref() != Some(&note) {
            room.note(&note);
            self.noted = Some(note);
        }
    }
}

impl zakuro::GameOverlay for Game {
    fn frame(&mut self, memory: &mut zakuro::Memory) -> zakuro::OverlayText {
        self.pace.look(memory);
        self.team_code.look(memory);
        self.touch = touch::wanted(memory);
        self.wide.look(memory);
        self.discord.look(memory);
        self.sync_check.look(memory);
        let wanted = self.pace.door_states();
        self.door_saved = self.doors.look(memory, wanted).or(self.door_saved.take());
        let renamed = self.name.look(memory, self.travel.free(), self.travel.crest() && !self.palette.is_open());
        if renamed.is_some() {
            self.autosave.owe();
        }
        // a new name is saved even w/ saving by itself off, but never in a room
        let wanted = self.pace.autosave() || self.autosave.owed() && self.travel.free();
        let writing = self.autosave.look(memory, wanted);
        self.quill.look(writing);
        if let Some(place) = self.gate.look(memory) {
            self.travel.pick(place);
        }
        if let Some(language) = self.shop.look(memory) {
            self.palette.stock(outfit::names(memory), true, self.travel.free());
            self.heroes.dress(0);
            self.palette.open(language, self.heroes.dressed(), outfit::worn(memory));
            // her lines are hers alone, so in a room the palette's own line stays
            if self.travel.free() {
                self.shop_talk.begin(memory);
            }
        }
        // trying an outfit on takes the hero to the shop, so at the castle the palette shows only the colours
        if let Some(language) = self.sage_colour.look(memory) {
            self.palette.stock(outfit::names(memory), false, false);
            self.heroes.dress(if self.travel.free() { sage_colour::steered(memory) } else { 0 });
            self.palette.open(language, self.heroes.dressed(), outfit::worn(memory));
        }
        let farewell = self.palette.farewell();
        self.shop_talk.follow(memory, self.palette.topic(), farewell);
        if let Some(number) = self.palette.tried_on() {
            self.try_on.ask(number);
            self.travel.pick(travel::FITTING_ROOM);
        }
        let travelled = self.travel.look(memory);
        if travelled.is_some() {
            self.try_on.cancel();
        }
        if self.travel.taken() {
            self.try_on.start(memory);
        }
        self.try_on.look(memory);
        let notice = renamed.or(self.name.notice()).or(travelled).or(self.materials.look(memory)).or(self.discord.notice()).or(self.sync_check.notice());
        zakuro::OverlayText { corner: self.pings.clone(), notice }
    }

    fn console(&mut self, system: &mut zakuro::System) {
        if !self.palette.load(system) {
            self.open_page = true;
        }
        self.heroes.update(system);
        self.pace.update(system);
        self.sync_check.update(system);
        self.quill.load(system);
        self.materials.update(system);
        self.name.update(system);
        self.note(system);
        self.travel.update(system);
        self.team_code.update(system);
        self.pings = pings(system);
        self.discord.update(system, self.heroes.worn());
        self.update.look(system);
    }

    fn input(&mut self, memory: &mut zakuro::Memory, input: zakuro::InputState) -> zakuro::InputState {
        let input = self.name.input(self.team_code.input(self.update.input(input)));
        let given = match self.palette.input(&mut self.heroes, input) {
            Some(taken) => taken,
            None => self.pace.input(memory, input),
        };
        self.shop_talk.press(given)
    }

    fn turbo(&self) -> bool {
        self.pace.turbo()
    }

    fn auto_save(&mut self) -> Option<String> {
        self.door_saved.take()
    }

    fn top_width(&mut self, width: f32) {
        self.wide.set(width);
    }

    fn wants_bottom_screen(&self) -> bool {
        self.touch || self.palette.is_open() || self.team_code.typing() || self.update.plate_up() || self.name.typing()
    }

    fn bottom_screen(&mut self, ctx: &zakuro::egui::Context, screen: &zakuro::BottomScreen) {
        self.palette.draw(ctx, screen);
        self.team_code.draw_box(ctx, screen);
        self.update.bottom_screen(ctx, screen);
        self.name.bottom_screen(ctx, screen);
    }

    fn top_screen(&mut self, ctx: &zakuro::egui::Context, screen: &zakuro::TopScreen) {
        self.quill.draw(ctx, screen);
        self.team_code.draw_code(ctx, screen);
    }

    fn menu_name(&self) -> Option<&str> {
        Some("Tri-Force-Madness")
    }

    fn menu(&mut self, ctx: &zakuro::egui::Context, open: &mut bool) {
        zakuro::egui::Window::new("Tri-Force-Madness").open(open).collapsible(false).resizable(false).show(ctx, |ui| {
            self.name.page(ui, self.travel.free());
            ui.separator();
            self.heroes.page(ui);
            ui.separator();
            self.pace.page(ui);

            ui.separator();
            self.materials.page(ui);
            ui.separator();
            self.discord.page(ui);
            self.team_code.page(ui);
            self.sync_check.page(ui);
        });
    }

    fn open_menu(&mut self) -> bool {
        std::mem::take(&mut self.open_page)
    }

    fn build(&self) -> Option<String> {
        Some(format!("Tri-Force-Madness {}", env!("CARGO_PKG_VERSION")))
    }

    /// the hero's name, so teammates know a player by the same name in the room as over their hero
    fn nickname(&self) -> Option<String> {
        self.name.shown().map(str::to_owned)
    }

    fn romfs_files(&self) -> Option<fn(&zakuro::Title) -> Vec<(String, Vec<u8>)>> {
        Some(romfs::files)
    }

    fn overrides(&self) -> Option<zakuro::Overrides> {
        Some(overrides())
    }

    fn game_file(&mut self, path: &std::path::Path) {
        self.discord.game_file(path);
    }

    fn room_failed(&mut self, reason: &str) {
        self.name.room_failed(reason);
    }

    fn room_joined(&mut self, invite: Option<zakuro::RoomInvite>) {
        self.team_code.room_joined(invite.as_ref());
        self.discord.room_joined(invite);
    }

    fn join_room(&mut self) -> Option<zakuro::RoomInvite> {
        self.discord.join_room()
    }

    fn windows(&mut self, ctx: &zakuro::egui::Context, data_dir: Option<&std::path::Path>, playing: bool) {
        self.update.windows(ctx, data_dir, playing);
    }

    fn settings(&mut self, ui: &mut zakuro::egui::Ui) {
        self.update.settings(ui);
    }
}

fn main() {
    // the release job writes this beside the zip, for the updater to tell when a new build needs the game recompiled
    if std::env::args().nth(1).as_deref() == Some("--library-needs") {
        print!("{}", update::Needs::this_build().file());
        return;
    }
    zakuro::run_with(None, Some(Box::new(Game::default())));
}
