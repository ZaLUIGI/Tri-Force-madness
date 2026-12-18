//! the hero's colour picked on the bottom screen, which her line in the costume shop opens:
//! the shop catalog's own look, w/ the outfit the hero wears in each colour, chosen by touch or the buttons
//!
//! the pieces come from the player's dump as it opens, and the hero wears each colour while the cursor is on it
//!
//! the catalog's shirt button turns to the outfits, any of them whether the player has it or not, one at a time and large,
//! in the colour under the cursor; choosing one shows it in every colour, and on their own the hero can try it on (outfit::TryOn)

use zakuro::egui::{self, epaint::Vertex, Color32, Mesh, Pos2, Rect, TextureHandle, TextureId, TextureOptions};
use zakuro::{BottomScreen, InputState, PadState, System};

use crate::art::{self, Font, Picture};
use crate::colours::{Color, Heroes};
use crate::outfit::{self, Dressed};
use crate::shop_talk::Say;
use crate::{lms, romfs, sarc::Sarc, yaz0};

const LAYOUTS: &str = "Archive/Common/Lyt_Game.arc";
const FONT: &str = "MessageFont.bffnt";
/// the outfits' names by number, in the order of romfs::LANGUAGES
const OUTFIT_NAMES: [&str; 3] = ["USen/CostumeName.msbt", "USfr/CostumeName.msbt", "USes/CostumeName.msbt"];

/// each colour w/ its name in each language, in the order of romfs::LANGUAGES, none wears the team's
const COLOURS: [(Option<Color>, [&str; 3]); 16] = [
    (None, ["As made", "D'origine", "Original"]),
    (Some([0x3C, 0xA0, 0x3C]), ["Green", "Vert", "Verde"]),
    (Some([0x3C, 0x6E, 0xD2]), ["Blue", "Bleu", "Azul"]),
    (Some([0xD2, 0x3C, 0x3C]), ["Red", "Rouge", "Rojo"]),
    (Some([0x8C, 0x3C, 0xC8]), ["Purple", "Violet", "Morado"]),
    (Some([0xF0, 0xC8, 0x28]), ["Yellow", "Jaune", "Amarillo"]),
    (Some([0xF0, 0x82, 0x28]), ["Orange", "Orange", "Naranja"]),
    (Some([0xF0, 0x8C, 0xBE]), ["Pink", "Rose", "Rosa"]),
    (Some([0x5A, 0xB4, 0xF0]), ["Sky blue", "Bleu ciel", "Celeste"]),
    (Some([0x28, 0xA0, 0xA0]), ["Teal", "Turquoise", "Turquesa"]),
    (Some([0xA0, 0xDC, 0x3C]), ["Lime", "Vert pomme", "Lima"]),
    (Some([0x8C, 0x5A, 0x32]), ["Brown", "Marron", "Marrón"]),
    (Some([0xE6, 0xE6, 0xE6]), ["White", "Blanc", "Blanco"]),
    (Some([0x82, 0x82, 0x82]), ["Grey", "Gris", "Gris"]),
    (Some([0x32, 0x32, 0x3C]), ["Black", "Noir", "Negro"]),
    (Some([0x28, 0x3C, 0x78]), ["Navy", "Marine", "Marino"]),
];
const PER_PAGE: usize = 8;

/// a colour's name in the palette, in the language, none for one it hasn't got
pub fn colour_name(color: Color, language: usize) -> Option<&'static str> {
    COLOURS.iter().find(|(known, _)| *known == Some(color)).and_then(|(_, names)| names.get(language).copied())
}
const PAGES: usize = COLOURS.len() / PER_PAGE;
const BACK: [&str; 3] = ["Back", "Retour", "Volver"];
const WEAR: [&str; 3] = ["Wear it", "Porter", "Llevarlo"];
const CHOOSE: [&str; 3] = ["Choose", "Choisir", "Elegir"];
const TRY_ON: [&str; 3] = ["Try it on", "L'essayer", "Probártelo"];

