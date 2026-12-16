//! the game's save quill over the top screen's corner while the game writes a save the program asked for (autosave),
//! as the game's throbber layout, Gm_Throbber00 in Lyt_Game.arc, draws it: its pictures from the player's dump, its moves from the layout's In, Loop and Out

use zakuro::egui::{self, epaint::Vertex, Color32, Mesh, Pos2, TextureHandle, TextureId, TextureOptions, Vec2};
use zakuro::{System, TopScreen};

use crate::art::{self, Picture};
use crate::{romfs, sarc::Sarc};

const LAYOUTS: &str = "Archive/Common/Lyt_Game.arc";

/// the layout's animations, in frames
const IN: u32 = 5;
const LOOP: u32 = 60;
const OUT: u32 = 5;
/// the quill's middle, in from the top screen's bottom right corner
const CORNER: Vec2 = Vec2::new(28.0, 28.0);

/// a curve's keys as the layout's animations keep them: frame, value and slope
type Keys = &'static [(f32, f32, f32)];
/// how the quill writes in Loop: across, up and its turn in degrees
const WRITE_X: Keys = &[(0.0, 0.0, -0.5), (20.0, -10.0, -0.5), (20.0, -10.0, 0.2), (70.0, 0.0, 0.2)];
const WRITE_Y: Keys = &[(0.0, 0.0, 0.1), (10.0, 1.0, 0.0), (20.0, 0.0, -0.1)];
const WRITE_TURN: Keys = &[(20.0, 0.0, -0.48), (25.0, -5.0, 0.13), (35.0, 2.0, 0.0), (45.0, -5.0, 0.0), (55.0, 2.0, 0.0), (65.0, -5.0, -0.13)];
/// the whole quill growing in In, and the ink dot each Loop
const GROW: Keys = &[(0.0, 0.0, 0.2), (5.0, 1.0, 0.0)];
const SHRINK: Keys = &[(0.0, 1.0, -0.01), (5.0, 0.0, -0.2)];

/// the materials' colours: the shadow's, which takes only the picture's shape, and the ink's
const SHADOW: Color32 = Color32::from_rgba_premultiplied(40, 17, 0, 145);
const INK: Color32 = Color32::from_rgb(85, 64, 24);

/// the pictures in the order the layout draws them: the shadow, the ink dot, the quill under and the one over it
type Art = [Picture; 4];

#[derive(Default)]
pub struct Quill {
    art: Option<Art>,
    textures: Vec<TextureHandle>,
    /// the pictures can't be read, so it never shows
    missing: bool,
    /// frames since it came in, none while it doesn't show
    shown: Option<u32>,
    /// frames since it began to go
    going: Option<u32>,
}

/// a curve's value at a frame, Hermite between keys as the layout plays them
fn at(keys: Keys, frame: f32) -> f32 {
    let (first, last) = (keys[0], keys[keys.len() - 1]);
    if frame <= first.0 {
        return first.1;
    }
    for pair in keys.windows(2) {
        let ((f0, v0, s0), (f1, v1, s1)) = (pair[0], pair[1]);
        if frame < f1 {
            let span = f1 - f0;
            let t = (frame - f0) / span;
            let (t2, t3) = (t * t, t * t * t);
            return (2.0 * t3 - 3.0 * t2 + 1.0) * v0 + (t3 - 2.0 * t2 + t) * span * s0 + (3.0 * t2 - 2.0 * t3) * v1 + (t3 - t2) * span * s1;
        }
    }
    last.1
}

/// a pane's place in the quill's own points, up being up as the layout has it
#[derive(Clone, Copy)]
struct Place {
    at: Vec2,
    turn: f32,
    scale: f32,
}

impl Place {
    /// a pane under this one, at its spot, turned by degrees and scaled
    fn child(self, at: Vec2, degrees: f32, scale: f32) -> Place {
        let (sin, cos) = self.turn.sin_cos();
        let at = at * self.scale;
        Place { at: self.at + Vec2::new(at.x * cos - at.y * sin, at.x * sin + at.y * cos), turn: self.turn + degrees.to_radians(), scale: self.scale * scale }
    }
}

/// a picture's corners on the screen, size wide and high around a place, middle being the quill's middle there:
/// top left, top right, bottom right and bottom left
fn corners(middle: Pos2, place: Place, size: Vec2) -> [Pos2; 4] {
    let half = size / 2.0;
    [(-half.x, half.y), (half.x, half.y), (half.x, -half.y), (-half.x, -half.y)].map(|(x, y)| {
        let corner = place.child(Vec2::new(x, y), 0.0, 1.0).at;
        Pos2::new(middle.x + corner.x, middle.y - corner.y)
    })
}

