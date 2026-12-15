mod bch;
mod colours;

/// what this program adds to Zakuro while the game runs
#[derive(Default)]
struct Game {
    heroes: colours::Heroes,
}

impl zakuro::GameOverlay for Game {
    fn frame(&mut self, _memory: &mut zakuro::Memory) -> zakuro::OverlayText {
        zakuro::OverlayText::default()
    }

    fn console(&mut self, system: &mut zakuro::System) {
        self.heroes.update(system);
    }

    fn menu_name(&self) -> Option<&str> {
        Some("Hero colours")
    }

    fn menu(&mut self, ctx: &zakuro::egui::Context, open: &mut bool) {
        self.heroes.page(ctx, open);
    }
}

fn main() {
    zakuro::run_with(None, Some(Box::new(Game::default())));
}
