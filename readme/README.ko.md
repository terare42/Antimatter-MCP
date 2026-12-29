<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · **한국어** · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Claude Code를 위한 영구 메모리입니다. Antimatter는 모든 대화를 내 컴퓨터의 아카이브 하나에 보관하고, Claude에게 그 안에서 내용을 다시 찾는 도구를 제공합니다. 이전 대화, 압축으로 현재 대화에서 빠진 내용, 결정, 해결한 오류, 그리고 설치해 둔 스킬, 에이전트, MCP 서버까지 찾을 수 있습니다.

![Antimatter: the Decisions page (demo data)](app.png)

## 하는 일

- **아카이브.** 모든 Claude Code 대화가 자동으로 저장됩니다. 압축한 뒤에도 Claude는 정확한 문구를 찾아냅니다.
- **브레인.** 각 대화에는 목표, 결정, 상태를 담은 짧은 요약이 있습니다. 공통 브레인에는 어디에나 적용되는 내용을 담습니다. 이전 버전은 되돌릴 수 있습니다.
- **검색.** 오타를 허용하고, 정확한 구절과 제외할 단어를 알아들으며, 이 프로젝트에 결과가 없으면 다른 프로젝트에서도 찾아봅니다.
- **교훈과 결정.** 해결한 오류와 이유가 담긴 결정이 필요한 때에 다시 나타납니다.
- **타임라인과 사용량.** 어느 날 무슨 일이 있었는지, 프로젝트마다 토큰을 얼마나 썼는지 보여 줍니다.
- **비밀 정보 보호막.** 키, 토큰, 비밀번호는 형태로 알아보고 저장하기 전에 가립니다.
- **압축과 삭제.** 긴 도구 출력은 줄일 수 있습니다. 삭제한 항목은 휴지통으로 가고, 모두 삭제하기 전에는 백업을 만듭니다.
- **Gemini.** Claude는 Gemini에게 질문하고, 파일을 보내고, Gemini가 만든 파일을 가져올 수 있습니다. 내 Google 계정으로 로그인하거나 내 API 키를 사용합니다.
- **스킬 찾기.** `/antimatter-find-skilld`는 skillsdirectory.com에서 알맞은 스킬을 찾아 사용한 다음 다시 끕니다.
- **데스크톱 앱.** Claude가 기억하는 내용을 18개 언어로 읽고, 검색하고, 고치고, 삭제할 수 있습니다. Claude도 35개의 도구를 통해 같은 기능을 직접 사용할 수 있습니다.

## 하지 않는 일

모델의 컨텍스트 창은 커지지 않습니다. Antimatter는 창 바깥에 텍스트를 저장하고, Claude가 필요한 부분을 가져옵니다. "30억 토큰"은 감당하도록 설계한 아카이브의 크기이지, 모델이 한 번에 보는 양이 아닙니다.

## 버전 2.2의 새로운 점

- **오류 브레이크.** 이전에 실패한 명령을 Claude가 다시 실행하기 전에 경고를 받고, 해결책이 있으면 함께 봅니다.
- **관리.** 같은 수정을 계속하면 규칙을 제안하고, 끝내지 못한 작업을 모아 주며, 삭제된 파일에 관한 메모나 서로 모순되는 메모를 보여 줍니다. 승인하기 전에는 아무것도 바뀌지 않습니다.
- **비공개 폴더와 대화.** 선택한 것은 그때부터 보관되지 않습니다.
- **설치 전 검사.** 스킬과 MCP 서버에 의심스러운 내용이 있는지 검사하고, 설치된 것이 바뀌면 알려 줍니다. 검사가 모든 위험을 잡아내지는 못합니다.
- **가져오기.** ChatGPT, claude.ai, Gemini에서 내려받은 대화를 가져옵니다.
- **대화로 만드는 스킬, 그리고 한 주 요약.** 요약은 공유할 수 있는 한 페이지입니다.

## 버전 2의 새로운 점

- **훨씬 적은 토큰.** 실제 아카이브 하나로 시험한 결과, 세션 시작 때 추가되는 글이 3,008자에서 701자로, 압축 후에는 7,068자에서 2,097자로, 질문 25개에서는 31,762자에서 12,198자로 줄었습니다. 비용이 0이 된 것은 아닙니다.
- **더 조용한 기억.** 오래된 기록은 메시지와 잘 맞을 때만 표시되고, `CLAUDE.md`에 같은 내용이 이미 있으면 표시되지 않습니다.
- **모두 연결.** 버튼 하나로 찾은 앱을 모두 연결합니다.
- **업데이트.** 버튼 하나로 확인, 다운로드, 설치까지 합니다.
- **지도.** 프로젝트 폴더의 파일과 그 연결을 보여 줍니다. Claude도 물어볼 수 있습니다.
- **MCP 서버.** 공개 레지스트리에서 검색하고, 무엇이 실행되는지 확인한 뒤 앱에 추가하거나 제거합니다.

## 설치

