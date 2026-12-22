33
22
<div align="center">

<img src="assets/anima-banner.jpg" alt="Anima — Model Context Protocol Web Bridge & Daemon" width="760" />

<h3>Manos locales, ecosistemas MCP upstream y herramientas autoforjadas, dentro de la IA del navegador.</h3>

<p>
  <img src="https://img.shields.io/badge/Rust-1.88%2B-0f172a?style=flat-square&logo=rust&logoColor=06b6d4" alt="Rust 1.88+" />
  <img src="https://img.shields.io/badge/MCP-JSON--RPC%202.0-0f172a?style=flat-square&color=06b6d4" alt="MCP JSON-RPC 2.0" />
  <img src="https://img.shields.io/badge/Transport-WebSocket%20%2B%20SSE-0f172a?style=flat-square&color=8b5cf6" alt="WebSocket + SSE" />
  <img src="https://img.shields.io/badge/Tests-85%20passing-0f172a?style=flat-square&color=10b981" alt="85 tests passing" />
  <img src="https://img.shields.io/badge/License-MIT-0f172a?style=flat-square&color=10b981" alt="MIT License" />
</p>

<p>
  <a href="README.md">English</a> &nbsp;&bull;&nbsp;
  <a href="README.zh-HK.md">繁體中文</a> &nbsp;&bull;&nbsp;
  <strong>Español</strong>
</p>

<p>
  <a href="#demo-en-vivo-y-capturas">Demo y capturas</a> &nbsp;&bull;&nbsp;
  <a href="#inicio-rápido">Inicio rápido</a> &nbsp;&bull;&nbsp;
  <a href="#modos-de-aprobación">Aprobación</a> &nbsp;&bull;&nbsp;
  <a href="#herramientas-integradas">Herramientas</a> &nbsp;&bull;&nbsp;
  <a href="#configuración">Configuración</a> &nbsp;&bull;&nbsp;
  <a href="#servidores-mcp-upstream">Upstream</a> &nbsp;&bull;&nbsp;
  <a href="#forja-de-herramientas">Forja</a> &nbsp;&bull;&nbsp;
  <a href="#modelo-de-seguridad">Seguridad</a> &nbsp;&bull;&nbsp;
  <a href="#arquitectura">Arquitectura</a> &nbsp;&bull;&nbsp;
  <a href="#resolución-de-problemas">Problemas</a>
</p>

</div>

---

**Anima** le da manos reales sobre tu máquina a la IA que ya tienes abierta en una pestaña: leer y editar archivos, buscar en el código, ejecutar comandos — sin copiar y pegar de un lado a otro.

Son dos piezas, ambas con licencia MIT:

| | |
| --- | --- |
| **`anima`** | Un único binario estático de Rust. Sirve una pasarela MCP en loopback, aplica el sandbox, agrega servidores MCP externos y carga en caliente las herramientas que forjes. Sin Node.js, sin dependencias en tiempo de ejecución, arranque en frío de milisegundos. |
| **`Anima Bridge`** | Una extensión MV3 con Shadow DOM (8 dependencias npm directas, 0 vulnerabilidades). Inserta las instrucciones en el chat, ejecuta las llamadas que emite el modelo y devuelve los resultados. |

**Cómo fluye realmente un turno:**

