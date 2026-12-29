<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · **Português** · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Memória permanente para o Claude Code. O Antimatter guarda todas as conversas num único arquivo no seu próprio computador e dá ao Claude as ferramentas para encontrar coisas nele de novo: conversas anteriores, o que a compactação tirou da conversa atual, decisões, erros resolvidos e as skills, os agentes e os servidores MCP que você instalou.

![Antimatter: the Decisions page (demo data)](app.png)

## O que ele faz

- **Arquivo.** Toda conversa do Claude Code é salva automaticamente. Depois da compactação, o Claude ainda encontra as palavras exatas.
- **Cérebros.** Cada conversa tem um resumo curto do objetivo, das decisões e do estado. Um cérebro geral guarda o que vale em todo lugar. Versões anteriores podem ser recuperadas.
- **Busca.** Perdoa erros de digitação, entende frases exatas e palavras indesejadas e procura nos seus outros projetos quando este não tem nada.
- **Lições e decisões.** Erros que foram resolvidos, e decisões com seus motivos, voltam quando importam.
- **Linha do tempo e consumo.** O que aconteceu em cada dia e quantos tokens cada projeto usou.
- **Escudo de segredos.** Chaves, tokens e senhas são reconhecidos pelo formato e ocultados antes de serem guardados.
- **Compactar e excluir.** Saídas longas de ferramentas podem ser encurtadas. O que você exclui vai para a lixeira, e antes de tudo ser excluído é feito um backup.
- **Gemini.** O Claude pode fazer perguntas ao Gemini, enviar arquivos e trazer os arquivos que ele criar. Você faz login com a sua própria conta do Google ou usa a sua própria chave de API.
- **Encontrar skills.** `/antimatter-find-skilld` procura uma skill adequada em skillsdirectory.com, usa-a e a desativa de novo.
- **Aplicativo de desktop.** Leia, pesquise, corrija e exclua o que o Claude lembra, em 18 idiomas. O próprio Claude pode usar as mesmas funções, por meio de 35 ferramentas.

## O que ele não faz

A janela de contexto do modelo não aumenta. O Antimatter guarda o texto fora da janela, e o Claude traz de volta as partes de que precisa. "3 bilhões de tokens" é o tamanho de arquivo para o qual ele foi feito, não algo que o modelo vê de uma só vez.

## Novidades da versão 2.2

- **Freio de erros.** O Claude é avisado antes de executar de novo um comando que já falhou, e vê a solução, se houver.
- **Manutenção.** Sugere uma regra quando você repete a mesma correção, reúne o trabalho que ficou em aberto e mostra notas sobre arquivos excluídos ou notas que se contradizem. Nada muda até você aprovar.
- **Pastas e conversas privadas.** O que você escolher deixa de ser arquivado a partir de então.
- **Verificação antes de instalar.** Skills e servidores MCP são analisados em busca de conteúdo suspeito, e você é avisado quando um instalado muda. A análise não consegue detectar todos os perigos.
- **Importação.** Traz as conversas que você baixou do ChatGPT, do claude.ai e do Gemini.
- **Skill a partir de uma conversa, e um resumo da semana** em uma única página que você pode compartilhar.

## Novidades da versão 2

- **Muito menos tokens.** No nosso teste com um arquivo real, o texto adicionado no início da sessão caiu de 3.008 para 701 caracteres, após a compactação de 7.068 para 2.097 e, em 25 perguntas, de 31.762 para 12.198. Ainda há um custo: não é zero.
- **Lembranças mais discretas.** Registros antigos só aparecem quando combinam bem com a mensagem, e não se o seu `CLAUDE.md` já diz o mesmo.
- **Conectar tudo.** Um botão conecta todos os aplicativos encontrados.
- **Atualizar.** Um botão verifica, baixa e instala.
- **Mapa.** Mostra os arquivos de uma pasta de projeto e como eles se ligam; o Claude também pode consultá-lo.
- **Servidores MCP.** Pesquise no registro público, veja o que será executado e adicione aos seus aplicativos ou remova.

## Instalação

