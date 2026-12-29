<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Nederlands** · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Blijvend geheugen voor Claude Code. Antimatter bewaart elk gesprek in één archief op je eigen computer en geeft Claude de tools om er weer dingen in te vinden: eerdere chats, wat door comprimeren uit de huidige chat is verdwenen, beslissingen, opgeloste fouten, en de skills, agents en MCP-servers die je hebt geïnstalleerd.

![Antimatter: the Decisions page (demo data)](app.png)

## Wat het doet

- **Archief.** Elke chat in Claude Code wordt vanzelf opgeslagen. Na het comprimeren vindt Claude nog steeds de exacte woorden.
- **Breinen.** Elke chat heeft een korte samenvatting van het doel, de beslissingen en de stand van zaken. Een algemeen brein bevat wat overal geldt. Oudere versies kunnen worden teruggehaald.
- **Zoeken.** Vergeeft typfouten, kent exacte zinsdelen en ongewenste woorden, en kijkt in je andere projecten als dit project niets oplevert.
- **Lessen en beslissingen.** Opgeloste fouten, en beslissingen met hun redenen, komen terug wanneer ze ertoe doen.
- **Tijdlijn en verbruik.** Wat er op welke dag is gebeurd, en hoeveel tokens elk project heeft gebruikt.
- **Geheimenschild.** Sleutels, tokens en wachtwoorden worden herkend aan hun vorm en verborgen voordat ze worden opgeslagen.
- **Comprimeren en verwijderen.** Lange tooluitvoer kan worden ingekort. Wat je verwijdert, gaat naar de prullenbak, en voordat alles wordt verwijderd, wordt er een back-up gemaakt.
- **Gemini.** Claude kan Gemini vragen stellen, bestanden sturen en de bestanden ophalen die Gemini maakt. Je logt in met je eigen Google-account of gebruikt je eigen API-sleutel.
- **Skills zoeken.** `/antimatter-find-skilld` zoekt een passende skill op skillsdirectory.com, gebruikt die en zet die weer uit.
- **Desktopapp.** Lees, doorzoek, corrigeer en verwijder wat Claude onthoudt, in 18 talen. Claude kan dezelfde functies zelf gebruiken, via 35 tools.

## Wat het niet doet

Het contextvenster van het model wordt niet groter. Antimatter bewaart tekst buiten het venster, en Claude haalt de delen terug die het nodig heeft. ‘3 miljard tokens’ is de archiefgrootte waarvoor het is gebouwd, niet iets wat het model in één keer ziet.

## Nieuw in versie 2.2

- **Foutenrem.** Claude wordt gewaarschuwd voordat het een opdracht opnieuw uitvoert die eerder mislukte, en ziet de oplossing als die er is.
- **Onderhoud.** Stelt een regel voor als je steeds dezelfde correctie maakt, verzamelt werk dat is blijven liggen en toont notities over verwijderde bestanden of notities die elkaar tegenspreken. Niets verandert totdat je het goedkeurt.
- **Privémappen en -chats.** Wat je kiest, wordt vanaf dan niet meer gearchiveerd.
- **Controle vóór het installeren.** Skills en MCP-servers worden gescand op verdachte inhoud, en je krijgt een melding als een geïnstalleerde verandert. De scan kan niet elk gevaar ontdekken.
- **Importeren.** Haalt de chats binnen die je van ChatGPT, claude.ai en Gemini hebt gedownload.
- **Een skill uit een chat, en een samenvatting van de week** als één pagina die je kunt delen.

## Nieuw in versie 2

- **Veel minder tokens.** In onze test met één echt archief daalde de tekst bij het begin van een sessie van 3.008 naar 701 tekens, na het comprimeren van 7.068 naar 2.097 en over 25 vragen van 31.762 naar 12.198. Het kost nog steeds iets: het is niet nul.
- **Rustiger herinneren.** Oude gegevens verschijnen alleen als ze goed bij het bericht passen, en niet als je `CLAUDE.md` hetzelfde al zegt.
- **Alles verbinden.** Eén knop verbindt elke gevonden app.
- **Bijwerken.** Eén knop controleert, downloadt en installeert.
- **Kaart.** Toont de bestanden van een projectmap en hoe ze samenhangen; Claude kan er ook naar vragen.
- **MCP-servers.** Zoek in het openbare register, bekijk wat er wordt uitgevoerd en voeg het toe aan je apps of verwijder het.

