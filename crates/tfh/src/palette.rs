//! the hero's colour picked on the bottom screen, which her line in the costume shop opens:
//! the shop catalog's own look, w/ the outfit the hero wears in each colour, chosen by touch or the buttons
//!
//! the pieces come from the player's dump as it opens, and the hero wears each colour while the cursor is on it

use zakuro::egui::{self, epaint::Vertex, Color32, Mesh, Pos2, Rect, TextureHandle, TextureId, TextureOptions};
use zakuro::{BottomScreen, InputState, PadState, System};

use crate::art::{self, Font, Picture};
use crate::colours::{Color, Heroes};
use crate::outfit::{self, Dressed};
use crate::{romfs, sarc::Sarc, yaz0};

const LAYOUTS: &str = "Archive/Common/Lyt_Game.arc";
const FONT: &str = "MessageFont.bffnt";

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
const PAGES: usize = COLOURS.len() / PER_PAGE;
const BACK: [&str; 3] = ["Back", "Retour", "Volver"];
const WEAR: [&str; 3] = ["Wear it", "Porter", "Llevarlo"];

/// the slots' middles on the screen, four across in two rows, where the catalog has them
const COLUMNS: [f32; 4] = [73.0, 131.0, 189.0, 247.0];
const ROWS: [f32; 2] = [73.0, 160.0];
const SLOT: (f32, f32) = (58.0, 86.0);
const BACK_BUTTON: [f32; 4] = [0.0, 208.0, 64.0, 32.0];
const WEAR_BUTTON: [f32; 4] = [196.0, 208.0, 128.0, 32.0];
const LEFT_ARROW: [f32; 4] = [2.0, 84.0, 32.0, 64.0];
const RIGHT_ARROW: [f32; 4] = [286.0, 84.0, 32.0, 64.0];
/// the slots' area between the curtains, where a turned page slides in, and how many seconds it takes
const SHELF: [f32; 4] = [40.0, 20.0, 280.0, 208.0];
const PAGE_TURN: f32 = 0.2;
/// button text: the catalog's brown on wood, and the colour's name in white w/ a dark edge
const INK: Color32 = Color32::from_rgb(70, 40, 10);
const NAME_EDGE: Color32 = Color32::from_rgb(50, 10, 20);
const TEXT_SIZE: f32 = 0.8;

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
    outfit: String,
    pressed: PadState,
    touched: bool,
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
        self.shown = Some(Shown { language, at, before: worn, outfit, pressed: PadState::all(), touched: true });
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
                self.art = Some(read(title)?);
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
        let tapped = input.touch.filter(|_| !shown.touched);
        shown.touched = input.touch.is_some();

        let was = shown.at;
        let mut done = None;
        if pressed.intersects(PadState::A) {
            done = Some(true);
        } else if pressed.intersects(PadState::B) {
            done = Some(false);
        } else if pressed.intersects(PadState::LEFT | PadState::CIRCLE_LEFT) {
            shown.at = step(shown.at, -1, 0);
        } else if pressed.intersects(PadState::RIGHT | PadState::CIRCLE_RIGHT) {
            shown.at = step(shown.at, 1, 0);
        } else if pressed.intersects(PadState::UP | PadState::CIRCLE_UP | PadState::DOWN | PadState::CIRCLE_DOWN) {
            shown.at = step(shown.at, 0, 1);
        } else if pressed.intersects(PadState::L) {
            shown.at = (shown.at + COLOURS.len() - PER_PAGE) % COLOURS.len();
        } else if pressed.intersects(PadState::R) {
            shown.at = (shown.at + PER_PAGE) % COLOURS.len();
        } else if let Some((x, y)) = tapped {
            let (x, y) = (x as f32, y as f32);
            let page = shown.at / PER_PAGE * PER_PAGE;
            if inside(WEAR_BUTTON, x, y) {
                done = Some(true);
            } else if inside(BACK_BUTTON, x, y) {
                done = Some(false);
            } else if inside(LEFT_ARROW, x, y) {
                shown.at = (shown.at + COLOURS.len() - PER_PAGE) % COLOURS.len();
            } else if inside(RIGHT_ARROW, x, y) {
                shown.at = (shown.at + PER_PAGE) % COLOURS.len();
            } else if let Some(slot) = (0..PER_PAGE).find(|&slot| inside(slot_rect(slot), x, y)) {
                shown.at = page + slot;
            }
        }
        if shown.at != was {
            heroes.wear(COLOURS[shown.at].0);
        }
        if shown.at / PER_PAGE != was / PER_PAGE {
            let rightward = pressed.intersects(PadState::RIGHT | PadState::CIRCLE_RIGHT | PadState::R) || tapped.is_some_and(|(x, y)| inside(RIGHT_ARROW, x as f32, y as f32));
            self.turns += if rightward { 1 } else { -1 };
        }
        if let Some(keep) = done {
            if !keep {
                heroes.wear(shown.before);
            }
            self.shown = None;
            self.letting_go = true;
        }
        Some(nothing)
    }

    /// draws it over the game's bottom screen
    pub fn draw(&mut self, ctx: &egui::Context, screen: &BottomScreen) {
        let (Some(shown), Some(art), Some((_, dressed))) = (&self.shown, &self.art, &self.dressed) else { return };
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
        let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let mirrored = Rect::from_min_max(Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0));

        // the catalog's red columns, its valance and curtains
        let column = Rect::from_min_max(Pos2::ZERO, Pos2::new(58.0 / 64.0, 224.0 / 256.0));
        for index in 0..8 {
            brush.quad(textures.columns.id(), [-72.0 + 58.0 * index as f32, 16.0, 58.0, 224.0], column, Color32::WHITE);
        }
        for index in 0..5 {
            brush.quad(textures.valance.id(), [64.0 * index as f32, 0.0, 64.0, 32.0], whole, Color32::WHITE);
        }
        brush.quad(textures.curtain.id(), [0.0, -11.0, 64.0, 256.0], whole, Color32::WHITE);
        brush.quad(textures.curtain.id(), [256.0, -11.0, 64.0, 256.0], mirrored, Color32::WHITE);

        // the pages slide past each other as one turns, egui easing them along
        let turning = ctx.animate_value_with_time(egui::Id::new("hero colour palette page"), self.turns as f32, PAGE_TURN);
        let shelf = painter.with_clip_rect(Rect::from_two_pos(screen.at(SHELF[0], SHELF[1]), screen.at(SHELF[2], SHELF[3])));
        let mut slots = Brush { screen, painter: &shelf };
        // the frame's picture is its left half
        let half = Rect::from_min_max(Pos2::ZERO, Pos2::new(29.0 / 32.0, 86.0 / 128.0));
        let half_mirrored = Rect::from_min_max(Pos2::new(half.max.x, 0.0), Pos2::new(0.0, half.max.y));
        // the page turned to and the one it left, each where it sits on the way
        let place = |turn: i32, slot: usize| {
            let [x, y, w, h] = slot_rect(slot);
            [x + (turn as f32 - turning) * (SHELF[2] - SHELF[0]), y, w, h]
        };
        for (turn, slot) in (turning.floor() as i32..=turning.ceil() as i32).flat_map(|turn| (0..PER_PAGE).map(move |slot| (turn, slot))) {
            let at = turn.rem_euclid(PAGES as i32) as usize * PER_PAGE + slot;
            let [x, y, w, h] = place(turn, slot);
            let frame = self.frames.get(at).unwrap_or(&textures.slot).id();
            slots.quad(frame, [x, y, w / 2.0, h], half, Color32::WHITE);
            slots.quad(frame, [x + w / 2.0, y, w / 2.0, h], half_mirrored, Color32::WHITE);
            slots.quad(self.outfits[at].id(), [x + 2.0, y - 7.0, 54.0, 108.0], whole, Color32::WHITE);
        }
        let [x, y, w, h] = place(self.turns, shown.at % PER_PAGE);
        for (right, down) in [(false, false), (true, false), (false, true), (true, true)] {
            let uv = Rect::from_min_max(Pos2::new(right as u8 as f32, down as u8 as f32), Pos2::new(!right as u8 as f32, !down as u8 as f32));
            let corner = [if right { x + w - 14.0 } else { x - 2.0 }, if down { y + h - 14.0 } else { y - 2.0 }, 16.0, 16.0];
            slots.quad(textures.cursor.id(), corner, uv, Color32::WHITE);
        }
        brush.quad(textures.arrow.id(), LEFT_ARROW, whole, Color32::WHITE);
        brush.quad(textures.arrow.id(), RIGHT_ARROW, mirrored, Color32::WHITE);

        brush.quad(textures.back.id(), BACK_BUTTON, whole, Color32::WHITE);
        brush.quad(textures.wear.id(), WEAR_BUTTON, whole, Color32::WHITE);
        brush.quad(textures.a_button.id(), [204.0, 216.0, 16.0, 16.0], whole, Color32::WHITE);
        let language = shown.language;
        let font = Lettering { font: &art.font, letters: textures.letters.id(), edges: textures.edges.id() };
        brush.text(&font, BACK[language], 44.0, 229.0, INK, None);
        brush.text(&font, WEAR[language], 268.0, 229.0, INK, None);
        brush.text(&font, COLOURS[shown.at].1[language], 130.0, 229.0, Color32::WHITE, Some(NAME_EDGE));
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

