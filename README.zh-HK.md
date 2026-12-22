33
22
<div align="center">

<img src="assets/anima-banner.jpg" alt="Anima — Model Context Protocol Web Bridge & Daemon" width="760" />

<h3>把本地雙手、上游 MCP 生態與自鍛工具，注入瀏覽器裡的 AI。</h3>

<p>
  <img src="https://img.shields.io/badge/Rust-1.88%2B-0f172a?style=flat-square&logo=rust&logoColor=06b6d4" alt="Rust 1.88+" />
  <img src="https://img.shields.io/badge/MCP-JSON--RPC%202.0-0f172a?style=flat-square&color=06b6d4" alt="MCP JSON-RPC 2.0" />
  <img src="https://img.shields.io/badge/Transport-WebSocket%20%2B%20SSE-0f172a?style=flat-square&color=8b5cf6" alt="WebSocket + SSE" />
  <img src="https://img.shields.io/badge/Tests-85%20passing-0f172a?style=flat-square&color=10b981" alt="85 tests passing" />
  <img src="https://img.shields.io/badge/License-MIT-0f172a?style=flat-square&color=10b981" alt="MIT License" />
</p>

<p>
  <a href="README.md">English</a> &nbsp;&bull;&nbsp;
  <strong>繁體中文</strong> &nbsp;&bull;&nbsp;
  <a href="README.es.md">Español</a>
</p>

<p>
  <a href="#實機演示與介面截圖">演示與截圖</a> &nbsp;&bull;&nbsp;
  <a href="#快速開始">快速開始</a> &nbsp;&bull;&nbsp;
  <a href="#審批模式">審批模式</a> &nbsp;&bull;&nbsp;
  <a href="#內建工具">工具</a> &nbsp;&bull;&nbsp;
  <a href="#設定檔">設定</a> &nbsp;&bull;&nbsp;
  <a href="#上游-mcp-伺服器">上游 MCP</a> &nbsp;&bull;&nbsp;
  <a href="#工具鍛造tool-forge">工具鍛造</a> &nbsp;&bull;&nbsp;
  <a href="#安全模型">安全</a> &nbsp;&bull;&nbsp;
  <a href="#架構">架構</a> &nbsp;&bull;&nbsp;
  <a href="#疑難排解">排錯</a>
</p>

</div>

---

**Anima** 讓你瀏覽器分頁裡那個 AI 真正長出本地雙手——讀寫檔案、搜尋程式碼、執行指令——而不用再來回複製貼上。

它由兩個部分組成，皆採用 MIT 授權：

| | |
| --- | --- |
| **`anima`** | 單一靜態 Rust 執行檔。提供回環 MCP 閘道、執行沙箱約束、聚合外部 MCP 伺服器、熱載入你鍛造的工具。無需 Node.js、零執行期依賴、毫秒級冷啟動。 |
| **`Anima Bridge`** | Shadow-DOM MV3 瀏覽器擴充功能（8 個直接 npm 依賴、0 個漏洞）。把工具說明插入對話、執行模型發出的呼叫、再把結果送回去。 |

**一輪對話實際是這樣流動的：**

