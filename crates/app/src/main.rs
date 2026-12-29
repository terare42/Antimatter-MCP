#![windows_subsystem = "windows"]
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

mod care;
mod commands;
mod desk;
mod extend;
mod gemini;
mod storage;

use std::sync::Arc;

use antimatter_core::paths::Paths;
use tauri::plugin::{self, TauriPlugin};
use tauri::{Manager, Runtime, Url, WebviewWindow};

use crate::desk::Desk;

fn show(window: &WebviewWindow) {
    // Fails only for a window that is already gone.
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

/// Whether an address is a page of the app: `tauri://localhost`, on Windows `http://tauri.localhost`.
fn is_own_page(url: &Url) -> bool {
    match url.scheme() {
        "tauri" => url.host_str() == Some("localhost"),
        "http" | "https" => url.host_str() == Some("tauri.localhost"),
        _ => false,
    }
}

/// Keeps the window on the app's own page. What is shown is text from any source, and the page can
/// call commands that delete.
fn stay_home<R: Runtime>() -> TauriPlugin<R> {
    plugin::Builder::new("stay-home").on_navigation(|_, url| is_own_page(url)).build()
}

fn main() {
    let paths = Paths::from_env();
    let keeper = paths.clone();
    // Claude Code may not be running, so the app imports too; `keep` lets one process at a time do it.
    std::thread::spawn(move || antimatter_core::keeper::keep(&keeper));
    let desk = Arc::new(Desk::new(paths));
    let ran = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                show(&window);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(stay_home())
        .manage(Arc::clone(&desk))
        .setup(move |app| {
            desk.settle_in();
            if let Some(window) = app.get_webview_window("main") {
                show(&window);
            }
            Ok(())
        })
        .invoke_handler(commands::all())
        .run(tauri::generate_context!());
    if let Err(e) = ran {
        eprintln!("antimatter: the window could not be opened: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apps_own_page_may_be_opened() {
        for (url, own) in [
            ("tauri://localhost/", true),
            ("http://tauri.localhost/index.html", true),
            ("https://example.com/", false),
            ("http://tauri.localhost.example.com/", false),
            ("http://localhost/", false),
            ("file:///C:/Windows/", false),
            ("data:text/html,x", false),
        ] {
            assert_eq!(is_own_page(&url.parse().unwrap()), own, "{url}");
        }
    }
}
