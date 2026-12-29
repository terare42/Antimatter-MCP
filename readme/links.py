# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Writes the row of language links into every README, in place of the line that marks it."""

import re
from pathlib import Path

NAMES = {
    "en": "English", "tr": "Türkçe", "ar": "العربية", "az": "Azərbaycanca", "de": "Deutsch", "es": "Español",
    "fr": "Français", "hi": "हिन्दी", "id": "Bahasa Indonesia", "it": "Italiano", "ja": "日本語", "ko": "한국어",
    "nl": "Nederlands", "pl": "Polski", "pt": "Português", "ru": "Русский", "uk": "Українська", "zh": "中文",
}
HERE = Path(__file__).resolve().parent

for code in NAMES:
    file = HERE.parent / "README.md" if code == "en" else HERE / f"README.{code}.md"
    up, down = ("", "readme/") if code == "en" else ("../", "")
    row = " · ".join(
        f"**{name}**" if other == code else f"[{name}]({up}README.md)" if other == "en" else f"[{name}]({down}README.{other}.md)"
        for other, name in NAMES.items()
    )
    text = file.read_text(encoding="utf-8")
    text, count = re.subn(r"<!-- languages -->(\n\n?.* · .*)?", lambda _: f"<!-- languages -->\n\n{row}", text, count=1)
    if not count:
        raise SystemExit(f"{file.name} has no line for the languages.")
    file.write_text(text, encoding="utf-8", newline="\n")
print("Links written in", len(NAMES), "files.")