```
Escribes un prompt  →  Bridge inserta el catálogo cercado en ```xml
El modelo responde con ```xml <anima_call name="read_file">{"path":"src/main.rs"}</anima_call> ```
Bridge detecta y estabiliza  →  puerta de aprobación / Full Auto  →  daemon ejecuta en PathSandbox
Bridge normaliza e inserta <anima_result>  →  autoenvía  →  el modelo continúa
```

Funciona en **15 sitios de chat**: **Gemini**, **Google AI Studio**, **ChatGPT** y **Arena (`arena.ai`)** están verificados como ciudadanos de primera clase (bucle automático completo, inserción ProseMirror/Tiptap/Quill, chip en línea y migración de URL en el primer turno), además de Claude, DeepSeek, Grok, Kimi, Qwen, Perplexity, Mistral, OpenRouter, T3 Chat, GitHub Copilot y Z.ai.

---

## Demo en vivo y capturas

Ejecución real de extremo a extremo en `gemini.google.com` contra el daemon Rust local (`127.0.0.1:3006`, interfaz en inglés, reproducción a 3×): abre **Anima Bridge**, pulsa **Insert Tools (14)**, consulta la batería con la herramienta forjada `get_battery_quick` en modo automático y luego pide crear una carpeta local (`exec_command` falla en la ruta inicial, devuelve el error y `cwd`, Gemini se autocorrige y crea la carpeta, verificado en Terminal de macOS).

<div align="center">

<img src="assets/demo.gif" alt="Anima Bridge End-to-End Demo" width="820" />

<p><a href="assets/demo.mp4">Ver vídeo MP4 en alta definición (assets/demo.mp4)</a></p>

</div>

### Galería de pantallas

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>1. Catálogo de herramientas y chip en línea</strong><br />
      <sub>Panel Shadow-DOM claro por defecto, logotipo transparente de Anima, punto de estado en vivo, herramientas forjadas + integradas y chip <code>MCP 14/14</code>.</sub><br /><br />
      <img src="assets/screenshot-tools.png" alt="Anima Bridge Tools Tab" />
    </td>
    <td width="50%" valign="top">
      <strong>2. Puerta de aprobación por riesgo</strong><br />
      <sub><code>list_dir</code> (solo lectura) corrió al instante (5 ms) mientras <code>exec_command</code> (alto riesgo) espera <strong>Approve &amp; Run</strong>, <strong>Approve &amp; Enable Full Auto</strong> o <strong>Deny</strong>.</sub><br /><br />
      <img src="assets/screenshot-approval.png" alt="Anima Bridge Approval Gate" />
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>3. Registro de actividad y auditoría</strong><br />
      <sub>Ejecuciones completadas con salida real, bucle automático de recuperación ante errores y respuesta final verificada del modelo.</sub><br /><br />
      <img src="assets/screenshot-activity.png" alt="Anima Bridge Activity and Audit" />
    </td>
    <td width="50%" valign="top">
      <strong>4. Ajustes, tema y modo Full Auto</strong><br />
      <sub>Guardado instantáneo sincronizado entre pestañas: 4 idiomas, tema Claro / Oscuro / Sistema, tarjeta Full Auto en un clic y freno de rondas.</sub><br /><br />
      <img src="assets/screenshot-settings.png" alt="Anima Bridge Settings Tab" />
    </td>
  </tr>
</table>

<p align="center">
  <strong>5. Popup de la barra</strong> — Icono transparente, estado de conexión, recuento de herramientas y versiones de Bridge / Daemon:<br /><br />
  <img src="assets/screenshot-popup.png" alt="Anima Bridge Toolbar Popup" width="310" />
</p>

---

## Inicio rápido

### 1. Instala el daemon

**macOS / Linux** (Apple Silicon, Intel, `x86_64`, `ARM64`) — instala en `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/tianrking/Anima/main/scripts/install.sh | bash
```

Si aparece `anima: command not found`, es que `~/.local/bin` aún no está en tu `PATH` — el instalador no modifica tu perfil de shell. Añádelo una vez:

```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc   # o ~/.bashrc
exec $SHELL
```

Antepón `ANIMA_INSTALL_DIR=/usr/local/bin` para instalar en una ruta que ya esté en el `PATH`, o `ANIMA_VERSION=v0.2.7` para fijar una versión concreta.

**Windows** (`x86_64` / `ARM64`, instala en `%LOCALAPPDATA%\Anima\bin` y actualiza tu `PATH`):

```powershell
irm https://raw.githubusercontent.com/tianrking/Anima/main/scripts/install.ps1 | iex
```

Ambos instaladores verifican la descarga contra `SHA256SUMS.txt` de [Releases](https://github.com/tianrking/Anima/releases/latest). ¿Prefieres compilarlo? Ve a [Compilar desde el código fuente](#compilar-desde-el-código-fuente).

### 2. Apúntalo a un proyecto

> [!IMPORTANT]
> `--root` **es** el límite de seguridad. Las herramientas de archivos solo pueden leer y escribir dentro de las raíces que indiques aquí, y `exec_command` solo puede ejecutarse con un directorio de trabajo dentro de ellas. **Sin `--root` se usa el directorio actual**, así que nombra el proyecto explícitamente en lugar de ejecutar `anima init` desde tu carpeta personal.

```bash
anima init --root ~/Proyectos/mi-app
anima doctor          # confirma raíces, runtimes, upstreams y número de herramientas
anima start           # sirve en 127.0.0.1:3006
```

`start` se ejecuta en primer plano. Desde otra terminal, `anima status` muestra qué se está ejecutando, `anima restart` recoge un binario o una configuración nuevos y `anima stop` libera el puerto. Arrancar un segundo daemon en un puerto ya ocupado te dice qué proceso lo retiene, en lugar de fallar con un escueto `Address already in use`.

¿Lo quieres al iniciar sesión? `anima service install --root ~/Proyectos/mi-app` registra un servicio launchd / systemd --user / Programador de tareas. Añade `--dry-run` primero para ver exactamente qué escribiría.

### 3. Carga la extensión

| Navegador | Pasos |
| --- | --- |
| **Chrome / Edge / Brave / Arc** | Descarga `anima-bridge-chrome.zip` desde [Releases](https://github.com/tianrking/Anima/releases/latest), descomprime, abre `chrome://extensions/`, activa **Modo de desarrollador** y pulsa **Cargar descomprimida**. |
| **Firefox** (121+) | Descarga `anima-bridge-firefox.xpi`, abre `about:debugging#/runtime/this-firefox` y pulsa **Cargar complemento temporal**. |

### 4. Tu primera conversación