/// the slots' middles on the screen, four across in two rows, where the catalog has them
const COLUMNS: [f32; 4] = [73.0, 131.0, 189.0, 247.0];
const ROWS: [f32; 2] = [73.0, 160.0];
const SLOT: (f32, f32) = (58.0, 86.0);
const BACK_BUTTON: [f32; 4] = [0.0, 208.0, 64.0, 32.0];
const WEAR_BUTTON: [f32; 4] = [196.0, 208.0, 128.0, 32.0];
const LEFT_ARROW: [f32; 4] = [2.0, 84.0, 32.0, 64.0];
const RIGHT_ARROW: [f32; 4] = [286.0, 84.0, 32.0, 64.0];
/// the catalog's description button, top right, here for the outfits
const SHIRT_BUTTON: [f32; 4] = [256.0, 0.0, 64.0, 32.0];
/// the outfit tried on, the size of this many slots, in the middle of the shelf
const FITTING: f32 = 1.75;
const FITTING_TOP: f32 = 38.0;
/// the outfit's name across the top, where the catalog has it
const NAME_LINE: f32 = 24.0;
/// the slots' area between the curtains, where a turned page slides in, and how many seconds it takes
const SHELF: [f32; 4] = [40.0, 20.0, 280.0, 208.0];
const PAGE_TURN: f32 = 0.2;
/// button text: the catalog's brown on wood, and the colour's name in white w/ a dark edge
const INK: Color32 = Color32::from_rgb(70, 40, 10);
const NAME_EDGE: Color32 = Color32::from_rgb(50, 10, 20);
const TEXT_SIZE: f32 = 0.8;
const WHOLE: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
const MIRRORED: Rect = Rect::from_min_max(Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0));
/// the slot's frame is the left half of its picture
const HALF: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(29.0 / 32.0, 86.0 / 128.0));
const HALF_MIRRORED: Rect = Rect::from_min_max(Pos2::new(29.0 / 32.0, 0.0), Pos2::new(0.0, 86.0 / 128.0));

/// the pieces as read from the dump
struct Art {
    columns: Picture,
    valance: Picture,
    curtain: Picture,
    slot: Picture,
    cursor: Picture,
    back: Picture,
    wear: Picture,
    a_button: Picture,
    arrow: Picture,
    shirt: Picture,
    x_button: Picture,
    font: Font,
}

/// the pieces as egui textures, once drawn
struct Textures {
    columns: TextureHandle,
    valance: TextureHandle,
    curtain: TextureHandle,
    slot: TextureHandle,
    cursor: TextureHandle,
    back: TextureHandle,
    wear: TextureHandle,
    a_button: TextureHandle,
    arrow: TextureHandle,
    shirt: TextureHandle,
    x_button: TextureHandle,
    letters: TextureHandle,
    edges: TextureHandle,
}

/// while it shows
struct Shown {
    language: usize,
    /// which colour the cursor's on
    at: usize,
    /// what the hero wore as it opened, for Back
    before: Option<Color>,
    /// the outfit shown, by its file name
    outfit: String,
    view: View,
    pressed: PadState,
    touched: bool,
}

/// which of its pages shows
enum View {
    Colours,
    /// one outfit at a time, w/ the one the colours showed before, for Back
    Outfits { before: String },
}

/// what a press or a touch asks for
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Nothing,
    Close { keep: bool },
    /// the cursor onto a colour, forward when it went right or down
    Colour { at: usize, forward: bool },
    Outfits,
    /// back to the colours, keeping the outfit looked at or not
    Colours { keep: bool },
    /// the hero puts the outfit on
    TryOn,
    /// the next outfit along, or the one before
    Outfit(isize),
}

#[derive(Default)]
pub struct Palette {
    art: Option<Art>,
    textures: Option<Textures>,
    /// the outfit last shown, by the name it was asked for, and its pictures as textures once drawn
    dressed: Option<(String, Dressed)>,
    outfits: Vec<TextureHandle>,
    /// the slot's frame in each colour, for an outfit whose picture can't show it
    frames: Vec<TextureHandle>,
    shown: Option<Shown>,
    /// the game's outfits' file names by number, and their names in each language
    wardrobe: Vec<Option<String>>,
    outfit_names: Vec<Vec<String>>,
    /// the shirt button turns to the outfits
    offers_outfits: bool,
    /// the hero can try an outfit on, which takes the game travelling back into the shop
    can_try_on: bool,
    /// the outfit the hero asked to try on, by number
    tried_on: Option<usize>,
    /// how it last closed, for her to answer
    farewell: Option<Say>,
    /// pages turned, right counting up, so a page slides the way it was turned even going round
    turns: i32,
    /// closed, but the buttons that closed it are still down
    letting_go: bool,
}

impl Palette {
    /// opens it on the colour and outfit the hero wears
    pub fn open(&mut self, language: usize, worn: Option<Color>, outfit: Option<String>) {
        let at = COLOURS.iter().position(|(color, _)| *color == worn).unwrap_or(0);
        let outfit = outfit.unwrap_or_else(|| outfit::PLAIN.to_owned());
        self.turns += (at / PER_PAGE) as i32 - self.turns.rem_euclid(PAGES as i32);
        self.shown = Some(Shown { language, at, before: worn, outfit, view: View::Colours, pressed: PadState::all(), touched: true });
    }

