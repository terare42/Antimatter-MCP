<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · **Français** · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Une mémoire permanente pour Claude Code. Antimatter conserve toutes les conversations dans une seule archive sur ton ordinateur et donne à Claude les outils pour y retrouver des choses : les conversations précédentes, ce que le compactage a retiré de la conversation en cours, les décisions, les erreurs résolues, ainsi que les skills, agents et serveurs MCP que tu as installés.

![Antimatter: the Decisions page (demo data)](app.png)

## Ce qu’il fait

- **Archive.** Chaque conversation Claude Code est enregistrée toute seule. Après un compactage, Claude retrouve toujours les mots exacts.
- **Cerveaux.** Chaque conversation a un court résumé de son objectif, de ses décisions et de son état. Un cerveau général contient ce qui vaut partout. Les versions précédentes peuvent être restaurées.
- **Recherche.** Elle pardonne les fautes de frappe, comprend les expressions exactes et les mots à exclure, et cherche dans tes autres projets quand celui-ci ne donne rien.
- **Leçons et décisions.** Les erreurs résolues, et les décisions avec leurs raisons, reviennent au moment où elles comptent.
- **Chronologie et consommation.** Ce qui s’est passé tel jour, et combien de tokens chaque projet a consommés.
- **Bouclier des secrets.** Les clés, tokens et mots de passe sont reconnus à leur forme et masqués avant d’être enregistrés.
- **Compresser et supprimer.** Les longues sorties d’outils peuvent être raccourcies. Ce que tu supprimes va à la corbeille, et avant de tout supprimer une sauvegarde est faite.
- **Gemini.** Claude peut interroger Gemini, lui envoyer des fichiers et rapporter les fichiers qu’il produit. Tu te connectes avec ton propre compte Google ou tu utilises ta propre clé API.
- **Trouver des skills.** `/antimatter-find-skilld` cherche un skill adapté sur skillsdirectory.com, l’utilise puis le désactive à nouveau.
- **Application de bureau.** Lis, cherche, corrige et supprime ce dont Claude se souvient, en 18 langues. Claude peut utiliser lui-même les mêmes fonctions, au moyen de 35 outils.

## Ce qu’il ne fait pas

La fenêtre de contexte du modèle ne s’agrandit pas. Antimatter stocke le texte en dehors de la fenêtre, et Claude rapporte les parties dont il a besoin. « 3 milliards de tokens » est la taille d’archive pour laquelle il est conçu, pas quelque chose que le modèle voit d’un seul coup.

## Nouveautés de la version 2.2

- **Frein à erreurs.** Claude est averti avant de relancer une commande qui a déjà échoué, et voit la solution s’il y en a une.
- **Entretien.** Propose une règle quand tu fais sans cesse la même correction, rassemble le travail resté en suspens et montre les notes sur des fichiers supprimés ou les notes qui se contredisent. Rien ne change tant que tu n’as pas approuvé.
- **Dossiers et chats privés.** Ce que tu choisis n’est plus archivé à partir de ce moment.
- **Vérification avant installation.** Les skills et les serveurs MCP sont analysés à la recherche de contenu suspect, et tu es prévenu quand un élément installé change. L’analyse ne peut pas détecter tous les dangers.
- **Importation.** Fait entrer les chats que tu as téléchargés depuis ChatGPT, claude.ai et Gemini.
- **Un skill à partir d’un chat, et un résumé de la semaine** en une seule page que tu peux partager.

## Nouveautés de la version 2

- **Beaucoup moins de tokens.** Dans notre essai sur une archive réelle, le texte ajouté au début de la session est passé de 3 008 à 701 caractères, après la compaction de 7 068 à 2 097, et sur 25 questions de 31 762 à 12 198. Le coût n’est pas nul pour autant.
- **Des rappels plus discrets.** Les anciens éléments ne s’affichent que s’ils correspondent bien au message, et pas si ton `CLAUDE.md` dit déjà la même chose.
- **Tout connecter.** Un bouton connecte toutes les applications trouvées.
- **Mettre à jour.** Un bouton vérifie, télécharge et installe.
- **Carte.** Montre les fichiers d’un dossier de projet et leurs liens ; Claude peut aussi l’interroger.
- **Serveurs MCP.** Cherche dans le registre public, vois ce qui sera exécuté, puis ajoute-le à tes applications ou retire-le.

