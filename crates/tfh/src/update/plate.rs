//! the update's button on the title's bottom screen: a small plate like Start Game's in the corner across from the help button,
//! w/ the game's own update badge on it; its pieces and font come from the player's dump, put together once into one picture

use zakuro::egui::{self, epaint::Vertex, Color32, Mesh, Pos2, Rect, TextureHandle, TextureOptions};
use zakuro::{BottomScreen, InputState};

use crate::art::{self, Font, Picture};
use crate::{romfs, sarc::Sarc, title, yaz0};

const FONT: &str = "MessageFont.bffnt";
/// the plate's words in each language, in the order of romfs::LANGUAGES
const OFFER: [&str; 3] = ["Update", "Mise à jour", "Actualizar"];
const BUSY: [&str; 3] = ["Updating...", "Mise à jour...", "Actualizando..."];

/// Start Game's colours: its plate, the frame's grey on the black base and shadow, and the letters' edge
const PURPLE: [f32; 4] = [65.0 / 255.0, 32.0 / 255.0, 60.0 / 255.0, 1.0];
const GREY: [f32; 4] = [160.0 / 255.0, 160.0 / 255.0, 160.0 / 255.0, 1.0];
const SHADOW: [f32; 4] = [160.0 / 255.0, 160.0 / 255.0, 160.0 / 255.0, 160.0 / 255.0];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const WHITE: [f32; 4] = [1.0; 4];
const EDGE: [f32; 4] = [38.0 / 255.0, 9.0 / 255.0, 0.0, 1.0];
/// Start Game's text box: its font size times its scale, in layout points per font texel
const LETTERS: (f32, f32) = (18.0 * 0.72, 24.0 * 0.74);

/// texels of the plate's picture per layout point, so it stays sharp drawn bigger than the console would
const DETAIL: f32 = 2.0;
/// the plate as the title draws Start Game, black base and badge included, past its own plate's width
const HEIGHT: f32 = 36.0;
const MARGINS: f32 = 32.0;
const MIN_WIDTH: f32 = 88.0;
/// room on each side of the words for the ornaments
const ORNAMENTS: f32 = 48.0;
/// how big the plate shows next to Start Game, and where its corner sits on the screen
const SIZE: f32 = 0.75;
const RIGHT: f32 = 300.0;
const TOP: f32 = 14.0;

/// the title's button pieces, as Start Game's layout uses them
pub struct Pieces {
    base: Picture,
    shadow: Picture,
    colour_top: Picture,
    colour_bottom: Picture,
    frame_top: Picture,
    frame_bottom: Picture,
    ornament: Picture,
    badge: Picture,
    font: Font,
}

pub fn read(title: &zakuro::Title) -> Result<Pieces, String> {
    let layouts = Sarc::read(romfs::read(title, title::LAYOUTS)?).ok_or(format!("{} isn't an archive", title::LAYOUTS))?;
    let picture = |name: &str| {
        let (_, file) = layouts.find(&format!("/{name}.bflim")).ok_or(format!("{} has no {name}", title::LAYOUTS))?;
        art::layout_picture(file).ok_or(format!("{name} can't be read"))
    };
    let boot = romfs::read(title, romfs::FLOWS).ok().and_then(yaz0::decompress).and_then(|bytes| Sarc::read(&bytes)).ok_or(format!("{} can't be read", romfs::FLOWS))?;
    let (_, font) = boot.find(FONT).ok_or(format!("no {FONT}"))?;
    Ok(Pieces {
        base: picture("BaseTitleBtn00")?,
        shadow: picture("BtnTitleShadow00")?,
        colour_top: picture("BtnTitleColor00T")?,
        colour_bottom: picture("BtnTitleColor00B")?,
        frame_top: picture("BtnTitleFrame00T")?,
        frame_bottom: picture("BtnTitleFrame00B")?,
        ornament: picture("BtnDecoration00")?,
        badge: picture("IconUpdate00")?,
        font: Font::read(font).ok_or(format!("{FONT} can't be read"))?,
    })
}

/// the plate on the screen, its picture made for the words it shows
pub struct Plate {
    pieces: Option<Pieces>,
    shown: Option<(String, TextureHandle)>,
    /// where the plate lies on the screen, while it shows
    area: Option<[f32; 4]>,
    touching: bool,
    /// a touch that began on the plate, kept from the game until it lets go
    pressing: bool,
}

