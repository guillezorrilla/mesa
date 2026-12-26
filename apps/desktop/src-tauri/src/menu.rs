//! The macOS app menu: Tauri's default, but About Mesa opens the app's own About screen (#478),
//! with the links and licenses the native panel lacks, by telling the renderer on `menu://about`,
//! and Quit Mesa asks first (quit.rs), where the native one ends the app at once.

use tauri::menu::{Menu, MenuItem, MenuItemKind};
use tauri::{App, Emitter};

use crate::quit;

const ABOUT: &str = "about";
const QUIT: &str = "quit";

pub fn install(app: &App) -> tauri::Result<()> {
    let menu = Menu::default(app.handle())?;
    // The app menu comes first, the native About panel first in it and Quit last.
    if let Some(MenuItemKind::Submenu(app_menu)) = menu.items()?.into_iter().next() {
        app_menu.remove_at(0)?;
        let about = MenuItem::with_id(app, ABOUT, "About Mesa", true, None::<&str>)?;
        app_menu.insert(&about, 0)?;
        app_menu.remove_at(app_menu.items()?.len() - 1)?;
        let quit = MenuItem::with_id(app, QUIT, "Quit Mesa", true, Some("CmdOrCtrl+Q"))?;
        app_menu.append(&quit)?;
    }
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        if event.id() == ABOUT {
            let _ = app.emit("menu://about", ());
        } else if event.id() == QUIT {
            quit::ask(app);
        }
    });
    Ok(())
}