fn read(title: &zakuro::Title) -> Result<Art, String> {
    let layouts = Sarc::read(romfs::read(title, LAYOUTS)?).ok_or(format!("{LAYOUTS} isn't an archive"))?;
    let picture = |name: &str| {
        let (_, file) = layouts.find(&format!("/{name}.bflim")).ok_or(format!("{LAYOUTS} has no {name}"))?;
        art::layout_picture(file).ok_or(format!("{name} can't be read"))
    };
    let boot = romfs::read(title, romfs::FLOWS).ok().and_then(yaz0::decompress).and_then(|bytes| Sarc::read(&bytes)).ok_or(format!("{} can't be read", romfs::FLOWS))?;
    let (_, font) = boot.find(FONT).ok_or(format!("no {FONT}"))?;
    Ok(Art {
        columns: picture("ClothBase01")?,
        valance: picture("ShopClothesCurtain00")?,
        curtain: picture("ShopClothesCurtain01")?,
        slot: picture("ClothBase00")?,
        cursor: picture("Cm_Cursor_00")?,
        back: picture("BtnReturnIdle00")?,
        wear: picture("BtnDecideIdle00")?,
        a_button: picture("IconAForBtn00")?,
        arrow: picture("LRArrow01")?,
        font: Font::read(font).ok_or(format!("{FONT} can't be read"))?,
    })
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
}
