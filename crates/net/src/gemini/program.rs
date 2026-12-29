// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Google way: the user's own, unchanged Antigravity program (`agy`), started without a window.
//! Its sign-in lives in the system's keychain, and nothing here looks for it.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use antimatter_core::error::{Error, Result, refused};
use serde_json::Value;

use super::files::Folder;

const FILE: &str = if cfg!(windows) { "agy.exe" } else { "agy" };
/// The program is told to give up a minute before it is stopped from here.
const PATIENCE: Duration = Duration::from_secs(11 * 60);
/// Windows takes about 32,000 characters in a command line.
const LONGEST_ARGUMENT: usize = 20_000;
const LONGEST_OUTPUT: u64 = 32 << 20;

const ABOUT: &str = "You are talking with Claude, another AI assistant, which writes to you on behalf of its user. \
Answer the message below. The files that belong to this conversation are in the current folder. If you are asked \
for a file, write it into the current folder. Work only in this folder.";

pub fn find() -> Option<PathBuf> {
    let listed = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect::<Vec<_>>());
    let usual = [
        std::env::var_os("LOCALAPPDATA").map(|folder| Path::new(&folder).join("agy").join("bin")),
        std::env::home_dir().map(|folder| folder.join(".local").join("bin")),
    ];
    // A relative entry would mean whatever folder this process happens to be in.
    listed
        .into_iter()
        .flatten()
        .chain(usual.into_iter().flatten())
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(FILE))
        .find(|file| file.is_file())
}

pub fn signed_in(program: &Path) -> bool {
    run(quiet(program).args(["login", "--status"]), Duration::from_secs(20)).is_ok_and(|done| done.fine)
}

