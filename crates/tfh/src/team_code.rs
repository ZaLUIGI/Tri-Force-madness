//! a team kept to friends: its code under the sage's line once it's made and on the pause page after, and the box a code is
//! typed in while he waits for one; what the player picked reaches the console's wireless, see sage_rooms

use zakuro::egui::{self, Align2, Color32, FontId};
use zakuro::{BottomScreen, InputState, Memory, PadState, System, TopScreen};

use crate::sage_rooms::{Rooms, Said};

/// where his text box's third line starts and how tall its letters are, in the top screen's points
const THIRD_LINE: (f32, f32) = (28.0, 214.0);
const LETTERS: f32 = 15.0;
const INK: Color32 = Color32::from_rgb(64, 56, 48);
/// frames A is held for the player once the code's given, to go on past his line
const PRESS: u8 = 8;
/// what the box shows b4 anything's typed
const HINT: &str = "K7MQ2X";

#[derive(Default)]
pub struct TeamCode {
    rooms: Rooms,
    /// the player's answer for the team about to open, not yet told to the console, and kept till it opens
    keep: Option<bool>,
    keeping: bool,
    /// the code being typed while he waits, the one given and not yet told to the console
    typing: Option<String>,
    given: Option<String>,
    press: u8,
    /// the code of the team the player opened for friends only
    code: Option<String>,
}

impl TeamCode {
    /// after each frame, his lines of ours
    pub fn look(&mut self, memory: &mut Memory) {
        match self.rooms.look(memory) {
            Some(Said::Open) => self.keep = Some(false),
            Some(Said::Kept) => self.keep = Some(true),
            Some(Said::AskCode) => self.typing = Some(String::new()),
            Some(Said::MadeKept) | None => {}
        }
    }

    pub fn update(&mut self, system: &mut System) {
        if let Some(kept) = self.keep.take() {
            self.keeping = kept;
            system.services.uds.keep_next_room(kept);
        }
        if let Some(code) = self.given.take() {
            system.services.uds.join_by_code(&code);
        }
    }

    /// the buttons stay off the game while a code's typed, then A goes on past his line
    pub fn input(&mut self, mut input: InputState) -> InputState {
        if self.typing.is_some() {
            return InputState::default();
        }
        if self.press > 0 {
            self.press -= 1;
            input.buttons |= PadState::A;
        }
        input
    }

    pub fn room_joined(&mut self, invite: Option<&zakuro::RoomInvite>) {
        self.code = invite.filter(|invite| invite.hosting && self.keeping).map(|invite| invite.code.clone());
        if invite.is_none() {
            self.keeping = false;
        }
    }

    pub fn typing(&self) -> bool {
        self.typing.is_some()
    }

    /// the box a code's typed in, over the bottom screen; Enter gives it, Escape gives none so he finds no team
    pub fn draw_box(&mut self, ctx: &egui::Context, screen: &BottomScreen) {
        let Some(typed) = self.typing.as_mut() else { return };
        let mut given = None;
        egui::Area::new(egui::Id::new("team code box")).fixed_pos(screen.at(40.0, 100.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let width = screen.at(280.0, 0.0).x - screen.at(40.0, 0.0).x - 16.0;
                let field = ui.add(egui::TextEdit::singleline(typed).hint_text(HINT).font(FontId::monospace(18.0)).desired_width(width));
                if !field.has_focus() && !field.lost_focus() {
                    field.request_focus();
                }
                let (enter, escape) = ui.input(|input| (input.key_pressed(egui::Key::Enter), input.key_pressed(egui::Key::Escape)));
                if escape {
                    given = Some(String::new());
                } else if enter && field.lost_focus() {
                    given = Some(typed.clone());
                }
            });
        });
        if given.is_some() {
            self.typing = None;
            self.given = given;
            self.press = PRESS;
        }
    }

    /// the team's code on his text box's third line, while he says it's made
    pub fn draw_code(&self, ctx: &egui::Context, screen: &TopScreen) {
        let (Some(code), Some(Said::MadeKept)) = (&self.code, self.rooms.showing()) else { return };
        let scale = (screen.at(0.0, 1.0) - screen.at(0.0, 0.0)).length();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("team code")));
        painter.text(screen.at(THIRD_LINE.0, THIRD_LINE.1), Align2::LEFT_CENTER, code, FontId::proportional(LETTERS * scale), INK);
    }

    /// the pause page's part: the code of the team kept to friends, to read out or copy
    pub fn page(&self, ui: &mut egui::Ui) {
        let Some(code) = &self.code else { return };
        ui.horizontal(|ui| {
            ui.label("Your team's code:");
            ui.monospace(code);
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(code.clone());
            }
        });
    }
}
