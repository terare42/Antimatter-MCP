<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · **Deutsch** · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Dauerhaftes Gedächtnis für Claude Code. Antimatter bewahrt jedes Gespräch in einem einzigen Archiv auf deinem eigenen Computer auf und gibt Claude die Werkzeuge, um darin wieder etwas zu finden: frühere Chats, was beim Komprimieren aus dem aktuellen Chat entfernt wurde, Entscheidungen, gelöste Fehler sowie die Skills, Agents und MCP-Server, die du installiert hast.

## Was es tut

- **Archiv.** Jeder Chat in Claude Code wird von selbst gespeichert. Auch nach dem Komprimieren findet Claude noch den genauen Wortlaut.
- **Gehirne.** Jeder Chat hat eine kurze Zusammenfassung seines Ziels, seiner Entscheidungen und seines Stands. Ein globales Gehirn enthält, was überall gilt. Ältere Versionen lassen sich zurückholen.
- **Suche.** Verzeiht Tippfehler, versteht exakte Wortgruppen und unerwünschte Wörter und sieht in deinen anderen Projekten nach, wenn dieses nichts hat.
- **Lehren und Entscheidungen.** Gelöste Fehler und Entscheidungen mit ihren Gründen tauchen wieder auf, wenn es darauf ankommt.
- **Zeitachse und Verbrauch.** Was an welchem Tag passiert ist und wie viele Tokens jedes Projekt verbraucht hat.
- **Schutz für Geheimnisse.** Schlüssel, Tokens und Passwörter werden an ihrer Form erkannt und verdeckt, bevor sie gespeichert werden.
- **Komprimieren und löschen.** Lange Tool-Ausgaben lassen sich kürzen. Was du löschst, kommt in den Papierkorb, und bevor alles gelöscht wird, wird ein Backup erstellt.
- **Gemini.** Claude kann Gemini fragen, ihm Dateien schicken und die Dateien zurückholen, die es erstellt. Du meldest dich mit deinem eigenen Google-Konto an oder verwendest deinen eigenen API-Schlüssel.
- **Skills finden.** `/antimatter-find-skilld` sucht auf skillsdirectory.com nach einem passenden Skill, verwendet ihn und schaltet ihn wieder aus.
- **Desktop-App.** Lies, durchsuche, korrigiere und lösche, woran sich Claude erinnert, in 18 Sprachen. Claude kann dieselben Funktionen selbst nutzen, über 35 Tools.

## Was es nicht tut

Das Kontextfenster des Modells wird nicht größer. Antimatter speichert Text außerhalb des Fensters, und Claude holt die Teile zurück, die es braucht. „3 Milliarden Tokens“ ist die Archivgröße, für die es ausgelegt ist, nicht etwas, das das Modell auf einmal sieht.

## Neu in Version 2.2

- **Fehlerbremse.** Claude wird gewarnt, bevor es einen Befehl erneut ausführt, der früher fehlgeschlagen ist, und sieht die Lösung, falls es eine gibt.
- **Pflege.** Schlägt eine Regel vor, wenn du immer wieder dasselbe korrigierst, sammelt liegen gebliebene Arbeit und zeigt Notizen über gelöschte Dateien oder Notizen, die einander widersprechen. Nichts ändert sich, bevor du zustimmst.
- **Private Ordner und Chats.** Was du auswählst, wird von da an nicht mehr archiviert.
- **Prüfung vor der Installation.** Skills und MCP-Server werden auf verdächtige Inhalte durchsucht, und du erfährst, wenn sich ein installierter ändert. Die Prüfung kann nicht jede Gefahr erkennen.
- **Import.** Holt die Chats herein, die du von ChatGPT, claude.ai und Gemini heruntergeladen hast.
- **Skill aus einem Chat und eine Wochenübersicht** als eine Seite, die du teilen kannst.

## Neu in Version 2

- **Deutlich weniger Tokens.** In unserem Test mit einem echten Archiv sank der Text beim Sitzungsstart von 3.008 auf 701 Zeichen, nach der Komprimierung von 7.068 auf 2.097 und über 25 Fragen von 31.762 auf 12.198. Ganz ohne Kosten geht es nicht.
- **Zurückhaltenderes Erinnern.** Alte Einträge erscheinen nur, wenn sie gut zur Nachricht passen, und nicht, wenn deine `CLAUDE.md` dasselbe schon sagt.
- **Alle verbinden.** Eine Schaltfläche verbindet jede gefundene App.
- **Aktualisieren.** Eine Schaltfläche prüft, lädt herunter und installiert.
- **Karte.** Zeigt die Dateien eines Projektordners und ihre Verbindungen; auch Claude kann sie befragen.
- **MCP-Server.** Im öffentlichen Verzeichnis suchen, sehen, was ausgeführt wird, dann zu deinen Apps hinzufügen oder entfernen.