impl Plate {
    pub fn new() -> Plate {
        Plate { pieces: None, shown: None, area: None, touching: false, pressing: false }
    }

    pub fn has_pieces(&self) -> bool {
        self.pieces.is_some()
    }

    pub fn give(&mut self, pieces: Pieces) {
        self.pieces = Some(pieces);
    }

    pub fn hide(&mut self) {
        self.area = None;
    }

    pub fn draw(&mut self, ctx: &egui::Context, screen: &BottomScreen, language: usize, busy: bool) {
        let Some(pieces) = &self.pieces else { return };
        let text = if busy { BUSY } else { OFFER }[language.min(2)];
        if self.shown.as_ref().is_none_or(|(shown, _)| shown != text) {
            let picture = picture(pieces, text);
            let image = egui::ColorImage::from_rgba_unmultiplied([picture.width, picture.height], &picture.bytes());
            self.shown = Some((text.to_owned(), ctx.load_texture("update plate", image, TextureOptions::LINEAR)));
        }
        let Some((_, texture)) = &self.shown else { return };
        let [width, height] = texture.size().map(|texels| texels as f32 / DETAIL * SIZE);
        let [x, y] = [RIGHT - width, TOP];
        self.area = Some([x, y, width, height]);
        let mut mesh = Mesh::with_texture(texture.id());
        for (x, y, u, v) in [(x, y, 0.0, 0.0), (x + width, y, 1.0, 0.0), (x + width, y + height, 1.0, 1.0), (x, y + height, 0.0, 1.0)] {
            mesh.vertices.push(Vertex { pos: screen.at(x, y), uv: Pos2::new(u, v), color: Color32::WHITE });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        let edges = Rect::from_two_pos(screen.at(0.0, 0.0), screen.at(320.0, 240.0));
        ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("update plate"))).with_clip_rect(edges).add(mesh);
    }

    /// true when a touch lands on the plate; that touch never reaches the game, nor do the rest of it while held
    pub fn input(&mut self, input: &mut InputState) -> bool {
        let began = input.touch.is_some() && !self.touching;
        self.touching = input.touch.is_some();
        let tapped = began && self.area.zip(input.touch).is_some_and(|(area, (x, y))| inside(area, x as f32, y as f32));
        self.pressing = self.touching && (self.pressing || tapped);
        if self.pressing {
            input.touch = None;
        }
        tapped
    }
}

fn inside([x, y, w, h]: [f32; 4], px: f32, py: f32) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

/// Start Game's button at the width the words need, as its layout stacks it
pub fn picture(pieces: &Pieces, text: &str) -> Picture {
    let font = &pieces.font;
    let words = font.width(text) * LETTERS.0 / font.cell.0 as f32;
    let width = (words + ORNAMENTS).max(MIN_WIDTH);
    let mut canvas = Canvas::new(width + MARGINS, HEIGHT);
    // the layout's points from the button's middle, y up, to the picture's from its corner
    let (mid_x, mid_y) = (width / 2.0 + 29.0, 19.0);
    let at = |x: f32, y: f32, w: f32, h: f32| [mid_x + x - w / 2.0, mid_y - y - h / 2.0, w, h];
    canvas.window(at(0.0, 1.0, width + 6.0, 36.0), [16.0; 4], (&pieces.base, &pieces.base), GREY, Some(BLACK));
    canvas.window(at(0.0, 0.0, width + 2.0, 32.0), [16.0, 16.0, 32.0, 0.0], (&pieces.shadow, &pieces.shadow), SHADOW, None);
    canvas.window(at(0.0, 1.0, width, 32.0), [16.0; 4], (&pieces.colour_top, &pieces.colour_bottom), PURPLE, Some(PURPLE));
    canvas.window(at(0.0, 0.0, width, 32.0), [32.0, 32.0, 16.0, 16.0], (&pieces.frame_top, &pieces.frame_bottom), WHITE, None);
    let ornament = &pieces.ornament;
    let whole = [0.0, 0.0, ornament.width as f32, ornament.height as f32];
    canvas.picture(ornament, at(6.0 - width / 2.0, 0.0, 24.0, 24.0), whole, WHITE);
    canvas.picture(ornament, at(width / 2.0 - 5.0, 0.0, 24.0, 24.0), [whole[2], 0.0, 0.0, whole[3]], WHITE);
    canvas.text(font, text, (mid_x, mid_y - 1.0));
    let badge = &pieces.badge;
    canvas.picture(badge, at(-13.0 - width / 2.0, 0.0, 32.0, 32.0), [0.0, 0.0, badge.width as f32, badge.height as f32], WHITE);
    canvas.picture_of()
}

