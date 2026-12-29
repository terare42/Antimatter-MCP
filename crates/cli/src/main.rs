// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `antimatter`: the MCP server, the Claude Code hooks and the connections to other apps in one program.

mod care;
mod hook;
mod manage;
mod more;
mod say;
mod serve;
mod tools;

use std::fs::File;
use std::io::Read as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use antimatter_core::apps::{self, App};
use antimatter_core::error::{Result, refused};
use antimatter_core::paths::Paths;
use antimatter_core::setup;
use antimatter_core::store::Store;

const HELP: &str = "\
Antimatter: permanent memory for Claude Code and other AI apps

  antimatter install          connect to Claude Code
  antimatter uninstall        disconnect; the archive stays
  antimatter apps             apps that can use the archive, and which are connected
  antimatter connect <app>    let an app use the archive; \"all\" for every app found here
  antimatter disconnect <app> take the connection out; \"all\" for every app
  antimatter setup            what the installer does: the first time every app found here is connected,
                              later only the connected ones are renewed; --remove takes all of it out
  antimatter status           size and state of the archive
  antimatter import <file>    take in the chats of a ChatGPT, claude.ai or Gemini export (.zip or .json),
                              or take over a ClaudeContext archive (context.db)
  antimatter serve            run as an MCP server (the connected apps do this)
  antimatter hook             run as a hook (Claude Code does this)
  antimatter --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let paths = Paths::from_env();
    let done = match args[..] {
        ["serve"] => {
            serve::serve(&paths);
            Ok(())
        }
        ["hook"] => {
            hook::run(&paths);
            Ok(())
        }
        ["install"] => install(&paths),
        ["uninstall"] => uninstall(&paths),
        ["apps"] => {
            show_apps(&paths);
            Ok(())
        }
        ["setup"] => set_up(&paths),
        ["setup", "--remove"] => {
            let done = disconnect_all(&paths);
            apps::start_over(&paths).and(done)
        }
        ["connect", "all"] => connect_all(&paths),
        ["connect", app] => App::from_id(app).and_then(|app| connect(&paths, app)),
        ["disconnect", "all"] => disconnect_all(&paths),
        ["disconnect", app] => App::from_id(app).and_then(|app| disconnect(&paths, app)),
        ["status"] => open(&paths).and_then(|s| say::status(&s)).map(|text| println!("{text}")),
        ["import", file] => import(&paths, Path::new(file)),
        ["--version" | "-V"] => {
            println!("antimatter {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [] | ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("antimatter: {e}");
            ExitCode::FAILURE
        }
    }
}

fn open(paths: &Paths) -> Result<Store> {
    Store::open(paths.clone(), Duration::from_secs(30))
}

fn import(paths: &Paths, file: &Path) -> Result<()> {
    let mut start = Vec::new();
    File::open(file)?.take(16).read_to_end(&mut start)?;
    if start == b"SQLite format 3\0" {
        let count = open(paths)?.import_legacy(file)?;
        println!("{count} messages taken over from {}", file.display());
        return Ok(());
    }
    let done = open(paths)?.import_chats(file)?;
    println!(
        "{}: {} new messages in {} chats, {} known already, {} chats or entries skipped",
        done.source, done.messages, done.chats, done.already, done.skipped
    );
    Ok(())
}

fn show_apps(paths: &Paths) {
    for app in apps::list(paths) {
        let state = match (app.connected, app.found) {
            (true, _) => "connected",
            (false, true) => "not connected",
            (false, false) => "not found on this computer",
        };
        println!("{:<16}{:<18}{state}", app.id, app.name);
    }
}

fn connect(paths: &Paths, app: App) -> Result<()> {
    if app == App::ClaudeCode {
        return install(paths);
    }
    apps::connect(paths, app, &std::env::current_exe()?)?;
    println!("Antimatter is connected to {0}. Restart {0} to use it.", app.name());
    Ok(())
}

fn connect_all(paths: &Paths) -> Result<()> {
    say_connected(apps::connect_found(paths, &std::env::current_exe()?)?)
}

fn set_up(paths: &Paths) -> Result<()> {
    say_connected(apps::set_up(paths, &std::env::current_exe()?)?)
}

fn say_connected(tried: Vec<(App, Result<()>)>) -> Result<()> {
    let mut failed = Vec::new();
    for (app, done) in tried {
        match done {
            Ok(()) => println!("Antimatter is connected to {0}. Restart {0} to use it.", app.name()),
            Err(e) => failed.push(format!("{} ({e})", app.name())),
        }
    }
    all_or("Not connected", &failed)
}

fn disconnect_all(paths: &Paths) -> Result<()> {
    let failed: Vec<_> = apps::disconnect_all(paths).iter().map(|(app, e)| format!("{} ({e})", app.name())).collect();
    println!("Antimatter is disconnected. The archive stays in {}.", paths.home.display());
    all_or("Still connected", &failed)
}

fn all_or(what: &str, failed: &[String]) -> Result<()> {
    if failed.is_empty() { Ok(()) } else { Err(refused("not_all", format!("{what}: {}", failed.join("; ")))) }
}

fn disconnect(paths: &Paths, app: App) -> Result<()> {
    if app == App::ClaudeCode {
        return uninstall(paths);
    }
    apps::disconnect(paths, app)?;
    println!("Antimatter is disconnected from {}. The archive stays.", app.name());
    Ok(())
}

fn install(paths: &Paths) -> Result<()> {
    setup::install(paths, &std::env::current_exe()?)?;
    println!("Antimatter is connected to Claude Code.");
    println!("Program: {}", setup::program(paths).display());
    println!("Archive: {}", paths.database().display());
    println!("Start a new Claude Code session to use it.");
    Ok(())
}

fn uninstall(paths: &Paths) -> Result<()> {
    setup::uninstall(paths)?;
    println!("Antimatter is disconnected from Claude Code.");
    println!("The archive and the program stay in {}.", paths.home.display());
    Ok(())
}