pub fn sign_in(program: &Path) -> Result<()> {
    let mut command = window(program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(broken)?;
    Ok(())
}

/// The program gets a window of its own, in case it has something to say or to ask.
#[cfg(windows)]
fn window(program: &Path) -> Command {
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut command = hidden(Command::new(Path::new(&system).join("System32").join("cmd.exe")));
    // Started from its own folder, so that no path has to survive cmd's rules for quoting.
    command.current_dir(program.parent().unwrap_or(program)).args([
        "/d",
        "/c",
        "start",
        "Google sign-in",
        FILE,
        "login",
    ]);
    command
}

#[cfg(not(windows))]
fn window(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.arg("login");
    command
}

pub fn sign_out(program: &Path) -> Result<()> {
    let done = run(quiet(program).arg("logout"), Duration::from_secs(60))?;
    if done.fine {
        Ok(())
    } else {
        Err(refused("gemini", format!("Signing out did not work. {}", last_words(&done.errors))))
    }
}

pub fn models(program: &Path) -> Result<Vec<String>> {
    let done = run(quiet(program).arg("models"), Duration::from_secs(60))?;
    if !done.fine {
        return Err(refused("gemini", format!("The list of models could not be read. {}", last_words(&done.errors))));
    }
    let names = done.output.split(|c: char| c.is_whitespace() || c == '*');
    let mut models: Vec<String> =
        names.filter(|w| w.contains('-') && super::model_name(w).is_ok()).map(str::to_owned).collect();
    models.dedup();
    Ok(models)
}

pub fn ask(
    program: &Path,
    folder: &Folder,
    log: &mut Value,
    model: Option<&str>,
    text: &str,
    sent: &[String],
) -> Result<(String, Vec<PathBuf>)> {
    let mut prompt = format!("{ABOUT}\n");
    if !sent.is_empty() {
        prompt.push_str(&format!("New files with this message: {}\n", sent.join(", ")));
    }
    let long = text.encode_utf16().count() > LONGEST_ARGUMENT;
    let letter = if long { Some(folder.put("message.md", text.as_bytes())?) } else { None };
    match &letter {
        Some(name) => prompt.push_str(&format!("\nThe message is long. Read all of it in the file {name}.")),
        None => prompt.push_str(&format!("\nThe message:\n{text}")),
    }

    let before = folder.look();
    let mut command = quiet(program);
    command.current_dir(folder.root()).arg("-p").arg(prompt);
    command.args(["--output-format", "json", "--mode", "accept-edits", "--sandbox", "--print-timeout", "10m"]);
    if let Some(model) = model {
        command.args(["--model", model]);
    }
    if let Some(id) = log["conversation"].as_str() {
        command.args(["--conversation", id]);
    }
    let done = run(&mut command, PATIENCE);
    if let Some(name) = letter {
        folder.drop_files(&[name])?;
    }
    let done = done?;
    let answer = last_object(&done.output);
    let said = |field: &str| answer.as_ref().and_then(|a| a[field].as_str()).unwrap_or_default().trim().to_owned();
    let (status, mut response, error) = (said("status"), said("response"), said("error"));
    if !done.fine || (!status.is_empty() && status != "SUCCESS") || response.is_empty() {
        let why = if error.is_empty() { last_words(&done.errors) } else { error };
        return Err(refused("gemini", format!("Gemini gave no answer. {status} {why}").trim().to_owned()));
    }
    let id = said("conversation_id");
    // It goes back onto a command line with the next message.
    if !id.is_empty()
        && id.len() <= 100
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !id.starts_with('-')
    {
        log["conversation"] = id.into();
    }
    // What needed an approval was left undone, and the program says so only here.
    if done.errors.to_lowercase().contains("denied") {
        response.push_str("\n\n[Google's program refused some actions that would have needed an approval.]");
    }
    Ok((response, folder.new_since(&before)))
}

struct Done {
    fine: bool,
    output: String,
    errors: String,
}

/// The program gets none of the user's keys: they are not its business, and with a Gemini key it would not
/// use the sign-in.
fn quiet(program: &Path) -> Command {
    let mut command = hidden(Command::new(program));
    for (name, _) in std::env::vars_os() {
        let upper = name.to_string_lossy().to_uppercase();
        if ["KEY", "TOKEN", "SECRET", "PASSWORD", "CREDENTIAL"].iter().any(|word| upper.contains(word)) {
            command.env_remove(name);
        }
    }
    command
}

#[cfg(windows)]
fn hidden(mut command: Command) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// A group of its own, so that it can be stopped with everything it started.
#[cfg(not(windows))]
fn hidden(mut command: Command) -> Command {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
    command
}

/// Stops a program started with `hidden`, together with the programs it started. What cannot be stopped is left.
fn stop_family(id: u32) {
    #[cfg(windows)]
    let mut command = {
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut command = hidden(Command::new(Path::new(&system).join("System32").join("taskkill.exe")));
        command.args(["/T", "/F", "/PID", &id.to_string()]);
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = Command::new("/bin/kill");
        command.args(["-KILL", "--", &format!("-{id}")]);
        command
    };
    let _ = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

fn run(command: &mut Command, patience: Duration) -> Result<Done> {
    let mut child =
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(broken)?;
    // Both are read while the program runs; a full pipe would stop it.
    let output = child.stdout.take().map(collect);
    let errors = child.stderr.take().map(collect);
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > patience {
            stop_family(child.id());
            // It may be gone already, which is what was wanted.
            let _ = child.kill();
            child.wait()?;
            return Err(refused("gemini", "Gemini took too long, so its program was stopped."));
        }
        thread::sleep(Duration::from_millis(50));
    };
    // Something the program left running may hold the pipes open; that is not worth waiting for.
    let read = |part: Option<Receiver<String>>| {
        part.and_then(|p| p.recv_timeout(Duration::from_secs(10)).ok()).unwrap_or_default()
    };
    Ok(Done { fine: status.success(), output: read(output), errors: read(errors) })
}

fn collect(pipe: impl Read + Send + 'static) -> Receiver<String> {
    let (done, wait) = mpsc::channel();
    thread::spawn(move || {
        let mut pipe = pipe;
        let mut bytes = Vec::new();
        // What was read up to an error is still worth having, and the rest is drained so the program can end.
        let _ = pipe.by_ref().take(LONGEST_OUTPUT).read_to_end(&mut bytes);
        let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        // Nobody may be listening any more.
        let _ = done.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    wait
}

/// The answer is one JSON object, possibly after lines of progress.
fn last_object(output: &str) -> Option<Value> {
    let whole = serde_json::from_str::<Value>(output.trim()).ok().filter(Value::is_object);
    whole.or_else(|| {
        output
            .match_indices('{')
            .filter(|(at, _)| *at == 0 || output[..*at].ends_with('\n'))
            .find_map(|(at, _)| serde_json::from_str::<Value>(output[at..].trim()).ok().filter(Value::is_object))
    })
}

fn last_words(errors: &str) -> String {
    let lines: Vec<&str> = errors.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    lines[lines.len().saturating_sub(3)..].join(" ").chars().take(400).collect()
}

fn broken(why: std::io::Error) -> Error {
    refused("gemini_program", format!("Google's Antigravity program (agy) did not start ({why})."))
}
