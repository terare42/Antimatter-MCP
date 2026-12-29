// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Everything in Antimatter that uses the network. It does so only when it is told to: to look for skills
//! in the public directory, to download one, to fetch an update, and to send Gemini what the user wants sent.

use std::sync::Arc;
use std::time::Duration;

use antimatter_core::error::{Error, Result, refused};
use serde_json::Value;
use ureq::http::Response;
use ureq::tls::TlsConfig;
use ureq::{Agent, Body};

pub mod directory;
pub mod gemini;
pub mod servers;
pub mod update;

/// No answer that is read into memory is longer than this.
const LONGEST_ANSWER: u64 = 4 << 20;

/// Says which program is asking, and nothing about the user. Only encrypted connections are made.
fn agent(patience: Duration) -> Agent {
    agent_with(patience, 10)
}

/// Follows no redirect, for requests that carry a key.
fn steady_agent(patience: Duration) -> Agent {
    agent_with(patience, 0)
}

fn agent_with(patience: Duration, redirects: u32) -> Agent {
    // Marked deprecated only because it lacks post-quantum key exchange; TLS 1.2 and 1.3 are unaffected.
    #[expect(deprecated)]
    let ring = Arc::new(rustls::crypto::ring::default_provider());
    Agent::config_builder()
        .tls_config(TlsConfig::builder().unversioned_rustls_crypto_provider(ring).build())
        .https_only(!cfg!(test)) // the tests bring a server of their own
        .http_status_as_error(false)
        .max_redirects(redirects)
        .max_redirects_will_error(redirects > 0)
        .user_agent(concat!("antimatter/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(patience))
        .build()
        .into()
}

/// Names that Windows keeps for devices, with any ending.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered =
        |start: &str| stem.strip_prefix(start).is_some_and(|n| n.chars().count() == 1 && !n.starts_with('0'));
    ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT")
}

fn failed(host: &str, why: impl std::fmt::Display) -> Error {
    refused("network", format!("{host} could not be reached or gave no usable answer ({why})."))
}

fn text(host: &str, mut answer: Response<Body>) -> Result<String> {
    if !answer.status().is_success() {
        return Err(failed(host, answer.status()));
    }
    answer.body_mut().with_config().limit(LONGEST_ANSWER).read_to_string().map_err(|e| failed(host, e))
}

fn json(host: &str, answer: Response<Body>) -> Result<Value> {
    serde_json::from_str(&text(host, answer)?).map_err(|e| failed(host, e))
}
