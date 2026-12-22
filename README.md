33
22
<div align="center">

<img src="assets/anima-banner.jpg" alt="Anima — Model Context Protocol Web Bridge & Daemon" width="760" />

<h3>Breathing local hands, upstream MCP ecosystems, and self-forging tools into web-based AI.</h3>

<p>
  <img src="https://img.shields.io/badge/Rust-1.88%2B-0f172a?style=flat-square&logo=rust&logoColor=06b6d4" alt="Rust 1.88+" />
  <img src="https://img.shields.io/badge/MCP-JSON--RPC%202.0-0f172a?style=flat-square&color=06b6d4" alt="MCP JSON-RPC 2.0" />
  <img src="https://img.shields.io/badge/Transport-WebSocket%20%2B%20SSE-0f172a?style=flat-square&color=8b5cf6" alt="WebSocket + SSE" />
  <img src="https://img.shields.io/badge/Tests-85%20passing-0f172a?style=flat-square&color=10b981" alt="85 tests passing" />
  <img src="https://img.shields.io/badge/License-MIT-0f172a?style=flat-square&color=10b981" alt="MIT License" />
</p>

<p>
  <strong>English</strong> &nbsp;&bull;&nbsp;
  <a href="README.zh-HK.md">繁體中文</a> &nbsp;&bull;&nbsp;
  <a href="README.es.md">Español</a>
</p>

<p>
  <a href="#live-demo">Demo &amp; Screenshots</a> &nbsp;&bull;&nbsp;
  <a href="#quickstart">Quickstart</a> &nbsp;&bull;&nbsp;
  <a href="#approval-modes">Approval Modes</a> &nbsp;&bull;&nbsp;
  <a href="#built-in-tools">Tools</a> &nbsp;&bull;&nbsp;
  <a href="#configuration">Configuration</a> &nbsp;&bull;&nbsp;
  <a href="#upstream-mcp-servers">Upstreams</a> &nbsp;&bull;&nbsp;
  <a href="#tool-forge">Tool Forge</a> &nbsp;&bull;&nbsp;
  <a href="#security-model">Security</a> &nbsp;&bull;&nbsp;
  <a href="#architecture">Architecture</a> &nbsp;&bull;&nbsp;
  <a href="#troubleshooting">Troubleshooting</a>
</p>

</div>

---

**Anima** gives the AI already open in your browser tab real hands on your machine — reading and editing files, searching code, running commands — without pasting anything back and forth.

It is two pieces, both MIT licensed:

| | |
| --- | --- |
| **`anima`** | A single static Rust binary. Serves a loopback MCP gateway, enforces the sandbox, aggregates external MCP servers, and hot-loads tools you forge. No Node.js, no runtime dependencies, millisecond cold start. |
| **`Anima Bridge`** | A Shadow-DOM MV3 browser extension (8 direct npm dependencies, 0 vulnerabilities). Inserts tool instructions into the chat, executes the calls the model emits, and feeds results back. |

**How a turn actually flows:**

```
You type a prompt  →  Bridge inserts the fenced tool catalogue into the chat
Model replies with ```xml <anima_call name="read_file">{"path":"src/main.rs"}</anima_call> ```
Bridge detects & stabilizes  →  approval gate / Full Auto  →  daemon executes inside PathSandbox
Bridge normalizes & inserts <anima_result>  →  auto-sends  →  model continues
```

Works on **15 chat sites** — **Gemini**, **Google AI Studio**, **ChatGPT**, and **Arena (`arena.ai`)** are verified first-class (end-to-end auto-loop, ProseMirror/Tiptap/Quill insertion, inline composer chip, and first-turn URL migration), plus Claude, DeepSeek, Grok, Kimi, Qwen, Perplexity, Mistral, OpenRouter, T3 Chat, GitHub Copilot, and Z.ai.

---

## Live Demo

End-to-end live run on real `gemini.google.com` against the local Rust daemon (`127.0.0.1:3006`, 3× playback): open **Anima Bridge**, click **Insert Tools (14)**, ask for battery status (forged `get_battery_quick` auto-runs and auto-returns), then ask to create a local folder (`exec_command` hits a guessed-path permission error, auto-feeds `cwd` back to Gemini, self-corrects, creates the folder, and is verified live in macOS Terminal).

<div align="center">

<img src="assets/demo.gif" alt="Anima Bridge End-to-End Demo" width="820" />

<p><a href="assets/demo.mp4">Watch full HD MP4 recording (assets/demo.mp4)</a></p>

</div>

### Interface Showcase

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>1. Tools Catalogue &amp; Inline Chip</strong><br />
      <sub>Light default Shadow-DOM drawer, transparent Anima logo, live status dot, Forged + Built-in tools, and inline composer <code>MCP 14/14</code> chip.</sub><br /><br />
      <img src="assets/screenshot-tools.png" alt="Anima Bridge Tools Tab" />
    </td>
    <td width="50%" valign="top">
      <strong>2. Risk-Ladder Approval Gate</strong><br />
      <sub>Read-only <code>list_dir</code> ran immediately (5 ms) while high-risk <code>exec_command</code> pauses for <strong>Approve &amp; Run</strong>, <strong>Approve &amp; Enable Full Auto</strong>, or <strong>Deny</strong>.</sub><br /><br />
      <img src="assets/screenshot-approval.png" alt="Anima Bridge Approval Gate" />
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>3. Activity Log &amp; Live Daemon Audit</strong><br />
      <sub>Live tool executions with real stdout, automatic error-recovery loop, and the model's grounded final answer.</sub><br /><br />
      <img src="assets/screenshot-activity.png" alt="Anima Bridge Activity and Audit" />
    </td>
    <td width="50%" valign="top">
      <strong>4. Settings, Theme &amp; Full Auto Mode</strong><br />
      <sub>Instant-saving controls synced across tabs: 4 UI languages, Light / Dark / Auto theme, one-click Full Auto card, and loop brake counter.</sub><br /><br />
      <img src="assets/screenshot-settings.png" alt="Anima Bridge Settings Tab" />
    </td>
  </tr>