    /// the game's outfits by number, whether the outfits page is offered, and whether the hero can try one on now
    pub fn stock(&mut self, wardrobe: Vec<Option<String>>, offers_outfits: bool, can_try_on: bool) {
        self.wardrobe = wardrobe;
        self.offers_outfits = offers_outfits;
        self.can_try_on = can_try_on;
    }

    /// the outfit the hero asked to try on as the palette closed, by number
    pub fn tried_on(&mut self) -> Option<usize> {
        self.tried_on.take()
    }

    /// what she talks about while it shows: the colour under the cursor, or the outfits
    pub fn topic(&self) -> Option<Say> {
        self.shown.as_ref().map(|shown| match shown.view {
            View::Colours => Say::Colour(shown.at),
            View::Outfits { .. } => Say::Outfits,
        })
    }

    /// how it closed, once
    pub fn farewell(&mut self) -> Option<Say> {
        self.farewell.take()
    }

    /// the numbers of the outfits on the outfits page, those the game names in the player's language
    fn catalog(&self, language: usize) -> Vec<usize> {
        if !self.offers_outfits {
            return Vec::new();
        }
        let names = self.outfit_names.get(language);
        let named = |number: usize| names.and_then(|names| names.get(number)).is_some_and(|name| !name.is_empty());
        (0..self.wardrobe.len()).filter(|&number| self.wardrobe[number].is_some() && named(number)).collect()
    }

    /// the outfit's number, by its file name
    fn number(&self, outfit: &str) -> Option<usize> {
        self.wardrobe.iter().position(|name| name.as_deref() == Some(outfit))
    }

    /// the outfit by steps along the outfits page from the one shown, going round
    fn outfit_along(&self, shown: &Shown, steps: isize) -> Option<String> {
        let catalog = self.catalog(shown.language);
        let place = self.number(&shown.outfit).and_then(|number| catalog.iter().position(|&listed| listed == number));
        let next = match place {
            Some(place) => (place as isize + steps).rem_euclid(catalog.len() as isize) as usize,
            None if steps < 0 => catalog.len().checked_sub(1)?,
            None => 0,
        };
        self.wardrobe[*catalog.get(next)?].clone()
    }

    pub fn is_open(&self) -> bool {
        self.shown.is_some()
    }

    /// reads the pieces the first time it opens, and the outfit's pictures when it opens on another, false when they can't be, closing it
    pub fn load(&mut self, system: &System) -> bool {
        let Some(shown) = &self.shown else { return true };
        if self.art.is_some() && self.dressed.as_ref().is_some_and(|(name, _)| *name == shown.outfit) {
            return true;
        }
        let colours: Vec<Option<Color>> = COLOURS.iter().map(|(color, _)| *color).collect();
        let dressed = system.title.as_ref().ok_or("no game".to_owned()).and_then(|title| {
            if self.art.is_none() {
                let (art, outfit_names) = read(title)?;
                self.art = Some(art);
                self.outfit_names = outfit_names;
            }
            outfit::dress(title, &shown.outfit, &colours)
        });
        match dressed {
            Ok(dressed) => {
                self.dressed = Some((shown.outfit.clone(), dressed));
                self.outfits.clear();
                true
            }
            Err(reason) => {
                log::warn!("the colour palette can't be drawn: {reason}");
                self.shown = None;
                false
            }
        }
    }

    /// takes the player's buttons and touches while it shows, none reach the game
    pub fn input(&mut self, heroes: &mut Heroes, input: InputState) -> Option<InputState> {
        let held = !input.buttons.is_empty() || input.touch.is_some();
        let nothing = InputState { buttons: PadState::empty(), circle_x: 0.0, circle_y: 0.0, c_stick_x: 0.0, c_stick_y: 0.0, touch: None, ..input };
        let Some(shown) = self.shown.as_mut() else {
            self.letting_go &= held;
            return self.letting_go.then_some(nothing);
        };
        let pressed = input.buttons - shown.pressed;
        shown.pressed = input.buttons;
        let tapped = input.touch.filter(|_| !shown.touched).map(|(x, y)| (x as f32, y as f32));
        shown.touched = input.touch.is_some();
        let ask = match shown.view {
            View::Colours => colour_ask(shown.at, pressed, tapped),
            View::Outfits { .. } => outfit_ask(shown.at, pressed, tapped, self.can_try_on),
        };
        self.answer(heroes, ask);
        Some(nothing)
    }