1. Baixe `Antimatter_2.2.0_x64-setup.exe` em [Releases](https://github.com/terare42/Antimatter-MCP/releases) e execute-o.
2. Inicie uma nova sessão do Claude Code.

É só isso: o instalador conecta todos os aplicativos compatíveis que encontrar. O instalador não é assinado com um certificado pago, por isso o Windows pode mostrar um aviso.

A versão 2.2.0 foi feita para o Windows 11. Os testes também passam no Linux e no macOS, mas o aplicativo ainda não foi usado lá. Nos dois casos, você precisa compilá-lo por conta própria.

## O que muda no seu computador

| Onde | O quê |
|---|---|
| `~/.antimatter/` | o arquivo, os backups e o programa |
| `~/.claude.json` | um servidor MCP, `Antimatter` |
| `~/.claude/settings.json` | cinco hooks: início da sessão, cada mensagem, antes de cada comando, ferramentas que falharam, compactação |
| `~/.claude/skills/` | duas skills: `antimatter` e `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | um bloco marcado que diz ao Claude para usar esta memória |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | um servidor MCP em cada um, se o aplicativo estiver instalado |

Todo o resto nesses arquivos continua como está. Só as conversas do Claude Code são arquivadas automaticamente; os outros aplicativos podem pesquisar, ler e adicionar notas.

## Gemini

- **Com o Google:** o login passa pelo programa do próprio Google, o [Antigravity CLI](https://antigravity.google/docs/cli), que você mesmo instala. O Antimatter nunca vê sua senha nem seus tokens de login.
- **Com uma chave de API:** crie uma no [Google AI Studio](https://aistudio.google.com/apikey) e informe-a no aplicativo. Ela fica no cofre de senhas do seu sistema.

O Google pode usar o que é enviado por contas pessoais e pelo nível gratuito da API para melhorar os produtos dele, e pessoas podem ler esse conteúdo. Não envie arquivos confidenciais por esse caminho.

Os arquivos de fora do projeto aberto só são enviados ao Gemini após uma segunda chamada confirmada, para que o Claude possa perguntar antes. As conversas com o Gemini ficam separadas, em `~/.antimatter/gemini/`; o escudo de segredos e a exclusão total não as abrangem.

## Privacidade

- O arquivo fica no seu computador. O Antimatter usa a internet somente para atualizações, para encontrar skills e servidores MCP e para o Gemini, e somente quando você ou o Claude pedem.
- O que o Claude consulta passa a fazer parte da conversa e vai para o modelo como qualquer outro texto.
- O escudo de segredos pega os tipos comuns de segredos, não todos.
- O arquivo não é criptografado. Qualquer pessoa que possa ler os seus arquivos pode lê-lo.
- Excluir não altera os backups que você fez antes nem os arquivos do próprio Claude Code. O espaço em disco é liberado quando a lixeira é esvaziada.

## Comandos

| Comando | |
|---|---|
| `antimatter install` | conectar ao Claude Code |
| `antimatter uninstall` | desconectar; o arquivo permanece |
| `antimatter apps` | aplicativos compatíveis e quais estão conectados |
| `antimatter connect all` | conectar todos os aplicativos encontrados |
| `antimatter disconnect all` | remover todas as conexões |
| `antimatter status` | tamanho e estado do arquivo |

O programa é `~/.antimatter/bin/antimatter`. Escreva suas próprias regras para o Claude em `~/.antimatter/rules.md`; elas têm prioridade sobre as embutidas.

## Remoção

Desinstale o Antimatter nas configurações do Windows. As conexões são removidas e o arquivo permanece. Para excluir o arquivo também, exclua `~/.antimatter/`.

## Compile você mesmo

Você precisa do [Rust](https://rustup.rs) 1.89 ou mais recente, do Python 3 e dos [requisitos do Tauri 2](https://v2.tauri.app/start/prerequisites/). Para o instalador, também de `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

O resultado fica em `dist/`. Mais informações para desenvolvedores: [DEVELOPING.md](../DEVELOPING.md) (em inglês).

## Licença

MPL-2.0. Veja [LICENSE](../LICENSE).