Abre [Gemini](https://gemini.google.com) (o cualquier sitio compatible). Verás una píldora **Anima** flotante en la esquina y un chip **⚡ MCP** en la barra del compositor. El punto se pone verde cuando el daemon responde.

Pulsa **Insert Tools**. El catálogo se escribe en el compositor — envíalo y luego pide lo que necesites:

> *Lee `src/main.rs` y dime qué imprime el comando `Doctor`.*

El modelo emite una llamada XML cercada, Anima la ejecuta dentro del sandbox y el resultado vuelve solo:

````xml
```xml
<anima_call id="c1" name="read_file">
{"path": "src/main.rs", "start_line": 180, "end_line": 230}
</anima_call>
```
````

Por defecto, **cada llamada espera a que pulses Approve & Run** en la pestaña **Activity**. Cuando confíes en el montaje, pasa al [modo Countdown](#modos-de-aprobación) o pulsa **Enable Full Auto** en **Settings** (o **Approve & Enable Full Auto** en la propia tarjeta pendiente).

---

## Modos de aprobación

Anima nunca ejecuta una llamada en cuanto la ve, salvo que se lo pidas. **Settings → Approval mode** elige la puerta:

| Modo | Comportamiento | Cuándo usarlo |
| --- | --- | --- |
| **Manual** *(por defecto)* | Cada llamada espera un clic explícito en **Approve & Run**. | Al empezar, o en un repositorio que no te puedes permitir que toquen. |
| **Countdown** | Las llamadas se ejecutan solas tras un retardo cancelable, con un aviso flotante en cuenta atrás. | El día a día. Mantienes el ritmo sin renunciar a la ventana de cancelación. |
| **Instant** | Se ejecutan en el momento en que se detectan. Sin vuelta atrás. | Solo en entornos desechables. |

### La cuenta atrás es una escalera de riesgo, no un retardo uniforme

| Clase | Retardo | Herramientas |
| --- | --- | --- |
| **Solo lectura** | inmediato | `read_file`, `list_dir`, `search_code`, `find_files`, `list_forged_tools` |
| **Modificadoras** | `countdownMs` (por defecto **3000**) | `write_file`, `edit_file`, `move_file`, y todas las forjadas y upstream |
| **Alto riesgo** | `highRiskCountdownMs` (por defecto **10000**) | `exec_command`, `delete_file`, `forge_tool`, `unforge_tool` |

Las de solo lectura ya están completamente acotadas por el sandbox de rutas, así que hacerte esperar por ellas es fricción pura — desactiva **Skip countdown for read-only tools** si no estás de acuerdo. Un lote siempre espera a su miembro más lento y sigue ejecutándose una sola vez, produciendo un único `<anima_result>`.

### Qué hace que la ventana de cancelación sea real

- **El aviso flota sobre la página** con **Cancel** y **Run now**, esté o no abierto el panel, y el chip en línea muestra una insignia `⏱` en vivo. Una cuenta atrás que no puedes ver sería modo Instant con pasos de más.
- **Se pausa mientras la pestaña está en segundo plano.** Chrome limita los temporizadores de fondo a aproximadamente una vez por minuto; sin esto, la ventana se consumiría donde nadie mira.
- **Cambiar de conversación la cancela.** Una llamada detectada en un hilo nunca puede dispararse en otro.
- **Cancelar se le comunica al modelo**, así que no reintentará la misma llamada en silencio.

### La guardia de alto riesgo prevalece sobre el modo

**Require approval for exec / delete / forge** está activa por defecto y gana en todas las direcciones. Con ella activa, esas cuatro herramientas vuelven al clic manual sea cual sea el modo — así que pasar a Countdown o Instant nunca puede debilitarlas en silencio. Si la desactivas, se unen a la escalera con `highRiskCountdownMs`.

> [!WARNING]
> La puerta de aprobación vive en la extensión, no en el daemon. Detiene al *modelo*, no a un proceso de tu máquina. Cualquier cosa que alcance `127.0.0.1:3006` puede llamar a las herramientas directamente — define `server.auth_token` si eso te importa.

### Funcionamiento desatendido (modo Full Auto)

Todos los ajustes de comportamiento (modo de aprobación, guardia de alto riesgo, autoinserción, autoenvío, idioma, tema y freno) **se guardan al instante al cambiar** y se sincronizan entre pestañas y el popup mediante `ANIMA_SETTINGS_UPDATED`.

Para que una conversación avance sola de principio a fin — el modelo emite una llamada, Anima la ejecuta, el resultado se inserta y se envía solo, el modelo continúa — usa **Enable Full Auto** en **Settings** (o pulsa **Approve & Enable Full Auto** en cualquier llamada en espera), lo que alinea las cuatro opciones y despacha al instante las llamadas en cola:

| Ajuste | Ponlo en | Por qué |
| --- | --- | --- |
| **Approval mode** | `Instant` | **No Countdown.** La cuenta atrás se *detiene* a propósito con la pestaña en segundo plano, porque una ventana de cancelación que nadie ve no es tal. Instant no usa reloj y sigue corriendo en segundo plano. |
| **Auto-insert `<anima_result>`** | activado | Inserta las salidas (o adjuntos `.txt` si son muy grandes) en el compositor. |
| **Auto-send after result insertion** | activado | Normaliza espacios NBSP y marcadores de ancho cero del editor, comprueba que estaba vacío antes de insertar y envía (con respaldo de Enter). |
| **Require approval for exec / delete / forge** | desactivado | Gana sobre el modo: con él activo, esas cuatro herramientas siguen esperando incluso en Instant. Mientras siga marcado fuera de Manual, un aviso ámbar en Settings permite desactivarlo con un clic. |

El envío automático solo se dispara si el compositor estaba **efectivamente vacío** antes de insertar (ignorando `\u200B` / `\u00A0`) y contiene exactamente ese resultado normalizado después — tu borrador nunca se envía por accidente y una cola serializada evita que lotes concurrentes se mezclen.

> [!CAUTION]
> Con Full Auto activo, `exec_command` y `delete_file` se ejecutan sin confirmación y sin vuelta atrás. Ese es el intercambio: no existe una configuración donde las herramientas corran desatendidas *y* cada llamada peligrosa siga revisándose.

**El freno.** Un modelo atascado reintentando una llamada fallida se ve igual que uno que avanza, y solo tú puedes distinguirlos. Por eso la automatización tiene un presupuesto: **Pausar tras N ejecuciones automáticas seguidas** (por defecto **25**). Agotarlo detiene la ejecución automática y devuelve la siguiente llamada a aprobación manual — no se pierde nada, el bucle simplemente deja de avanzar hasta que mires. Aprobar, denegar, pulsar **Reanudar automatización** o cambiar de conversación lo rellenan. Ponlo a `0` para quitar el freno y dejar que el bucle corra sin límite.

### Tema, idioma y versiones

- **Settings → Tema** usa por defecto el tema **Claro (suave)** en el panel Shadow-DOM, la píldora flotante, el chip `⚡ MCP` y el popup, y permite cambiar en vivo a **Oscuro** o **Automático (sistema)** con un logotipo transparente nítido sobre cualquier barra de herramientas.
- **Settings → Language** cambia la extensión entre English, 繁體中文, 简体中文 y Español. Por defecto sigue al navegador, asignando `zh-HK` y `zh-MO` a caracteres tradicionales junto con `zh-TW`.
- **Settings → Versiones** lista las versiones de la **extensión** y del **daemon** e indica si coinciden; la cabecera de la barra lateral y el popup muestran el mismo par de un vistazo. Una discrepancia se señala explícitamente — lo habitual es un `pnpm build` que no se ha recogido con **↻ recargar** en `chrome://extensions/`, o un daemon al que le falta `anima restart`.

### Reglas personalizadas / Prompt del sistema

**Settings → Custom Rules / System Prompt (optional)** te permite añadir tus propias reglas de seguridad, convenciones de código o instrucciones de flujo de trabajo sin tocar el daemon. Déjalo vacío para desactivarlo: no se inyecta ninguna etiqueta `<anima_custom_rules>` ni `<anima_reminder>`.

- **Inyección inicial:** al pulsar **Insert Tools**, si hay reglas escritas, se añaden al final del catálogo dentro de `<anima_custom_rules>...</anima_custom_rules>` y el contador de rondas se reinicia a `0`.
- **Reinserción manual:** cuando el campo no está vacío, aparece un botón **Insert Rules** en el pie de la barra lateral para insertar solo el bloque `<anima_custom_rules>` en el compositor cuando lo necesites (reiniciando también el contador).
- **Recordatorios periódicos:** **Auto-remind every N tool rounds** admite `0`–`100` (por defecto `0`). `0` envía las reglas solo al insertar herramientas inicialmente. Con `N > 0`, cada `N` rondas normales de resultado de herramienta (excluyendo respuestas de autocorrección `parse-error`), se añade un bloque `<anima_reminder>...</anima_reminder>` al `<anima_result>` indicando al modelo que siga las reglas sin confirmar aparte. Cambiar de conversación reinicia el contador.

### Protocolo resiliente de llamadas

Los editores web de chat suelen alterar el Markdown de las respuestas (eliminan `\"`, convierten `__name__` en negrita `name`, introducen `&nbsp;` / caracteres de ancho cero o emiten JSON incompleto durante el streaming). Anima blinda toda la cadena:

1. **Bloques cercados ```` ```xml ````**: `Insert Tools` pide envolver cada `<anima_call>` en un bloque ```` ```xml ```` para que el renderizador Markdown no corrompa comillas ni bloques de código.
2. **Saneado estructural de JSON**: `callParser` admite comillas tipográficas en atributos y limpia `\u00A0` y caracteres invisibles *solo* fuera de literales de cadena JSON.
3. **Autocorrección de errores de parseo**: si un JSON llega roto, Bridge registra el fallo y devuelve `<anima_result status="error">` al chat (bajo el freno de rondas) para que el modelo se corrija en el turno siguiente.
4. **Lectura en el DOM vivo y estabilidad de 300 ms**: filtra paneles de razonamiento directamente sobre el DOM vivo (conservando saltos de línea de `innerText`) y espera 300 ms de texto estable antes de ejecutar.
5. **Identificadores `uid` únicos**: cada llamada detectada recibe un `uid` único para evitar colisiones cuando el modelo reutiliza `id="c1"` en varios turnos.

---

## Herramientas integradas

13 herramientas, todas acotadas por `PathSandbox` y `CommandGuard`. Las rutas relativas se resuelven contra la primera raíz permitida, y todos los listados usan `/` como separador en cualquier plataforma.

### Sistema de archivos

| Herramienta | Qué hace | Detalles |
| --- | --- | --- |
| `read_file` | Lee un archivo de texto UTF-8 | Rebanado `start_line` / `end_line` en base 1, límite `max_bytes`, rechaza binarios |
| `write_file` | Crea o sobrescribe | `.anima.tmp.<uuid>` hermano + `sync_all()` + rename atómico: un fallo nunca deja un archivo a medias |
| `edit_file` | Edición quirúrgica | Coincidencia exacta de `old_text` o rango de líneas en base 1; devuelve un diff unificado; `dry_run` previsualiza |
| `list_dir` | Explora un árbol | `max_depth` 1–6, `sort_by` `name` \| `size` \| `modified`, filtra enlaces simbólicos que escapan |
| `move_file` | Mueve o renombra | Ambos extremos en el sandbox; no sobrescribe sin `overwrite` |
| `delete_file` | Borrado seguro | **A la papelera del sistema por defecto.** `permanent: true` exige además `allow_permanent_delete`; borrar una raíz permitida siempre se rechaza |

### Búsqueda

| Herramienta | Qué hace | Detalles |
| --- | --- | --- |
| `search_code` | Búsqueda de contenido | Respeta `.gitignore` vía `ignore` + `regex`; literal o regex, filtro glob, líneas de contexto |
| `find_files` | Búsqueda por nombre | Subcadena sin distinguir mayúsculas o glob `*` / `?`, con límites de profundidad y resultados |

### Ejecución y autoextensión

| Herramienta | Qué hace | Detalles |
| --- | --- | --- |
| `exec_command` | Ejecuta un comando acotado | El directorio de trabajo debe estar dentro de una raíz; lista negra de regex; al expirar muere todo el grupo de procesos (Unix `setpgid` + `kill(-pid, SIGKILL)`, Windows `taskkill /T /F`); salida truncada 60% cabeza / 40% cola |
| `forge_tool` | Crea o actualiza una herramienta | Escribe script + `.toml` atómicamente, recarga el registro y emite `notifications/tools/list_changed` |
| `unforge_tool` | Elimina una forjada | Borra ambos archivos del directorio de herramientas y emite `list_changed` |
| `list_forged_tools` | Inspecciona las forjadas | Devuelve runtime, esquema, punto de entrada y opcionalmente el código (`include_code: true`) |
| `propose_capability` | Pide más acceso | Propone `add_root`, `mount_upstream`, `unmount_upstream` o `forge_tool` para autorización humana con un clic. Ver [Concesiones de capacidad](#concesiones-de-capacidad). |

---

## Configuración

`anima init` escribe `~/.anima/config.toml`. Cambia la ubicación con `--home` o `$ANIMA_HOME`. El archivo completo con sus valores por defecto:

```toml
upstreams = []

[server]
host = "127.0.0.1"          # solo loopback; cambiarlo expone el daemon
port = 3006
auth_token = ""             # si se define, todos los endpoints lo exigen
allowed_origins = []        # Origins de navegador adicionales

[security]
allowed_roots = ["/ruta/a/tu/proyecto"]     # el límite del sandbox
allow_permanent_delete = false              # necesario para que delete_file omita la papelera
blocked_command_patterns = [                # regex que exec_command rechaza
    '(?i)\brm\s+(-[a-z]*[rf][a-z]*\s+)+(/|~/?)(\s|$|\*)',
    '(?i)\bmkfs(\.[a-z0-9]+)?\b',
    '(?i)\bdd\b.*\bof=/dev/',
    ':\(\)\s*\{\s*:\|:&\s*\};:',
    '(?i)\b(shutdown|reboot|halt|poweroff)\b',
    '>\s*/dev/(sd[a-z]|nvme[0-9]+|disk[0-9]+)',
]

[exec]
default_timeout_ms = 30000
max_timeout_ms = 120000     # el timeout_ms por llamada se recorta a este valor
max_output_bytes = 65536    # stdout y stderr se truncan cada uno a esto

[forge]
default_timeout_ms = 30000
max_timeout_ms = 120000
allowed_runtimes = ["python3", "python", "bash", "sh", "pwsh", "powershell"]
```

**Notas sobre los campos**

- Las entradas de `allowed_roots` se canonicalizan al arrancar. Una que no exista se **descarta con un aviso**, no con un error — usa `anima doctor` para ver cuáles sobrevivieron.
- `blocked_command_patterns` es una protección contra erratas, **no un límite de seguridad**. Una lista negra de regex sobre un shell es evitable por construcción; el límite real es `allowed_roots` más la puerta de aprobación.
- `auth_token` está vacío por defecto, lo que significa que cualquier proceso local puede llamar al daemon. Defínelo y pega el mismo valor en **Anima Bridge → Settings → Auth Token**.
- Los ajustes de la extensión (modo de aprobación, duraciones, BM25, autoenvío) viven en la extensión, no aquí.

---

## Referencia de la CLI

Cada comando lleva documentación completa. `-h` da resúmenes de una línea; `--help` da el detalle con ejemplos:

```bash
anima --help              # qué sirve Anima, endpoints, archivos, variables de entorno
anima start --help        # y así para cada subcomando
```

| Comando | Propósito |
| --- | --- |
| `anima init` | Crea el directorio home, `config.toml` y `tools/`. `--root <DIR>` (repetible), `--home <DIR>`, `--force` |
| `anima start` | Sirve la pasarela en primer plano. `--port`, `--root`, `--home` — las anulaciones aplican a la ejecución, no reescriben `config.toml` |
| `anima status` | Qué se está ejecutando: versión, pid, tiempo activo, número de herramientas y sesiones del navegador conectadas. `--json` para el documento de salud en crudo. Sale con `1` si no hay nada ejecutándose, para poder usarlo en un script |
| `anima stop` | Detiene el daemon en ejecución y espera a que se libere el puerto. `--timeout <SECS>` (por defecto 10), `--force` para matarlo si no sale |
| `anima restart` | `stop` y luego `start`, esperando en medio a que el puerto quede libre. Acepta las mismas anulaciones `--port` / `--root` / `--home` que `start` |
| `anima doctor` | Imprime lo que el daemon usaría realmente, sin arrancarlo |
| `anima tools list` | Lista herramientas integradas y forjadas. Lee del disco, así que no muestra las upstream — para esas usa `GET /api/tools` |
| `anima logs` | Muestra el final del log de auditoría JSONL. `--limit <N>` (por defecto 30) |
| `anima service install` | Registra y arranca el servicio. `--dry-run` imprime la definición sin escribirla |
| `anima service status` | Muestra la definición instalada y si está en marcha |
| `anima service uninstall` | Lo detiene y lo elimina. Admite `--dry-run` |

**Entorno:** `ANIMA_HOME` anula `~/.anima` · `RUST_LOG=debug` para trazas detalladas · `ANIMA_INSTALL_DIR` / `ANIMA_VERSION` para los instaladores.

### Endpoints HTTP

| Endpoint | Propósito |
| --- | --- |
| `GET /health` | Estado, tiempo activo y número de herramientas |
| `GET /ws` | WebSocket JSON-RPC 2.0, subprotocolo `mcp-v1` |
| `GET /sse` + `POST /message` | Transporte SSE con despacho asíncrono 202 |
| `GET /api/tools` | Catálogo completo (`?include_code=true`) |
| `POST /api/route-tools` | Enrutado de intención BM25 Top-K |
| `GET /api/grants` · `POST /api/grants/{id}/approve` \| `/deny` | Concesiones de capacidad |
| `GET /api/audit` | Entradas recientes de auditoría (`?limit=N`) |
| `GET /api/config` | Configuración efectiva |

---

## Servidores MCP upstream

Cualquier servidor MCP `stdio` de terceros puede fusionarse en la misma pasarela. Añádelo a `config.toml`; sus herramientas aparecen con espacio de nombres `<name>.<tool>`, y los eventos `notifications/tools/list_changed` del upstream se reenvían automáticamente.

```toml
[[upstreams]]
name = "github"
command = "npx"
args = ["-y", "@modelcontextprotocol/server-github"]
enabled = true
timeout_ms = 30000

[upstreams.env]
GITHUB_PERSONAL_ACCESS_TOKEN = "ghp_..."
```

El modelo también puede proponer uno a mitad de conversación con `propose_capability` — permanece inerte hasta que lo apruebes. Ver [Concesiones de capacidad](#concesiones-de-capacidad).

---

## Enrutado de intención BM25

Cuando el daemon sirve más de 30 herramientas, inyectar cada esquema en el chat consume mucho contexto. Activa **BM25 intent routing** en **Settings** (o llama a `POST /api/route-tools`) y Anima puntúa el catálogo contra tu borrador actual, inyectando solo las Top-K más relevantes más las fijadas (`read_file`, `edit_file`, `propose_capability`).

Es Okapi BM25 de manual (`k1=1.5`, `b=0.75`) sobre un documento sintético por herramienta, ponderado **nombre ×3, nombres de parámetros ×2, descripciones ×1**. El tokenizador divide identificadores ASCII por `_`, `-`, `.` y camelCase (así `search_code` produce `search_code`, `search`, `code`) y emite unigramas y bigramas CJK.

```
consulta "delete a file" → delete_file 6.571 · write_file 2.074 · move_file 2.006
```

> [!NOTE]
> BM25 es coincidencia léxica. Las descripciones de las herramientas integradas están en inglés, así que una consulta en otro idioma puntúa **0.0 contra todas** y el Top-K degenera en orden alfabético. Mantén el enrutado desactivado, o consulta en inglés, hasta que tu catálogo lleve descripciones en tu idioma.

---

## Forja de herramientas

Cuando el modelo necesita una capacidad que no existe, llama a `forge_tool` y la nueva herramienta está viva en la misma conversación — sin reiniciar. También puedes añadirlas a mano; el vigilante detecta los cambios en unos 150 ms.

```bash
cp examples/tools/*.toml examples/tools/*.py ~/.anima/tools/
chmod +x ~/.anima/tools/*.py
```

El **[Starter Forge Pack](examples/tools/README.md)** incluye `git_brief`, `sqlite_query` (solo lectura), `http_fetch_json`, `port_check` y `sys_info`.

**Contrato de ejecución.** Los argumentos llegan como JSON por `stdin`, con `ANIMA_TOOL_NAME` y `ANIMA_TOOLS_DIR` en el entorno. Lo que el script escriba en `stdout` se convierte en el resultado MCP; un código de salida distinto de cero lo convierte en error con `stderr`. Runtimes permitidos: `python3`, `python`, `bash`, `sh`, `pwsh`, `powershell`.

Un manifiesto que edites hasta dejarlo inválido registra un aviso y **mantiene cargada la versión válida anterior**, así que una errata no puede tumbar una herramienta que funcionaba.

### Concesiones de capacidad

`propose_capability` permite al modelo pedir más de lo que tiene: una nueva raíz de trabajo, un servidor upstream o una herramienta forjada. La petición se guarda con un **TTL de 10 minutos y no hace absolutamente nada** hasta que pulsas **Authorize & Activate** en la tarjeta del panel. Al aprobarla, el daemon persiste el cambio, actualiza el sandbox o el upstream en vivo, lo registra y envía las nuevas herramientas a todos los clientes conectados.

<details>
<summary>Secuencia completa de autorización</summary>

```mermaid
sequenceDiagram
    autonumber
    participant LLM as "Web Chat AI"
    participant Ext as "Anima Bridge"
    participant User as "Tú"
    participant Daemon as "anima (:3006)"

    LLM->>Ext: "<anima_call name='propose_capability'>"
    Ext->>Daemon: JSON-RPC tools/call
    Daemon->>Daemon: Valida y guarda PendingGrant (TTL 10 min)
    Daemon-->>Ext: Envía "notifications/anima/grant_requested"
    Ext-->>User: Insignia "Auth" parpadeante + tarjeta
    User->>Ext: Pulsa "Authorize & Activate"
    Ext->>Daemon: "POST /api/grants/{id}/approve"
    Daemon->>Daemon: Persiste config, actualiza sandbox/upstream, audita
    Daemon-->>Ext: Envía "notifications/tools/list_changed"
    Ext-->>LLM: "<anima_result>" con lo desbloqueado
    LLM->>Ext: Usa la nueva capacidad de inmediato
```

</details>

---

## Modelo de seguridad

Anima está pensado para autonomía en una estación de trabajo de desarrollo. Lo que eso realmente garantiza:

| Capa | Garantía |
| --- | --- |
| **Red** | Escucha solo en `127.0.0.1`. Nada de tu LAN puede alcanzarlo. |
| **Origin y token** | Solo se aceptan clientes CLI sin `Origin`, `chrome-extension://`, `moz-extension://`, `localhost`, `127.0.0.1` y tus `allowed_origins`; el resto recibe `403`. Con `auth_token` definido, todo endpoint exige además `Authorization: Bearer <token>` o `?token=`. |
| **Archivos** | Las lecturas canonicalizan a través de enlaces simbólicos. Las escrituras canonicalizan el ancestro existente más profundo y rechazan `..` en el resto, así que ni enlaces ni travesías escapan de `allowed_roots`. |
| **Borrado** | Va a la papelera del sistema. El borrado permanente exige `permanent: true` **y** `allow_permanent_delete`. Una raíz permitida nunca puede borrarse. |
| **Procesos** | Un comando expirado se lleva consigo todo su árbol de procesos en cualquier plataforma. |
| **Capacidades** | Las ampliaciones propuestas desde el chat son inertes hasta que un humano las aprueba, y caducan a los 10 minutos. |
| **Auditoría** | Cada llamada y cada transición de concesión se añade a `~/.anima/logs/audit.jsonl`, legible con `anima logs` o `GET /api/audit`. |

> [!WARNING]
> **Ten claro dónde está el límite.** `allowed_roots` lo aplica el daemon y es un límite real. La puerta de aprobación la aplica la extensión y detiene al *modelo*, no a otro software de tu máquina. `blocked_command_patterns` protege contra erratas, no es un sandbox. Si en esta máquina se ejecuta código no confiable, define `auth_token`.

---

## Arquitectura

### Arquitectura del sistema

```mermaid
flowchart LR
    subgraph Browser["1. Navegador — Anima Bridge (Shadow DOM, MV3)"]
        DOM["Registro desacoplado de sitios (15)\nPrincipales verificados: Gemini · AI Studio (Chat + /apps) · ChatGPT · Arena\nEstándar: Claude · DeepSeek · Grok · Kimi +7"]
        UI["UI Shadow DOM Claro/Oscuro + Chip en línea\nHerramientas · Full Auto · Cuenta atrás · Tarjetas · .txt"]
        Clients["Clientes WS (mcp-v1) y SSE\nSincronización instantánea · Keepalive MV3 alarms"]
        DOM <--> UI <--> Clients
    end

    subgraph Gateway["2. Pasarela loopback — 127.0.0.1:3006"]
        WS["WS /ws, /message\nmcp-v1 full-duplex"]
        SSE["SSE /sse + POST /message\nDespacho asíncrono 202"]
        API["Sidecar HTTP\n/api/tools · route-tools · grants · audit · config"]
        Guard["Guardia de seguridad\nLista de Origins + Bearer / ?token="]
    end

    subgraph Daemon["3. Ejecución — anima (binario Rust único)"]
        RPC["McpDispatcher\nJSON-RPC 2.0"]
        Registry["Registro de 3 niveles (RwLock)\nIntegradas · Forjadas · Upstream + vigilante 150ms"]
        Router["Router de intención BM25\nTokenizador ASCII + CJK"]
        Sandbox["PathSandbox + CommandGuard\ncanonicalize + lista negra regex"]
        GrantsAudit["GrantManager + AuditLogger\nAprobación en dos fases + audit.jsonl"]
        Core["13 herramientas integradas\nFS atómico · Papelera · search_code · exec_command"]
        Forge["Runtime de la forja\ntools/*.toml + stdin/stdout"]
        Upstreams["Multiplexor stdio upstream\nMCP hijos de [[upstreams]]"]

        RPC --> Registry
        RPC --> Core
        RPC --> Forge
        RPC --> Upstreams
        Core --> Sandbox
        Core --> GrantsAudit
        Forge -->|rename atómico| Registry
        Upstreams -->|namespaced y list_changed| Registry
        GrantsAudit -->|add_root / mount / forge en vivo| Registry
        Registry --> Router
        Registry -->|difunde ToolsChanged| WS
        Registry -->|difunde ToolsChanged| SSE
        GrantsAudit -->|difunde GrantEvent| WS
        GrantsAudit -->|difunde GrantEvent| SSE
    end

    Clients <--> WS
    Clients <--> SSE
    Clients --> API
    WS --> Guard --> RPC
    SSE --> Guard
    API --> Guard
```

### Ciclo completo de un turno

```mermaid
sequenceDiagram
    autonumber
    participant User as "Usuario / Compositor"
    participant Bridge as "Anima Bridge (Content + SW)"
    participant Chat as "Modelo Web AI"
    participant Daemon as "anima Daemon (:3006)"

    User->>Bridge: Pulsa "Insert Tools" (o chip ⚡ MCP)
    Bridge->>User: Inserta instrucciones cercadas ```xml <anima_call>
    User->>Chat: Envía el prompt
    Chat-->>Bridge: Emite ```xml <anima_call>
    Bridge->>Bridge: Lectura DOM viva (sin pensamiento) + estabilidad 300ms + saneado JSON
    alt JSON inválido
        Bridge->>User: Inserta y autoenvía <anima_result status="error"> de corrección
    else Llamada válida
        Bridge->>Bridge: Puerta (Manual / Countdown / Instant / Full Auto + Freno)
        Bridge->>Daemon: JSON-RPC tools/call (WS mcp-v1 o SSE)
        Daemon->>Daemon: PathSandbox / CommandGuard + ejecución + audit.jsonl
        Daemon-->>Bridge: ToolResult
        Bridge->>User: Entrega serializada (adjunto .txt si >= umbral) + autoenvío normalizado
        User->>Chat: Envía <anima_result> automáticamente
    end
```

### Mapa del repositorio y módulos

| Ruta | Responsabilidad |
| --- | --- |
| `daemon/src/main.rs`, `service.rs`, `process.rs` | CLI (`init`, `start`, `status`, `stop`, `restart`, `doctor`, `tools`, `logs`, `service`), sondeo PID, servicio de inicio |
| `daemon/src/mcp/` | Sidecar HTTP Axum, `WS /ws` (`mcp-v1`), `SSE /sse` + `POST /message`, despachador JSON-RPC 2.0, guardia Origin/Bearer |
| `daemon/src/registry/` | Registro de 3 niveles (`RwLock`), vigilante de 150 ms, router de intención Okapi BM25 |
| `daemon/src/tools/`, `sandbox.rs`, `grants.rs`, `audit.rs` | 13 herramientas integradas, `PathSandbox` + `CommandGuard`, concesiones en dos fases, auditoría JSONL |
| `daemon/src/upstream/` | Multiplexor `stdio` para servidores MCP hijos con espacios de nombres y `list_changed` |
| `extension/src/background/` & `extension/src/mcp/` | Service worker MV3, clientes WS/SSE, alarmas keepalive, difusiones `ANIMA_STATE_UPDATED` y `ANIMA_SETTINGS_UPDATED` |
| `extension/src/content/adapters/` | 15 adaptadores desacoplados (`gemini.ts`, `aistudio.ts`, `chatgpt.ts`, `arena.ts`, `base.ts` declarativo y `domUtils.ts` en vivo) |
| `extension/src/content/ui/` & `extension/src/popup/` | Panel Shadow-DOM claro/oscuro, chip en línea, popup de barra e iconos transparentes |
| `extension/src/shared/` | `promptBuilder.ts`, `callParser.ts`, `approvalPlan.ts`, `batchExecutor.ts`, `autoRounds.ts`, `settings.ts`, `i18n.ts` |

<details>
<summary>Contrato daemon ↔ extensión</summary>

| Canal | Propósito | Contrato |
| --- | --- | --- |
| **`WS /ws` (`mcp-v1`) y `SSE /sse`** | JSON-RPC 2.0 bidireccional y push en vivo | `initialize` (`listChanged: true`), `tools/list`, `tools/call`, `ping`, más `notifications/tools/list_changed`, `notifications/anima/grant_requested`, `notifications/anima/grant_resolved` |
| **Sidecar HTTP** | Snapshot, enrutado, concesiones, auditoría | `GET /api/tools`, `POST /api/route-tools`, `GET /api/grants`, `POST /api/grants/{id}/approve\|deny`, `GET /api/audit`, `GET /api/config` |
| **Bus MV3** | Service worker ↔ content script / popup | `ANIMA_GET_STATE`, `ANIMA_CALL_TOOL`, `ANIMA_APPROVE_GRANT`, `ANIMA_DENY_GRANT`, `ANIMA_GET_AUDIT`, `ANIMA_ROUTE_TOOLS`, `ANIMA_GET_SETTINGS`, `ANIMA_SAVE_SETTINGS`, más difusiones `ANIMA_STATE_UPDATED` y `ANIMA_SETTINGS_UPDATED` |

</details>

**Adaptadores de sitio.** Gemini y AI Studio tienen adaptadores dedicados: detección de iconos Material independiente del idioma, eliminación de bloques de razonamiento plegables, protección del editor Monaco en `/apps` y seguimiento de turnos a través de migraciones de URL del primer turno (`/app` → `/app/<id>`, `/prompts/new_chat` → `/prompts/<id>`). Los otros doce sitios son especificaciones declarativas sobre un adaptador compartido, de 14 a 28 líneas cada una.

**Resultados grandes.** Una salida de 12 000 caracteres o más se adjunta como archivo `.txt` mediante inyección `DataTransfer` / zona de arrastre, dejando un breve puntero `<anima_result_attachment>` en el compositor. El umbral es configurable.

---

## Resolución de problemas

| Síntoma | Qué comprobar |
| --- | --- |
| **El punto sigue gris, la extensión dice desconectado** | ¿Está el daemon en marcha? `curl http://127.0.0.1:3006/health`. Si definiste `auth_token`, el mismo valor debe estar en **Settings → Auth Token**. |
| **«path escapes allowed_roots»** | Ejecuta `anima doctor`. Una raíz que no existía al arrancar se descartó con un aviso. Vuelve a ejecutar `anima init --force --root <DIR>`, o deja que el modelo proponga un `add_root`. |
| **Se detectan llamadas pero no pasa nada** | Abre la pestaña **Activity** — seguramente esperan aprobación. Cambia a modo Countdown si quieres que avancen solas. |
| **Nada ocurre tras recargar la extensión** | Refresca la pestaña del chat una vez, o pulsa **Reconnect** en el popup de la barra. |
| **El autoenvío nunca se dispara** | Es intencionado: solo envía desde un compositor **vacío**; un borrador existente se deja para que lo revises. |
| **BM25 devuelve herramientas irrelevantes** | ¿Estás consultando en un idioma que no está en las descripciones? Ver [la nota](#enrutado-de-intención-bm25). |
| **Una herramienta forjada dejó de aparecer** | Un `.toml` inválido mantiene la versión anterior y registra un aviso. Revisa con `RUST_LOG=debug anima start`. |

---

## Desarrollo

### Compilar desde el código fuente

```bash
# Daemon → ./target/release/anima (Windows: .\target\release\anima.exe)
cd daemon && cargo build --release --locked

# Extensión → dist/ (Chrome, Edge, Brave, Arc) y dist-firefox/ (Firefox)
cd ../extension && pnpm install --frozen-lockfile && pnpm build
```

### Iterar sobre la extensión

> [!IMPORTANT]
> Para desarrollar, usa **Cargar descomprimida** con `extension/dist/`, **no** con un release descomprimido. Un zip de release es una instantánea congelada: nunca cambia, así que ↻ recargar sigue sirviendo la misma compilación vieja y la versión en `chrome://extensions/` no se mueve por muchas veces que recompiles. `dist/` es la salida viva del build: cada `pnpm build` queda a un ↻ de ejecutarse.

```bash
cd extension && pnpm build          # reescribe dist/ en el sitio
# luego pulsa ↻ en la tarjeta de Anima Bridge en chrome://extensions/
```

`pnpm build` vacía `dist/` sin borrar el directorio en sí, de modo que una carpeta ya cargada por Chrome nunca desaparece a mitad del build — si no, Chrome desactiva la extensión con *"manifest file is missing or unreadable"*.

**Settings → Versiones** confirma qué se está ejecutando realmente. Si la versión de la extensión no coincide con la que acabas de compilar, Chrome sigue sirviendo una copia antigua — casi siempre una carpeta de release descomprimida en lugar de `dist/`. Elimina esa entrada y carga `extension/dist/`.

### Verificación

CI corre sobre una matriz de 3 sistemas (**Ubuntu · macOS · Windows**): formato, Clippy con `-D warnings` en cada sistema, la suite de Rust, la auditoría/typecheck/test/build de la extensión y el E2E completo. Para reproducirlo localmente:

```bash
cd daemon
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                                   # 22 tests
cargo build --release

cd ../extension
pnpm audit --audit-level=moderate
pnpm type-check
pnpm test                                    # 63 tests
pnpm build

cd .. && node scripts/verify-e2e.mjs         # 9 comprobaciones en vivo
```

Clippy corre en los tres sistemas porque las ramas `cfg(windows)` y los targets de test no se compilan en ningún otro sitio. Si tienes los targets instalados puedes cubrirlo localmente sin CI:

```bash
cargo clippy --all-targets --target x86_64-pc-windows-msvc  -- -D warnings
cargo clippy --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
```

---

## Comparativa

| Dimensión | `MCP-SuperAssistant` | `MCP-SuperAssistant-G` | **Anima** |
| --- | --- | --- | --- |
| **Runtime local** | Proxy Node.js + MCP de filesystem/shell aparte | Proxy Node.js + MCP externos | **Binario Rust estático único**, cero dependencias en ejecución |
| **Extensión** | Puente MV3 original | Fork MV3 multiturno mejorado | **React MV3 con Shadow DOM**, 8 deps npm directas, 0 vulnerabilidades |
| **Transporte** | SSE / WebSocket | SSE / WS + instrucciones compactadas | **WS (`mcp-v1`) + SSE de respaldo + sidecar HTTP + keepalive MV3** |
| **Herramientas** | Delegadas a MCP externos | Delegadas a MCP externos | **13 nativas**: FS atómico, lectura por líneas, ediciones `dry_run`, papelera, búsqueda `.gitignore`, `exec_command` con grupo de procesos |
| **Recarga en caliente** | Reinicio / refresco manual | Autoactiva herramientas nuevas | **Vigilante de 150 ms + forja + `list_changed` en vivo** |
| **Ampliación de capacidades** | No soportada | No soportada | **`propose_capability` en dos fases**, autorización con un clic, sin reinicio |
| **Agregación upstream** | Proxy externo | Proxy externo | **Multiplexor stdio en Rust + router BM25 Top-K** |
| **UX de aprobación** | Parseo e inserción por llamada | Adjuntos grandes + UX multiturno | **Puerta de 3 modos (Manual / Countdown cancelable / Instant) + escalera de riesgo + auditoría JSONL** |

---

## Inspiración y agradecimientos

Tanto el daemon `anima` como la extensión `Anima Bridge` están implementados desde cero bajo licencia MIT, pero su arquitectura y flujo de trabajo deben mucho a dos proyectos pioneros:

- **[MCP-SuperAssistant](https://github.com/srbhptl39/MCP-SuperAssistant)** de `srbhptl39` — inauguró el paradigma de puente extensión-a-MCP-local y las convenciones de transporte `SSE` / `WebSocket` (`mcp-v1`) en loopback.
- **[MCP-SuperAssistant-G](https://github.com/andrewngcanton-gif/MCP-SuperAssistant-G)** de `andrewngcanton-gif` — inspiró la ergonomía multiturno, la poda compacta de instrucciones, la autoactivación de herramientas recién descubiertas y los flujos refinados de Gemini / AI Studio.

---

## Licencia

**[MIT](LICENSE)** &copy; 2026 [tianrking](mailto:tian.r.king@gmail.com)

---

## Comunidad

Compartido con orgullo junto a la comunidad **[LINUX DO](https://linux.do)** — comentarios, ideas y contribuciones son siempre bienvenidos.

---
