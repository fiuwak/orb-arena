use godot::classes::control::{FocusMode, MouseFilter};
use godot::classes::{Control, IControl, InputEvent};
use godot::classes::notify::ControlNotification;
use godot::prelude::*;

mod app;
mod audio;
mod drills;
mod map;
mod net;
mod save;
mod sim;
mod ui;
mod weapon;
mod world;

use app::App;

#[derive(GodotClass)]
#[class(init, base = Control)]
struct OrbArena {
    base: Base<Control>,
    app: Option<App>,
    quitting: f64,
}

#[godot_api]
impl IControl for OrbArena {
    fn ready(&mut self) {
        self.base().get_tree().set_auto_accept_quit(false);
        let app = {
            let mut base = self.base_mut();
            base.set_mouse_filter(MouseFilter::STOP);
            base.set_focus_mode(FocusMode::ALL);
            base.set_anchors_and_offsets_preset(godot::classes::control::LayoutPreset::FULL_RECT);
            App::new(&mut base)
        };
        self.app = Some(app);
    }

    fn on_notification(&mut self, what: ControlNotification) {
        let Some(app) = self.app.as_mut() else { return };
        match what {
            ControlNotification::WM_CLOSE_REQUEST => app.quit_requested = true,
            ControlNotification::WM_WINDOW_FOCUS_OUT => app.focus_lost(),
            _ => {}
        }
    }

    fn process(&mut self, delta: f64) {
        if self.quitting > 0.0 {
            self.quitting -= delta;
            if self.quitting <= 0.0 {
                self.base().get_tree().quit();
            }
            return;
        }
        let Some(mut app) = self.app.take() else {
            return;
        };
        if app.quit_requested {
            // Let the audio mixer retire playback references before engine shutdown.
            app.shutdown();
            self.quitting = 0.13;
            return;
        }
        app.update(delta as f32, delta as f32);
        self.app = Some(app);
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
