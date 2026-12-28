# Developing Antimatter

| Folder | |
|---|---|
| `crates/core` | archive, search, brains, catalog, trash, backups, secret shield, setup |
| `crates/net` | everything that uses the network: updates, skills, Gemini |
| `crates/cli` | the MCP server, the hooks and the commands |
| `crates/app` | the desktop app (Tauri 2, plain HTML, CSS and JavaScript) |

```
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
node crates/app/dev/languages.mjs
```

`ANTIMATTER_HOME`, `ANTIMATTER_APP_DATA` and `CLAUDE_CONFIG_DIR` point Antimatter at other folders, so a trial does not touch your real archive.

On Windows the linker fails on paths longer than 260 characters. If the project lies deep in other folders, set `CARGO_TARGET_DIR` to a short one.

## Texts

Turkish and English are in `crates/app/ui/strings.js`, the 16 others in `crates/app/ui/lang/`. `languages.mjs` checks that none is missing. The translations, also those of the README in `readme/`, were made by a language model and not checked by native speakers. Corrections are welcome.

## Building

- `python release.py` builds the two programs into `dist/`.
- `python release.py --bundle` also makes the installer.
- `python release.py --source` packs the source without anything private or built.
- `python release.py --update <key file>` makes the signed files of an update.

## Publishing an update

The app looks for updates in the GitHub repository named in `crates/net/src/update.rs` and installs only files signed with the key whose public half is written there. For a fork, change both: `cargo run -p antimatter-net --example publish -- new-key <file>` makes a key pair.

1. Raise `version` in `Cargo.toml` and put what is new at the top of `crates/app/ui/notes.js`; `release.py` stops when the two versions differ.
2. Run `python release.py --bundle --update <key file>`.
3. Push a branch `files-v<version>` that holds only the four files in `dist/update/`, the installer and `notes.md` (its first line is the title of the release).
4. Push the tag `v<version>`. `.github/workflows/release.yml` checks the files, attaches them to a draft and publishes it when all are there. Delete the branch afterwards.

By hand it works too: attach the same five files to a new GitHub release, and publish it only after all of them are attached.

Keep the key file outside this folder and keep a copy. Without it, installed copies cannot be updated any more.

## Measurements

On one Windows 11 desktop computer, with a test archive of 2 billion tokens (3.6 million messages, 7.7 GB), the slowest everyday operation took about 0.3 seconds. Looking for a text in the whole archive to delete it took 11 seconds the first time and 5 the second.

`cargo run --release --example accuracy -- <antimatter folder> <project folder> <questions file>` measures the search: each line of the file holds the words to search for, a tab, and a text that only the right record contains. On the author's own archive (about 24,000 messages) with 25 questions, 20 had the right record in first place and 23 among the first five. The author's helper wrote the questions knowing the answers, so expect less from vague ones.

`crates/cli/src/serve_tests.rs` holds a budget for the tool definitions. A new tool or a longer description that breaks it has to save the characters elsewhere.
