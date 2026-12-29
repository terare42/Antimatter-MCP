// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The key way: the Gemini API with the user's own key.

use std::path::PathBuf;
use std::time::Duration;

use antimatter_core::error::{Error, Result, refused};
use serde_json::{Value, json};
use ureq::Body;
use ureq::http::Response;

use super::files::{Folder, MOST_BYTES, ending, mime};
use crate::{failed, steady_agent};

pub const HOST: &str = "https://generativelanguage.googleapis.com";
const NAME: &str = "Gemini";
const TEXT_MODEL: &str = "gemini-flash-latest";
const PICTURE_MODEL: &str = "gemini-3.1-flash-image";
const PATIENCE: Duration = Duration::from_secs(10 * 60);
/// Pictures come inside the answer.
const LONGEST_ANSWER: u64 = 128 << 20;
/// How often Gemini may save files before it has to answer.
const MOST_ROUNDS: usize = 8;
const MOST_SAVED: usize = 50;

const ABOUT: &str = "You are talking with Claude, another AI assistant, which writes to you on behalf of its user. \
Answer its messages. When you are asked for a text file (code, a document, data), hand it over with save_file \
instead of pasting it into the answer.";

pub fn models(host: &str, key: &str) -> Result<Vec<String>> {
    let answer = steady_agent(Duration::from_secs(30))
        .get(format!("{host}/v1beta/models?pageSize=1000"))
        .header("x-goog-api-key", key)
        .call()
        .map_err(|e| failed(NAME, e))?;
    let list = read(answer, key)?;
    let models = list["models"].as_array().into_iter().flatten();
    Ok(models
        .filter(|m| {
            m["supportedGenerationMethods"].as_array().is_some_and(|all| all.iter().any(|one| one == "generateContent"))
        })
        .filter_map(|m| m["name"].as_str()?.strip_prefix("models/").map(str::to_owned))
        .collect())
}

#[expect(clippy::too_many_arguments, reason = "all of it belongs to the one request")]
pub fn ask(
    host: &str,
    key: &str,
    folder: &Folder,
    log: &mut Value,
    model: Option<&str>,
    image: bool,
    text: &str,
    sent: &[String],
) -> Result<(String, Vec<PathBuf>)> {
    let model = model.unwrap_or(if image { PICTURE_MODEL } else { TEXT_MODEL });
    let draws = image || model.contains("image") || model.contains("banana");

    let mut parts = Vec::new();
    for name in sent {
        let kind = mime(name, &folder.read(name)?).ok_or_else(|| {
            refused(
                "gemini_file",
                format!(
                    "Gemini cannot read {name}. It takes text, PDF, pictures, sound and video; convert the file first."
                ),
            )
        })?;
        parts.push(json!({"text": format!("File: {name}")}));
        parts.push(stored(name, kind));
    }
    parts.push(json!({"text": text}));
    let mut contents = log["contents"].as_array().cloned().unwrap_or_default();
    contents.push(json!({"role": "user", "parts": parts}));

    let mut words = Vec::new();
    let mut received = Vec::new();
    let result = (|| {
        for _ in 0..MOST_ROUNDS {
            let mut content = request(host, key, model, draws, folder, &contents)?;
            let mut results = Vec::new();
            for part in content["parts"].as_array_mut().into_iter().flatten() {
                if part["thought"] != true
                    && let Some(said) = part["text"].as_str()
                {
                    words.push(said.to_owned());
                }
                if let Some(name) = keep_picture(folder, part)? {
                    received.push(name);
                }
                if part["functionCall"].is_object() {
                    let call = &part["functionCall"];
                    let outcome =
                        if received.len() < MOST_SAVED { save(folder, call) } else { Err("too many files".into()) };
                    let response = match outcome {
                        Ok(name) => {
                            received.push(name.clone());
                            json!({"saved_as": name})
                        }
                        Err(why) => json!({"error": why}),
                    };
                    let mut result = json!({"name": call["name"], "response": response});
                    if call["id"].is_string() {
                        result["id"] = call["id"].clone();
                    }
                    results.push(json!({"functionResponse": result}));
                }
            }
            contents.push(content);
            if results.is_empty() {
                return Ok(());
            }
            contents.push(json!({"role": "user", "parts": results}));
        }
        Err(refused("gemini", "Gemini kept saving files without an answer, so it was stopped."))
    })();
    let answer = words.concat().trim().to_owned();
    let result = result.and_then(|()| {
        if answer.is_empty() && received.is_empty() {
            Err(refused("gemini", "Gemini's answer was empty."))
        } else {
            Ok(())
        }
    });
    if let Err(why) = result {
        // The first failure is the one to report.
        let _ = folder.drop_files(&received);
        return Err(why);
    }
    log["contents"] = contents.into();
    Ok((answer, received.iter().map(|name| folder.path(name)).collect()))
}

