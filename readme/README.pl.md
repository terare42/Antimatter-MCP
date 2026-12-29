<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · **Polski** · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Trwała pamięć dla Claude Code. Antimatter przechowuje każdą rozmowę w jednym archiwum na twoim komputerze i daje Claude narzędzia, by mógł w nim ponownie coś znaleźć: wcześniejsze czaty, to, co kompresja usunęła z bieżącego czatu, decyzje, rozwiązane błędy oraz zainstalowane przez ciebie skille, agentów i serwery MCP.

![Antimatter: the Decisions page (demo data)](app.png)

## Co robi

- **Archiwum.** Każdy czat z Claude Code zapisuje się sam. Po kompresji Claude nadal znajduje dokładne słowa.
- **Mózgi.** Każdy czat ma krótkie podsumowanie celu, decyzji i stanu. Mózg ogólny zawiera to, co obowiązuje wszędzie. Starsze wersje można przywrócić.
- **Wyszukiwanie.** Wybacza literówki, rozumie dokładne frazy i niechciane słowa, a gdy w tym projekcie nic nie ma, szuka w pozostałych.
- **Wnioski i decyzje.** Rozwiązane błędy oraz decyzje z ich uzasadnieniem wracają wtedy, gdy mają znaczenie.
- **Oś czasu i zużycie.** Co wydarzyło się którego dnia i ile tokenów zużył każdy projekt.
- **Tarcza sekretów.** Klucze, tokeny i hasła są rozpoznawane po kształcie i ukrywane, zanim zostaną zapisane.
- **Kompresja i usuwanie.** Długie wyniki narzędzi można skrócić. To, co usuniesz, trafia do kosza, a przed usunięciem wszystkiego powstaje kopia zapasowa.
- **Gemini.** Claude może zadawać Gemini pytania, wysyłać mu pliki i odbierać pliki, które Gemini przygotuje. Logujesz się własnym kontem Google lub używasz własnego klucza API.
- **Szukanie skilli.** `/antimatter-find-skilld` szuka pasującego skilla na skillsdirectory.com, używa go i z powrotem wyłącza.
- **Aplikacja na komputer.** Czytaj, przeszukuj, poprawiaj i usuwaj to, co Claude pamięta, w 18 językach. Claude może sam korzystać z tych samych funkcji przez 35 narzędzi.

## Czego nie robi

Okno kontekstu modelu się nie powiększa. Antimatter przechowuje tekst poza oknem, a Claude przywołuje te części, których potrzebuje. „3 miliardy tokenów” to rozmiar archiwum, z myślą o którym powstał program, a nie coś, co model widzi naraz.

## Nowości w wersji 2.2

- **Hamulec błędów.** Claude dostaje ostrzeżenie, zanim ponownie uruchomi polecenie, które wcześniej się nie powiodło, i widzi rozwiązanie, jeśli takie jest.
- **Porządki.** Proponują regułę, gdy wciąż robisz tę samą poprawkę, zbierają niedokończoną pracę i pokazują notatki o usuniętych plikach albo notatki, które sobie przeczą. Nic się nie zmienia, dopóki tego nie zatwierdzisz.
- **Prywatne foldery i czaty.** To, co wybierzesz, od tej chwili nie jest archiwizowane.
- **Sprawdzenie przed instalacją.** Skille i serwery MCP są skanowane pod kątem podejrzanej zawartości, a gdy zainstalowany element się zmieni, dostajesz informację. Skan nie wykryje każdego zagrożenia.
- **Import.** Wczytuje czaty pobrane z ChatGPT, claude.ai i Gemini.
- **Skill z czatu i podsumowanie tygodnia** jako jedna strona, którą możesz udostępnić.

## Nowości w wersji 2

- **Znacznie mniej tokenów.** W naszej próbie na jednym prawdziwym archiwum tekst dodawany na początku sesji zmalał z 3008 do 701 znaków, po kompresji z 7068 do 2097, a przy 25 pytaniach z 31 762 do 12 198. Koszt nie spadł do zera.
- **Dyskretniejsze przypominanie.** Stare zapisy pojawiają się tylko wtedy, gdy dobrze pasują do wiadomości, i nie pojawiają się, gdy twój `CLAUDE.md` mówi już to samo.
- **Połącz wszystko.** Jeden przycisk łączy wszystkie znalezione aplikacje.
- **Aktualizuj.** Jeden przycisk sprawdza, pobiera i instaluje.
- **Mapa.** Pokazuje pliki w folderze projektu i powiązania między nimi; Claude też może z niej korzystać.
- **Serwery MCP.** Szukaj w publicznym rejestrze, zobacz, co zostanie uruchomione, a potem dodaj to do aplikacji lub usuń.

