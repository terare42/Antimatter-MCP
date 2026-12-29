<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · **Español** · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Memoria permanente para Claude Code. Antimatter guarda todas las conversaciones en un único archivo en tu propio equipo y da a Claude las herramientas para volver a encontrar cosas en él: chats anteriores, lo que la compactación quitó del actual, decisiones, errores resueltos y las skills, los agentes y los servidores MCP que tienes instalados.

![Antimatter: the Decisions page (demo data)](app.png)

## Qué hace

- **Archivo.** Cada chat de Claude Code se guarda solo. Después de una compactación, Claude sigue encontrando las palabras exactas.
- **Cerebros.** Cada chat tiene un breve resumen de su objetivo, sus decisiones y su estado. Un cerebro general contiene lo que vale en todas partes. Se pueden recuperar las versiones anteriores.
- **Búsqueda.** Perdona los errores de escritura, admite frases exactas y palabras excluidas, y mira en tus otros proyectos cuando en este no hay nada.
- **Lecciones y decisiones.** Los errores que se resolvieron y las decisiones con sus motivos vuelven cuando importan.
- **Cronología y consumo.** Qué pasó cada día y cuántos tokens usó cada proyecto.
- **Escudo de secretos.** Las claves, los tokens y las contraseñas se reconocen por su forma y se ocultan antes de guardarse.
- **Comprimir y eliminar.** Las salidas largas de herramientas se pueden acortar. Lo que eliminas va a la papelera, y antes de eliminarlo todo se hace una copia de seguridad.
- **Gemini.** Claude puede preguntar a Gemini, enviarle archivos y traer los archivos que genere. Inicias sesión con tu propia cuenta de Google o usas tu propia clave de API.
- **Buscar skills.** `/antimatter-find-skilld` busca una skill adecuada en skillsdirectory.com, la usa y vuelve a desactivarla.
- **Aplicación de escritorio.** Lee, busca, corrige y elimina lo que Claude recuerda, en 18 idiomas. Claude puede usar esas mismas funciones por sí mismo, mediante 35 herramientas.

## Qué no hace

La ventana de contexto del modelo no crece. Antimatter guarda el texto fuera de la ventana, y Claude recupera las partes que necesita. «3000 millones de tokens» es el tamaño de archivo para el que está diseñado, no algo que el modelo vea de una vez.

## Novedades de la versión 2.2

- **Freno de errores.** Claude recibe un aviso antes de volver a ejecutar un comando que ya falló, y ve la solución si la hay.
- **Mantenimiento.** Propone una regla cuando haces una y otra vez la misma corrección, reúne el trabajo que quedó pendiente y muestra notas sobre archivos borrados o notas que se contradicen. Nada cambia hasta que lo apruebas.
- **Carpetas y chats privados.** Lo que elijas deja de archivarse a partir de ese momento.
- **Comprobación antes de instalar.** Los skills y servidores MCP se analizan en busca de contenido sospechoso, y se te avisa cuando cambia uno instalado. El análisis no puede detectar todos los peligros.
- **Importación.** Trae los chats que hayas descargado de ChatGPT, claude.ai y Gemini.
- **Skill a partir de un chat, y un resumen de la semana** en una sola página que puedes compartir.

## Novedades de la versión 2

- **Muchos menos tokens.** En nuestra prueba con un archivo real, el texto añadido al iniciar la sesión bajó de 3008 a 701 caracteres, tras la compactación de 7068 a 2097 y en 25 preguntas de 31 762 a 12 198. Sigue teniendo un coste: no es cero.
- **Recuerdos más discretos.** Los registros antiguos solo aparecen cuando encajan bien con el mensaje, y no si tu `CLAUDE.md` ya dice lo mismo.
- **Conectar todo.** Un botón conecta todas las aplicaciones encontradas.
- **Actualizar.** Un botón comprueba, descarga e instala.
- **Mapa.** Muestra los archivos de una carpeta de proyecto y cómo se enlazan; Claude también puede consultarlo.
- **Servidores MCP.** Busca en el registro público, mira qué se ejecutará y añádelo a tus aplicaciones o quítalo.

