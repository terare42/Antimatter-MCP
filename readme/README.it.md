<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · **Italiano** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Memoria permanente per Claude Code. Antimatter conserva tutte le chat in un unico archivio sul tuo computer e dà a Claude gli strumenti per ritrovarci le cose: le chat precedenti, ciò che la compattazione ha tolto da quella in corso, le decisioni, gli errori risolti e le skill, gli agenti e i server MCP che hai installato.

![Antimatter: the Decisions page (demo data)](app.png)

## Cosa fa

- **Archivio.** Ogni chat di Claude Code viene salvata da sé. Dopo la compattazione, Claude ritrova ancora le parole esatte.
- **Cervelli.** Ogni chat ha un breve riassunto del suo obiettivo, delle decisioni e dello stato. Un cervello globale contiene ciò che vale ovunque. Le versioni precedenti si possono ripristinare.
- **Ricerca.** Perdona gli errori di battitura, riconosce le frasi esatte e le parole da escludere, e guarda negli altri tuoi progetti quando in questo non c’è nulla.
- **Lezioni e decisioni.** Gli errori risolti, e le decisioni con i loro motivi, tornano quando servono.
- **Cronologia e consumo.** Cosa è successo in quale giorno, e quanti token ha usato ogni progetto.
- **Scudo dei segreti.** Chiavi, token e password vengono riconosciuti dalla loro forma e nascosti prima di essere salvati.
- **Comprimere ed eliminare.** I lunghi output degli strumenti si possono accorciare. Ciò che elimini va nel cestino, e prima di eliminare tutto viene fatto un backup.
- **Gemini.** Claude può fare domande a Gemini, inviargli file e riportare i file che produce. Accedi con il tuo account Google o usi la tua chiave API.
- **Trovare skill.** `/antimatter-find-skilld` cerca una skill adatta su skillsdirectory.com, la usa e poi la disattiva di nuovo.
- **App desktop.** Leggi, cerca, correggi ed elimina ciò che Claude ricorda, in 18 lingue. Claude può usare da sé le stesse funzioni, tramite 35 strumenti.

## Cosa non fa

La finestra di contesto del modello non si ingrandisce. Antimatter conserva il testo fuori dalla finestra, e Claude riporta le parti che gli servono. «3 miliardi di token» è la dimensione dell’archivio per cui è progettato, non qualcosa che il modello vede tutto insieme.

## Novità della versione 2.2

- **Freno agli errori.** Claude viene avvisato prima di eseguire di nuovo un comando che era fallito, e vede la soluzione se c’è.
- **Manutenzione.** Propone una regola quando fai sempre la stessa correzione, raccoglie il lavoro rimasto in sospeso e mostra le note su file eliminati o le note che si contraddicono. Nulla cambia finché non approvi.
- **Cartelle e chat private.** Ciò che scegli da quel momento non viene più archiviato.
- **Controllo prima di installare.** Skill e server MCP vengono analizzati alla ricerca di contenuti sospetti, e vieni avvisato quando uno installato cambia. L’analisi non può individuare ogni pericolo.
- **Importazione.** Porta dentro le chat che hai scaricato da ChatGPT, claude.ai e Gemini.
- **Uno skill da una chat, e un riepilogo della settimana** in un’unica pagina che puoi condividere.

## Novità della versione 2

- **Molti meno token.** Nella nostra prova su un archivio reale, il testo aggiunto all’inizio della sessione è sceso da 3.008 a 701 caratteri, dopo la compattazione da 7.068 a 2.097 e su 25 domande da 31.762 a 12.198. Un costo resta: non è zero.
- **Ricordi più discreti.** I vecchi elementi compaiono solo quando si adattano bene al messaggio, e non se il tuo `CLAUDE.md` dice già la stessa cosa.
- **Collega tutto.** Un pulsante collega tutte le app trovate.
- **Aggiorna.** Un pulsante controlla, scarica e installa.
- **Mappa.** Mostra i file di una cartella di progetto e i loro legami; anche Claude può consultarla.
- **Server MCP.** Cerca nel registro pubblico, guarda che cosa verrà eseguito, poi aggiungilo alle tue app o rimuovilo.