```
你輸入提示詞  →  Bridge 把帶 ```xml 圍欄的工具目錄插入對話
模型回覆 ```xml <anima_call name="read_file">{"path":"src/main.rs"}</anima_call> ```
Bridge 偵測並防抖穩定  →  審批閘門 / 全自動模式  →  daemon 在 PathSandbox 內執行
Bridge 正規化並插入 <anima_result>  →  自動送出  →  模型繼續
```

支援 **15 個對話網站**——**Gemini**、**Google AI Studio**、**ChatGPT** 與 **Arena（`arena.ai`）** 皆為實機驗證的一等公民（完整支援全自動閉環、ProseMirror/Tiptap/Quill 插入、輸入框內聯晶片與首輪 URL 遷移），另有 Claude、DeepSeek、Grok、Kimi、Qwen、Perplexity、Mistral、OpenRouter、T3 Chat、GitHub Copilot 與 Z.ai。

---

## 實機演示與介面截圖

以下為真實 `gemini.google.com` 連接本機 Rust daemon（`127.0.0.1:3006`）的實機操作錄影（英文介面，3 倍速播放）：展開 **Anima Bridge**、點擊 **Insert Tools (14)** 裝備工具、先呼叫鍛造工具 `get_battery_quick` 自動查詢電量，再讓模型建立本機資料夾（`exec_command` 首次路徑報錯後自動回傳錯誤與 `cwd`、模型自我修正重試成功，最後於 macOS 終端機 `ls` 即場驗證）。

<div align="center">

<img src="assets/demo.gif" alt="Anima Bridge End-to-End Demo" width="820" />

<p><a href="assets/demo.mp4">查看高畫質 MP4 實機影片（assets/demo.mp4）</a></p>

</div>

### 各頁面介面展示

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>1. 工具目錄與快捷晶片（Tools）</strong><br />
      <sub>清淡淺色預設 Shadow-DOM 抽屜、透明底 Anima 標誌、即時連線狀態點、鍛造 + 內建工具與輸入框 <code>MCP 14/14</code> 晶片。</sub><br /><br />
      <img src="assets/screenshot-tools.png" alt="Anima Bridge Tools Tab" />
    </td>
    <td width="50%" valign="top">
      <strong>2. 風險階梯審批閘門（Approval）</strong><br />
      <sub>唯讀 <code>list_dir</code> 在 5 ms 內直接完成，高危 <code>exec_command</code> 停在待審批，提供 <strong>Approve &amp; Run</strong>、<strong>Approve &amp; Enable Full Auto</strong> 與 <strong>Deny</strong>。</sub><br /><br />
      <img src="assets/screenshot-approval.png" alt="Anima Bridge Approval Gate" />
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>3. 活動記錄與 Daemon 審計（Activity）</strong><br />
      <sub>顯示真實本地執行輸出、錯誤自動回傳與自我修正閉環，以及模型基於實測結果給出的最終摘要。</sub><br /><br />
      <img src="assets/screenshot-activity.png" alt="Anima Bridge Activity and Audit" />
    </td>
    <td width="50%" valign="top">
      <strong>4. 設定、外觀主題與全自動模式（Settings）</strong><br />
      <sub>所有行為開關即時儲存並跨分頁同步：4 種介面語言、淺色 / 深色 / 跟隨系統主題、一鍵全自動卡片與迴圈煞車計數。</sub><br /><br />
      <img src="assets/screenshot-settings.png" alt="Anima Bridge Settings Tab" />
    </td>
  </tr>
</table>

<p align="center">
  <strong>5. 工具列彈出視窗（Popup）</strong>—— 透明底圖示、即時連線狀態、工具統計與擴充功能 / Daemon 版本對齊：<br /><br />
  <img src="assets/screenshot-popup.png" alt="Anima Bridge Toolbar Popup" width="310" />
</p>

---

## 快速開始

### 1. 安裝 daemon

**macOS / Linux**（Apple Silicon、Intel、`x86_64`、`ARM64`）——安裝至 `~/.local/bin`：

```bash
curl -fsSL https://raw.githubusercontent.com/tianrking/Anima/main/scripts/install.sh | bash
```

若出現 `anima: command not found`，代表 `~/.local/bin` 尚未在你的 `PATH` 中——安裝腳本不會改寫你的 shell 設定檔。手動加入一次即可：

```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc   # 或 ~/.bashrc
exec $SHELL
```

在指令前加上 `ANIMA_INSTALL_DIR=/usr/local/bin` 可安裝到已在 `PATH` 的位置，或用 `ANIMA_VERSION=v0.2.7` 指定特定版本。

**Windows**（`x86_64` / `ARM64`，安裝至 `%LOCALAPPDATA%\Anima\bin` 並更新使用者 `PATH`）：

```powershell
irm https://raw.githubusercontent.com/tianrking/Anima/main/scripts/install.ps1 | iex
```

兩個安裝腳本都會以 [Releases](https://github.com/tianrking/Anima/releases/latest) 的 `SHA256SUMS.txt` 驗證下載內容。想自行編譯？見 [從原始碼編譯](#從原始碼編譯)。

### 2. 指定要開放的專案

> [!IMPORTANT]
> `--root` 就是安全邊界。檔案工具只能讀寫你在此列出的目錄，`exec_command` 的工作目錄也只能落在其中。**不帶 `--root` 時會採用當前目錄**——所以請明確指定專案，不要在家目錄下直接執行 `anima init`。

```bash
anima init --root ~/Projects/my-app
anima doctor          # 確認 roots、執行期、上游與工具數量
anima start           # 服務於 127.0.0.1:3006
```

`start` 會在前景執行。另開一個終端機時，`anima status` 顯示目前執行中的狀態，`anima restart` 可套用新的執行檔或設定，`anima stop` 則釋放連接埠。若連接埠已被占用，啟動第二個時會明確指出是哪個行程占著，而不是只丟一句 `Address already in use`。

想開機自動啟動？執行 `anima service install --root ~/Projects/my-app` 會註冊 launchd / systemd --user / 工作排程器服務。先加 `--dry-run` 可預覽它會寫入什麼。

### 3. 載入瀏覽器擴充功能

| 瀏覽器 | 步驟 |
| --- | --- |
| **Chrome / Edge / Brave / Arc** | 從 [Releases](https://github.com/tianrking/Anima/releases/latest) 下載 `anima-bridge-chrome.zip`，解壓縮，開啟 `chrome://extensions/`，啟用**開發人員模式**，點**載入未封裝項目**選擇該資料夾。 |
| **Firefox**（121+） | 下載 `anima-bridge-firefox.xpi`，開啟 `about:debugging#/runtime/this-firefox`，點**載入臨時附加元件**。 |

### 4. 你的第一次對話

