// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use antimatter_core::error::Error;
use antimatter_core::paths::{AppFolders, Paths};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::api::{base64, from_base64};
use super::{Access, Message, chats, delete_chat, exchange};

const KEY: &str = "a-key-only-for-this-test";

fn world() -> (TempDir, Paths) {
    let root = tempfile::tempdir().unwrap();
    let at = |name: &str| root.path().join(name);
    let paths = Paths {
        home: at("home"),
        claude: at("claude"),
        claude_json: at("claude.json"),
        app_data: Vec::new(),
        apps: AppFolders {
            claude_desktop: Vec::new(),
            codex: at("codex"),
            gemini: at("cli"),
            opencode: at("opencode"),
        },
        project: at("project"),
    };
    fs::create_dir_all(&paths.project).unwrap();
    fs::create_dir_all(&paths.home).unwrap();
    (root, paths)
}

/// Answers each request with the next of `answers` and hands over what was asked.
fn google(answers: Vec<(u16, Value)>) -> (Access, Receiver<(String, Value)>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("http://{}", server.local_addr().unwrap());
    let (tell, asked) = mpsc::channel();
    thread::spawn(move || {
        for (status, answer) in answers {
            let (stream, _) = server.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let (mut head, mut length) = (String::new(), 0);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
                head.push_str(&line);
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            tell.send((head, serde_json::from_slice(&body).unwrap_or(Value::Null))).unwrap();
            let answer = answer.to_string();
            let length = answer.len();
            let head = format!("HTTP/1.1 {status} X\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n");
            reader.into_inner().write_all((head + &answer).as_bytes()).unwrap();
        }
    });
    (Access::Key { host, key: KEY.to_owned() }, asked)
}

fn says(parts: Value) -> (u16, Value) {
    (200, json!({"candidates": [{"content": {"role": "model", "parts": parts}, "finishReason": "STOP"}]}))
}

fn code(error: &Error) -> &str {
    match error {
        Error::Refused { code, .. } => code,
        other => panic!("{other}"),
    }
}

#[test]
fn a_conversation_keeps_its_files_and_its_signatures() {
    let (_root, paths) = world();
    fs::write(paths.project.join("plan.txt"), "the plan").unwrap();
    let (access, asked) = google(vec![
        says(json!([{"text": "Nice plan.", "thoughtSignature": "sig-1"}])),
        says(json!([{"text": "Same as before."}])),
    ]);
    let files = [PathBuf::from("plan.txt")];
    let first = exchange(&paths, &access, None, &Message { text: "Look at this", files: &files, ..Message::default() })
        .unwrap();
    assert_eq!(first.text, "Nice plan.");
    let (head, body) = asked.recv().unwrap();
    assert!(head.starts_with("POST /v1beta/models/gemini-flash-latest:generateContent"));
    assert!(head.contains(KEY) && !head.lines().next().unwrap().contains(KEY));
    assert_eq!(body["contents"][0]["parts"][1]["inlineData"]["data"], base64(b"the plan"));

    let next = Message { text: "And now?", chat: Some(&first.chat), ..Message::default() };
    assert_eq!(exchange(&paths, &access, None, &next).unwrap().chat, first.chat);
    let (_, body) = asked.recv().unwrap();
    assert_eq!(body["contents"][1]["parts"][0], json!({"text": "Nice plan.", "thoughtSignature": "sig-1"}));
    assert_eq!(body["contents"][0]["parts"][1]["inlineData"]["data"], base64(b"the plan"));

    let kept = fs::read_to_string(paths.home.join("gemini").join(&first.chat).join("chat.json")).unwrap();
    assert!(!kept.contains(KEY) && !kept.contains(&base64(b"the plan")));
    let all = chats(&paths).unwrap();
    assert_eq!((all.len(), all[0].turns, all[0].title.as_str()), (1, 2, "Look at this"));
    delete_chat(&paths, &first.chat).unwrap();
    assert!(chats(&paths).unwrap().is_empty());
}