    fn answer(&mut self, heroes: &mut Heroes, ask: Ask) {
        let along = match ask {
            Ask::Outfit(steps) => self.shown.as_ref().and_then(|shown| self.outfit_along(shown, steps)),
            _ => None,
        };
        let has_outfits = self.shown.as_ref().is_some_and(|shown| !self.catalog(shown.language).is_empty());
        let tried_on = self.shown.as_ref().and_then(|shown| self.number(&shown.outfit));
        let Some(shown) = self.shown.as_mut() else { return };
        match ask {
            Ask::Nothing => {}
            Ask::Close { keep } => {
                if !keep {
                    heroes.wear(shown.before);
                }
                self.farewell = Some(if keep { Say::Kept } else { Say::Back });
                self.shown = None;
                self.letting_go = true;
            }
            Ask::Colour { at, forward } if at != shown.at => {
                if at / PER_PAGE != shown.at / PER_PAGE {
                    self.turns += if forward { 1 } else { -1 };
                }
                shown.at = at;
                heroes.wear(COLOURS[at].0);
            }
            Ask::Colour { .. } => {}
            Ask::Outfits if has_outfits => shown.view = View::Outfits { before: shown.outfit.clone() },
            Ask::Outfits => {}
            Ask::Colours { keep } => {
                if let (false, View::Outfits { before }) = (keep, &shown.view) {
                    shown.outfit = before.clone();
                }
                shown.view = View::Colours;
            }
            Ask::Outfit(_) => {
                if let Some(outfit) = along {
                    shown.outfit = outfit;
                }
            }
            Ask::TryOn => {
                self.tried_on = tried_on;
                self.farewell = Some(Say::TryOn);
                self.shown = None;
                self.letting_go = true;
            }
        }
    }

    /// draws it over the game's bottom screen
    pub fn draw(&mut self, ctx: &egui::Context, screen: &BottomScreen) {
        let (Some(shown), Some(art), Some((_, dressed))) = (&self.shown, &self.art, &self.dressed) else { return };
        let outfit_name = self.number(&shown.outfit).and_then(|number| self.outfit_names.get(shown.language)?.get(number).cloned());
        let has_outfits = !self.catalog(shown.language).is_empty();
        let textures = self.textures.get_or_insert_with(|| upload(ctx, art));
        if self.outfits.is_empty() {
            self.outfits = dressed.pictures.iter().enumerate().map(|(index, picture)| load(ctx, &format!("{} {index}", dressed.name), picture)).collect();
            self.frames.clear();
            if !dressed.shows_colour {
                let frame = |color: &Option<Color>| color.map_or_else(|| art.slot.clone(), |color| outfit::tinted(&art.slot, color));
                self.frames = COLOURS.iter().enumerate().map(|(index, (color, _))| load(ctx, &format!("frame {index}"), &frame(color))).collect();
            }
        }
        // the catalog's pieces run past the screen's edges, as the game's own layout has them
        let edges = Rect::from_two_pos(screen.at(0.0, 0.0), screen.at(320.0, 240.0));
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("hero colour palette"))).with_clip_rect(edges);
        let mut brush = Brush { screen, painter: &painter };
        backdrop(&mut brush, textures);

        let shelf = painter.with_clip_rect(Rect::from_two_pos(screen.at(SHELF[0], SHELF[1]), screen.at(SHELF[2], SHELF[3])));
        let mut slots = Brush { screen, painter: &shelf };
        let pictures = Pictures { outfits: &self.outfits, frames: &self.frames, slot: textures.slot.id() };
        let outfits_page = match shown.view {
            View::Colours => {
                // the pages slide past each other as one turns, egui easing them along
                let turning = ctx.animate_value_with_time(egui::Id::new("hero colour palette page"), self.turns as f32, PAGE_TURN);
                colour_page(&mut slots, &pictures, textures.cursor.id(), (self.turns, turning), shown.at);
                false
            }
            View::Outfits { .. } => {
                let (w, h) = (SLOT.0 * FITTING, SLOT.1 * FITTING);
                pictures.slot(&mut slots, shown.at, [160.0 - w / 2.0, FITTING_TOP, w, h], FITTING);
                true
            }
        };
        brush.quad(textures.arrow.id(), LEFT_ARROW, WHOLE, Color32::WHITE);
        brush.quad(textures.arrow.id(), RIGHT_ARROW, MIRRORED, Color32::WHITE);
        if has_outfits {
            brush.quad(textures.shirt.id(), SHIRT_BUTTON, WHOLE, Color32::WHITE);
            brush.quad(textures.x_button.id(), [SHIRT_BUTTON[0] + 4.0, SHIRT_BUTTON[1] + 8.0, 16.0, 16.0], WHOLE, Color32::WHITE);
        }
        brush.quad(textures.back.id(), BACK_BUTTON, WHOLE, Color32::WHITE);
        brush.quad(textures.wear.id(), WEAR_BUTTON, WHOLE, Color32::WHITE);
        brush.quad(textures.a_button.id(), [204.0, 216.0, 16.0, 16.0], WHOLE, Color32::WHITE);

        let language = shown.language;
        let font = Lettering { font: &art.font, letters: textures.letters.id(), edges: textures.edges.id() };
        brush.text(&font, BACK[language], 44.0, 229.0, INK, None);
        let decide = match (outfits_page, self.can_try_on) {
            (false, _) => WEAR,
            (true, false) => CHOOSE,
            (true, true) => TRY_ON,
        };
        brush.text(&font, decide[language], 268.0, 229.0, INK, None);
        brush.text(&font, COLOURS[shown.at].1[language], 130.0, 229.0, Color32::WHITE, Some(NAME_EDGE));
        if let Some(name) = outfit_name {
            brush.text(&font, &name, 160.0, NAME_LINE, Color32::WHITE, Some(NAME_EDGE));
        }
    }
}

