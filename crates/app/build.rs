// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Only what is listed here can be called from the window, and only as the capability file allows.
const COMMANDS: &[&str] = &[
    "start",
    "overview",
    "chats",
    "chat",
    "strip",
    "messages",
    "message",
    "search",
    "notes",
    "note_save",
    "delete",
    "brain",
    "brain_save",
    "brain_step",
    "catalog",
    "entry",
    "switch",
    "skip",
    "forget",
    "traces",
    "purge",
    "shield",
    "leaks",
    "mask",
    "timeline",
    "ledger",
    "usage",
    "backup",
    "connect",
    "connect_all",
    "disconnect",
    "update",
    "update_state",
    "update_check",
    "update_get",
    "keep_drafts",
    "keep_language",
    "show_folder",
    "trash",
    "restore",
    "empty_trash",
    "compressible",
    "compress",
    "backups",
    "delete_backup",
    "restore_backup",
    "everything",
    "forget_everything",
    "gemini_state",
    "gemini_way",
    "gemini_models",
    "gemini_model",
    "gemini_key",
    "gemini_sign_in",
    "gemini_sign_out",
    "gemini_chats",
    "gemini_delete",
    "gemini_page",
    "servers_find",
    "servers_added",
    "server_add",
    "server_remove",
    "project_map",
    "map_about",
    "habits",
    "habit_accept",
    "habit_dismiss",
    "stale",
    "stale_right",
    "open_ends",
    "open_end_close",
    "private_folders",
    "private_folder_add",
    "private_folder_remove",
    "import_chats",
    "summary_save",
    "skill_draft",
    "skill_save",
    "installed_check",
    "installed_trust",
];

/// The window is packed together with the program, which `release.py` puts in `binaries`. Tests need
/// no more than a file of that name, so that a fresh copy of the source builds without a release.
fn stand_in() -> std::io::Result<()> {
    let var = |name| std::env::var(name).unwrap_or_default();
    if var("PROFILE") != "debug" {
        return Ok(());
    }
    let end = if var("CARGO_CFG_TARGET_OS") == "windows" { ".exe" } else { "" };
    let file = std::path::Path::new("binaries").join(format!("antimatter-{}{end}", var("TARGET")));
    if file.exists() {
        return Ok(());
    }
    std::fs::create_dir_all("binaries")?;
    std::fs::write(file, "")
}

fn main() {
    if let Err(e) = stand_in() {
        println!("cargo::warning=binaries: {e}");
    }
    let app = tauri_build::AppManifest::new().commands(COMMANDS);
    if let Err(e) = tauri_build::try_build(tauri_build::Attributes::new().app_manifest(app)) {
        eprintln!("{e:#}");
        std::process::exit(1);
    }
}