1. [Releases](https://github.com/terare42/Antimatter-MCP/releases)에서 `Antimatter_2.2.0_x64-setup.exe`를 내려받아 실행합니다.
2. Claude Code 세션을 새로 시작합니다.

이것으로 끝입니다. 설치 프로그램은 찾아낸 지원 앱을 모두 연결합니다. 설치 프로그램은 유료 인증서로 서명되어 있지 않아 Windows에서 경고가 표시될 수 있습니다.

버전 2.2.0은 Windows 11용으로 만들어졌습니다. Linux와 macOS에서도 테스트가 통과하지만, 아직 그곳에서 앱을 사용해 보지는 않았습니다. 두 환경 모두 직접 빌드해야 합니다.

## 컴퓨터에서 바뀌는 것

| 위치 | 내용 |
|---|---|
| `~/.antimatter/` | 아카이브, 백업, 프로그램 |
| `~/.claude.json` | MCP 서버 하나, `Antimatter` |
| `~/.claude/settings.json` | 훅 다섯 개: 세션 시작, 메시지마다, 명령 실행 전, 실패한 도구, 압축 |
| `~/.claude/skills/` | 스킬 두 개: `antimatter`와 `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | Claude에게 이 메모리를 사용하라고 알려 주는 표시된 블록 하나 |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | 앱이 설치되어 있으면 각각 MCP 서버 하나 |

이 파일들의 나머지 내용은 그대로 남습니다. 자동으로 보관되는 것은 Claude Code 대화뿐이며, 다른 앱은 검색하고 읽고 메모를 추가할 수 있습니다.

## Gemini

- **Google 계정으로:** 로그인은 Google이 만든 프로그램인 [Antigravity CLI](https://antigravity.google/docs/cli)로 하며, 이 프로그램은 직접 설치해야 합니다. Antimatter는 비밀번호나 로그인 토큰을 볼 수 없습니다.
- **API 키로:** [Google AI Studio](https://aistudio.google.com/apikey)에서 키를 만들어 앱에 입력합니다. 키는 시스템의 키체인에 보관됩니다.

Google은 개인 계정과 API 무료 등급으로 보낸 내용을 제품 개선에 사용할 수 있으며, 사람이 읽을 수도 있습니다. 기밀 파일은 이 방법으로 보내지 마세요.

열려 있는 프로젝트 밖의 파일은 확인된 두 번째 호출 후에만 Gemini로 전송되므로 Claude가 먼저 물어볼 수 있습니다. Gemini와의 대화는 `~/.antimatter/gemini/`에 따로 보관되며, 비밀 보호와 전체 삭제는 여기에 적용되지 않습니다.

## 개인정보 보호

- 아카이브는 내 컴퓨터에 남습니다. Antimatter는 업데이트, 스킬과 MCP 서버 찾기, Gemini에만 인터넷을 사용하며, 나 또는 Claude가 요청할 때만 사용합니다.
- Claude가 찾아본 내용은 대화의 일부가 되어 다른 텍스트와 마찬가지로 모델에 전달됩니다.
- 비밀 정보 보호막은 흔한 종류의 비밀 정보를 잡아내지만, 전부 잡아내지는 않습니다.
- 아카이브는 암호화되어 있지 않습니다. 내 파일을 읽을 수 있는 사람은 누구나 아카이브를 읽을 수 있습니다.
- 삭제해도 이전에 만든 백업이나 Claude Code 자체 파일은 바뀌지 않습니다. 디스크 공간은 휴지통을 비우면 확보됩니다.

## 명령어

| 명령어 | |
|---|---|
| `antimatter install` | Claude Code에 연결 |
| `antimatter uninstall` | 연결 해제. 아카이브는 남음 |
| `antimatter apps` | 지원하는 앱과 연결된 앱 보기 |
| `antimatter connect all` | 찾은 모든 앱 연결 |
| `antimatter disconnect all` | 모든 연결 해제 |
| `antimatter status` | 아카이브의 크기와 상태 |

프로그램은 `~/.antimatter/bin/antimatter`에 있습니다. Claude에게 적용할 나만의 규칙은 `~/.antimatter/rules.md`에 작성하세요. 이 규칙은 기본 내장 규칙보다 우선합니다.

## 제거

Windows 설정에서 Antimatter를 제거합니다. 연결은 해제되고 아카이브는 남습니다. 아카이브까지 삭제하려면 `~/.antimatter/`를 삭제하세요.

## 직접 빌드하기

[Rust](https://rustup.rs) 1.89 이상, Python 3, [Tauri 2의 요구 사항](https://v2.tauri.app/start/prerequisites/)이 필요합니다. 설치 프로그램을 만들려면 `cargo install tauri-cli`도 필요합니다.

```
python release.py --bundle
cargo test --workspace
```

결과물은 `dist/`에 생깁니다. 개발자를 위한 추가 정보: [DEVELOPING.md](../DEVELOPING.md)(영어).

## 라이선스

MPL-2.0. [LICENSE](../LICENSE)를 참고하세요.
