use godot::classes::control::{FocusMode, MouseFilter};
use godot::classes::{Control, Engine, IControl, InputEvent, SceneTree};
use godot::prelude::*;

mod app;
mod audio;
mod map;
mod net;
mod save;
mod sim;
mod ui;
mod world;

use app::App;

#[derive(GodotClass)]
#[class(init, base = Control)]
struct OrbArena {
    base: Base<Control>,
    app: Option<App>,
}

#[godot_api]
impl IControl for OrbArena {
    fn ready(&mut self) {
        let app = {
            let mut base = self.base_mut();
            base.set_mouse_filter(MouseFilter::STOP);
            base.set_focus_mode(FocusMode::ALL);
            base.set_anchors_and_offsets_preset(godot::classes::control::LayoutPreset::FULL_RECT);
            App::new(&mut base)
        };
        self.app = Some(app);
    }

    fn process(&mut self, delta: f64) {
        let Some(mut app) = self.app.take() else {
            return;
        };
        app.update(delta as f32, delta as f32);
        let quit = app.quit_requested;
        self.app = Some(app);
        if quit {
            let ml = Engine::singleton().get_main_loop();
            if let Some(ml) = ml {
                if let Ok(mut tree) = ml.try_cast::<SceneTree>() {
                    tree.quit();
                }
            }
        }
        self.base_mut().queue_redraw();
    }

    fn input(&mut self, event: Gd<InputEvent>) {
        if let Some(mut app) = self.app.take() {
            app.on_input(event);
            self.app = Some(app);
        }
    }

    fn gui_input(&mut self, event: Gd<InputEvent>) {
        if let Some(mut app) = self.app.take() {
            app.on_gui_input(event);
            self.app = Some(app);
        }
    }

    fn draw(&mut self) {
        let Some(mut app) = self.app.take() else {
            return;
        };
        let size = self.base().get_size();
        {
            let mut base = self.base_mut();
            ui::draw(&mut app, &mut base, size);
        }
        self.app = Some(app);
    }
}

#[gdextension]
unsafe impl ExtensionLibrary for OrbArena {}