## Installation

1. Télécharge `Antimatter_2.2.0_x64-setup.exe` depuis [Releases](https://github.com/terare42/Antimatter-MCP/releases) et lance-le.
2. Démarre une nouvelle session Claude Code.

C’est tout : l’installateur connecte toutes les applications prises en charge qu’il trouve. L’installateur n’est pas signé avec un certificat payant, Windows peut donc afficher un avertissement.

La version 2.2.0 est faite pour Windows 11. Les tests passent aussi sous Linux et macOS, mais l’application n’y a pas encore été utilisée. Pour les deux, tu dois la compiler toi-même.

## Ce qui est modifié sur ton ordinateur

| Où | Quoi |
|---|---|
| `~/.antimatter/` | l’archive, les sauvegardes et le programme |
| `~/.claude.json` | un serveur MCP, `Antimatter` |
| `~/.claude/settings.json` | cinq hooks : début de session, chaque message, avant chaque commande, outils en échec, compactage |
| `~/.claude/skills/` | deux skills : `antimatter` et `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | un bloc balisé qui dit à Claude d’utiliser cette mémoire |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | un serveur MCP chacun, si l’application est installée |

Tout le reste de ces fichiers reste tel quel. Seules les conversations de Claude Code sont archivées automatiquement ; les autres applications peuvent chercher, lire et ajouter des notes.

## Gemini

- **Avec Google :** la connexion passe par le programme de Google, [Antigravity CLI](https://antigravity.google/docs/cli), que tu installes toi-même. Antimatter ne voit jamais ton mot de passe ni tes jetons de connexion.
- **Avec une clé API :** crées-en une dans [Google AI Studio](https://aistudio.google.com/apikey) et saisis-la dans l’application. Elle est gardée dans le trousseau de ton système.

Google peut utiliser ce qui est envoyé avec des comptes personnels et avec l’offre gratuite de l’API pour améliorer ses produits, et des personnes peuvent le lire. N’envoie pas de fichiers confidentiels de cette façon.

Les fichiers situés hors du projet ouvert ne partent vers Gemini qu'après un second appel confirmé, afin que Claude puisse d'abord vous demander. Les conversations avec Gemini sont conservées à part, dans `~/.antimatter/gemini/` ; ni le bouclier à secrets ni la suppression totale ne les concernent.

## Confidentialité

- L’archive reste sur ton ordinateur. Antimatter n’utilise Internet que pour les mises à jour, pour trouver des skills et des serveurs MCP et pour Gemini, et seulement quand toi ou Claude le demandez.
- Ce que Claude consulte devient une partie de la conversation et part vers le modèle comme n’importe quel autre texte.
- Le bouclier des secrets repère les types de secrets courants, pas tous.
- L’archive n’est pas chiffrée. Quiconque peut lire tes fichiers peut la lire.
- La suppression ne modifie pas les sauvegardes faites auparavant ni les propres fichiers de Claude Code. L’espace disque est libéré quand la corbeille est vidée.

## Commandes

| Commande | |
|---|---|
| `antimatter install` | connecter à Claude Code |
| `antimatter uninstall` | déconnecter ; l’archive reste |
| `antimatter apps` | les applications prises en charge, et celles qui sont connectées |
| `antimatter connect all` | connecter toutes les applications trouvées |
| `antimatter disconnect all` | retirer toutes les connexions |
| `antimatter status` | taille et état de l’archive |

Le programme est `~/.antimatter/bin/antimatter`. Écris tes propres règles pour Claude dans `~/.antimatter/rules.md` ; elles passent avant les règles intégrées.

## Désinstallation

Désinstalle Antimatter dans les paramètres de Windows. Les connexions sont retirées et l’archive reste. Pour supprimer aussi l’archive, supprime `~/.antimatter/`.

## Compiler toi-même

Il te faut [Rust](https://rustup.rs) 1.89 ou plus récent, Python 3 et les [prérequis de Tauri 2](https://v2.tauri.app/start/prerequisites/). Pour l’installateur, il faut aussi `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

Le résultat se trouve dans `dist/`. Plus d’informations pour les développeurs (en anglais) : [DEVELOPING.md](../DEVELOPING.md).

## Licence

MPL-2.0. Voir [LICENSE](../LICENSE).