/// the catalog's red columns, its valance and curtains
fn backdrop(brush: &mut Brush, textures: &Textures) {
    let column = Rect::from_min_max(Pos2::ZERO, Pos2::new(58.0 / 64.0, 224.0 / 256.0));
    for index in 0..8 {
        brush.quad(textures.columns.id(), [-72.0 + 58.0 * index as f32, 16.0, 58.0, 224.0], column, Color32::WHITE);
    }
    for index in 0..5 {
        brush.quad(textures.valance.id(), [64.0 * index as f32, 0.0, 64.0, 32.0], WHOLE, Color32::WHITE);
    }
    brush.quad(textures.curtain.id(), [0.0, -11.0, 64.0, 256.0], WHOLE, Color32::WHITE);
    brush.quad(textures.curtain.id(), [256.0, -11.0, 64.0, 256.0], MIRRORED, Color32::WHITE);
}

/// the colours' slots, the page turned to and the one it left each where it sits on the way, w/ the cursor on at
fn colour_page(brush: &mut Brush, pictures: &Pictures, cursor: TextureId, (turns, turning): (i32, f32), at: usize) {
    let place = |turn: i32, slot: usize| {
        let [x, y, w, h] = slot_rect(slot);
        [x + (turn as f32 - turning) * (SHELF[2] - SHELF[0]), y, w, h]
    };
    for (turn, slot) in (turning.floor() as i32..=turning.ceil() as i32).flat_map(|turn| (0..PER_PAGE).map(move |slot| (turn, slot))) {
        pictures.slot(brush, turn.rem_euclid(PAGES as i32) as usize * PER_PAGE + slot, place(turn, slot), 1.0);
    }
    let [x, y, w, h] = place(turns, at % PER_PAGE);
    for (right, down) in [(false, false), (true, false), (false, true), (true, true)] {
        let uv = Rect::from_min_max(Pos2::new(right as u8 as f32, down as u8 as f32), Pos2::new(!right as u8 as f32, !down as u8 as f32));
        let corner = [if right { x + w - 14.0 } else { x - 2.0 }, if down { y + h - 14.0 } else { y - 2.0 }, 16.0, 16.0];
        brush.quad(cursor, corner, uv, Color32::WHITE);
    }
}

/// the outfit's picture and the slot's frame in each colour, as textures
struct Pictures<'a> {
    outfits: &'a [TextureHandle],
    frames: &'a [TextureHandle],
    slot: TextureId,
}

impl Pictures<'_> {
    /// a slot w/ the outfit in the colour at, the outfit as much larger as the slot is than the catalog's
    fn slot(&self, brush: &mut Brush, at: usize, [x, y, w, h]: [f32; 4], scale: f32) {
        let frame = self.frames.get(at).map_or(self.slot, TextureHandle::id);
        brush.quad(frame, [x, y, w / 2.0, h], HALF, Color32::WHITE);
        brush.quad(frame, [x + w / 2.0, y, w / 2.0, h], HALF_MIRRORED, Color32::WHITE);
        if let Some(outfit) = self.outfits.get(at) {
            brush.quad(outfit.id(), [x + 2.0 * scale, y - 7.0 * scale, 54.0 * scale, 108.0 * scale], WHOLE, Color32::WHITE);
        }
    }
}

/// the cursor moved across by across and down by down, onto the next page past a row's end
fn step(at: usize, across: isize, down: usize) -> usize {
    let (page, slot) = (at / PER_PAGE, at % PER_PAGE);
    if down > 0 {
        return page * PER_PAGE + (slot + 4) % PER_PAGE;
    }
    let column = slot % 4;
    let page = match (across, column) {
        (-1, 0) => (page + PAGES - 1) % PAGES,
        (1, 3) => (page + 1) % PAGES,
        _ => page,
    };
    let column = (column as isize + across).rem_euclid(4) as usize;
    page * PER_PAGE + slot / 4 * 4 + column
}