開啟 [Gemini](https://gemini.google.com)（或任一支援站點）。角落會出現浮動的 **Anima** 膠囊，輸入框工具列會出現 **⚡ MCP** 晶片。daemon 連通後圓點轉綠。

點 **Insert Tools**，工具目錄會寫進輸入框——送出之後，直接提出你的需求：

> *讀一下 `src/main.rs`，告訴我 `Doctor` 指令會印出什麼。*

模型發出帶圍欄的 XML 呼叫，Anima 在沙箱內執行，結果自動流回：

````xml
```xml
<anima_call id="c1" name="read_file">
{"path": "src/main.rs", "start_line": 180, "end_line": 230}
</anima_call>
```
````

預設情況下**每一次呼叫都會停下來等你在 Activity 分頁按 Approve & Run**。等你信任這套流程之後，可切到[倒數模式](#審批模式)保留取消視窗，或在 **Settings** 點 **Enable Full Auto**（也可在待審批卡片直接點 **Approve & Enable Full Auto**）進入全自動循環。

---

## 審批模式

除非你明確要求，Anima 絕不會在偵測到呼叫的瞬間就執行。**Settings → Approval mode** 決定閘門形態：

| 模式 | 行為 | 什麼時候用 |
| --- | --- | --- |
| **Manual**（預設） | 每次呼叫都等你按 **Approve & Run**。 | 剛上手，或在不容有失的倉庫裡工作。 |
| **Countdown** | 倒數結束後自動執行，期間浮動橫幅持續顯示並可取消。 | 日常工作。既保持流暢，又保留反悔視窗。 |
| **Instant** | 偵測到就立即執行，沒有反悔餘地。 | 僅限用完即棄的沙箱環境。 |

### 倒數是一道風險階梯，不是統一延遲

| 工具類別 | 延遲 | 工具 |
| --- | --- | --- |
| **唯讀** | 立即執行 | `read_file`、`list_dir`、`search_code`、`find_files`、`list_forged_tools` |
| **寫入類** | `countdownMs`（預設 **3000**） | `write_file`、`edit_file`、`move_file`，以及全部鍛造與上游工具 |
| **高危** | `highRiskCountdownMs`（預設 **10000**） | `exec_command`、`delete_file`、`forge_tool`、`unforge_tool` |

唯讀工具本來就被路徑沙箱完整兜住，讓你為它們等待純粹是摩擦——若你不同意，可關閉 **Skip countdown for read-only tools**。同一批次一律以最慢成員為準，而且仍然只執行一次、只產生一個 `<anima_result>`。

### 是什麼讓這個反悔視窗名副其實

- **橫幅浮在頁面上**，帶 **Cancel** 與 **Run now**，無論抽屜開或關都看得見，inline chip 另有即時 `⏱` 徽章。看不見的倒數不過是多了幾步的 Instant 模式。
- **分頁切到背景時倒數暫停。** Chrome 會把背景計時器壓到約一分鐘一次；沒有這一步，反悔視窗就會在無人注視時被耗盡。
- **切換對話即取消。** 在某個對話偵測到的呼叫，絕不會射進另一個對話。
- **取消會通知模型**，所以它不會下一輪默默重試同一個呼叫。

### 高危閘門凌駕於模式之上

**Require approval for exec / delete / forge** 預設開啟，且在任何方向上都優先。開啟時，無論你選哪個模式，那四個工具都退回手動點擊——所以切到 Countdown 或 Instant 都無法悄悄削弱它。關閉後，它們會以 `highRiskCountdownMs` 加入倒數階梯。

> [!WARNING]
> 審批閘門位於擴充功能，而非 daemon。它攔的是**模型**，不是你機器上的其他程式。任何能連到 `127.0.0.1:3006` 的東西都能直接呼叫工具——若你在意這點，請設定 `server.auth_token`。

### 無人值守運行（全自動模式）

所有行為類設定（審批模式、高危確認、自動插入、自動送出、語言、主題、迴圈煞車）**修改即刻儲存**，並透過 `ANIMA_SETTINGS_UPDATED` 同步給所有已開啟的分頁與工具列彈窗，無需每次滑到底部按儲存。

要讓一段對話端到端自己跑到底——模型發出呼叫、Anima 執行、結果自動插入並送出、模型繼續——可以直接在 **Settings** 點擊 **Enable Full Auto**（或在待審批卡片點 **Approve & Enable Full Auto**），系統會一次對齊四項設定並立即放行當前排隊中的待審批呼叫：

| 設定 | 設成 | 原因 |
| --- | --- | --- |
| **Approval mode** | `Instant` | **不是 Countdown。** 分頁切到背景時倒數會**停住**，因為看不見的倒數不算撤銷窗口。Instant 完全不碰時鐘，背景分頁照跑。 |
| **Auto-insert `<anima_result>`** | 開 | 把工具輸出（超長時自動轉為 `.txt` 附件）寫回輸入框。 |
| **Auto-send after result insertion** | 開 | 先正規化編輯器內的 NBSP 與零寬字元，確認插入前輸入框為空後再自動送出（必要時附 Enter 備援）。 |
| **Require approval for exec / delete / forge** | 關 | 它凌駕於模式之上，開著時那四個工具在 Instant 下依然會停下等你。在非 Manual 模式下勾選時，設定頁會顯示醒目提示與一鍵解除按鈕。 |

自動送出只在插入前輸入框**實質為空**（忽略 `\u200B` / `\u00A0` 佔位符）、且插入後正規化內容正好等於該結果時才觸發——你的草稿永遠不會被誤送，並透過序列化佇列避免多批次交錯。

> [!CAUTION]
> 開啟全自動模式後，`exec_command` 與 `delete_file` 將零確認執行且無法撤銷。這就是取捨：不存在「既能無人值守、又能逐一審查危險呼叫」的設定組合。

**煞車機制。** 模型陷入重試迴圈時，看起來和正在推進完全一樣，只有你分得出來。所以自動化有一份預算：**連續自動執行幾輪後暫停**（預設 **25**）。用完後自動執行停止，下一個呼叫退回手動審批——不會遺失任何東西，迴圈只是停在原地等你來看。批准、拒絕、按下 **恢復自動化**、或切換到另一個對話，都會把預算加滿。設為 `0` 即取消煞車，讓迴圈無限制執行。

### 外觀主題、語言與版本

- **Settings → 外觀主題**：預設為清淡通透的 **淺色（Light）** 介面，覆蓋 Shadow-DOM 抽屜、懸浮膠囊、輸入框 `⚡ MCP` 晶片與工具列彈窗，隨時可切換為 **深色** 或 **跟隨系統**；透明底 Anima 圖示在淺色與深色工具列上皆清晰可辨。
- **Settings → Language**：可在 English、繁體中文、简体中文、Español 之間切換。預設跟隨瀏覽器語言，並把 `zh-HK`、`zh-MO` 與 `zh-TW` 一併對應到繁體。
- **Settings → 版本**：列出 **擴充功能** 與 **Daemon** 的版本並標示是否一致；側邊欄標題與工具列彈出視窗也會並排顯示同一組數字。版本不一致時會明確提示重新載入擴充功能或執行 `anima restart`。

### 高可靠工具呼叫協定細節

網頁 AI 聊天介面常會改寫回覆中的 Markdown（吞掉 `\"` 跳脫、把 `__name__` 變成粗體 `name`、插入 `&nbsp;` 或零寬字元，或在串流中途只吐出半截 JSON）。Anima 在整條鏈路上做了加固：

1. **```` ```xml ```` 圍欄提示詞**：插入工具說明時要求模型用 ```` ```xml ```` 程式碼區塊包住 `<anima_call>`，保護 JSON 引號與程式碼內容不被網頁 Markdown 破壞。
2. **結構空白精準清理**：`callParser` 屬性支援彎引號，並僅在 JSON 字串字面量**外部**清理 `\u00A0` 與零寬字元，字串內部內容完整保留。
3. **解析失敗自動回傳糾錯**：遇到無效 JSON 時記錄錯誤並回填 `<anima_result status="error">` 格式修正提示（受煞車上限控制），讓模型下一輪自動修正。
4. **Live DOM 讀取與 300ms 穩定防抖**：直接在 live DOM 上剔除思考區塊（保留推理模型的排版換行，不再因 `cloneNode` 丟失換行），並等待回覆文字穩定 300ms 後再觸發執行。
5. **全域唯一 `uid`**：每次偵測到的呼叫皆配發遞增 `uid`，即使模型多輪重複使用 `id="c1"` 也不會在佇列或歷史紀錄發生衝突。

---

## 內建工具

13 個工具，全部受 `PathSandbox` 與 `CommandGuard` 約束。相對路徑以第一個 allowed root 為基準解析，而且所有列表在任何平台都以 `/` 作為路徑分隔符輸出。

### 檔案系統

| 工具 | 功能 | 關鍵細節 |
| --- | --- | --- |
| `read_file` | 讀取 UTF-8 文字檔 | 1-based `start_line` / `end_line` 切片、`max_bytes` 上限、拒絕二進位檔 |
| `write_file` | 建立或覆寫 | 同級 `.anima.tmp.<uuid>` + `sync_all()` + 原子 rename，崩潰也絕不留下半截檔案 |
| `edit_file` | 精準修改 | 精確 `old_text` 比對或 1-based 行範圍；回傳 unified diff；`dry_run` 可預覽而不寫入 |
| `list_dir` | 瀏覽目錄樹 | `max_depth` 1–6、`sort_by` `name` \| `size` \| `modified`、過濾逃出沙箱的符號連結 |
| `move_file` | 移動或改名 | 來源與目的地皆受沙箱約束；非 `overwrite` 不覆蓋 |
| `delete_file` | 安全刪除 | **預設進系統回收筒。** `permanent: true` 還需額外開啟 `allow_permanent_delete`；刪除 allowed root 本身一律拒絕 |

### 搜尋

| 工具 | 功能 | 關鍵細節 |
| --- | --- | --- |
| `search_code` | 內容搜尋 | 基於 `ignore` + `regex` 並尊重 `.gitignore`；字面或正則、glob 過濾、上下文行數 |
| `find_files` | 檔名搜尋 | 大小寫不敏感子字串或 `*` / `?` glob，含深度與結果數上限 |

### 執行與自我擴展

| 工具 | 功能 | 關鍵細節 |
| --- | --- | --- |
| `exec_command` | 執行受限指令 | 工作目錄必須在 root 內；正則黑名單；逾時連整個行程組一起清除（Unix `setpgid` + `kill(-pid, SIGKILL)`，Windows `taskkill /T /F`）；輸出按 60% 頭 / 40% 尾截斷 |
| `forge_tool` | 建立或更新工具 | 原子寫入腳本 + `.toml`，重載登錄表，推送 `notifications/tools/list_changed` |
| `unforge_tool` | 移除鍛造工具 | 從 tools 目錄刪除兩個檔案並推送 `list_changed` |
| `list_forged_tools` | 檢視鍛造工具 | 回傳執行期、schema、進入點，可選附原始碼（`include_code: true`） |
| `propose_capability` | 請求更多權限 | 提議 `add_root`、`mount_upstream`、`unmount_upstream` 或 `forge_tool`，交由人類一鍵授權。見[能力授權](#能力授權) |

---

## 設定檔

`anima init` 會寫出 `~/.anima/config.toml`。可用 `--home` 或 `$ANIMA_HOME` 改變位置。完整欄位與預設值如下：

```toml
upstreams = []

[server]
host = "127.0.0.1"          # 僅回環；改動此值等於把 daemon 暴露出去
port = 3006
auth_token = ""             # 設定後，所有端點都要求它
allowed_origins = []        # 內建允許清單之外的額外瀏覽器 Origin

[security]
allowed_roots = ["/path/to/your/project"]   # 沙箱邊界
allow_permanent_delete = false              # delete_file 要跳過回收筒必須先開這個
blocked_command_patterns = [                # exec_command 會拒絕的正則
    '(?i)\brm\s+(-[a-z]*[rf][a-z]*\s+)+(/|~/?)(\s|$|\*)',
    '(?i)\bmkfs(\.[a-z0-9]+)?\b',
    '(?i)\bdd\b.*\bof=/dev/',
    ':\(\)\s*\{\s*:\|:&\s*\};:',
    '(?i)\b(shutdown|reboot|halt|poweroff)\b',
    '>\s*/dev/(sd[a-z]|nvme[0-9]+|disk[0-9]+)',
]

[exec]
default_timeout_ms = 30000
max_timeout_ms = 120000     # 單次呼叫的 timeout_ms 會被鉗制到此值
max_output_bytes = 65536    # stdout 與 stderr 各自截斷到此長度

[forge]
default_timeout_ms = 30000
max_timeout_ms = 120000
allowed_runtimes = ["python3", "python", "bash", "sh", "pwsh", "powershell"]
```

**欄位說明**

- `allowed_roots` 的每一項都會在啟動時正規化。不存在的項目會被**記錄警告後丟棄**，而不是報錯——執行 `anima doctor` 可看出哪些存活下來。
- `blocked_command_patterns` 是防手滑的便利措施，**不是安全邊界**。在 shell 之上做正則黑名單先天可繞；真正的邊界是 `allowed_roots` 加上審批閘門。
- `auth_token` 預設為空，意即本機任何行程都能呼叫 daemon。設定它之後，把同一個值貼進 **Anima Bridge → Settings → Auth Token**。
- 擴充功能的設定（審批模式、倒數時長、BM25、自動送出）存在擴充功能內，不在此檔。

---

## CLI 參考

每個指令都帶完整說明。`-h` 給一行摘要，`--help` 給完整細節與實例：

```bash
anima --help              # Anima 提供什麼、端點、檔案佈局、環境變數
anima start --help        # 每個子指令都有
```

| 指令 | 用途 |
| --- | --- |
| `anima init` | 建立 home 目錄、`config.toml` 與 `tools/`。`--root <DIR>`（可重複）、`--home <DIR>`、`--force` |
| `anima start` | 前景啟動閘道。`--port <PORT>`、`--root <DIR>`、`--home <DIR>`——覆寫僅對本次執行生效，不會改寫 `config.toml` |
| `anima status` | 顯示執行中的版本、pid、已運行時間、工具數與已連上的瀏覽器工作階段。`--json` 輸出原始 health 文件。沒有在執行時以 `1` 結束，方便用於腳本判斷 |
| `anima stop` | 停止執行中的 daemon 並等待連接埠釋放。`--timeout <SECS>`（預設 10）、`--force` 在不肯結束時強制終止 |
| `anima restart` | 先 `stop` 再 `start`，中間等待連接埠釋放。接受與 `start` 相同的 `--port` / `--root` / `--home` 覆寫 |
| `anima doctor` | 不啟動服務，印出 daemon 實際會採用的設定 |
| `anima tools list` | 列出內建與鍛造工具。它讀磁碟，所以看不到上游工具——那些請用 `GET /api/tools` |
| `anima logs` | 檢視 JSONL 審計日誌尾端。`--limit <N>`（預設 30） |
| `anima service install` | 註冊並啟動自動啟動服務。`--dry-run` 只印出定義不寫入 |
| `anima service status` | 顯示已安裝的定義與執行狀態 |
| `anima service uninstall` | 停止並移除，同樣支援 `--dry-run` |

**環境變數：** `ANIMA_HOME` 覆寫 `~/.anima` · `RUST_LOG=debug` 開啟詳細追蹤 · `ANIMA_INSTALL_DIR` / `ANIMA_VERSION` 供安裝腳本使用。

### HTTP 端點

| 端點 | 用途 |
| --- | --- |
| `GET /health` | 狀態、執行時間與工具數量 |
| `GET /ws` | WebSocket JSON-RPC 2.0，子協定 `mcp-v1` |
| `GET /sse` + `POST /message` | SSE 傳輸，非同步 202 派發 |
| `GET /api/tools` | 完整目錄（`?include_code=true` 可附鍛造原始碼） |
| `POST /api/route-tools` | BM25 Top-K 意圖路由 |
| `GET /api/grants` · `POST /api/grants/{id}/approve` \| `/deny` | 能力授權 |
| `GET /api/audit` | 近期審計記錄（`?limit=N`） |
| `GET /api/config` | 生效中的設定 |

---

## 上游 MCP 伺服器

任何第三方 `stdio` MCP 伺服器都能併入同一個閘道。加進 `config.toml` 後，其工具會以 `<name>.<tool>` 命名空間出現，上游的 `notifications/tools/list_changed` 事件也會自動轉發。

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

模型也能在對話中用 `propose_capability` 提議掛載——在你批准之前它完全不會生效。見[能力授權](#能力授權)。

---

## BM25 意圖路由

當 daemon 提供 30 個以上的工具時，把每個 schema 都塞進對話會吃掉大量上下文。在 **Settings** 開啟 **BM25 intent routing**（或直接呼叫 `POST /api/route-tools`），Anima 會拿你當前的草稿對工具目錄評分，只注入 Top-K 最相關的工具，外加釘住的核心工具（`read_file`、`edit_file`、`propose_capability`）。

它是教科書式的 Okapi BM25（`k1=1.5`、`b=0.75`），對每個工具合成一篇文件，權重為**工具名 ×3、參數名 ×2、描述 ×1**。分詞器把 ASCII 識別字按 `_`、`-`、`.` 與 camelCase 切開（所以 `search_code` 會產生 `search_code`、`search`、`code`），並對 CJK 發出單字與二元組。

```
查詢 "delete a file" → delete_file 6.571 · write_file 2.074 · move_file 2.006
```

> [!NOTE]
> BM25 是純詞彙比對。內建工具的描述是英文寫的，因此**以其他語言查詢時所有工具都是 0.0 分**，Top-K 會退化成字母順序。在你的工具目錄帶上該語言的描述之前，請關閉路由，或以英文提問。

---

## 工具鍛造（Tool Forge）

當模型需要一個不存在的能力時，它會呼叫 `forge_tool`，新工具在同一輪對話內即刻可用——無需重啟。你也可以手動放入工具；監看器約 150ms 內就會察覺變更。

```bash
cp examples/tools/*.toml examples/tools/*.py ~/.anima/tools/
chmod +x ~/.anima/tools/*.py
```

**[入門鍛造包](examples/tools/README.md)** 附帶 `git_brief`、`sqlite_query`（唯讀）、`http_fetch_json`、`port_check` 與 `sys_info`。

**執行期契約。** 參數以 JSON 經 `stdin` 傳入，環境變數帶有 `ANIMA_TOOL_NAME` 與 `ANIMA_TOOLS_DIR`。腳本寫到 `stdout` 的內容成為 MCP 結果；非零結束碼則轉為帶 `stderr` 的錯誤。允許的執行期為 `python3`、`python`、`bash`、`sh`、`pwsh`、`powershell`。

若你把某個 manifest 改成無效狀態，系統會記錄警告並**保留前一個有效版本**，所以一個筆誤不會讓正常工具下線。

### 能力授權

`propose_capability` 讓模型可以請求它目前沒有的權限——新的工作區根目錄、上游伺服器或鍛造工具。該請求會以 **10 分鐘 TTL 儲存，且在你點擊側邊欄卡片上的 Authorize & Activate 之前完全不起作用**。批准後，daemon 會持久化變更、即時更新沙箱或上游、寫入日誌，並把新工具推送給所有已連線的用戶端。

<details>
<summary>完整授權時序</summary>

```mermaid
sequenceDiagram
    autonumber
    participant LLM as "Web Chat AI"
    participant Ext as "Anima Bridge"
    participant User as "你"
    participant Daemon as "anima (:3006)"

    LLM->>Ext: "<anima_call name='propose_capability'>"
    Ext->>Daemon: JSON-RPC tools/call
    Daemon->>Daemon: 驗證並儲存 PendingGrant（10 分鐘 TTL）
    Daemon-->>Ext: 推送 "notifications/anima/grant_requested"
    Ext-->>User: 閃動的 "Auth" 徽章 + 授權卡片
    User->>Ext: 點擊 "Authorize & Activate"
    Ext->>Daemon: "POST /api/grants/{id}/approve"
    Daemon->>Daemon: 持久化設定、更新沙箱/上游、寫審計日誌
    Daemon-->>Ext: 推送 "notifications/tools/list_changed"
    Ext-->>LLM: 插入 "<anima_result>" 列出已解鎖內容
    LLM->>Ext: 立刻使用新能力
```

</details>

---

## 安全模型

Anima 是為開發者工作站上的自主運作而設計的。它實際提供的保證：

| 層級 | 保證 |
| --- | --- |
| **網路** | 僅綁定 `127.0.0.1`。區域網路上任何裝置都碰不到。 |
| **Origin 與 Token** | 只接受無 `Origin` 的 CLI 用戶端、`chrome-extension://`、`moz-extension://`、`localhost`、`127.0.0.1` 以及你的 `allowed_origins`，其餘一律 `403`。設定 `auth_token` 後，所有端點額外要求 `Authorization: Bearer <token>` 或 `?token=`。 |
| **檔案系統** | 讀取時穿透符號連結做正規化；寫入時對最深的既存祖先正規化並拒絕其餘路徑中的 `..`，因此符號連結與路徑穿越都逃不出 `allowed_roots`。 |
| **刪除** | 預設進系統回收筒。永久刪除同時需要 `permanent: true` 與 `allow_permanent_delete`。allowed root 本身永遠不可刪。 |
| **行程** | 逾時的指令在任何平台上都會連同整棵行程樹一起終止。 |
| **能力** | 對話中提議的擴權在人類批准前完全惰性，並於 10 分鐘後過期。 |
| **審計** | 每次工具呼叫與授權狀態變更都會追加到 `~/.anima/logs/audit.jsonl`，可用 `anima logs` 或 `GET /api/audit` 查閱。 |

> [!WARNING]
> **請認清邊界在哪。** `allowed_roots` 由 daemon 強制執行，是真實邊界。審批閘門由擴充功能執行，攔的是**模型**，不是你機器上的其他軟體。`blocked_command_patterns` 是防手滑，不是沙箱。若這台機器上會執行不可信程式碼，請設定 `auth_token`。

---

## 架構

### 系統總覽圖

```mermaid
flowchart LR
    subgraph Browser["1. 瀏覽器 — Anima Bridge (Shadow DOM, MV3)"]
        DOM["解耦站點註冊表 (15 站)\n主力實機驗證: Gemini · AI Studio (Chat + /apps) · ChatGPT · Arena\n標準: Claude · DeepSeek · Grok · Kimi +7"]
        UI["淺/深色 Shadow DOM UI + Inline Chip\n工具 · 全自動 · 倒數 · 授權卡 · .txt 附件"]
        Clients["WS (mcp-v1) 與 SSE 用戶端\n設定即時同步 · MV3 Alarms 保活"]
        DOM <--> UI <--> Clients
    end

    subgraph Gateway["2. 回環閘道 — 127.0.0.1:3006"]
        WS["WS /ws, /message\n全雙工 mcp-v1"]
        SSE["SSE /sse + POST /message\n非同步 202 派發"]
        API["HTTP 旁路 API\n/api/tools · route-tools · grants · audit · config"]
        Guard["安全守衛\nOrigin 允許清單 + Bearer / ?token="]
    end

    subgraph Daemon["3. 執行層 — anima (單一 Rust 執行檔)"]
        RPC["McpDispatcher\nJSON-RPC 2.0"]
        Registry["三層登錄表 (RwLock)\n內建 · 鍛造 · 上游 + 150ms 監看器"]
        Router["BM25 意圖路由\nASCII + CJK 分詞"]
        Sandbox["PathSandbox + CommandGuard\ncanonicalize + 正則黑名單"]
        GrantsAudit["GrantManager + AuditLogger\n兩階段審批 + audit.jsonl"]
        Core["13 個內建工具\n原子 FS · 回收筒 · search_code · exec_command"]
        Forge["工具鍛造執行期\ntools/*.toml + stdin/stdout"]
        Upstreams["上游 Stdio 多工器\n[[upstreams]] 子行程 MCP"]

        RPC --> Registry
        RPC --> Core
        RPC --> Forge
        RPC --> Upstreams
        Core --> Sandbox
        Core --> GrantsAudit
        Forge -->|原子 rename| Registry
        Upstreams -->|命名空間與 list_changed| Registry
        GrantsAudit -->|即時 add_root / mount / forge| Registry
        Registry --> Router
        Registry -->|廣播 ToolsChanged| WS
        Registry -->|廣播 ToolsChanged| SSE
        GrantsAudit -->|廣播 GrantEvent| WS
        GrantsAudit -->|廣播 GrantEvent| SSE
    end

    Clients <--> WS
    Clients <--> SSE
    Clients --> API
    WS --> Guard --> RPC
    SSE --> Guard
    API --> Guard
```

### 端到端完整呼叫時序

```mermaid
sequenceDiagram
    autonumber
    participant User as "使用者 / 輸入框"
    participant Bridge as "Anima Bridge (Content + SW)"
    participant Chat as "網頁 AI 模型"
    participant Daemon as "anima Daemon (:3006)"

    User->>Bridge: 點擊「Insert Tools」或 ⚡ MCP 晶片
    Bridge->>User: 插入帶 ```xml 圍欄的 <anima_call> 說明
    User->>Chat: 送出提問
    Chat-->>Bridge: 串流輸出 ```xml <anima_call>
    Bridge->>Bridge: Live DOM 掃描（剔除思考塊）+ 300ms 防抖 + JSON 空白清理
    alt JSON 參數格式錯誤
        Bridge->>User: 回填並自動送出 <anima_result status="error"> 糾錯提示
    else 合法呼叫
        Bridge->>Bridge: 審批閘門（Manual / Countdown / Instant / Full Auto + 煞車）
        Bridge->>Daemon: JSON-RPC tools/call (WS mcp-v1 或 SSE)
        Daemon->>Daemon: PathSandbox / CommandGuard 驗證 + 執行 + 寫入 audit.jsonl
        Daemon-->>Bridge: ToolResult
        Bridge->>User: 序列化回填（超長轉 .txt）+ NBSP 正規化自動送出
        User->>Chat: 自動提交 <anima_result> 繼續下一輪
    end
```

### 倉庫與模組結構

| 路徑 | 職責 |
| --- | --- |
| `daemon/src/main.rs`, `service.rs`, `process.rs` | CLI（`init`、`start`、`status`、`stop`、`restart`、`doctor`、`tools`、`logs`、`service`）、PID 健康探測、系統開機服務範本 |
| `daemon/src/mcp/` | Axum HTTP 旁路、`WS /ws`（`mcp-v1`）、`SSE /sse` + `POST /message`、JSON-RPC 2.0 派發、Origin 與 Bearer 守衛 |
| `daemon/src/registry/` | 三層工具登錄表（`RwLock`）、150ms 鍛造監看器、Okapi BM25 意圖路由 |
| `daemon/src/tools/`, `sandbox.rs`, `grants.rs`, `audit.rs` | 13 個內建工具、`PathSandbox` + `CommandGuard`、兩階段 `propose_capability` 授權、JSONL 審計日誌 |
| `daemon/src/upstream/` | 子行程 `stdio` MCP 多工器與 `list_changed` 轉發 |
| `extension/src/background/` & `extension/src/mcp/` | MV3 Service Worker、WS/SSE 用戶端、保活鬧鐘、`ANIMA_STATE_UPDATED` / `ANIMA_SETTINGS_UPDATED` 廣播 |
| `extension/src/content/adapters/` | 15 站點解耦轉接器（`gemini.ts`、`aistudio.ts`、`chatgpt.ts`、`arena.ts`、宣告式 `base.ts` 與 `domUtils.ts`） |
| `extension/src/content/ui/` & `extension/src/popup/` | 淺/深色 Shadow-DOM 抽屜、快捷晶片、工具列彈窗與透明底向量/PNG 圖示 |
| `extension/src/shared/` | `promptBuilder.ts`、`callParser.ts`、`approvalPlan.ts`、`batchExecutor.ts`、`autoRounds.ts`、`settings.ts`、`i18n.ts` |

<details>
<summary>Daemon ↔ 擴充功能契約</summary>

| 通道 | 用途 | 契約 |
| --- | --- | --- |
| **`WS /ws`（`mcp-v1`）與 `SSE /sse`** | 雙向 JSON-RPC 2.0 與即時推送 | `initialize`（`listChanged: true`）、`tools/list`、`tools/call`、`ping`，以及伺服器推送的 `notifications/tools/list_changed`、`notifications/anima/grant_requested`、`notifications/anima/grant_resolved` |
| **HTTP 旁路** | 快照、路由、授權、審計 | `GET /api/tools`、`POST /api/route-tools`、`GET /api/grants`、`POST /api/grants/{id}/approve\|deny`、`GET /api/audit`、`GET /api/config` |
| **MV3 執行期匯流排** | Service Worker ↔ Content Script / 彈窗 | `ANIMA_GET_STATE`、`ANIMA_CALL_TOOL`、`ANIMA_APPROVE_GRANT`、`ANIMA_DENY_GRANT`、`ANIMA_GET_AUDIT`、`ANIMA_ROUTE_TOOLS`、`ANIMA_GET_SETTINGS`、`ANIMA_SAVE_SETTINGS`，以及 `ANIMA_STATE_UPDATED`、`ANIMA_SETTINGS_UPDATED` 廣播 |

</details>

**站點轉接器。** Gemini 與 AI Studio 有專屬轉接器：語系無關的 Material 圖示辨識、摺疊思考區塊剝離、`/apps` 上的 Monaco 編輯器保護，以及跨首輪 URL 遷移（`/app` → `/app/<id>`、`/prompts/new_chat` → `/prompts/<id>`）的輪次追蹤。其餘十二站是共用轉接器之上的宣告式規格，每個僅 14–28 行。

**大型結果。** 輸出達到 12,000 字元以上時，會透過 `DataTransfer` / 拖放區注入轉為 `.txt` 附件，並在輸入框留下簡短的 `<anima_result_attachment>` 指標。閾值可調。

---

## 疑難排解

| 症狀 | 檢查什麼 |
| --- | --- |
| **圓點一直是灰的，擴充功能顯示斷線** | daemon 起來了嗎？`curl http://127.0.0.1:3006/health`。若你設了 `auth_token`，**Settings → Auth Token** 必須填入同一個值。 |
| **出現「path escapes allowed_roots」** | 執行 `anima doctor`。啟動時不存在的 root 會被記錄警告後丟棄。重新執行 `anima init --force --root <DIR>`，或讓模型用 `propose_capability` 提議 `add_root`。 |
| **偵測到工具呼叫卻沒反應** | 打開 **Activity** 分頁——它們多半在等待審批。想讓它們自動進行，切換到 Countdown 模式。 |
| **重載擴充功能後毫無動靜** | 重新整理對話分頁一次，或點工具列彈窗裡的 **Reconnect**。 |
| **自動送出從不觸發** | 這是刻意設計：只有在輸入框**為空**時才會送出，已有草稿會留給你檢查。 |
| **BM25 回傳不相關的工具** | 你是不是在用工具描述沒有涵蓋的語言提問？見[上面的說明](#bm25-意圖路由)。 |
| **某個鍛造工具不見了** | 無效的 `.toml` 會保留前一版並記錄警告。用 `RUST_LOG=debug anima start` 查看。 |

---

## 開發

### 從原始碼編譯

```bash
# Daemon → ./target/release/anima（Windows：.\target\release\anima.exe）
cd daemon && cargo build --release --locked

# 擴充功能 → dist/（Chrome、Edge、Brave、Arc）與 dist-firefox/（Firefox）
cd ../extension && pnpm install --frozen-lockfile && pnpm build
```

### 開發時如何迭代擴充功能

> [!IMPORTANT]
> 開發時請用**載入未封裝項目**載入 `extension/dist/`，**不要**載入解壓後的發布 zip。發布 zip 是凍結快照，內容永遠不變——所以你按多少次 ↻ 重新載入都還是那份舊構建，`chrome://extensions/` 顯示的版本也永遠不動。`dist/` 才是即時構建產物，每次 `pnpm build` 之後按一下 ↻ 就生效。

```bash
cd extension && pnpm build          # 就地改寫 dist/
# 然後到 chrome://extensions/ 在 Anima Bridge 卡片上按 ↻
```

`pnpm build` 只清空 `dist/` 的內容，不會刪掉目錄本身——否則 Chrome 已載入的資料夾會在構建過程中消失，導致擴充功能被停用並報 *"manifest file is missing or unreadable"*。

**Settings → 版本** 可以確認實際跑的是哪一版。若那裡顯示的擴充功能版本與你剛構建的不符，代表 Chrome 還在跑舊的那份——最常見的原因就是載入了解壓的發布資料夾而不是 `dist/`。移除那一項，改載入 `extension/dist/` 即可。

### 驗證

CI 在三系統矩陣（**Ubuntu · macOS · Windows**）上執行：格式檢查、在每個系統上以 `-D warnings` 執行 Clippy、Rust 測試套件、擴充功能的審計/型別檢查/測試/建置，以及完整的跨棧 E2E。本機重現：

```bash
cd daemon
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                                   # 22 個測試
cargo build --release

cd ../extension
pnpm audit --audit-level=moderate
pnpm type-check
pnpm test                                    # 63 個測試
pnpm build

cd .. && node scripts/verify-e2e.mjs         # 9 項跨棧實地檢查
```

Clippy 之所以要在三個系統上跑，是因為 `cfg(windows)` 分支與測試專屬目標在別處根本不會被編譯。若你已安裝對應 target，不靠 CI 也能在本機覆蓋：

```bash
cargo clippy --all-targets --target x86_64-pc-windows-msvc  -- -D warnings
cargo clippy --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
```

---

## 橫向對比

| 維度 | `MCP-SuperAssistant` | `MCP-SuperAssistant-G` | **Anima** |
| --- | --- | --- | --- |
| **本地執行期** | Node.js proxy + 獨立的 filesystem/shell MCP | Node.js proxy + 外部 MCP | **單一靜態 Rust 執行檔**，零執行期依賴 |
| **擴充功能** | 原創 MV3 橋接 | 強化多輪的 MV3 分支 | **Shadow-DOM React MV3**，8 個直接 npm 依賴、0 漏洞 |
| **傳輸** | SSE / WebSocket | SSE / WS + 精簡指令 | **WS（`mcp-v1`）+ SSE 備援 + HTTP 旁路 + MV3 alarms 保活** |
| **內建工具** | 委派給外部 MCP | 委派給外部 MCP | **13 個原生**：原子 FS、行切片讀取、`dry_run` 編輯、回收筒、`.gitignore` 感知搜尋、行程組 `exec_command` |
| **熱重載** | 重啟 / 手動刷新 | 自動啟用新發現的工具 | **150ms 監看器 + 工具鍛造 + 即時 `list_changed`** |
| **能力擴展** | 不支援 | 不支援 | **兩階段 `propose_capability`**，一鍵授權，免重啟 |
| **上游聚合** | 外部 proxy | 外部 proxy | **內建 Rust stdio 多工器 + BM25 Top-K 路由** |
| **審批體驗** | 逐次解析與插入 | 大型附件 + 多輪體驗 | **三模式閘門（Manual / 可取消 Countdown / Instant）+ 風險階梯 + JSONL 審計日誌** |

---

## 靈感與致謝

`anima` daemon 與 `Anima Bridge` 擴充功能皆為 MIT 授權下從零實作，但其架構與工作流深受兩個開創性專案啟發：

- **[MCP-SuperAssistant](https://github.com/srbhptl39/MCP-SuperAssistant)**（作者 `srbhptl39`）—— 開創了「瀏覽器擴充功能橋接本地 MCP」這一範式，以及回環 `SSE` / `WebSocket`（`mcp-v1`）的傳輸約定。
- **[MCP-SuperAssistant-G](https://github.com/andrewngcanton-gif/MCP-SuperAssistant-G)**（作者 `andrewngcanton-gif`）—— 啟發了多輪對話體驗、精簡指令裁剪、新發現工具的預設自動啟用，以及打磨過的 Gemini / AI Studio 工作流。

---

## 授權

**[MIT](LICENSE)** &copy; 2026 [tianrking](mailto:tian.r.king@gmail.com)

---

## 社群與交流

本專案同步分享並感謝 **[LINUX DO](https://linux.do)** 社群的支持與交流，歡迎各位佬友回饋建議與參與貢獻。

---