## Instalación

1. Descarga `Antimatter_2.2.0_x64-setup.exe` de [Releases](https://github.com/terare42/Antimatter-MCP/releases) y ejecútalo.
2. Inicia una nueva sesión de Claude Code.

Eso es todo: el instalador conecta todas las aplicaciones compatibles que encuentra. El instalador no está firmado con un certificado de pago, así que Windows puede mostrar una advertencia.

La versión 2.2.0 está hecha para Windows 11. Las pruebas también pasan en Linux y macOS, pero la aplicación todavía no se ha usado allí. En ambos tienes que compilarla tú.

## Qué cambia en tu equipo

| Dónde | Qué |
|---|---|
| `~/.antimatter/` | el archivo, las copias de seguridad y el programa |
| `~/.claude.json` | un servidor MCP, `Antimatter` |
| `~/.claude/settings.json` | cinco hooks: inicio de sesión, cada mensaje, antes de cada comando, herramientas fallidas, compactación |
| `~/.claude/skills/` | dos skills: `antimatter` y `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | un bloque marcado que indica a Claude que use esta memoria |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | un servidor MCP en cada una, si la aplicación está instalada |

Todo lo demás en esos archivos se queda como está. Solo los chats de Claude Code se archivan solos; las otras aplicaciones pueden buscar, leer y añadir notas.

## Gemini

- **Con Google:** el inicio de sesión funciona con un programa de Google, [Antigravity CLI](https://antigravity.google/docs/cli), que instalas tú. Antimatter nunca ve tu contraseña ni tus tokens de inicio de sesión.
- **Con una clave de API:** crea una en [Google AI Studio](https://aistudio.google.com/apikey) e introdúcela en la aplicación. Se guarda en el almacén de contraseñas de tu sistema.

Google puede usar lo que se envía mediante cuentas personales y el nivel gratuito de la API para mejorar sus productos, y puede haber personas que lo lean. No envíes archivos confidenciales por esa vía.

Los archivos de fuera del proyecto abierto solo se envían a Gemini tras una segunda llamada confirmada, para que Claude pueda preguntarte antes. Las conversaciones con Gemini se guardan aparte, en `~/.antimatter/gemini/`; ni el escudo de secretos ni el borrado total las incluyen.

## Privacidad

- El archivo se queda en tu equipo. Antimatter usa internet solo para las actualizaciones, para buscar skills y servidores MCP y para Gemini, y solo cuando tú o Claude lo pedís.
- Lo que Claude consulta pasa a formar parte de la conversación y va al modelo como cualquier otro texto.
- El escudo de secretos detecta los tipos de secretos habituales, no todos.
- El archivo no está cifrado. Cualquiera que pueda leer tus ficheros puede leerlo.
- Eliminar no cambia las copias de seguridad que hiciste antes ni los ficheros propios de Claude Code. El espacio en disco se libera al vaciar la papelera.

## Comandos

| Comando | |
|---|---|
| `antimatter install` | conectar con Claude Code |
| `antimatter uninstall` | desconectar; el archivo se conserva |
| `antimatter apps` | aplicaciones compatibles y cuáles están conectadas |
| `antimatter connect all` | conectar todas las aplicaciones encontradas |
| `antimatter disconnect all` | quitar todas las conexiones |
| `antimatter status` | tamaño y estado del archivo |

El programa es `~/.antimatter/bin/antimatter`. Escribe tus propias reglas para Claude en `~/.antimatter/rules.md`; tienen prioridad sobre las incorporadas.

## Desinstalación

Desinstala Antimatter desde la configuración de Windows. Las conexiones se quitan y el archivo se conserva. Para eliminar también el archivo, borra `~/.antimatter/`.

## Compílalo tú

Necesitas [Rust](https://rustup.rs) 1.89 o posterior, Python 3 y los [requisitos de Tauri 2](https://v2.tauri.app/start/prerequisites/). Para el instalador, además, `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

El resultado está en `dist/`. Más información para desarrolladores (en inglés): [DEVELOPING.md](../DEVELOPING.md).

## Licencia

MPL-2.0. Consulta [LICENSE](../LICENSE).