/// what a press or touch asks for on the colours page
fn colour_ask(at: usize, pressed: PadState, tapped: Option<(f32, f32)>) -> Ask {
    let page = |forward: bool| Ask::Colour { at: (at + if forward { PER_PAGE } else { COLOURS.len() - PER_PAGE }) % COLOURS.len(), forward };
    if pressed.intersects(PadState::A) {
        Ask::Close { keep: true }
    } else if pressed.intersects(PadState::B) {
        Ask::Close { keep: false }
    } else if pressed.intersects(PadState::X) {
        Ask::Outfits
    } else if pressed.intersects(PadState::LEFT | PadState::CIRCLE_LEFT) {
        Ask::Colour { at: step(at, -1, 0), forward: false }
    } else if pressed.intersects(PadState::RIGHT | PadState::CIRCLE_RIGHT) {
        Ask::Colour { at: step(at, 1, 0), forward: true }
    } else if pressed.intersects(PadState::UP | PadState::CIRCLE_UP | PadState::DOWN | PadState::CIRCLE_DOWN) {
        Ask::Colour { at: step(at, 0, 1), forward: true }
    } else if pressed.intersects(PadState::L) {
        page(false)
    } else if pressed.intersects(PadState::R) {
        page(true)
    } else if let Some((x, y)) = tapped {
        if inside(WEAR_BUTTON, x, y) {
            Ask::Close { keep: true }
        } else if inside(BACK_BUTTON, x, y) {
            Ask::Close { keep: false }
        } else if inside(SHIRT_BUTTON, x, y) {
            Ask::Outfits
        } else if inside(LEFT_ARROW, x, y) {
            page(false)
        } else if inside(RIGHT_ARROW, x, y) {
            page(true)
        } else {
            (0..PER_PAGE).find(|&slot| inside(slot_rect(slot), x, y)).map_or(Ask::Nothing, |slot| Ask::Colour { at: at / PER_PAGE * PER_PAGE + slot, forward: true })
        }
    } else {
        Ask::Nothing
    }
}

/// what a press or touch asks for on the outfits page, where up and down go thru the colours one by one,
/// and A tries the outfit on when the hero can, else shows it in the colours
fn outfit_ask(at: usize, pressed: PadState, tapped: Option<(f32, f32)>, can_try_on: bool) -> Ask {
    let colour = |forward: bool| Ask::Colour { at: (at + if forward { 1 } else { COLOURS.len() - 1 }) % COLOURS.len(), forward };
    let decide = if can_try_on { Ask::TryOn } else { Ask::Colours { keep: true } };
    if pressed.intersects(PadState::A) {
        decide
    } else if pressed.intersects(PadState::X) {
        Ask::Colours { keep: true }
    } else if pressed.intersects(PadState::B) {
        Ask::Colours { keep: false }
    } else if pressed.intersects(PadState::LEFT | PadState::CIRCLE_LEFT | PadState::L) {
        Ask::Outfit(-1)
    } else if pressed.intersects(PadState::RIGHT | PadState::CIRCLE_RIGHT | PadState::R) {
        Ask::Outfit(1)
    } else if pressed.intersects(PadState::UP | PadState::CIRCLE_UP) {
        colour(false)
    } else if pressed.intersects(PadState::DOWN | PadState::CIRCLE_DOWN) {
        colour(true)
    } else if let Some((x, y)) = tapped {
        if inside(WEAR_BUTTON, x, y) {
            decide
        } else if inside(SHIRT_BUTTON, x, y) {
            Ask::Colours { keep: true }
        } else if inside(BACK_BUTTON, x, y) {
            Ask::Colours { keep: false }
        } else if inside(LEFT_ARROW, x, y) {
            Ask::Outfit(-1)
        } else if inside(RIGHT_ARROW, x, y) {
            Ask::Outfit(1)
        } else {
            Ask::Nothing
        }
    } else {
        Ask::Nothing
    }
}

fn slot_rect(slot: usize) -> [f32; 4] {
    let (x, y) = (COLUMNS[slot % 4], ROWS[slot / 4]);
    [x - SLOT.0 / 2.0, y - SLOT.1 / 2.0, SLOT.0, SLOT.1]
}

fn inside([x, y, w, h]: [f32; 4], px: f32, py: f32) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

/// the game's font as textures
struct Lettering<'a> {
    font: &'a Font,
    letters: TextureId,
    edges: TextureId,
}

/// paints textured quads given in the screen's points
struct Brush<'a> {
    screen: &'a BottomScreen,
    painter: &'a egui::Painter,
}