</table>

<p align="center">
  <strong>5. Toolbar Popup</strong> — Transparent icon, live connection status, tool counts, and Bridge/Daemon version parity:<br /><br />
  <img src="assets/screenshot-popup.png" alt="Anima Bridge Toolbar Popup" width="310" />
</p>

---

## Quickstart

### 1. Install the daemon

**macOS / Linux** (Apple Silicon, Intel, `x86_64`, `ARM64`) — installs to `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/tianrking/Anima/main/scripts/install.sh | bash
```

If `anima: command not found`, `~/.local/bin` is not on your `PATH` yet — the installer does not edit your shell profile. Add it once:

```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc   # or ~/.bashrc
exec $SHELL
```

Set `ANIMA_INSTALL_DIR=/usr/local/bin` before the command to install somewhere already on `PATH`, or `ANIMA_VERSION=v0.2.7` to pin a specific release.

**Windows** (`x86_64` / `ARM64`, installs to `%LOCALAPPDATA%\Anima\bin` and updates your `PATH`):

```powershell
irm https://raw.githubusercontent.com/tianrking/Anima/main/scripts/install.ps1 | iex
```

Both installers verify the download against `SHA256SUMS.txt` from [Releases](https://github.com/tianrking/Anima/releases/latest). Prefer to build it yourself? See [Build from source](#build-from-source).

### 2. Point it at a project

> [!IMPORTANT]
> `--root` is the security boundary. The filesystem tools can only read and write inside the roots you name here, and `exec_command` can only run with a working directory inside them. **With no `--root`, the current directory is used** — so name the project explicitly rather than running `anima init` from your home directory.

```bash
anima init --root ~/Projects/my-app
anima doctor          # confirms roots, runtimes, upstreams, and tool count
anima start           # serves on 127.0.0.1:3006
```

`start` runs in the foreground. From another terminal, `anima status` shows what is running, `anima restart` picks up a new binary or config, and `anima stop` frees the port. Starting a second one on a port that is already taken tells you which process holds it rather than failing with a bare `Address already in use`.

Want it running at login instead? `anima service install --root ~/Projects/my-app` registers a launchd / systemd --user / Task Scheduler service. Add `--dry-run` first to see exactly what it would write.

### 3. Load the browser extension

| Browser | Steps |
| --- | --- |
| **Chrome / Edge / Brave / Arc** | Download `anima-bridge-chrome.zip` from [Releases](https://github.com/tianrking/Anima/releases/latest), unzip, open `chrome://extensions/`, enable **Developer mode**, click **Load unpacked**, select the folder. |
| **Firefox** (121+) | Download `anima-bridge-firefox.xpi`, open `about:debugging#/runtime/this-firefox`, click **Load Temporary Add-on**. |

### 4. Your first conversation

Open [Gemini](https://gemini.google.com) (or any supported site). You will see a floating **Anima** pill in the corner and an **⚡ MCP** chip in the composer toolbar. The dot is green once the daemon is reachable.

Click **Insert Tools**. The tool catalogue is written into the composer — send it, then just ask for what you want:

> *Read `src/main.rs` and tell me what the `Doctor` command prints.*

The model emits a fenced XML call, Anima runs it inside the sandbox, and the result flows back automatically:

````xml
```xml
<anima_call id="c1" name="read_file">
{"path": "src/main.rs", "start_line": 180, "end_line": 230}
</anima_call>
```
````

By default **every call waits for you to click Approve & Run** in the **Activity** tab. Once you trust the setup, switch to [Countdown mode](#approval-modes) for a cancellable undo window, or click **Enable Full Auto** in **Settings** (or **Approve & Enable Full Auto** directly on any pending call card) for hands-free loops.

---

## Approval Modes

Anima never runs a tool call the moment it sees one unless you ask it to. **Settings → Approval mode** picks the gate:

| Mode | Behaviour | Use it when |
| --- | --- | --- |
| **Manual** *(default)* | Every call waits for an explicit **Approve & Run** click. | Getting started, or working in a repository you cannot afford to have touched. |
| **Countdown** | Calls run on their own after a cancellable delay, with a floating banner counting down. | Day-to-day work. You keep flow without giving up the undo window. |
| **Instant** | Calls run the moment they are detected. No undo. | Throwaway sandboxes only. |

### The countdown is a risk ladder, not a flat delay

| Tool class | Delay | Tools |
| --- | --- | --- |
| **Read-only** | runs immediately | `read_file`, `list_dir`, `search_code`, `find_files`, `list_forged_tools` |
| **Mutating** | `countdownMs` (default **3000**) | `write_file`, `edit_file`, `move_file`, all forged and upstream tools |
| **High-risk** | `highRiskCountdownMs` (default **10000**) | `exec_command`, `delete_file`, `forge_tool`, `unforge_tool` |

Read-only tools are already fully bounded by the path sandbox, so making you wait on them is pure friction — turn that off with **Skip countdown for read-only tools** if you disagree. A batch always waits for its slowest member and still executes once, producing a single `<anima_result>`.

### What makes the undo window real

- **The banner floats over the page** with **Cancel** and **Run now**, whether or not the drawer is open, and the inline chip carries a live `⏱` badge. A countdown you cannot see would just be instant mode with extra steps.
- **It pauses while the tab is in the background.** Chrome throttles background timers to roughly once a minute; without this the window would be spent where nobody is watching.
- **Switching conversations cancels it.** A call detected in one thread can never fire into another.
- **Cancelling tells the model**, so it will not silently retry the same call next turn.

### The high-risk guard outranks the mode

**Require approval for exec / delete / forge** is on by default and wins in every direction. With it on, those four tools fall back to a manual click no matter which mode you pick — so switching to Countdown or Instant can never silently weaken them. Turn it off and they join the countdown ladder at `highRiskCountdownMs`.

> [!WARNING]
> The approval gate lives in the extension, not in the daemon. It stops the model, not a process on your machine. Anything that can reach `127.0.0.1:3006` can call tools directly — set `server.auth_token` if that matters to you.

### Running unattended (Full Auto Mode)

All behavioral settings (approval mode, high-risk confirmation, auto-insert, auto-send, language, theme, loop brake) **save immediately on change** and synchronize across open tabs and the popup via `ANIMA_SETTINGS_UPDATED` — no scroll-to-bottom save click required.

To let a conversation drive itself end-to-end — model emits a call, Anima runs it, the result inserts and sends automatically, the model continues — use the **Enable Full Auto** button in **Settings** (or click **Approve & Enable Full Auto** directly on any awaiting call), which aligns all four knobs and immediately flushes any queued pending calls:

| Setting | Set it to | Why |
| --- | --- | --- |
| **Approval mode** | `Instant` | **Not Countdown.** A countdown deliberately *holds* while the tab is in the background, because an undo window nobody can see is not an undo window. Instant skips the clock entirely and keeps running in a background tab. |
| **Auto-insert `<anima_result>`** | on | Writes tool outputs (or `.txt` attachments when oversized) back into the composer. |
| **Auto-send after result insertion** | on | Normalizes editor NBSPs/zero-width placeholders, checks that the composer was empty beforehand, and clicks Send cleanly (with Enter fallback if needed). |
| **Require approval for exec / delete / forge** | off | It outranks the mode, so with it on those four tools still stop and wait even in Instant. While unchecked in `Manual` off-modes, an amber banner in Settings reminds you and offers a one-click toggle. |

Auto-send only fires when the composer was **effectively empty** before the result was inserted (ignoring `\u200B` / `\u00A0` rich-text placeholders) and holds that exact normalized result afterwards — a draft of yours is never sent by accident, and serialized delivery prevents concurrent batches from interleaving.

> [!CAUTION]
> With Full Auto enabled, `exec_command` and `delete_file` run with no confirmation and no undo. That is the trade: there is no configuration where tools run unattended *and* every dangerous call is still reviewed.

**The brake.** A model stuck retrying a failing call looks exactly like one making progress, and only you can tell them apart. So automation gets a budget: **Pause automation after N consecutive auto-runs** (default **25**). Spending it stops automatic execution and hands the next call back to manual approval — nothing is lost, the loop simply stops advancing until you look. Approving, denying, pressing **Resume automation**, or moving to another conversation refills the budget. Set it to `0` to remove the brake and let the loop run without limit.

### Theme, Language & Versions

- **Settings → Theme** defaults to **Light (soft & airy)** across the Shadow-DOM drawer, floating pill, inline `⚡ MCP` chip, and toolbar popup, and can be switched anytime to **Dark** or **Auto (follow system)** with a transparent-background Anima icon that stays crisp on any browser toolbar.
- **Settings → Language** switches the extension between English, 繁體中文, 简体中文, and Español. The default follows your browser, mapping `zh-HK` and `zh-MO` to traditional characters alongside `zh-TW`.
- **Settings → Versions** lists the **Bridge** and **Daemon** versions with a line telling you whether they agree; the sidebar header and the toolbar popup show the same pair at a glance. A mismatch is called out explicitly — the usual cause being a `pnpm build` that has not been picked up with a **↻ reload** in `chrome://extensions/`, or a daemon that still needs `anima restart`.

### Custom Rules / System Prompt

**Settings → Custom Rules / System Prompt (optional)** lets you attach your own safety rules, coding conventions, or workflow instructions without editing the daemon. Leave it empty to disable — no `<anima_custom_rules>` or `<anima_reminder>` tags are injected.

- **Initial injection:** When you click **Insert Tools**, non-empty rules are appended at the end of the tool catalogue inside `<anima_custom_rules>...</anima_custom_rules>`, and the reminder round counter resets to `0`.
- **Manual re-injection:** Once rules are filled in, an **Insert Rules** button appears in the sidebar footer so you can insert just the `<anima_custom_rules>` block into the composer anytime (also resetting the round counter).
- **Periodic reminders:** **Auto-remind every N tool rounds** accepts `0`–`100` (default `0`). `0` sends the rules only on the initial **Insert Tools**. When `N > 0`, every `N` normal tool-result rounds (excluding `parse-error` self-healing replies), Anima appends an `<anima_reminder>...</anima_reminder>` block to the `<anima_result>` payload with a note telling the model to follow the rules silently without acknowledging separately. Switching conversations resets the round counter.

### Resilient Tool-Call Protocol

Web AI chat UIs routinely rewrite raw Markdown in replies (stripping `\"` escapes, turning `__name__` into bold `name`, inserting `&nbsp;` / zero-width chars, or streaming partial JSON). Anima handles this across the full pipeline:

1. **Fenced XML prompting**: `Insert Tools` asks the model to wrap every `<anima_call>` inside a fenced ```` ```xml ```` code block so Markdown renderers preserve JSON escaping and Python/code blocks intact.
2. **Structural JSON sanitization**: `callParser` supports curly quotes on attributes and normalizes `\u00A0` / zero-width characters *only* outside JSON string literals, preserving exact string values.
3. **Parse-error self-healing**: if a model emits malformed JSON, the Bridge records the error and feeds an actionable `<anima_result status="error">` correction block back into the chat (respecting the loop brake) so the model self-corrects on the next turn.
4. **Live DOM reading & stability debounce**: thought/reasoning panels are stripped on the live DOM (preserving layout `innerText` newlines instead of detached-clone collapse), and automatic scans wait for 300 ms of stable text before dispatching.
5. **Unique call UIDs**: every detected call gets an internal monotonic `uid` so models reusing `id="c1"` across turns never collide in the Activity queue or history.

---

## Built-in Tools

13 tools, all bounded by `PathSandbox` and `CommandGuard`. Relative paths resolve against the first allowed root, and every listing renders paths with `/` separators on every platform.

### Filesystem

| Tool | What it does | Notable details |
| --- | --- | --- |
| `read_file` | Read a UTF-8 text file | 1-based `start_line` / `end_line` slicing, `max_bytes` bound, refuses binaries |
| `write_file` | Create or overwrite | Sibling `.anima.tmp.<uuid>` + `sync_all()` + atomic rename, so a crash never leaves a half-written file |
| `edit_file` | Surgical edit | Exact `old_text` match or a 1-based line range; returns a unified diff; `dry_run` previews without writing |
| `list_dir` | Explore a tree | `max_depth` 1–6, `sort_by` `name` \| `size` \| `modified`, filters symlinks that escape the sandbox |
| `move_file` | Move or rename | Both ends sandboxed; refuses to clobber unless `overwrite` |
| `delete_file` | Delete safely | **OS trash by default.** `permanent: true` additionally requires `allow_permanent_delete`; deleting an allowed root itself is always refused |

### Search

| Tool | What it does | Notable details |
| --- | --- | --- |
| `search_code` | Content search | `.gitignore`-aware via `ignore` + `regex`; literal or regex, glob filter, context lines |
| `find_files` | Filename search | Case-insensitive substring or `*` / `?` glob, with depth and result bounds |

### Execution and self-extension

| Tool | What it does | Notable details |
| --- | --- | --- |
| `exec_command` | Run a bounded command | Working directory must be inside a root; regex blacklist; on timeout the whole process group dies (Unix `setpgid` + `kill(-pid, SIGKILL)`, Windows `taskkill /T /F`); output truncated 60% head / 40% tail |
| `forge_tool` | Create or update a tool | Writes script + `.toml` atomically, reloads the registry, pushes `notifications/tools/list_changed` |
| `unforge_tool` | Remove a forged tool | Deletes both files from the tools directory and pushes `list_changed` |
| `list_forged_tools` | Inspect forged tools | Returns runtime, schema, entrypoint, and optionally the source (`include_code: true`) |
| `propose_capability` | Ask for more access | Proposes `add_root`, `mount_upstream`, `unmount_upstream`, or `forge_tool` for one-click human authorization. See [Capability grants](#capability-grants). |

---

## Configuration

`anima init` writes `~/.anima/config.toml`. Override the location with `--home` or `$ANIMA_HOME`. Here is the complete file with its defaults:

```toml
upstreams = []

[server]
host = "127.0.0.1"          # loopback only; changing this exposes the daemon
port = 3006
auth_token = ""             # when set, every endpoint requires it
allowed_origins = []        # extra browser Origins beyond the built-in allowlist

[security]
allowed_roots = ["/path/to/your/project"]   # the sandbox boundary
allow_permanent_delete = false              # must be true before delete_file can skip the trash
blocked_command_patterns = [                # regexes refused by exec_command
    '(?i)\brm\s+(-[a-z]*[rf][a-z]*\s+)+(/|~/?)(\s|$|\*)',
    '(?i)\bmkfs(\.[a-z0-9]+)?\b',
    '(?i)\bdd\b.*\bof=/dev/',
    ':\(\)\s*\{\s*:\|:&\s*\};:',
    '(?i)\b(shutdown|reboot|halt|poweroff)\b',
    '>\s*/dev/(sd[a-z]|nvme[0-9]+|disk[0-9]+)',
]

[exec]
default_timeout_ms = 30000
max_timeout_ms = 120000     # per-call timeout_ms is clamped to this
max_output_bytes = 65536    # stdout and stderr are each truncated to this

[forge]
default_timeout_ms = 30000
max_timeout_ms = 120000
allowed_runtimes = ["python3", "python", "bash", "sh", "pwsh", "powershell"]
```

**Field notes**

- `allowed_roots` entries are canonicalized at startup. An entry that does not exist is **dropped with a warning**, not an error — run `anima doctor` to see which survived.
- `blocked_command_patterns` is a convenience guard against typos, **not a security boundary**. A regex denylist over a shell is bypassable by construction; the real boundary is `allowed_roots` plus the approval gate.
- `auth_token` is empty by default, which means any local process can call the daemon. Set it, then paste the same value into **Anima Bridge → Settings → Auth Token**.
- Browser extension settings (approval mode, countdown durations, BM25, auto-send) live in the extension, not here.

---

## CLI Reference

Every command carries full documentation. `-h` gives one-line summaries, `--help` gives the detail, including worked examples:

```bash
anima --help              # what Anima serves, endpoints, file layout, env vars
anima start --help        # and so on for every subcommand
```

| Command | Purpose |
| --- | --- |
| `anima init` | Create the home directory, `config.toml`, and `tools/`. `--root <DIR>` (repeatable), `--home <DIR>`, `--force` |
| `anima start` | Serve the gateway in the foreground. `--port <PORT>`, `--root <DIR>`, `--home <DIR>` — overrides apply to the run, they do not rewrite `config.toml` |
| `anima status` | What is running: version, pid, uptime, tool counts, attached browser sessions. `--json` for the raw health document. Exits `1` when nothing is running, so it can gate a script |
| `anima stop` | Stop the running daemon and wait for the port to be released. `--timeout <SECS>` (default 10), `--force` to kill if it will not exit |
| `anima restart` | `stop` then `start`, waiting in between so the port is free. Takes the same `--port` / `--root` / `--home` overrides as `start` |
| `anima doctor` | Print what the daemon would actually use, without starting it |
| `anima tools list` | List built-in and forged tools. Reads from disk, so upstream tools are not shown — use `GET /api/tools` against a running daemon for those |
| `anima logs` | Tail the JSONL audit log. `--limit <N>` (default 30) |
| `anima service install` | Register and start the autostart service. `--dry-run` prints the definition without writing it |
| `anima service status` | Show the installed definition and whether it is running |
| `anima service uninstall` | Stop and remove it. `--dry-run` supported |

**Environment:** `ANIMA_HOME` overrides `~/.anima` · `RUST_LOG=debug` for verbose tracing · `ANIMA_INSTALL_DIR` / `ANIMA_VERSION` for the installers.

### HTTP endpoints

| Endpoint | Purpose |
| --- | --- |
| `GET /health` | Status, uptime, and tool counts |
| `GET /ws` | WebSocket JSON-RPC 2.0, subprotocol `mcp-v1` |
| `GET /sse` + `POST /message` | SSE transport with async 202 dispatch |
| `GET /api/tools` | Full catalogue (`?include_code=true` for forged sources) |
| `POST /api/route-tools` | BM25 Top-K intent routing |
| `GET /api/grants` · `POST /api/grants/{id}/approve` \| `/deny` | Capability grants |
| `GET /api/audit` | Recent audit entries (`?limit=N`) |
| `GET /api/config` | Effective configuration |

---

## Upstream MCP Servers

Any third-party `stdio` MCP server can be merged into the same gateway. Add it to `config.toml`; its tools appear namespaced as `<name>.<tool>`, and upstream `notifications/tools/list_changed` events are forwarded automatically.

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

The model can also propose one mid-conversation with `propose_capability` — it stays inert until you approve it. See [Capability grants](#capability-grants).

---

## BM25 Intent Routing

Once the daemon serves 30+ tools, injecting every schema into the chat burns a lot of context. Enable **BM25 intent routing** in **Settings** (or call `POST /api/route-tools`) and Anima scores the catalogue against your current draft, injecting only the Top-K most relevant tools plus pinned ones (`read_file`, `edit_file`, `propose_capability`).

It is textbook Okapi BM25 (`k1=1.5`, `b=0.75`) over a synthetic document per tool, weighted **tool name ×3, parameter names ×2, descriptions ×1**. The tokenizer splits ASCII identifiers on `_`, `-`, `.` and camelCase (so `search_code` yields `search_code`, `search`, `code`) and emits CJK unigrams plus bigrams.

```
query "delete a file" → delete_file 6.571 · write_file 2.074 · move_file 2.006
```

> [!NOTE]
> BM25 is lexical matching. Built-in tool descriptions are written in English, so a query in another language scores **0.0 against every tool** and the Top-K degrades to alphabetical order. Keep routing off, or prompt in English, until your catalogue carries descriptions in your language.

---

## Tool Forge

When the model needs a capability that does not exist, it calls `forge_tool` and the new tool is live in the same conversation — no restart. You can also drop tools in by hand; the watcher picks up changes within about 150ms.

```bash
cp examples/tools/*.toml examples/tools/*.py ~/.anima/tools/
chmod +x ~/.anima/tools/*.py
```

The **[Starter Forge Pack](examples/tools/README.md)** ships `git_brief`, `sqlite_query` (read-only), `http_fetch_json`, `port_check`, and `sys_info`.

**Runtime contract.** Arguments arrive as JSON on `stdin`, with `ANIMA_TOOL_NAME` and `ANIMA_TOOLS_DIR` in the environment. Whatever the script writes to `stdout` becomes the MCP result; a non-zero exit turns it into an error carrying `stderr`. Allowed runtimes are `python3`, `python`, `bash`, `sh`, `pwsh`, `powershell`.

A manifest you edit into an invalid state logs a warning and **keeps the previously valid version loaded**, so a typo cannot take a working tool offline.

### Capability grants

`propose_capability` lets the model ask for more than it currently has — a new workspace root, an upstream server, or a forged tool. The request is stored with a **10-minute TTL and does nothing at all** until you click **Authorize & Activate** on the card in the sidebar. On approval the daemon persists the change, updates the sandbox or upstream live, logs it, and pushes the new tools to every connected client.

<details>
<summary>Full authorization sequence</summary>

```mermaid
sequenceDiagram
    autonumber
    participant LLM as "Web Chat AI"
    participant Ext as "Anima Bridge"
    participant User as "You"
    participant Daemon as "anima (:3006)"

    LLM->>Ext: "<anima_call name='propose_capability'>"
    Ext->>Daemon: JSON-RPC tools/call
    Daemon->>Daemon: Validate, store PendingGrant (10-min TTL)
    Daemon-->>Ext: Push "notifications/anima/grant_requested"
    Ext-->>User: Pulsing "Auth" badge + authorization card
    User->>Ext: Clicks "Authorize & Activate"
    Ext->>Daemon: "POST /api/grants/{id}/approve"
    Daemon->>Daemon: Persist config, update sandbox/upstream, log audit
    Daemon-->>Ext: Push "notifications/tools/list_changed"
    Ext-->>LLM: "<anima_result>" listing what was unlocked
    LLM->>Ext: Uses the new capability immediately
```

</details>

---

## Security Model

Anima is built for autonomy on a developer workstation. What that actually buys you:

| Layer | Guarantee |
| --- | --- |
| **Network** | Binds `127.0.0.1` only. Nothing on your LAN can reach it. |
| **Origin & token** | Only no-`Origin` CLI clients, `chrome-extension://`, `moz-extension://`, `localhost`, `127.0.0.1`, and your `allowed_origins` are accepted; everything else gets `403`. With `auth_token` set, every endpoint additionally requires `Authorization: Bearer <token>` or `?token=`. |
| **Filesystem** | Reads canonicalize through symlinks. Writes canonicalize the deepest existing ancestor and reject `..` in the remaining path, so no symlink or traversal escapes `allowed_roots`. |
| **Deletion** | Routes to the OS trash. Permanent deletion needs both `permanent: true` and `allow_permanent_delete`. An allowed root can never be deleted. |
| **Processes** | A timed-out command takes its entire process tree with it on every platform. |
| **Capabilities** | Chat-proposed expansions are inert until a human approves them, and expire after 10 minutes. |
| **Audit** | Every tool call and grant transition is appended to `~/.anima/logs/audit.jsonl`, readable via `anima logs` or `GET /api/audit`. |

> [!WARNING]
> **Know where the boundary is.** `allowed_roots` is enforced by the daemon and is a real boundary. The approval gate is enforced by the extension and stops the *model*, not other software on your machine. `blocked_command_patterns` is a typo guard, not a sandbox. If untrusted code runs on this machine, set `auth_token`.

---

## Architecture

### System Architecture

```mermaid
flowchart LR
    subgraph Browser["1. Browser — Anima Bridge (Shadow DOM, MV3)"]
        DOM["Decoupled Site Registry (15 sites)\nVerified First-Class: Gemini · AI Studio (Chat + /apps) · ChatGPT · Arena\nStandard: Claude · DeepSeek · Grok · Kimi +7"]
        UI["Light/Dark Shadow DOM UI + Inline Chip\nTools · Full Auto · Countdown · Auth Cards · .txt Attach"]
        Clients["WS (mcp-v1) & SSE Clients\nInstant Settings Sync · MV3 Alarms Keepalive"]
        DOM <--> UI <--> Clients
    end

    subgraph Gateway["2. Loopback Gateway — 127.0.0.1:3006"]
        WS["WS /ws, /message\nFull-Duplex mcp-v1"]
        SSE["SSE /sse + POST /message\nAsync 202 Dispatch"]
        API["HTTP Sidecar\n/api/tools · route-tools · grants · audit · config"]
        Guard["Security Guard\nOrigin Allowlist + Bearer / ?token="]
    end

    subgraph Daemon["3. Execution — anima (single Rust binary)"]
        RPC["McpDispatcher\nJSON-RPC 2.0"]
        Registry["3-Tier Registry (RwLock)\nBuilt-in · Forged · Upstream + 150ms Watcher"]
        Router["BM25 Intent Router\nASCII + CJK Tokenizer"]
        Sandbox["PathSandbox + CommandGuard\ncanonicalize + Regex Denylist"]
        GrantsAudit["GrantManager + AuditLogger\nTwo-Phase Approval + audit.jsonl"]
        Core["13 Built-in Tools\nAtomic FS · OS Trash · search_code · exec_command"]
        Forge["Tool Forge Runtime\ntools/*.toml + stdin/stdout"]
        Upstreams["Upstream Stdio Multiplexer\n[[upstreams]] child MCPs"]

        RPC --> Registry
        RPC --> Core
        RPC --> Forge
        RPC --> Upstreams
        Core --> Sandbox
        Core --> GrantsAudit
        Forge -->|atomic rename| Registry
        Upstreams -->|namespaced & list_changed| Registry
        GrantsAudit -->|live add_root / mount / forge| Registry
        Registry --> Router
        Registry -->|broadcast ToolsChanged| WS
        Registry -->|broadcast ToolsChanged| SSE
        GrantsAudit -->|broadcast GrantEvent| WS
        GrantsAudit -->|broadcast GrantEvent| SSE
    end

    Clients <--> WS
    Clients <--> SSE
    Clients --> API
    WS --> Guard --> RPC
    SSE --> Guard
    API --> Guard
```

### End-to-End Turn Loop

```mermaid
sequenceDiagram
    autonumber
    participant User as "User / Composer"
    participant Bridge as "Anima Bridge (Content + SW)"
    participant Chat as "Web AI Model"
    participant Daemon as "anima Daemon (:3006)"

    User->>Bridge: Clicks "Insert Tools" (or ⚡ MCP chip)
    Bridge->>User: Inserts fenced ```xml <anima_call> instructions
    User->>Chat: Sends prompt
    Chat-->>Bridge: Streams fenced ```xml <anima_call> reply
    Bridge->>Bridge: Live DOM scan (excludes thoughts) + 300ms stability check + JSON sanitization
    alt Invalid JSON arguments
        Bridge->>User: Inserts & auto-sends <anima_result status="error"> hint
    else Valid tool call
        Bridge->>Bridge: Approval Gate (Manual / Countdown / Instant / Full Auto + Loop Brake)
        Bridge->>Daemon: JSON-RPC tools/call (WS mcp-v1 or SSE)
        Daemon->>Daemon: PathSandbox / CommandGuard + execute + audit.jsonl
        Daemon-->>Bridge: ToolResult
        Bridge->>User: Serialized delivery (.txt attach if >= threshold) + NBSP-normalized Auto-Send
        User->>Chat: Submits <anima_result> automatically
    end
```

### Repository & Module Map

| Path | Responsibility |
| --- | --- |
| `daemon/src/main.rs`, `service.rs`, `process.rs` | CLI (`init`, `start`, `status`, `stop`, `restart`, `doctor`, `tools`, `logs`, `service`), PID health probing, OS autostart manifests |
| `daemon/src/mcp/` | Axum HTTP sidecar, `WS /ws` (`mcp-v1`), `SSE /sse` + `POST /message`, JSON-RPC 2.0 dispatcher, Origin & Bearer guard |
| `daemon/src/registry/` | 3-tier tool registry (`RwLock`), 150ms Forge file watcher, Okapi BM25 intent router |
| `daemon/src/tools/`, `sandbox.rs`, `grants.rs`, `audit.rs` | 13 built-in tools, `PathSandbox` + `CommandGuard`, two-phase `propose_capability` grants, JSONL audit logger |
| `daemon/src/upstream/` | Child `stdio` MCP multiplexer with tool namespacing and `list_changed` forwarding |
| `extension/src/background/` & `extension/src/mcp/` | MV3 service worker, WS/SSE clients, keepalive alarms, `ANIMA_SETTINGS_UPDATED` / `ANIMA_STATE_UPDATED` broadcasts |
| `extension/src/content/adapters/` | 15 decoupled chat adapters (`gemini.ts`, `aistudio.ts`, `chatgpt.ts`, `arena.ts`, declarative `base.ts` + 11 sites, live `domUtils.ts`) |
| `extension/src/content/ui/` & `extension/src/popup/` | Light/Dark Shadow-DOM Drawer, Inline Chip, Toolbar Popup, transparent vector/PNG icons |
| `extension/src/shared/` | `promptBuilder.ts`, `callParser.ts`, `approvalPlan.ts`, `batchExecutor.ts`, `autoRounds.ts`, `settings.ts`, `i18n.ts` |

<details>
<summary>Daemon ↔ extension contract</summary>

| Channel | Purpose | Contract |
| --- | --- | --- |
| **`WS /ws` (`mcp-v1`) & `SSE /sse`** | Bidirectional JSON-RPC 2.0 and live push | `initialize` (`listChanged: true`), `tools/list`, `tools/call`, `ping`, plus server-pushed `notifications/tools/list_changed`, `notifications/anima/grant_requested`, `notifications/anima/grant_resolved` |
| **HTTP sidecar** | Snapshot, routing, grants, audit | `GET /api/tools`, `POST /api/route-tools`, `GET /api/grants`, `POST /api/grants/{id}/approve\|deny`, `GET /api/audit`, `GET /api/config` |
| **MV3 runtime bus** | Service worker ↔ content script / popup | `ANIMA_GET_STATE`, `ANIMA_CALL_TOOL`, `ANIMA_APPROVE_GRANT`, `ANIMA_DENY_GRANT`, `ANIMA_GET_AUDIT`, `ANIMA_ROUTE_TOOLS`, `ANIMA_GET_SETTINGS`, `ANIMA_SAVE_SETTINGS`, plus `ANIMA_STATE_UPDATED` & `ANIMA_SETTINGS_UPDATED` broadcasts |

</details>

**Site adapters.** Gemini and AI Studio have dedicated adapters: locale-agnostic Material icon detection, collapsible thought-block stripping, Monaco editor protection on `/apps`, and turn tracking across first-turn URL migrations (`/app` → `/app/<id>`, `/prompts/new_chat` → `/prompts/<id>`). The other twelve sites are declarative specs over a shared adapter, 14–28 lines each.

**Large results.** Output at or above 12,000 characters is attached as a `.txt` file via `DataTransfer` / drop-zone injection, leaving a short `<anima_result_attachment>` pointer in the composer. Threshold configurable.

---

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| **Dot stays grey, extension says disconnected** | Is the daemon up? `curl http://127.0.0.1:3006/health`. If you set `auth_token`, the same value must be in **Settings → Auth Token**. |
| **"path escapes allowed_roots"** | Run `anima doctor`. A root that did not exist at startup was dropped with a warning. Re-run `anima init --force --root <DIR>` or let the model `propose_capability` an `add_root`. |
| **Tool calls are detected but nothing happens** | Open the **Activity** tab — they are probably waiting on approval. Switch to Countdown mode if you want them to proceed on their own. |
| **Nothing happens after reloading the extension** | Refresh the chat tab once, or click **Reconnect** in the toolbar popup. |
| **Auto-send never fires** | By design it only sends from an **empty** composer; an existing draft is left for you to review. |
| **BM25 returns irrelevant tools** | Are you prompting in a language your tool descriptions are not written in? See [the note above](#bm25-intent-routing). |
| **A forged tool stopped appearing** | An invalid `.toml` keeps the previous version loaded and logs a warning. Check `RUST_LOG=debug anima start`. |

---

## Development

### Build from source

```bash
# Daemon → ./target/release/anima (Windows: .\target\release\anima.exe)
cd daemon && cargo build --release --locked

# Extension → dist/ (Chrome, Edge, Brave, Arc) and dist-firefox/ (Firefox)
cd ../extension && pnpm install --frozen-lockfile && pnpm build
```

### Iterating on the extension

> [!IMPORTANT]
> For development, **Load unpacked** `extension/dist/` — not an unzipped release. A release zip is a frozen snapshot: it never changes, so ↻ reload keeps serving the same old build and the version in `chrome://extensions/` never moves no matter how many times you rebuild. `dist/` is the live build output, so every `pnpm build` is one ↻ away from running.

```bash
cd extension && pnpm build          # rewrites dist/ in place
# then press ↻ on the Anima Bridge card in chrome://extensions/
```

`pnpm build` empties `dist/` without deleting the directory itself, so a folder Chrome already has loaded never disappears mid-build — otherwise Chrome disables the extension with *"manifest file is missing or unreadable"*.

**Settings → Versions** confirms what is actually running. If the Bridge version there does not match what you just built, Chrome is still serving an older copy — most often an unzipped release folder loaded instead of `dist/`. Remove that entry and load `extension/dist/` instead.

### Verification

CI runs on a 3-OS matrix (**Ubuntu · macOS · Windows**): formatting, Clippy with `-D warnings` on every OS, the Rust suite, the extension audit/type-check/test/build, and the full cross-stack E2E. To reproduce it locally:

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

cd .. && node scripts/verify-e2e.mjs         # 9 live cross-stack checks
```

Clippy runs on all three operating systems because `cfg(windows)` branches and test-only targets compile nowhere else. If you have the targets installed, you can cover that locally without CI:

```bash
cargo clippy --all-targets --target x86_64-pc-windows-msvc  -- -D warnings
cargo clippy --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
```

---

## How Anima Compares

| Dimension | `MCP-SuperAssistant` | `MCP-SuperAssistant-G` | **Anima** |
| --- | --- | --- | --- |
| **Local runtime** | Node.js proxy + separate filesystem/shell MCP servers | Node.js proxy + external MCP servers | **Single static Rust binary**, zero runtime dependencies |
| **Extension** | Original MV3 bridge | Enhanced multi-turn MV3 fork | **Shadow-DOM React MV3**, 8 direct npm deps, 0 vulnerabilities |
| **Transport** | SSE / WebSocket | SSE / WS + compacted instructions | **WS (`mcp-v1`) + SSE fallback + HTTP sidecar + MV3 alarms keepalive** |
| **Built-in tools** | Delegated to external MCPs | Delegated to external MCPs | **13 native**: atomic FS, line-slice reads, `dry_run` edits, OS trash, `.gitignore`-aware search, process-group `exec_command` |
| **Hot reload** | Restart / manual refresh | Auto-enables newly seen tools | **150ms watcher + Tool Forge + live `list_changed`** |
| **Capability expansion** | Not supported | Not supported | **Two-phase `propose_capability`** with one-click authorization, no restart |
| **Upstream aggregation** | External proxy | External proxy | **Built-in Rust stdio multiplexer + BM25 Top-K router** |
| **Approval UX** | Per-call parsing and insert | Large attachments + multi-turn UX | **3-mode gate (Manual / cancellable Countdown / Instant) + graduated risk ladder + JSONL audit log** |

---

## Inspiration & Acknowledgments

Both the `anima` daemon and the `Anima Bridge` extension are implemented from scratch under the MIT License, but the architecture and workflow owe a great deal to two pioneering projects:

- **[MCP-SuperAssistant](https://github.com/srbhptl39/MCP-SuperAssistant)** by `srbhptl39` — pioneered the browser-extension-to-local-MCP bridge paradigm and the loopback `SSE` / `WebSocket` (`mcp-v1`) transport conventions.
- **[MCP-SuperAssistant-G](https://github.com/andrewngcanton-gif/MCP-SuperAssistant-G)** by `andrewngcanton-gif` — inspired the multi-turn ergonomics, compact instruction pruning, default auto-enablement of newly discovered tools, and the refined Gemini / AI Studio workflows.

---

## License

**[MIT](LICENSE)** &copy; 2026 [tianrking](mailto:tian.r.king@gmail.com)

---

## Community

Proudly shared with and supported by the **[LINUX DO](https://linux.do)** community — discussions, feedback, and contributions are always welcome.

---