#[test]
fn files_come_back_and_stay_in_their_folder() {
    let (_root, paths) = world();
    let call =
        |name: &str| json!({"functionCall": {"name": "save_file", "id": "7", "args": {"name": name, "content": "hi"}}});
    let (access, asked) = google(vec![
        says(
            json!([call("../../../evil.txt"), call("evil.txt"), {"inlineData": {"mimeType": "image/png", "data": base64(b"png")}}]),
        ),
        says(json!([{"text": "Done."}])),
    ]);
    let answer = exchange(&paths, &access, None, &Message { text: "Files please", ..Message::default() }).unwrap();
    let folder = paths.home.join("gemini").join(&answer.chat).join("files");
    let names = ["evil.txt", "evil-2.txt", "gemini.png"];
    assert_eq!(answer.files, names.map(|n| folder.join(n)));
    assert_eq!(fs::read(&answer.files[2]).unwrap(), b"png");
    asked.recv().unwrap();
    let (_, second) = asked.recv().unwrap();
    assert_eq!(second["contents"][2]["parts"][0]["functionResponse"]["response"]["saved_as"], "evil.txt");
    assert_eq!(second["contents"][2]["parts"][0]["functionResponse"]["id"], "7");
    assert_eq!(
        second["contents"][1]["parts"][2],
        json!({"inlineData": {"mimeType": "image/png", "data": base64(b"png")}})
    );
}

#[test]
fn a_failure_leaves_nothing_and_names_no_key() {
    let (_root, paths) = world();
    fs::write(paths.project.join("a.txt"), "a").unwrap();
    let (access, _asked) = google(vec![(403, json!({"error": {"message": format!("bad key {KEY}")}}))]);
    let files = [PathBuf::from("a.txt")];
    let error =
        exchange(&paths, &access, None, &Message { text: "Hi", files: &files, ..Message::default() }).unwrap_err();
    assert_eq!(code(&error), "gemini_key");
    assert!(!error.to_string().contains(KEY));
    assert_eq!(fs::read_dir(paths.home.join("gemini")).unwrap().count(), 0);
}

#[test]
fn credentials_are_not_sent() {
    let (_root, paths) = world();
    let secret = "password = \"kX9#mQ2vLp7wRt4z\"";
    fs::write(paths.project.join("notes.txt"), secret).unwrap();
    fs::write(paths.project.join(".env"), "A=1").unwrap();
    fs::write(paths.home.join("archive.db"), "x").unwrap();
    let access = Access::Key { host: "http://127.0.0.1:9".to_owned(), key: KEY.to_owned() };
    for file in ["notes.txt", ".env", "../home/archive.db"] {
        let files = [PathBuf::from(file)];
        let error =
            exchange(&paths, &access, None, &Message { text: "Hi", files: &files, ..Message::default() }).unwrap_err();
        assert_eq!(code(&error), "gemini_secret", "{file}");
    }
    let error = exchange(&paths, &access, None, &Message { text: secret, ..Message::default() }).unwrap_err();
    assert_eq!(code(&error), "gemini_secret");
}

#[test]
fn credentials_are_found_in_other_encodings_and_programs_folders() {
    let (_root, paths) = world();
    let secret = "password = \"kX9#mQ2vLp7wRt4z\"";
    let mut wide = vec![0xff, 0xfe];
    wide.extend(secret.encode_utf16().flat_map(u16::to_le_bytes));
    fs::write(paths.project.join("wide.txt"), wide).unwrap();
    let mut latin = b"caf\xe9\n".to_vec();
    latin.extend(secret.as_bytes());
    fs::write(paths.project.join("latin.txt"), latin).unwrap();
    fs::create_dir_all(&paths.apps.codex).unwrap();
    fs::write(paths.apps.codex.join("any.txt"), "x").unwrap();
    for file in ["wide.txt", "latin.txt", "../codex/any.txt"] {
        assert_eq!(code(&super::outside(&paths, &[PathBuf::from(file)]).unwrap_err()), "gemini_secret", "{file}");
    }
    fs::write(paths.project.join("data.zip"), b"PK\x03\x04\xff\xfe").unwrap();
    assert_eq!(code(&super::outside(&paths, &[PathBuf::from("data.zip")]).unwrap_err()), "gemini_file");
}