impl Brush<'_> {
    fn quad(&mut self, texture: TextureId, [x, y, w, h]: [f32; 4], uv: Rect, tint: Color32) {
        let mut mesh = Mesh::with_texture(texture);
        let corners = [(x, y, uv.min.x, uv.min.y), (x + w, y, uv.max.x, uv.min.y), (x + w, y + h, uv.max.x, uv.max.y), (x, y + h, uv.min.x, uv.max.y)];
        for (x, y, u, v) in corners {
            mesh.vertices.push(Vertex { pos: self.screen.at(x, y), uv: Pos2::new(u, v), color: tint });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        self.painter.add(mesh);
    }

    /// a line of the game's font, middle at x, sitting on the line at y, w/ an edge of its own colour or none
    fn text(&mut self, lettering: &Lettering, text: &str, middle: f32, line: f32, color: Color32, edge: Option<Color32>) {
        if let Some(edge) = edge {
            self.letters(lettering.font, lettering.edges, text, middle, line, edge);
        }
        self.letters(lettering.font, lettering.letters, text, middle, line, color);
    }

    fn letters(&mut self, font: &Font, texture: TextureId, text: &str, middle: f32, line: f32, color: Color32) {
        let (sheet_w, sheet_h) = (font.fill.width as f32, font.fill.height as f32);
        let (cell_w, cell_h) = (font.cell.0 as f32, font.cell.1 as f32);
        let mut pen = middle - font.width(text) * TEXT_SIZE / 2.0;
        for c in text.chars() {
            let ((u, v), width) = font.glyph(c);
            let (u, v) = (u as f32, v as f32);
            let uv = Rect::from_min_max(Pos2::new(u / sheet_w, v / sheet_h), Pos2::new((u + cell_w) / sheet_w, (v + cell_h) / sheet_h));
            let top = line - font.ascent * TEXT_SIZE;
            self.quad(texture, [pen + width.left * TEXT_SIZE, top, cell_w * TEXT_SIZE, cell_h * TEXT_SIZE], uv, color);
            pen += width.advance * TEXT_SIZE;
        }
    }
}

/// the pieces, and the outfits' names by number in each language
fn read(title: &zakuro::Title) -> Result<(Art, Vec<Vec<String>>), String> {
    let layouts = Sarc::read(romfs::read(title, LAYOUTS)?).ok_or(format!("{LAYOUTS} isn't an archive"))?;
    let picture = |name: &str| {
        let (_, file) = layouts.find(&format!("/{name}.bflim")).ok_or(format!("{LAYOUTS} has no {name}"))?;
        art::layout_picture(file).ok_or(format!("{name} can't be read"))
    };
    let boot = romfs::read(title, romfs::FLOWS).ok().and_then(yaz0::decompress).and_then(|bytes| Sarc::read(&bytes)).ok_or(format!("{} can't be read", romfs::FLOWS))?;
    let (_, font) = boot.find(FONT).ok_or(format!("no {FONT}"))?;
    let outfit_names = OUTFIT_NAMES.iter().map(|path| boot.find(path).map(|(_, names)| texts(names)).unwrap_or_default()).collect();
    let art = Art {
        columns: picture("ClothBase01")?,
        valance: picture("ShopClothesCurtain00")?,
        curtain: picture("ShopClothesCurtain01")?,
        slot: picture("ClothBase00")?,
        cursor: picture("Cm_Cursor_00")?,
        back: picture("BtnReturnIdle00")?,
        wear: picture("BtnDecideIdle00")?,
        a_button: picture("IconAForBtn00")?,
        arrow: picture("LRArrow01")?,
        shirt: picture("BtnDescription00")?,
        x_button: picture("IconXForBtn00")?,
        font: Font::read(font).ok_or(format!("{FONT} can't be read"))?,
    };
    Ok((art, outfit_names))
}

/// every message's text, plain
fn texts(file: &[u8]) -> Vec<String> {
    let Some(msbt) = lms::Msbt::read(file) else { return Vec::new() };
    (0..msbt.len()).map(|index| msbt.text(index).map(lms::plain).unwrap_or_default()).collect()
}

fn load(ctx: &egui::Context, name: &str, picture: &Picture) -> TextureHandle {
    let image = egui::ColorImage::from_rgba_unmultiplied([picture.width, picture.height], &picture.bytes());
    ctx.load_texture(format!("hero colour palette {name}"), image, TextureOptions::LINEAR)
}