/// premultiplied colours, DETAIL texels to a layout point, each piece laid over the ones before
struct Canvas {
    width: usize,
    height: usize,
    texels: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(width: f32, height: f32) -> Canvas {
        let (width, height) = ((width * DETAIL).ceil() as usize, (height * DETAIL).ceil() as usize);
        Canvas { width, height, texels: vec![[0.0; 4]; width * height] }
    }

    /// lays the colour paint gives each texel of the area over it, paint seeing the texel's middle in points from the area's corner
    fn paint(&mut self, [x, y, w, h]: [f32; 4], paint: impl Fn(f32, f32) -> Option<[f32; 4]>) {
        let columns = ((x * DETAIL).floor().max(0.0) as usize)..(((x + w) * DETAIL).ceil() as usize).min(self.width);
        for row in ((y * DETAIL).floor().max(0.0) as usize)..(((y + h) * DETAIL).ceil() as usize).min(self.height) {
            for column in columns.clone() {
                let (px, py) = ((column as f32 + 0.5) / DETAIL - x, (row as f32 + 0.5) / DETAIL - y);
                if !(0.0..w).contains(&px) || !(0.0..h).contains(&py) {
                    continue;
                }
                if let Some(colour) = paint(px, py) {
                    let under = &mut self.texels[row * self.width + column];
                    *under = std::array::from_fn(|channel| colour[channel] + under[channel] * (1.0 - colour[3]));
                }
            }
        }
    }

    /// a picture stretched over the area from its texels at uv, corner to corner
    fn picture(&mut self, picture: &Picture, area: [f32; 4], [u0, v0, u1, v1]: [f32; 4], tint: [f32; 4]) {
        let [w, h] = [area[2], area[3]];
        self.paint(area, |px, py| Some(tinted(sample(picture, u0 + (u1 - u0) * px / w, v0 + (v1 - v0) * py / h), tint)));
    }

    /// a window pane as the layouts draw one: a corner piece in each corner, pinwheel-wise, each running on along its side
    /// by its inner texels, and the middle filled when there's a colour for it; one picture for all four corners turns over top to bottom too
    fn window(&mut self, area: [f32; 4], [left, right, top, bottom]: [f32; 4], (upper, lower): (&Picture, &Picture), tint: [f32; 4], fill: Option<[f32; 4]>) {
        let one = std::ptr::eq(upper, lower);
        let [w, h] = [area[2], area[3]];
        self.paint(area, |px, py| {
            let (on_left, on_top) = if py < top && px < w - right {
                (true, true)
            } else if px >= w - right && py < h - bottom {
                (false, true)
            } else if py >= h - bottom && px >= left {
                (false, false)
            } else if px < left && py >= top {
                (true, false)
            } else {
                return fill.map(|fill| tinted([1.0; 4], fill));
            };
            let picture = if on_top { upper } else { lower };
            let u = if on_left { px } else { w - px };
            let v = match (on_top, one) {
                (true, _) => py,
                (false, true) => h - py,
                (false, false) => picture.height as f32 - (h - py),
            };
            Some(tinted(sample(picture, u, v), tint))
        });
    }

    /// a line of the game's font, its middle at the point, white w/ Start Game's edge
    fn text(&mut self, font: &Font, text: &str, (middle, centre): (f32, f32)) {
        let (cell_w, cell_h) = (font.cell.0 as f32, font.cell.1 as f32);
        let (scale_x, scale_y) = (LETTERS.0 / cell_w, LETTERS.1 / cell_h);
        let top = centre - cell_h * scale_y / 2.0;
        for (sheet, colour) in [(&font.edge, EDGE), (&font.fill, WHITE)] {
            let mut pen = middle - font.width(text) * scale_x / 2.0;
            for c in text.chars() {
                let ((u, v), width) = font.glyph(c);
                let (u, v) = (u as f32, v as f32);
                let area = [pen + width.left * scale_x, top, cell_w * scale_x, cell_h * scale_y];
                self.picture(sheet, area, [u, v, u + cell_w, v + cell_h], colour);
                pen += width.advance * scale_x;
            }
        }
    }

