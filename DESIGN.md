---
name: Antimatter
description: An archive of every Claude Code chat, found again by colour.
colors:
  deep: "#003868"
  navy: "#06223b"
  sky: "#79c4ee"
  lime: "#a9d13f"
  sun: "#ffcf2e"
  amber: "#ffa02e"
  silver: "#c3cfd8"
  paper: "#ffffff"
  rail: "#eef3f7"
  soft: "#4b6275"
  line: "#d5dfe7"
  wash: "#e9f0f5"
  edge: "#7b91a4"
  link: "#00569c"
  bad: "#b3261e"
typography:
  display:
    fontFamily: "Bahnschrift, DIN Alternate, DIN 2014, Segoe UI, system-ui, sans-serif"
    fontSize: "30px"
    fontWeight: 600
    lineHeight: 1.1
    letterSpacing: "-0.012em"
  title:
    fontFamily: "Bahnschrift, DIN Alternate, DIN 2014, Segoe UI, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 600
    lineHeight: 1.3
  body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.6
  label:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "12.5px"
    fontWeight: 400
rounded:
  mark: "2px"
  control: "5px"
spacing:
  gap: "8px"
  section: "24px"
  page: "36px"
components:
  button-main:
    backgroundColor: "{colors.deep}"
    textColor: "{colors.paper}"
    rounded: "{rounded.control}"
    height: "34px"
    padding: "1px 14px 0"
  button:
    backgroundColor: "{colors.wash}"
    textColor: "{colors.navy}"
    rounded: "{rounded.control}"
    height: "34px"
    padding: "1px 14px 0"
  field:
    backgroundColor: "{colors.deep}"
    textColor: "#f2f8fc"
    padding: "24px 36px"
---

# Design System: Antimatter

## Overview

**Creative North Star: "The Games Wayfinder"**

Visitors crossed the 1972 Munich Games by colour and by sign. Antimatter works the same way: each of its six places owns one flat colour and one sign, in the rail and across the top of its page. You know where you are before you read a word.

Below the coloured field everything is quiet: plain paper, navy ink, thin rules. The colour says where you are, the paper holds what you came to read.

**Key Characteristics:**
- Six places, six flat colours, six signs.
- The skyline: every chat is one block, its height the number of messages, its colour the project.
- DIN lettering for titles and controls, a plain text face for reading.
- No shadows on the page, no gradients, no ornament without a meaning.

## Colors

Clear, unmixed colours on white or on dark navy. The values above are the light scheme; `crates/app/ui/style.css` holds both through `light-dark()`.

### Primary
- **Stadium Blue** (`deep`): the general brain, the band behind every skyline, and the main button in the light scheme. The main button is `sky` in the dark scheme.

### Secondary
- **Lawn Lime** (`lime`): Chats.
- **Signal Sun** (`sun`): Search, and the selection colour.
- **Marker Amber** (`amber`): Notes, and the user's own messages.
- **Tent Sky** (`sky`): Catalog, and Claude's messages.
- **Pylon Silver** (`silver`): Settings.

### Neutral
- **Navy Ink** (`navy`): text on paper and on every light field.
- `soft` for secondary text, `line` for rules, `wash` for resting controls, `edge` for input borders.

### Named Rules
**The One Place, One Colour Rule.** A page shows its own colour in its field and in its rail entry, and never borrows another place's colour for decoration.

**The Red Means Danger Rule.** `bad` appears only on deleting and on failure.

**The Legend Rule.** A colour that carries data has a legend or a word beside it. Squares stand for projects, circles for speakers.

## Typography

**Display Font:** Bahnschrift, with DIN Alternate and Segoe UI after it
**Body Font:** Segoe UI Variable Text, with the system face after it

Both come with the system, because the window loads nothing from outside.

### Hierarchy
- **Display** (600, 30px, 1.1): the name of the place. One per page.
- **Title** (600, 16px, 1.3): section names inside a page. Buttons use the same face at 14px.
- **Body** (400, 15px, 1.6): brains, messages and notes, at most 76 characters a line. Controls and lists use 14px.
- **Label** (400, 12.5px): times, counts and file names.

## Layout

A rail of 216px and one page beside it. The page is at most 1072px wide with 36px of side space. Every right edge in a page ends on the same line as its field. Chats use two columns, the list and the chat. At 940px and below the rail is 176px, side space is 22px, and the chat replaces the list.

## Elevation & Depth

Flat. Depth comes from fields of colour and from `rail` against `paper`. Only things that float above the page have a shadow: the dialog, the toast and the tip.

## Shapes

Small, even corners (5px) on controls, none on fields and blocks. Signs are drawn from flat shapes on 45 and 90 degrees, in one colour.

## Components

### Buttons
Compact and flat, 34px high. `main` is filled, the plain one rests on `wash`, `quiet` has no ground until it is hovered. A press scales to .97 in 140ms. Disabled is 45% opacity. Focus is a 2px ring, 2px away.

### Fields
The coloured head of a page: title, one line of explanation, the page's main control, and the page's sign cut large at the top right. Text never runs over the sign.

### Skyline
Blocks on `deep`, standing on its bottom edge. When there are more chats than room, each block shows the largest chat in its group. The one under the pointer turns white. Arrow keys move the marker, Enter opens it.

### Inputs
White box, 1px `edge` border, 5px corners. On a coloured field the border is navy.

### Navigation
A coloured tile with its sign, then the name. The current place fills its whole row with its colour.

### Readable text
A brain is shown as a document. Section names hang in a side column. Clicking the text or pressing Edit turns it into a text area with the same measure.

## Do's and Don'ts

### Do:
- **Do** give a new place its own colour and its own sign.
- **Do** keep navy text on lime, sun, amber, sky and silver, and white text on `deep`.
- **Do** use `cubic-bezier(.23, 1, .32, 1)` and stay under 300ms.
- **Do** write every text in Turkish and English in `strings.js` and in the 16 files in `lang/`.

### Don't:
- **Don't** animate what a key press starts, or moving between places.
- **Don't** put a card inside a card. Use a rule or space.
- **Don't** use a gradient, or a shadow on anything that does not float.
- **Don't** redraw the mark. It is the star picture in `icons/`.
