mod blocker;
mod model;
mod reader;
mod ui;
mod webview;

use gtk4::prelude::*;
use gtk4::Application;
use ui::AppController;

const APP_ID: &str = "app.searchbrowser.SearchLinux";

fn main() -> gtk4::glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(|app| {
        let ctrl = AppController::build(app);
        ctrl.window.present();
    });
    app.run()
}