    fn picture_of(&self) -> Picture {
        let texels = self.texels.iter().map(|&[r, g, b, a]| {
            let straight = |channel: f32| if a > 0.0 { (channel / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            [straight(r), straight(g), straight(b), (a * 255.0).round() as u8]
        });
        Picture { width: self.width, height: self.height, texels: texels.collect() }
    }
}

/// a picture's colour at a point in texels, premultiplied and blended from the four nearest, its edge texels running on past it
fn sample(picture: &Picture, u: f32, v: f32) -> [f32; 4] {
    let (x, y) = (u - 0.5, v - 0.5);
    let (left, top) = (x.floor(), y.floor());
    let (across, down) = (x - left, y - top);
    let texel = |tx: f32, ty: f32| {
        let (tx, ty) = ((tx.max(0.0) as usize).min(picture.width - 1), (ty.max(0.0) as usize).min(picture.height - 1));
        let [r, g, b, a] = picture.texels[ty * picture.width + tx].map(|channel| channel as f32 / 255.0);
        [r * a, g * a, b * a, a]
    };
    let [a, b, c, d] = [texel(left, top), texel(left + 1.0, top), texel(left, top + 1.0), texel(left + 1.0, top + 1.0)];
    std::array::from_fn(|channel| {
        let upper = a[channel] + (b[channel] - a[channel]) * across;
        let lower = c[channel] + (d[channel] - c[channel]) * across;
        upper + (lower - upper) * down
    })
}

/// a premultiplied colour through a material's colour, as a white texel takes the material's colour
fn tinted(colour: [f32; 4], [r, g, b, a]: [f32; 4]) -> [f32; 4] {
    [colour[0] * r * a, colour[1] * g * a, colour[2] * b * a, colour[3] * a]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touching(at: Option<(u16, u16)>) -> InputState {
        InputState { touch: at, ..InputState::default() }
    }

    #[test]
    fn a_touch_on_the_plate_is_kept_from_the_game_until_it_lets_go() {
        let mut plate = Plate::new();
        plate.area = Some([240.0, 14.0, 60.0, 27.0]);
        let mut held = touching(Some((260, 20)));
        assert!(plate.input(&mut held));
        assert_eq!(held.touch, None);
        let mut dragged = touching(Some((100, 120)));
        assert!(!plate.input(&mut dragged));
        assert_eq!(dragged.touch, None);
        plate.input(&mut touching(None));
        let mut elsewhere = touching(Some((160, 118)));
        assert!(!plate.input(&mut elsewhere));
        assert_eq!(elsewhere.touch, Some((160, 118)));
    }

    #[test]
    fn a_touch_held_from_before_the_plate_showed_stays_the_games() {
        let mut plate = Plate::new();
        plate.input(&mut touching(Some((260, 20))));
        plate.area = Some([240.0, 14.0, 60.0, 27.0]);
        let mut held = touching(Some((260, 20)));
        assert!(!plate.input(&mut held));
        assert_eq!(held.touch, Some((260, 20)));
    }

    #[test]
    fn a_window_runs_its_corner_pieces_on_along_the_sides() {
        let corner = Picture { width: 2, height: 2, texels: vec![[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255, 255, 255, 255]] };
        let mut canvas = Canvas::new(8.0, 6.0);
        canvas.window([0.0, 0.0, 8.0, 6.0], [2.0; 4], (&corner, &corner), WHITE, Some(BLACK));
        let at = |x: usize, y: usize| canvas.texels[y * canvas.width + x].map(|channel| (channel * 255.0).round() as u8);
        // the outer corner texel in each corner, the inner one along the top's middle, and the fill
        assert_eq!(at(0, 0), [255, 0, 0, 255]);
        assert_eq!(at(15, 0), [255, 0, 0, 255]);
        assert_eq!(at(15, 11), [255, 0, 0, 255]);
        assert_eq!(at(8, 0)[..2], [0, 255]);
        assert_eq!(at(8, 6), [0, 0, 0, 255]);
    }
}