fn request(host: &str, key: &str, model: &str, draws: bool, folder: &Folder, contents: &[Value]) -> Result<Value> {
    let mut body = json!({"contents": with_files(folder, contents)?});
    if draws {
        body["generationConfig"] = json!({"responseModalities": ["TEXT", "IMAGE"]});
    } else {
        body["systemInstruction"] = json!({"parts": [{"text": ABOUT}]});
        body["tools"] = json!([{"functionDeclarations": [{
            "name": "save_file",
            "description": "Hands a text file over to Claude and its user.",
            "parameters": {
                "type": "OBJECT",
                "properties": {
                    "name": {"type": "STRING", "description": "File name with its ending, without folders"},
                    "content": {"type": "STRING", "description": "The whole content of the file"},
                },
                "required": ["name", "content"],
            },
        }]}]);
    }
    let answer = steady_agent(PATIENCE)
        .post(format!("{host}/v1beta/models/{model}:generateContent"))
        .header("x-goog-api-key", key)
        .header("content-type", "application/json")
        .send(serde_json::to_vec(&body)?.as_slice())
        .map_err(|e| failed(NAME, e))?;
    let mut answer = read(answer, key)?;
    let candidate = answer.pointer_mut("/candidates/0").map(Value::take).unwrap_or_default();
    let has_parts = candidate["content"]["parts"].as_array().is_some_and(|parts| !parts.is_empty());
    if !has_parts {
        let why = [&candidate["finishReason"], &answer["promptFeedback"]["blockReason"]];
        let why = why.iter().find_map(|w| w.as_str()).unwrap_or("no reason given");
        return Err(refused("gemini", format!("Gemini gave no answer ({why}).")));
    }
    let mut content = candidate["content"].clone();
    content["role"] = "model".into();
    Ok(content)
}

/// The conversation is kept with names of files and sent with what is in them.
fn with_files(folder: &Folder, contents: &[Value]) -> Result<Vec<Value>> {
    let mut total = 0;
    let mut contents = contents.to_vec();
    for part in contents.iter_mut().filter_map(|c| c["parts"].as_array_mut()).flatten() {
        let Some(name) = part["storedFile"]["name"].as_str() else { continue };
        let bytes = folder.read(name).map_err(|_| {
            refused(
                "gemini_file",
                format!("{name} is no longer in the conversation's folder. Start a new conversation."),
            )
        })?;
        total += bytes.len() as u64;
        if total > MOST_BYTES {
            return Err(refused(
                "gemini_file",
                "The files of this conversation are together too big. Start a new conversation.",
            ));
        }
        let data = json!({"mimeType": part["storedFile"]["mimeType"], "data": base64(&bytes)});
        if let Some(part) = part.as_object_mut() {
            part.remove("storedFile");
            part.insert("inlineData".to_owned(), data);
        }
    }
    Ok(contents)
}

fn stored(name: &str, kind: &str) -> Value {
    json!({"storedFile": {"name": name, "mimeType": kind}})
}

/// Turns a picture inside the answer into a file. The rest of the part, such as its signature, stays.
fn keep_picture(folder: &Folder, part: &mut Value) -> Result<Option<String>> {
    let Some(data) = part["inlineData"]["data"].as_str() else {
        // Looking a field up must not leave an empty one behind in what goes back to Gemini.
        return Ok(None);
    };
    let kind = part["inlineData"]["mimeType"].as_str().unwrap_or_default().to_owned();
    let bytes = from_base64(data).ok_or_else(|| refused("gemini", "A file in Gemini's answer was damaged."))?;
    if part["thought"] == true {
        // A draft on the way to the picture that was asked for.
        if let Some(part) = part.as_object_mut() {
            part.remove("inlineData");
            part.insert("text".to_owned(), "".into());
        }
        return Ok(None);
    }
    let name = folder.put(&format!("gemini.{}", ending(&kind)), &bytes)?;
    if let Some(part) = part.as_object_mut() {
        part.remove("inlineData");
        part.insert("storedFile".to_owned(), json!({"name": name, "mimeType": kind}));
    }
    Ok(Some(name))
}

fn save(folder: &Folder, call: &Value) -> std::result::Result<String, String> {
    if call["name"] != "save_file" {
        return Err("there is only save_file".to_owned());
    }
    let (Some(name), Some(content)) = (call["args"]["name"].as_str(), call["args"]["content"].as_str()) else {
        return Err("name and content are needed".to_owned());
    };
    folder.put(name, content.as_bytes()).map_err(|e| e.to_string())
}

fn read(mut answer: Response<Body>, key: &str) -> Result<Value> {
    let status = answer.status();
    let text = answer.body_mut().with_config().limit(LONGEST_ANSWER).read_to_string().map_err(|e| failed(NAME, e))?;
    let body = serde_json::from_str::<Value>(&text);
    if status.is_success() {
        return body.map_err(|e| failed(NAME, e));
    }
    let why = body.ok().and_then(|b| b["error"]["message"].as_str().map(str::to_owned)).unwrap_or_default();
    let why: String = why.replace(key, "[key]").chars().take(400).collect();
    Err(explain(status.as_u16(), &why))
}

fn explain(status: u16, why: &str) -> Error {
    match status {
        401 | 403 => refused("gemini_key", format!("Google did not accept the Gemini API key. {why}")),
        400 if why.contains("API key") => {
            refused("gemini_key", format!("Google did not accept the Gemini API key. {why}"))
        }
        429 => refused("gemini_limit", format!("The limit of this Gemini API key is used up for now. {why}")),
        _ => refused("gemini", format!("Gemini refused the request ({status}). {why}")),
    }
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(super) fn base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let at = |i: usize| u32::from(group.get(i).copied().unwrap_or(0));
        let bits = at(0) << 16 | at(1) << 8 | at(2);
        for i in 0..4 {
            if i <= group.len() {
                text.push(char::from(LETTERS[(bits >> (18 - 6 * i) & 63) as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

pub(super) fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut held) = (0u32, 0);
    for letter in text.trim_end_matches('=').bytes() {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        held += 6;
        if held >= 8 {
            held -= 8;
            bytes.push((bits >> held & 0xff) as u8);
        }
    }
    Some(bytes)
}