## Installazione

1. Scarica `Antimatter_2.2.0_x64-setup.exe` da [Releases](https://github.com/terare42/Antimatter-MCP/releases) ed eseguilo.
2. Avvia una nuova sessione di Claude Code.

È tutto: il programma di installazione connette ogni app supportata che trova. Il programma di installazione non è firmato con un certificato a pagamento, quindi Windows potrebbe mostrare un avviso.

La versione 2.2.0 è fatta per Windows 11. I test passano anche su Linux e macOS, ma lì l’app non è ancora stata usata. Per entrambi devi compilarla da te.

## Cosa viene modificato sul tuo computer

| Dove | Cosa |
|---|---|
| `~/.antimatter/` | l’archivio, i backup e il programma |
| `~/.claude.json` | un server MCP, `Antimatter` |
| `~/.claude/settings.json` | cinque hook: avvio della sessione, ogni messaggio, prima di ogni comando, strumenti falliti, compattazione |
| `~/.claude/skills/` | due skill: `antimatter` e `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | un blocco contrassegnato che dice a Claude di usare questa memoria |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | un server MCP ciascuno, se l’app è installata |

Tutto il resto di quei file resta com’è. Solo le chat di Claude Code vengono archiviate automaticamente; le altre app possono cercare, leggere e aggiungere note.

## Gemini

- **Con Google:** l’accesso passa dal programma di Google, [Antigravity CLI](https://antigravity.google/docs/cli), che installi tu. Antimatter non vede mai la tua password né i tuoi token di accesso.
- **Con una chiave API:** creane una in [Google AI Studio](https://aistudio.google.com/apikey) e inseriscila nell’app. Viene conservata nel portachiavi del sistema.

Google può usare ciò che viene inviato tramite account personali e il livello gratuito dell’API per migliorare i suoi prodotti, e delle persone possono leggerlo. Non inviare file riservati in questo modo.

I file esterni al progetto aperto vengono inviati a Gemini solo dopo una seconda chiamata confermata, così Claude può prima chiederti. Le conversazioni con Gemini sono conservate a parte, in `~/.antimatter/gemini/`; lo scudo dei segreti e l'eliminazione totale non le comprendono.

## Privacy

- L’archivio resta sul tuo computer. Antimatter usa Internet solo per gli aggiornamenti, per trovare skill e server MCP e per Gemini, e solo quando lo chiedete tu o Claude.
- Ciò che Claude consulta diventa parte della conversazione e va al modello come qualsiasi altro testo.
- Lo scudo dei segreti intercetta i tipi di segreti più comuni, non tutti.
- L’archivio non è cifrato. Chiunque possa leggere i tuoi file può leggerlo.
- L’eliminazione non modifica i backup fatti in precedenza né i file propri di Claude Code. Lo spazio su disco si libera quando si svuota il cestino.

## Comandi

| Comando | |
|---|---|
| `antimatter install` | connette a Claude Code |
| `antimatter uninstall` | disconnette; l’archivio resta |
| `antimatter apps` | le app supportate e quali sono connesse |
| `antimatter connect all` | connette tutte le app trovate |
| `antimatter disconnect all` | rimuove tutte le connessioni |
| `antimatter status` | dimensione e stato dell’archivio |

Il programma è `~/.antimatter/bin/antimatter`. Scrivi le tue regole per Claude in `~/.antimatter/rules.md`; hanno la precedenza su quelle integrate.

## Rimozione

Disinstalla Antimatter dalle impostazioni di Windows. Le connessioni vengono rimosse e l’archivio resta. Per eliminare anche l’archivio, elimina `~/.antimatter/`.

## Compilalo da te

Ti servono [Rust](https://rustup.rs) 1.89 o più recente, Python 3 e i [requisiti di Tauri 2](https://v2.tauri.app/start/prerequisites/). Per il programma di installazione serve anche `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

Il risultato è in `dist/`. Altre informazioni per gli sviluppatori (in inglese): [DEVELOPING.md](../DEVELOPING.md).

## Licenza

MPL-2.0. Vedi [LICENSE](../LICENSE).