## Installeren

1. Download `Antimatter_2.2.0_x64-setup.exe` van [Releases](https://github.com/terare42/Antimatter-MCP/releases) en voer het uit.
2. Start een nieuwe sessie in Claude Code.

Dat is alles: het installatieprogramma verbindt elke ondersteunde app die het vindt. Het installatieprogramma is niet ondertekend met een betaald certificaat, dus Windows kan een waarschuwing tonen.

Versie 2.2.0 is gemaakt voor Windows 11. De tests slagen ook op Linux en macOS, maar de app is daar nog niet gebruikt. Voor beide moet je de app zelf bouwen.

## Wat er op je computer verandert

| Waar | Wat |
|---|---|
| `~/.antimatter/` | het archief, de back-ups en het programma |
| `~/.claude.json` | één MCP-server, `Antimatter` |
| `~/.claude/settings.json` | vijf hooks: start van een sessie, elk bericht, vóór elke opdracht, mislukte tools, comprimeren |
| `~/.claude/skills/` | twee skills: `antimatter` en `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | één gemarkeerd blok dat Claude vertelt dit geheugen te gebruiken |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | elk één MCP-server, als de app is geïnstalleerd |

Al het andere in die bestanden blijft zoals het is. Alleen chats uit Claude Code worden vanzelf gearchiveerd; de andere apps kunnen zoeken, lezen en notities toevoegen.

## Gemini

- **Met Google:** inloggen gaat via Googles eigen programma, [Antigravity CLI](https://antigravity.google/docs/cli), dat je zelf installeert. Antimatter ziet je wachtwoord of je inlogtokens nooit.
- **Met een API-sleutel:** maak er een in [Google AI Studio](https://aistudio.google.com/apikey) en voer hem in de app in. Hij wordt bewaard in de sleutelhanger van je systeem.

Google kan wat via persoonlijke accounts en de gratis API-laag wordt verstuurd gebruiken om zijn producten te verbeteren, en mensen kunnen het lezen. Stuur op die manier geen vertrouwelijke bestanden.

Bestanden van buiten het geopende project gaan pas na een tweede, bevestigde aanroep naar Gemini, zodat Claude het je eerst kan vragen. Gesprekken met Gemini worden apart bewaard in `~/.antimatter/gemini/`; het geheimenschild en alles verwijderen gelden daar niet voor.

## Privacy

- Het archief blijft op je computer. Antimatter gebruikt het internet alleen voor updates, voor het zoeken van skills en MCP-servers en voor Gemini, en alleen wanneer jij of Claude daarom vraagt.
- Wat Claude opzoekt, wordt deel van het gesprek en gaat naar het model zoals elke andere tekst.
- Het geheimenschild vangt de gangbare soorten geheimen, niet elk geheim.
- Het archief is niet versleuteld. Iedereen die je bestanden kan lezen, kan het lezen.
- Verwijderen verandert niets aan back-ups die je eerder hebt gemaakt of aan de eigen bestanden van Claude Code. Schijfruimte komt vrij wanneer de prullenbak wordt geleegd.

## Opdrachten

| Opdracht | |
|---|---|
| `antimatter install` | verbinden met Claude Code |
| `antimatter uninstall` | verbinding verbreken; het archief blijft |
| `antimatter apps` | ondersteunde apps, en welke verbonden zijn |
| `antimatter connect all` | elke gevonden app verbinden |
| `antimatter disconnect all` | alle verbindingen verwijderen |
| `antimatter status` | grootte en toestand van het archief |

Het programma is `~/.antimatter/bin/antimatter`. Schrijf je eigen regels voor Claude in `~/.antimatter/rules.md`; die gaan voor op de ingebouwde regels.

## Verwijderen

Verwijder Antimatter via de instellingen van Windows. De verbindingen worden verwijderd en het archief blijft. Wil je ook het archief verwijderen, verwijder dan `~/.antimatter/`.

## Zelf bouwen

Je hebt [Rust](https://rustup.rs) 1.89 of nieuwer nodig, Python 3 en de [vereisten van Tauri 2](https://v2.tauri.app/start/prerequisites/). Voor het installatieprogramma ook `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

Het resultaat staat in `dist/`. Meer voor ontwikkelaars: [DEVELOPING.md](../DEVELOPING.md) (in het Engels).

## Licentie

MPL-2.0. Zie [LICENSE](../LICENSE).