fn read(title: &zakuro::Title) -> Result<Art, String> {
    let layouts = Sarc::read(romfs::read(title, LAYOUTS)?).ok_or(format!("{LAYOUTS} isn't an archive"))?;
    let picture = |name: &str| {
        let (_, file) = layouts.find(&format!("/{name}.bflim")).ok_or(format!("{LAYOUTS} has no {name}"))?;
        art::layout_picture(file).ok_or(format!("{name} can't be read"))
    };
    let over = picture("MW_SaveIcon_00")?;
    // the shadow's material keeps the quill's shape in one colour
    let shadow = Picture { texels: over.texels.iter().map(|&[_, _, _, alpha]| [255, 255, 255, alpha]).collect(), ..over.clone() };
    Ok([shadow, picture("MW_SaveIcon_02")?, picture("MW_SaveIcon_01")?, over])
}

impl Quill {
    /// once a frame, w/ whether the game writes a save the program asked for; it shows for one loop at least
    pub fn look(&mut self, writing: bool) {
        match (self.shown, self.going) {
            (None, _) => self.shown = writing.then_some(0),
            (Some(_), Some(going)) if going >= OUT => (self.shown, self.going) = (None, None),
            (Some(_), Some(going)) => self.going = Some(going + 1),
            (Some(shown), None) => {
                self.shown = Some(shown + 1);
                if !writing && shown >= IN + LOOP {
                    self.going = Some(0);
                }
            }
        }
    }

    /// reads the pictures the first time it shows
    pub fn load(&mut self, system: &System) {
        if self.shown.is_none() || self.art.is_some() || self.missing {
            return;
        }
        match system.title.as_ref().ok_or("no game".to_owned()).and_then(read) {
            Ok(art) => self.art = Some(art),
            Err(reason) => {
                log::warn!("the save quill can't be drawn: {reason}");
                self.missing = true;
            }
        }
    }

    /// each picture as it shows now, w/ its corners on a top screen width wide, in the game's points, and its tint
    pub fn layers(&self, width: f32) -> Vec<(&Picture, [Pos2; 4], Color32)> {
        let (Some(shown), Some(art)) = (self.shown, &self.art) else { return Vec::new() };
        let (whole, writes) = match self.going {
            Some(going) => (at(SHRINK, going as f32), None),
            None if shown < IN => (at(GROW, shown as f32), None),
            None => (1.0, Some(((shown - IN) % LOOP) as f32)),
        };
        let quill = Place { at: Vec2::ZERO, turn: 0.0, scale: whole };
        let icon = match writes {
            Some(frame) => quill.child(Vec2::new(at(WRITE_X, frame), at(WRITE_Y, frame)), at(WRITE_TURN, frame), 1.0),
            None => quill,
        };
        let dot = icon.child(Vec2::new(3.0, 3.0), -0.488, writes.map_or(0.0, |frame| at(GROW, frame)));
        let layers = icon.child(Vec2::new(-1.0, 0.0), 0.0, 1.0);
        let middle = Pos2::new(width - CORNER.x, 240.0 - CORNER.y);
        let places = [(icon, Vec2::new(33.0, 30.0), SHADOW), (dot, Vec2::splat(16.0), INK), (layers, Vec2::splat(32.0), Color32::WHITE), (layers, Vec2::splat(32.0), Color32::WHITE)];
        art.iter().zip(places).map(|(picture, (place, size, tint))| (picture, corners(middle, place, size), tint)).collect()
    }

    pub fn draw(&mut self, ctx: &egui::Context, screen: &TopScreen) {
        let Some(art) = self.art.as_ref().filter(|_| self.shown.is_some()) else { return };
        if self.textures.is_empty() {
            self.textures = art
                .iter()
                .enumerate()
                .map(|(index, picture)| {
                    let image = egui::ColorImage::from_rgba_unmultiplied([picture.width, picture.height], &picture.bytes());
                    ctx.load_texture(format!("save quill {index}"), image, TextureOptions::LINEAR)
                })
                .collect();
        }
        let textures: Vec<TextureId> = self.textures.iter().map(TextureHandle::id).collect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("save quill")));
        for ((_, corners, tint), texture) in self.layers(screen.width()).into_iter().zip(textures) {
            let mut mesh = Mesh::with_texture(texture);
            for (corner, uv) in corners.into_iter().zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]) {
                mesh.vertices.push(Vertex { pos: screen.at(corner.x, corner.y), uv: Pos2::new(uv.0, uv.1), color: tint });
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(mesh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_meet_their_keys() {
        assert_eq!(at(GROW, -1.0), 0.0);
        assert!((at(GROW, 5.0) - 1.0).abs() < 1e-6);
        assert!((at(WRITE_X, 20.0) + 10.0).abs() < 1e-6);
        let halfway = at(GROW, 2.5);
        assert!(halfway > 0.0 && halfway < 1.0);
    }

    #[test]
    fn shows_a_loop_at_least_then_goes() {
        let mut quill = Quill::default();
        quill.look(true);
        quill.look(false);
        assert!(quill.shown.is_some());
        for _ in 0..IN + LOOP + OUT + 2 {
            quill.look(false);
        }
        assert!(quill.shown.is_none());
    }
}