fn upload(ctx: &egui::Context, art: &Art) -> Textures {
    let load = |name: &str, picture: &Picture| load(ctx, name, picture);
    Textures {
        columns: load("columns", &art.columns),
        valance: load("valance", &art.valance),
        curtain: load("curtain", &art.curtain),
        slot: load("slot", &art.slot),
        cursor: load("cursor", &art.cursor),
        back: load("back", &art.back),
        wear: load("wear", &art.wear),
        a_button: load("a button", &art.a_button),
        arrow: load("arrow", &art.arrow),
        shirt: load("shirt", &art.shirt),
        x_button: load("x button", &art.x_button),
        letters: load("letters", &art.font.fill),
        edges: load("edges", &art.font.edge),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_runs_across_pages_and_rows() {
        assert_eq!(step(0, 1, 0), 1);
        assert_eq!(step(3, 1, 0), 8, "past a row's end, onto the next page");
        assert_eq!(step(8, -1, 0), 3, "and back");
        assert_eq!(step(0, -1, 0), 11, "the first page's left goes round to the last");
        assert_eq!(step(5, 0, 1), 1, "down from the second row goes up");
    }

    fn pressing(buttons: PadState) -> InputState {
        InputState { buttons, ..InputState::default() }
    }

    /// a palette open on the plain tunic, w/ the outfits a, unnamed b, link and c
    fn fitting_room() -> (Palette, Heroes) {
        let names = ["costume_a", "costume_b", "link", "costume_c"];
        let mut palette = Palette { outfit_names: vec![vec!["A".into(), String::new(), "Tunic".into(), "C".into()]], ..Palette::default() };
        palette.stock(names.iter().map(|name| Some(name.to_string())).collect(), true, false);
        palette.open(0, None, None);
        let mut heroes = Heroes::default();
        // the first input only sees what's already held
        palette.input(&mut heroes, pressing(PadState::empty()));
        (palette, heroes)
    }

    fn press(palette: &mut Palette, heroes: &mut Heroes, buttons: PadState) {
        palette.input(heroes, pressing(buttons));
        palette.input(heroes, pressing(PadState::empty()));
    }

    fn outfit(palette: &Palette) -> &str {
        &palette.shown.as_ref().unwrap().outfit
    }

    #[test]
    fn the_outfits_go_round_past_unnamed_ones() {
        let (mut palette, mut heroes) = fitting_room();
        press(&mut palette, &mut heroes, PadState::X);
        assert!(matches!(palette.shown.as_ref().unwrap().view, View::Outfits { .. }));
        press(&mut palette, &mut heroes, PadState::RIGHT);
        assert_eq!(outfit(&palette), "costume_c");
        press(&mut palette, &mut heroes, PadState::RIGHT);
        assert_eq!(outfit(&palette), "costume_a", "round to the first");
        press(&mut palette, &mut heroes, PadState::RIGHT);
        assert_eq!(outfit(&palette), "link", "past b, which has no name");
    }

    #[test]
    fn back_from_the_outfits_shows_the_one_before() {
        let (mut palette, mut heroes) = fitting_room();
        press(&mut palette, &mut heroes, PadState::X);
        press(&mut palette, &mut heroes, PadState::LEFT);
        press(&mut palette, &mut heroes, PadState::B);
        assert_eq!(outfit(&palette), "link");
        assert!(palette.is_open(), "B goes back to the colours, not out");
        press(&mut palette, &mut heroes, PadState::X);
        press(&mut palette, &mut heroes, PadState::LEFT);
        press(&mut palette, &mut heroes, PadState::A);
        assert_eq!(outfit(&palette), "costume_a", "A keeps it for the colours");
        assert!(matches!(palette.shown.as_ref().unwrap().view, View::Colours));
    }

    #[test]
    fn up_and_down_go_thru_the_colours_on_the_outfits_page() {
        assert_eq!(outfit_ask(0, PadState::DOWN, None, false), Ask::Colour { at: 1, forward: true });
        assert_eq!(outfit_ask(0, PadState::UP, None, false), Ask::Colour { at: COLOURS.len() - 1, forward: false });
        assert_eq!(outfit_ask(3, PadState::empty(), Some((300.0, 10.0)), true), Ask::Colours { keep: true }, "the shirt button goes back");
        assert_eq!(colour_ask(3, PadState::empty(), Some((300.0, 10.0))), Ask::Outfits);
    }

    #[test]
    fn a_tries_the_outfit_on_when_the_hero_can() {
        let (mut palette, mut heroes) = fitting_room();
        palette.can_try_on = true;
        press(&mut palette, &mut heroes, PadState::X);
        press(&mut palette, &mut heroes, PadState::RIGHT);
        press(&mut palette, &mut heroes, PadState::A);
        assert!(!palette.is_open());
        assert_eq!(palette.tried_on(), Some(3));
        assert_eq!(palette.tried_on(), None, "asked once");
    }

    #[test]
    fn no_outfits_page_wo_the_games_list() {
        let mut palette = Palette::default();
        palette.open(0, None, None);
        let mut heroes = Heroes::default();
        palette.input(&mut heroes, pressing(PadState::empty()));
        press(&mut palette, &mut heroes, PadState::X);
        assert!(matches!(palette.shown.as_ref().unwrap().view, View::Colours));
    }
}