#[test]
fn a_file_outside_the_project_needs_a_yes() {
    let (root, paths) = world();
    fs::write(root.path().join("letter.txt"), "dear").unwrap();
    let files = [PathBuf::from("../letter.txt")];
    let (access, _asked) = google(vec![says(json!([{"text": "Read."}]))]);
    let message = Message { text: "Hi", files: &files, ..Message::default() };
    assert_eq!(code(&exchange(&paths, &access, None, &message).unwrap_err()), "gemini_outside");
    let agreed: Vec<PathBuf> = super::outside(&paths, &files).unwrap().into_iter().map(|(path, _)| path).collect();
    assert_eq!(agreed.len(), 1);
    assert_eq!(exchange(&paths, &access, None, &Message { agreed: &agreed, ..message }).unwrap().text, "Read.");
}

#[test]
fn an_answer_or_a_record_of_the_wrong_shape_is_an_error() {
    let (_root, paths) = world();
    let (access, _asked) = google(vec![(200, json!({"promptFeedback": {"blockReason": "SAFETY"}})), (200, json!({}))]);
    for _ in 0..2 {
        let error = exchange(&paths, &access, None, &Message { text: "Hi", ..Message::default() }).unwrap_err();
        assert_eq!(code(&error), "gemini");
    }
    let id = "0b0f1a52-6a55-4a3e-9d0a-111111111111";
    let folder = paths.home.join("gemini").join(id);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("chat.json"), "[1]").unwrap();
    let error = exchange(&paths, &access, None, &Message { text: "Hi", chat: Some(id), ..Message::default() });
    assert_eq!(code(&error.unwrap_err()), "gemini_chat");
}

#[test]
fn an_id_cannot_lead_out_of_the_folder() {
    let (_root, paths) = world();
    fs::create_dir_all(paths.home.join("gemini")).unwrap();
    for id in ["..", "../..", "", "C:\\", "00000000-0000-0000-0000-000000000000"] {
        assert_eq!(code(&delete_chat(&paths, id).unwrap_err()), "no_gemini_chat");
    }
    assert!(paths.home.is_dir());
}

#[test]
fn base64_goes_there_and_back() {
    for bytes in [&b""[..], b"a", b"ab", b"abc", b"\xff\x00\xfe\x01"] {
        assert_eq!(from_base64(&base64(bytes)).unwrap(), bytes);
    }
    assert_eq!(base64(b"Man!"), "TWFuIQ==");
}

/// A stand-in for Google's program: it writes a file and says what it was told.
#[test]
fn the_google_way_runs_the_program_in_the_conversations_folder() {
    let (root, paths) = world();
    let source = root.path().join("fake.rs");
    fs::write(
        &source,
        r##"fn main() {
            let args: Vec<String> = std::env::args().skip(1).collect();
            assert!(std::env::var("GEMINI_API_KEY").is_err());
            std::fs::write("result.csv", "1,2").unwrap();
            let next = args.iter().position(|a| a == "--conversation").map_or("none", |i| &args[i + 1]);
            let plan = std::fs::read_to_string("plan.txt").unwrap();
            println!("working");
            println!("{{\"conversation_id\":\"c-1\",\"status\":\"SUCCESS\",\"response\":\"{plan} {next} {}\"}}", args[0]);
        }"##,
    )
    .unwrap();
    let program = root.path().join(if cfg!(windows) { "agy.exe" } else { "agy" });
    let built = std::process::Command::new("rustc").arg(&source).arg("-o").arg(&program).status().unwrap();
    assert!(built.success());
    fs::write(paths.project.join("plan.txt"), "plan").unwrap();
    let access = Access::Google(program);
    let files = [PathBuf::from("plan.txt")];
    let first =
        exchange(&paths, &access, Some("gemini-x"), &Message { text: "--help", files: &files, ..Message::default() });
    let first = first.unwrap();
    assert_eq!(first.text, "plan none -p");
    assert_eq!(first.files.len(), 1);
    assert!(first.files[0].ends_with("result.csv"));
    let next =
        exchange(&paths, &access, None, &Message { text: "more", chat: Some(&first.chat), ..Message::default() });
    assert_eq!(next.unwrap().text, "plan c-1 -p");
}
