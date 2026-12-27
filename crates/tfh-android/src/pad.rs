//! the console's buttons, drawn beside its screens and touched

use std::collections::HashMap;
use std::path::Path;

use zakuro::egui::{pos2, vec2, Align2, Color32, Context, Event, FontId, Id, LayerId, Order, Painter, Pos2, Rect, Stroke, TouchPhase, Vec2};
use zakuro::{GameOverlay, InputState, Memory, OverlayText, PadState};

const FACE: Color32 = Color32::from_rgba_premultiplied(28, 28, 28, 28);
const HELD: Color32 = Color32::from_rgba_premultiplied(110, 110, 110, 110);
const EDGE: Color32 = Color32::from_rgba_premultiplied(120, 120, 120, 120);

#[derive(Default)]
pub struct Pad {
    fingers: HashMap<u64, Finger>,
    held: Held,
}

struct Finger {
    down: Pos2,
    at: Pos2,
}

#[derive(Default)]
struct Held {
    buttons: PadState,
    /// how far the circle pad is pushed, right and up, 1 all the way
    circle: Vec2,
}

struct Button {
    name: &'static str,
    pad: PadState,
    at: Pos2,
    radius: f32,
}

/// where everything goes on a window
struct Places {
    circle: Pos2,
    circle_radius: f32,
    buttons: [Button; 8],
}

impl Places {
    fn new(window: Rect) -> Places {
        let height = window.height();
        // the screens, one over the other, are 400 by 480
        let side = ((window.width() - height * 400.0 / 480.0) / 2.0).max(height * 0.4);
        let (left, right) = (window.left() + side / 2.0, window.right() - side / 2.0);
        let button = |name, pad, x: f32, y: f32, radius: f32| Button { name, pad, at: pos2(x, window.top() + y * height), radius: radius * height };
        let apart = 0.12 * height;
        Places {
            circle: pos2(left, window.top() + 0.6 * height),
            circle_radius: 0.15 * height,
            buttons: [
                button("A", PadState::A, right + apart, 0.6, 0.07),
                button("B", PadState::B, right, 0.72, 0.07),
                button("X", PadState::X, right, 0.48, 0.07),
                button("Y", PadState::Y, right - apart, 0.6, 0.07),
                button("L", PadState::L, left, 0.18, 0.08),
                button("R", PadState::R, right, 0.18, 0.08),
                button("Select", PadState::SELECT, left, 0.91, 0.055),
                button("Start", PadState::START, right, 0.91, 0.055),
            ],
        }
    }

    fn held<'a>(&self, fingers: impl Iterator<Item = &'a Finger>) -> Held {
        let mut held = Held::default();
        for finger in fingers {
            // a finger that started on the circle pad keeps it wherever it slides
            if finger.down.distance(self.circle) < self.circle_radius * 1.4 {
                let push = (finger.at - self.circle) / self.circle_radius;
                let push = push / push.length().max(1.0);
                held.circle = vec2(push.x, -push.y);
                continue;
            }
            for button in &self.buttons {
                held.buttons.set(button.pad, held.buttons.contains(button.pad) || finger.at.distance(button.at) < button.radius * 1.15);
            }
        }
        held
    }

    fn draw(&self, painter: &Painter, held: &Held) {
        let edge = Stroke::new(1.5, EDGE);
        painter.circle(self.circle, self.circle_radius, FACE, edge);
        let knob = self.circle + vec2(held.circle.x, -held.circle.y) * self.circle_radius * 0.6;
        painter.circle(knob, self.circle_radius * 0.45, if held.circle == Vec2::ZERO { FACE } else { HELD }, edge);
        for button in &self.buttons {
            let face = if held.buttons.contains(button.pad) { HELD } else { FACE };
            painter.circle(button.at, button.radius, face, edge);
            let size = if button.name.len() > 1 { 0.5 } else { 0.9 };
            painter.text(button.at, Align2::CENTER_CENTER, button.name, FontId::proportional(button.radius * size), Color32::WHITE);
        }
    }
}

impl GameOverlay for Pad {
    fn frame(&mut self, _memory: &mut Memory) -> OverlayText {
        OverlayText::default()
    }

    fn input(&mut self, _memory: &mut Memory, mut input: InputState) -> InputState {
        input.buttons |= self.held.buttons;
        if self.held.circle != Vec2::ZERO {
            (input.circle_x, input.circle_y) = (self.held.circle.x, self.held.circle.y);
        }
        input
    }

    fn windows(&mut self, ctx: &Context, _data_dir: Option<&Path>, playing: bool) {
        ctx.input(|input| {
            for event in &input.events {
                // fingers lifted over another app never say so
                if matches!(event, Event::WindowFocused(false)) {
                    self.fingers.clear();
                }
                let Event::Touch { id, phase, pos, .. } = *event else { continue };
                match phase {
                    TouchPhase::Start => drop(self.fingers.insert(id.0, Finger { down: pos, at: pos })),
                    TouchPhase::Move => {
                        if let Some(finger) = self.fingers.get_mut(&id.0) {
                            finger.at = pos;
                        }
                    }
                    TouchPhase::End | TouchPhase::Cancel => drop(self.fingers.remove(&id.0)),
                }
            }
        });
        if !playing {
            self.held = Held::default();
            return;
        }
        let places = Places::new(ctx.content_rect());
        self.held = places.held(self.fingers.values());
        places.draw(&ctx.layer_painter(LayerId::new(Order::Background, Id::new("pad"))), &self.held);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finger_steers_while_another_presses() {
        let places = Places::new(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
        let a = places.buttons[0].at;
        // slid far past the pad's edge, over another button
        let steering = Finger { down: places.circle, at: places.buttons[4].at };
        let pressing = Finger { down: a, at: a };
        let held = places.held([&steering, &pressing].into_iter());
        assert_eq!(held.buttons, PadState::A);
        assert_eq!(held.circle, vec2(0.0, 1.0));
    }

    #[test]
    fn nothing_covers_the_screens() {
        let places = Places::new(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
        let screens = 340.0..=940.0;
        for button in &places.buttons {
            assert!(!screens.contains(&(button.at.x + button.radius)) && !screens.contains(&(button.at.x - button.radius)), "{}", button.name);
        }
    }
}
