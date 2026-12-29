# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(Tauri 2 desktop window; the interface is plain HTML, CSS and JavaScript embedded in the program.)

## Users

People who use Claude Code every day and want earlier conversations, and what compaction removed, to stay reachable. They open the window beside their editor to read a chat again, find a sentence, correct what a "brain" says, or check that everything is connected. (Inferred from the owner's brief: made for everyone, not only for the owner.)

## Product Purpose

Antimatter archives every Claude Code conversation on the user's own computer and gives Claude tools to find and read it again. Each chat has a brain (goal, decisions, state, next step) and one general brain spans all of them. The window lets a person see, correct and control all of that. Goal: an archive of three billion tokens that stays fast.

## Positioning

What compaction takes out of the context stays on disk, whole, and can be fetched word for word. The archive grows; the model's context window does not.

## Operating Context

- Opened next to a terminal or editor, often for under a minute, sometimes for long reading.
- Real content is long, mixed-language chat text, tool output, file paths and short notes.
- Six places: general brain, chats, search, notes, catalog of installed skills/agents/MCP servers, settings.
- The owner plans new features beyond context; the navigation must be able to grow.

## Capabilities and Constraints

- The window itself loads nothing from outside: strict content security policy, no inline styles in markup. Updates, skills and Gemini go through the Rust side, only on request.
- Token counts are estimates (four characters per token).
- 18 languages: Turkish and English in `strings.js`, the others in `lang/`. Light and dark follow the system.
- Unsaved text is kept as a draft; a brain changed elsewhere raises a conflict, never a silent overwrite.
- Up to 5000 chats in the list and very long chats must stay smooth.
- Windows is tested; macOS and Linux are not.

## Brand Commitments

Name "Antimatter". Own mark: a particle and its antiparticle curling away from one point. The mark in use is the star picture the owner supplied. The visual world is open: the owner rejected the grey and white first look on 2026-12-27 and asked for a strong new design.

## Evidence on Hand

Real archive figures from the program itself. No testimonials, users' numbers or press: do not invent any.

## Product Principles

- Nothing typed or archived is lost without the user saying so.
- The user can see and correct everything the model is told about them.
- Reading comes first; tools stay near and quiet.
- State facts (size, speed, connection) plainly, including when something is off.

## Accessibility & Inclusion

Keyboard use throughout, visible focus, reduced motion, forced colours, contrast of at least 4.5:1.