## Installation

1. Lade `Antimatter_2.2.0_x64-setup.exe` von [Releases](https://github.com/terare42/Antimatter-MCP/releases) herunter und führe die Datei aus.
2. Starte eine neue Claude-Code-Sitzung.

Das ist alles: Das Installationsprogramm verbindet jede unterstützte App, die es findet. Es ist nicht mit einem kostenpflichtigen Zertifikat signiert, deshalb zeigt Windows möglicherweise eine Warnung an.

Version 2.2.0 ist für Windows 11 gemacht. Unter Linux laufen die Tests durch, aber die App wurde dort noch nicht benutzt. Der Code ist auch für macOS geschrieben und wurde dort nicht ausgeführt. Für beide musst du sie selbst bauen.

## Was auf deinem Computer geändert wird

| Wo | Was |
|---|---|
| `~/.antimatter/` | das Archiv, die Backups und das Programm |
| `~/.claude.json` | ein MCP-Server, `Antimatter` |
| `~/.claude/settings.json` | fünf Hooks: Sitzungsstart, jede Nachricht, vor jedem Befehl, fehlgeschlagene Tools, Komprimieren |
| `~/.claude/skills/` | zwei Skills: `antimatter` und `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | ein markierter Block, der Claude anweist, dieses Gedächtnis zu nutzen |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | je ein MCP-Server, wenn die App installiert ist |

Alles andere in diesen Dateien bleibt, wie es ist. Nur Chats aus Claude Code werden von selbst archiviert; die anderen Apps können suchen, lesen und Notizen hinzufügen.

## Gemini

- **Mit Google:** Die Anmeldung läuft über Googles eigenes Programm, [Antigravity CLI](https://antigravity.google/docs/cli), das du selbst installierst. Antimatter sieht weder dein Passwort noch deine Anmeldetokens.
- **Mit einem API-Schlüssel:** Erstelle einen in [Google AI Studio](https://aistudio.google.com/apikey) und gib ihn in der App ein. Er wird im Passwortspeicher deines Systems abgelegt.

Google darf das, was über private Konten und die kostenlose API-Stufe gesendet wird, zur Verbesserung seiner Produkte nutzen, und Menschen dürfen es lesen. Sende auf diesem Weg keine vertraulichen Dateien.

Dateien von außerhalb des geöffneten Projekts gehen erst nach einem zweiten, bestätigten Aufruf an Gemini, damit Claude dich vorher fragen kann. Gespräche mit Gemini liegen getrennt in `~/.antimatter/gemini/`; der Geheimnisschutz und das Löschen von allem erfassen sie nicht.

## Datenschutz

- Das Archiv bleibt auf deinem Computer. Antimatter nutzt das Internet nur für Updates, für die Suche nach Skills und MCP-Servern und für Gemini, und nur, wenn du oder Claude darum bittet.
- Was Claude nachschlägt, wird Teil des Gesprächs und geht wie jeder andere Text an das Modell.
- Der Schutz für Geheimnisse erkennt die gängigen Arten von Geheimnissen, nicht jedes einzelne.
- Das Archiv ist nicht verschlüsselt. Wer deine Dateien lesen kann, kann auch das Archiv lesen.
- Das Löschen ändert nichts an Backups, die du früher erstellt hast, oder an den eigenen Dateien von Claude Code. Speicherplatz wird frei, wenn der Papierkorb geleert wird.

## Befehle

| Befehl | |
|---|---|
| `antimatter install` | mit Claude Code verbinden |
| `antimatter uninstall` | trennen; das Archiv bleibt |
| `antimatter apps` | unterstützte Apps und welche verbunden sind |
| `antimatter connect all` | jede gefundene App verbinden |
| `antimatter disconnect all` | alle Verbindungen entfernen |
| `antimatter status` | Größe und Zustand des Archivs |

Das Programm ist `~/.antimatter/bin/antimatter`. Eigene Regeln für Claude schreibst du in `~/.antimatter/rules.md`; sie haben Vorrang vor den eingebauten.

## Entfernen

Deinstalliere Antimatter in den Windows-Einstellungen. Die Verbindungen werden entfernt und das Archiv bleibt. Um auch das Archiv zu löschen, lösche `~/.antimatter/`.

## Selbst bauen

Du brauchst [Rust](https://rustup.rs) 1.89 oder neuer, Python 3 und die [Voraussetzungen von Tauri 2](https://v2.tauri.app/start/prerequisites/). Für das Installationsprogramm außerdem `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

Das Ergebnis liegt in `dist/`. Mehr für Entwickler (auf Englisch): [DEVELOPING.md](../DEVELOPING.md).

## Lizenz

MPL-2.0. Siehe [LICENSE](../LICENSE).
