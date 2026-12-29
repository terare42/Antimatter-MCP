<img src="crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

**English** · [Türkçe](readme/README.tr.md) · [العربية](readme/README.ar.md) · [Azərbaycanca](readme/README.az.md) · [Deutsch](readme/README.de.md) · [Español](readme/README.es.md) · [Français](readme/README.fr.md) · [हिन्दी](readme/README.hi.md) · [Bahasa Indonesia](readme/README.id.md) · [Italiano](readme/README.it.md) · [日本語](readme/README.ja.md) · [한국어](readme/README.ko.md) · [Nederlands](readme/README.nl.md) · [Polski](readme/README.pl.md) · [Português](readme/README.pt.md) · [Русский](readme/README.ru.md) · [Українська](readme/README.uk.md) · [中文](readme/README.zh.md)

Permanent memory for Claude Code. Antimatter keeps every conversation in one archive on your own computer and gives Claude the tools to find things in it again: earlier chats, what compaction removed from the current one, decisions, solved errors, and the skills, agents and MCP servers you have installed.

![Antimatter: the Decisions page (demo data)](readme/app.png)

## What it does

- **Archive.** Every Claude Code chat is saved by itself. After compaction, Claude still finds the exact words.
- **Brains.** Each chat has a short summary of its goal, decisions and state. A general brain holds what applies everywhere. Older versions can be brought back.
- **Search.** Forgives typing errors, knows exact phrases and unwanted words, and looks in your other projects when this one has nothing.
- **Lessons and decisions.** Errors that were solved, and decisions with their reasons, come back when they matter.
- **Timeline and usage.** What happened on which day, and how many tokens each project used.
- **Secret shield.** Keys, tokens and passwords are recognised by their shape and hidden before they are stored.
- **Compress and delete.** Long tool output can be shortened. What you delete goes to the trash, and before everything is deleted a backup is made.
- **Gemini.** Claude can ask Gemini, send it files and bring back the files it makes. You sign in with your own Google account or use your own API key.
- **Find skills.** `/antimatter-find-skilld` looks for a fitting skill on skillsdirectory.com, uses it and switches it off again.
- **Desktop app.** Read, search, correct and delete what Claude remembers, in 18 languages. Claude can use the same functions itself, through 35 tools.

## What it does not do

The model's context window does not grow. Antimatter stores text outside the window, and Claude brings back the parts it needs. "3 billion tokens" is the size of archive it is built for, not something the model sees at once.

## New in version 2.2

- **Error brake.** Claude is warned before it runs a command again that failed earlier, and sees the solution if there is one.
- **Upkeep.** Suggests a rule when you keep making the same correction, collects work left open, and shows notes about deleted files or notes that contradict each other. Nothing changes until you approve it.
- **Private folders and chats.** What you choose is not archived from then on.
- **Check before installing.** Skills and MCP servers are scanned for suspicious content, and you are told when an installed one changes. The scan cannot catch every danger.
- **Import.** Brings in the chats you downloaded from ChatGPT, claude.ai and Gemini.
- **Skill from a chat, and a summary of the week** as one page that you can share.

## New in version 2

- **Far fewer tokens.** In our test on one real archive, the text added at session start fell from 3,008 to 701 characters, after compaction from 7,068 to 2,097, and over 25 questions from 31,762 to 12,198. It still costs something: it is not zero.
- **Quieter recall.** Old records are shown only when they fit the message well, and not when your `CLAUDE.md` already says the same.
- **Connect all.** One button connects every app that was found.
- **Update.** One button checks, downloads and installs.
- **Map.** Shows the files of a project folder and how they are linked; Claude can ask it too.
- **MCP servers.** Search the public registry, see what will run, then add it to your apps or remove it.

## Install

1. Download `Antimatter_2.2.0_x64-setup.exe` from [Releases](https://github.com/terare42/Antimatter-MCP/releases) and run it.
2. Start a new Claude Code session.

That is all: the installer connects every supported app it finds. The installer is not signed with a paid certificate, so Windows may show a warning.

Version 2.2.0 is made for Windows 11. The tests also pass on Linux and macOS, but the app has not been used there yet. For both you have to build it yourself.

## What gets changed on your computer

| Where | What |
|---|---|
| `~/.antimatter/` | the archive, backups and the program |
| `~/.claude.json` | one MCP server, `Antimatter` |
| `~/.claude/settings.json` | five hooks: session start, each message, before a command, failed tools, compaction |
| `~/.claude/skills/` | two skills: `antimatter` and `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | one marked block that tells Claude to use this memory |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | one MCP server each, if the app is installed |

Everything else in those files stays as it is. Only Claude Code chats are archived by themselves; the other apps can search, read and add notes.

## Gemini

- **With Google:** sign-in runs through Google's own program, [Antigravity CLI](https://antigravity.google/docs/cli), which you install yourself. Antimatter never sees your password or your sign-in tokens.
- **With an API key:** make one in [Google AI Studio](https://aistudio.google.com/apikey) and enter it in the app. It is kept in your system's keychain.

Google may use what is sent through personal accounts and the free API tier to improve its products, and people may read it. Do not send confidential files that way.

Files from outside the open project go to Gemini only after a second, confirmed call, so that Claude can ask you first. Conversations with Gemini are kept apart, in `~/.antimatter/gemini/`; the secret shield and "delete everything" do not cover them.

## Privacy

- The archive stays on your computer. Antimatter uses the internet only for updates, for finding skills and MCP servers and for Gemini, and only when you or Claude ask for it.
- What Claude looks up becomes part of the conversation and goes to the model like any other text.
- The secret shield catches the common kinds of secrets, not every one.
- The archive is not encrypted. Anyone who can read your files can read it.
- Deleting does not change backups you made earlier or Claude Code's own files. Disk space is freed when the trash is emptied.

## Commands

| Command | |
|---|---|
| `antimatter install` | connect to Claude Code |
| `antimatter uninstall` | disconnect; the archive stays |
| `antimatter apps` | supported apps, and which are connected |
| `antimatter connect all` | connect every app found |
| `antimatter disconnect all` | take every connection out |
| `antimatter status` | size and state of the archive |

The program is `~/.antimatter/bin/antimatter`. Write your own rules for Claude in `~/.antimatter/rules.md`; they come before the built-in ones.

## Remove

Uninstall Antimatter in the Windows settings. The connections are taken out and the archive stays. To delete the archive too, delete `~/.antimatter/`.

## Build it yourself

You need [Rust](https://rustup.rs) 1.89 or newer, Python 3 and the [requirements of Tauri 2](https://v2.tauri.app/start/prerequisites/). For the installer also `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

The result is in `dist/`. More for developers: [DEVELOPING.md](DEVELOPING.md).

## Licence

MPL-2.0. See [LICENSE](LICENSE).
