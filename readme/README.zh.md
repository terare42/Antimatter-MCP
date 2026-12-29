<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · **中文**

Claude Code 的永久记忆。Antimatter 把所有对话保存在你自己电脑上的一个存档中，并为 Claude 提供在其中重新查找内容的工具：以前的对话、当前对话中被压缩掉的内容、决定、已解决的错误，以及你安装的技能、智能体和 MCP 服务器。

![Antimatter: the Decisions page (demo data)](app.png)

## 功能

- **存档。** 每个 Claude Code 对话都会自动保存。压缩之后，Claude 仍能找到原话。
- **大脑。** 每个对话都有一份关于目标、决定和状态的简短摘要。通用大脑保存在任何地方都适用的内容。可以找回旧版本。
- **搜索。** 容忍打字错误，支持精确短语和排除词；当前项目中没有结果时，会到你的其他项目中查找。
- **经验和决定。** 已解决的错误，以及带有理由的决定，会在需要时重新出现。
- **时间线和用量。** 哪一天发生了什么，以及每个项目用了多少 token。
- **机密护盾。** 密钥、令牌和密码会按其格式被识别，并在保存前隐藏。
- **压缩和删除。** 过长的工具输出可以缩短。删除的内容会进入回收站；在删除全部内容之前会先备份。
- **Gemini。** Claude 可以向 Gemini 提问、发送文件，并取回它生成的文件。你用自己的 Google 账号登录，或使用自己的 API 密钥。
- **查找技能。** `/antimatter-find-skilld` 在 skillsdirectory.com 上查找合适的技能，使用后再将其停用。
- **桌面应用。** 阅读、搜索、更正和删除 Claude 记住的内容，支持 18 种语言。Claude 自己也可以通过 35 个工具使用同样的功能。

## 它不做什么

模型的上下文窗口不会变大。Antimatter 把文本保存在窗口之外，Claude 取回它需要的部分。“30 亿 token”是它按此设计的存档大小，而不是模型一次能看到的内容。

## 版本 2.2 的新内容

- **错误刹车。** Claude 在再次运行以前失败过的命令之前会收到警告，如果有解决办法也会看到。
- **维护。** 当你一再做同样的更正时，它会建议一条规则；它还会收集未完成的工作，并显示提到已删除文件的笔记或互相矛盾的笔记。在你批准之前不会有任何改动。
- **私密文件夹和对话。** 你选中的内容从此不再存档。
- **安装前检查。** 扫描技能和 MCP 服务器中的可疑内容，已安装的内容发生变化时会告诉你。扫描无法发现所有危险。
- **导入。** 导入你从 ChatGPT、claude.ai 和 Gemini 下载的对话。
- **从对话生成技能，以及每周总结：** 总结是一个可以分享的页面。

## 版本 2 的新内容

- **token 用量大幅减少。** 我们在一个真实存档上测试：会话开始时添加的文字从 3,008 个字符降到 701 个，压缩之后从 7,068 个降到 2,097 个，25 个问题合计从 31,762 个降到 12,198 个。仍有开销，并不是零。
- **回忆更安静。** 旧记录只有在与消息很吻合时才显示；如果你的 `CLAUDE.md` 已经写了同样的内容，就不会显示。
- **全部连接。** 一个按钮连接找到的所有应用。
- **更新。** 一个按钮完成检查、下载和安装。
- **地图。**显示项目文件夹中的文件及其关联；Claude 也可以查询。
- **MCP 服务器。**在公共注册表中搜索，查看将运行什么，然后添加到你的应用或移除。

## 安装

1. 从 [Releases](https://github.com/terare42/Antimatter-MCP/releases) 下载 `Antimatter_2.2.0_x64-setup.exe` 并运行。
2. 开始一个新的 Claude Code 会话。

这样就完成了：安装程序会连接它找到的每个受支持的应用。安装程序没有用付费证书签名，因此 Windows 可能会显示警告。

2.2.0 版本是为 Windows 11 制作的。在 Linux 和 macOS 上测试也可以通过，但应用还没有在那里使用过。这两个系统都需要你自己构建。

## 会对你的电脑做哪些改动

| 位置 | 内容 |
|---|---|
| `~/.antimatter/` | 存档、备份和程序 |
| `~/.claude.json` | 一个 MCP 服务器，`Antimatter` |
| `~/.claude/settings.json` | 五个钩子：会话开始、每条消息、每条命令之前、失败的工具调用、压缩 |
| `~/.claude/skills/` | 两个技能：`antimatter` 和 `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | 一个带标记的区块，告诉 Claude 使用这套记忆 |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | 如果应用已安装，各添加一个 MCP 服务器 |

这些文件中的其他内容保持原样。只有 Claude Code 的对话会自动存档；其他应用可以搜索、阅读和添加笔记。

## Gemini

- **使用 Google 账号：** 登录通过 Google 自己的程序 [Antigravity CLI](https://antigravity.google/docs/cli) 进行，该程序由你自己安装。Antimatter 永远看不到你的密码或登录令牌。
- **使用 API 密钥：** 在 [Google AI Studio](https://aistudio.google.com/apikey) 中创建一个密钥并在应用中输入。密钥保存在你系统的密码库中。

通过个人账号和免费 API 层级发送的内容，Google 可能会用来改进产品，并且可能有人查看。不要通过这种方式发送机密文件。

打开的项目之外的文件，只有在第二次经确认的调用之后才会发送给 Gemini，这样 Claude 可以先询问你。与 Gemini 的对话单独保存在 `~/.antimatter/gemini/`；机密防护和全部删除都不涵盖它们。

## 隐私

- 存档保留在你的电脑上。Antimatter 只在更新、查找技能和 MCP 服务器和使用 Gemini 时联网，而且只在你或 Claude 提出要求时。
- Claude 查到的内容会成为对话的一部分，像其他文本一样发送给模型。
- 机密护盾能拦截常见类型的机密，但不是全部。
- 存档没有加密。任何能读取你文件的人都能读取它。
- 删除不会改动你之前做的备份，也不会改动 Claude Code 自己的文件。清空回收站后才会释放磁盘空间。

## 命令

| 命令 | |
|---|---|
| `antimatter install` | 连接到 Claude Code |
| `antimatter uninstall` | 断开连接；存档保留 |
| `antimatter apps` | 受支持的应用，以及哪些已连接 |
| `antimatter connect all` | 连接找到的所有应用 |
| `antimatter disconnect all` | 移除所有连接 |
| `antimatter status` | 存档的大小和状态 |

程序位于 `~/.antimatter/bin/antimatter`。把你自己给 Claude 的规则写在 `~/.antimatter/rules.md` 中；它们优先于内置规则。

## 卸载

在 Windows 设置中卸载 Antimatter。连接会被移除，存档保留。如果也要删除存档，请删除 `~/.antimatter/`。

## 自行构建

你需要 [Rust](https://rustup.rs) 1.89 或更新版本、Python 3，以及 [Tauri 2 的前置要求](https://v2.tauri.app/start/prerequisites/)。构建安装程序还需要 `cargo install tauri-cli`。

```
python release.py --bundle
cargo test --workspace
```

构建结果位于 `dist/`。面向开发者的更多信息：[DEVELOPING.md](../DEVELOPING.md)（英文）。

## 许可证

MPL-2.0. 见 [LICENSE](../LICENSE)。
