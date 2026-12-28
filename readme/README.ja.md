<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · **日本語** · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Claude Code のための永続メモリです。Antimatter はすべての会話を自分のコンピューター上の 1 つのアーカイブに保存し、そこから情報をもう一度探すためのツールを Claude に提供します。以前のチャット、現在のチャットから圧縮で取り除かれた内容、決定、解決したエラー、インストールしたスキル、エージェント、MCP サーバーなどです。

## できること

- **アーカイブ。** Claude Code のすべてのチャットは自動で保存されます。圧縮のあとでも、Claude は正確な言葉を見つけられます。
- **ブレイン。** 各チャットには、目的、決定、状況の短い要約があります。共通ブレインには、どこでも当てはまることを置きます。以前のバージョンは復元できます。
- **検索。** 入力ミスを許容し、完全一致のフレーズや除外したい単語を理解し、このプロジェクトに何もなければほかのプロジェクトも調べます。
- **教訓と決定。** 解決したエラーや、理由を添えた決定は、必要なときに戻ってきます。
- **タイムラインと使用量。** どの日に何があったか、各プロジェクトが何トークン使ったかがわかります。
- **機密情報シールド。** キー、トークン、パスワードは形式から判別され、保存される前に隠されます。
- **圧縮と削除。** 長いツール出力は短くできます。削除したものはゴミ箱に移り、すべてを削除する前にはバックアップが作成されます。
- **Gemini。** Claude は Gemini に質問し、ファイルを送り、Gemini が作ったファイルを受け取れます。自分の Google アカウントでログインするか、自分の API キーを使います。
- **スキルを探す。** `/antimatter-find-skilld` は skillsdirectory.com で合うスキルを探して使い、使い終わると再びオフにします。
- **デスクトップアプリ。** Claude が覚えていることを、18 の言語で読み、検索し、修正し、削除できます。Claude 自身も 24 個のツールを通して同じ機能を使えます。

## できないこと

モデルのコンテキストウィンドウは大きくなりません。Antimatter はウィンドウの外にテキストを保存し、Claude が必要な部分を持ち込みます。「20 億トークン」は想定しているアーカイブの規模であり、モデルが一度に見る量ではありません。

## バージョン 2 の新機能

- **トークンを大幅に削減。** 実際のアーカイブ 1 つで試したところ、セッション開始時に追加される文字数は 3,008 から 701 に、圧縮後は 7,068 から 2,097 に、25 個の質問の合計は 31,762 から 12,198 に減りました。ゼロになったわけではありません。
- **控えめな想起。** 古い記録はメッセージによく合うときだけ表示され、`CLAUDE.md` に同じ内容がある場合は表示されません。
- **すべて接続。** ボタン 1 つで、見つかったすべてのアプリを接続します。
- **更新。** ボタン 1 つで確認、ダウンロード、インストールまで行います。
- **マップ。**プロジェクトフォルダー内のファイルとそのつながりを表示します。Claude も参照できます。
- **MCP サーバー。**公開レジストリを検索し、何が実行されるかを確認してから、アプリに追加したり削除したりできます。

## インストール

1. [Releases](https://github.com/terare42/Antimatter-MCP/releases) から `Antimatter_2.1.0_x64-setup.exe` をダウンロードして実行します。
2. Claude Code の新しいセッションを開始します。

これで完了です。インストーラーは、対応しているアプリを見つけるとすべて接続します。インストーラーは有料の証明書で署名されていないため、Windows が警告を表示することがあります。

バージョン 2.1.0 は Windows 11 でビルドして試しました。コードは macOS と Linux 向けにも書かれていますが、まだそれらの上では実行していません。

## コンピューターで変更されるもの

| 場所 | 内容 |
|---|---|
| `~/.antimatter/` | アーカイブ、バックアップ、プログラム |
| `~/.claude.json` | MCP サーバー 1 つ、`Antimatter` |
| `~/.claude/settings.json` | フック 4 つ：セッション開始、各メッセージ、失敗したツール、圧縮 |
| `~/.claude/skills/` | スキル 2 つ：`antimatter` と `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | このメモリを使うよう Claude に指示する、目印付きのブロック 1 つ |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | アプリがインストールされていれば、それぞれに MCP サーバー 1 つ |

これらのファイルのほかの部分はそのままです。自動でアーカイブされるのは Claude Code のチャットだけです。ほかのアプリは、検索、閲覧、メモの追加ができます。

## Gemini

- **Google でログイン：** ログインには Google 独自のプログラム [Antigravity CLI](https://antigravity.google/docs/cli) を使います。これは自分でインストールします。Antimatter がパスワードやログイントークンを目にすることはありません。
- **API キーを使う：** [Google AI Studio](https://aistudio.google.com/apikey) でキーを作成し、アプリに入力します。キーはシステムのキーチェーンに保存されます。

Google は、個人アカウントや API の無料枠を通して送られた内容を製品の改善に使うことがあり、人が読む可能性もあります。機密ファイルはこの方法で送らないでください。

開いているプロジェクトの外にあるファイルは、確認済みの 2 回目の呼び出しの後にのみ Gemini に送られるため、Claude は先にあなたに確認できます。Gemini との会話は `~/.antimatter/gemini/` に別に保存され、シークレットシールドと全削除の対象にはなりません。

## プライバシー

- アーカイブはあなたのコンピューターにとどまります。Antimatter がインターネットを使うのは、アップデート、スキルと MCP サーバーの検索、Gemini のためだけで、あなたか Claude が求めたときに限ります。
- Claude が調べた内容は会話の一部になり、ほかのテキストと同じようにモデルに送られます。
- 機密情報シールドが検出するのはよくある種類の機密情報で、すべてではありません。
- アーカイブは暗号化されていません。あなたのファイルを読める人は、アーカイブも読めます。
- 削除しても、以前作成したバックアップや Claude Code 自身のファイルは変わりません。ディスクの空き容量は、ゴミ箱を空にすると増えます。

## コマンド

| コマンド | |
|---|---|
| `antimatter install` | Claude Code に接続する |
| `antimatter uninstall` | 接続を解除する。アーカイブは残る |
| `antimatter apps` | 対応アプリと、接続されているアプリを表示する |
| `antimatter connect all` | 見つかったすべてのアプリを接続する |
| `antimatter disconnect all` | すべての接続を解除する |
| `antimatter status` | アーカイブのサイズと状態 |

プログラムは `~/.antimatter/bin/antimatter` にあります。Claude 向けの自分のルールは `~/.antimatter/rules.md` に書いてください。組み込みのルールより優先されます。

## 削除

Windows の設定で Antimatter をアンインストールします。接続は解除され、アーカイブは残ります。アーカイブも削除するには、`~/.antimatter/` を削除してください。

## 自分でビルドする

[Rust](https://rustup.rs) 1.89 以降、Python 3、[Tauri 2 の前提条件](https://v2.tauri.app/start/prerequisites/) が必要です。インストーラーを作るには `cargo install tauri-cli` も必要です。

```
python release.py --bundle
cargo test --workspace
```

結果は `dist/` に出力されます。開発者向けの詳細：[DEVELOPING.md](../DEVELOPING.md)（英語）。

## ライセンス

Apache-2.0. [LICENSE](../LICENSE) を参照してください。