## Instalacja

1. Pobierz `Antimatter_2.2.0_x64-setup.exe` z [Releases](https://github.com/terare42/Antimatter-MCP/releases) i uruchom go.
2. Rozpocznij nową sesję Claude Code.

To wszystko: instalator łączy każdą obsługiwaną aplikację, którą znajdzie. Instalator nie jest podpisany płatnym certyfikatem, więc Windows może wyświetlić ostrzeżenie.

Wersja 2.2.0 jest przeznaczona dla Windows 11. Testy przechodzą też w systemach Linux i macOS, ale aplikacja nie była tam jeszcze używana. W obu przypadkach musisz zbudować ją samodzielnie.

## Co zmienia się na twoim komputerze

| Gdzie | Co |
|---|---|
| `~/.antimatter/` | archiwum, kopie zapasowe i program |
| `~/.claude.json` | jeden serwer MCP, `Antimatter` |
| `~/.claude/settings.json` | pięć hooków: start sesji, każda wiadomość, przed każdym poleceniem, nieudane narzędzia, kompresja |
| `~/.claude/skills/` | dwa skille: `antimatter` i `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | jeden oznaczony blok, który każe Claude korzystać z tej pamięci |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | po jednym serwerze MCP, jeśli aplikacja jest zainstalowana |

Cała reszta w tych plikach pozostaje bez zmian. Same archiwizują się tylko czaty z Claude Code; pozostałe aplikacje mogą wyszukiwać, czytać i dodawać notatki.

## Gemini

- **Przez Google:** logowanie odbywa się przez własny program Google, [Antigravity CLI](https://antigravity.google/docs/cli), który instalujesz samodzielnie. Antimatter nigdy nie widzi twojego hasła ani tokenów logowania.
- **Kluczem API:** utwórz go w [Google AI Studio](https://aistudio.google.com/apikey) i wpisz w aplikacji. Jest przechowywany w pęku kluczy systemu.

Google może używać treści wysyłanych przez konta osobiste i darmowy poziom API do ulepszania swoich produktów, a ludzie mogą je czytać. Nie wysyłaj w ten sposób poufnych plików.

Pliki spoza otwartego projektu trafiają do Gemini dopiero po drugim, potwierdzonym wywołaniu, aby Claude mógł najpierw zapytać. Rozmowy z Gemini są przechowywane osobno, w `~/.antimatter/gemini/`; osłona sekretów i usunięcie wszystkiego ich nie obejmują.

## Prywatność

- Archiwum zostaje na twoim komputerze. Antimatter korzysta z internetu tylko do aktualizacji, do szukania skilli i serwerów MCP i do Gemini, i tylko wtedy, gdy ty lub Claude o to poprosicie.
- To, co Claude wyszukuje, staje się częścią rozmowy i trafia do modelu jak każdy inny tekst.
- Tarcza sekretów wychwytuje popularne rodzaje sekretów, nie wszystkie.
- Archiwum nie jest zaszyfrowane. Każdy, kto może czytać twoje pliki, może je przeczytać.
- Usuwanie nie zmienia kopii zapasowych utworzonych wcześniej ani własnych plików Claude Code. Miejsce na dysku zwalnia się po opróżnieniu kosza.

## Polecenia

| Polecenie | |
|---|---|
| `antimatter install` | połącz z Claude Code |
| `antimatter uninstall` | rozłącz; archiwum zostaje |
| `antimatter apps` | obsługiwane aplikacje i które z nich są połączone |
| `antimatter connect all` | połącz każdą znalezioną aplikację |
| `antimatter disconnect all` | usuń wszystkie połączenia |
| `antimatter status` | rozmiar i stan archiwum |

Program to `~/.antimatter/bin/antimatter`. Własne zasady dla Claude zapisz w `~/.antimatter/rules.md`; mają pierwszeństwo przed wbudowanymi.

## Usuwanie

Odinstaluj Antimatter w ustawieniach systemu Windows. Połączenia zostaną usunięte, a archiwum zostanie. Aby usunąć także archiwum, usuń `~/.antimatter/`.

## Samodzielne budowanie

Potrzebujesz [Rust](https://rustup.rs) 1.89 lub nowszego, Pythona 3 oraz [wymagań Tauri 2](https://v2.tauri.app/start/prerequisites/). Do instalatora także `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

Wynik znajduje się w `dist/`. Więcej dla programistów: [DEVELOPING.md](../DEVELOPING.md) (po angielsku).

## Licencja

MPL-2.0. Zobacz [LICENSE](../LICENSE).
