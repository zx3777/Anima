/**
 * UI translations for the Bridge.
 *
 * English is the key source: every other locale is a `Partial` of it, so a
 * missing or newly added string falls back to English rather than rendering a
 * blank label, and `tsc` rejects a key that does not exist in English.
 */

export const LOCALES = ['en', 'zh-TW', 'zh-CN', 'es'] as const;
export type Locale = (typeof LOCALES)[number];

/** What the user picked. `auto` follows the browser UI language. */
export type LanguagePreference = Locale | 'auto';

export const LANGUAGE_OPTIONS: Array<{ value: LanguagePreference; label: string }> = [
  { value: 'auto', label: 'Auto (browser language)' },
  { value: 'en', label: 'English' },
  { value: 'zh-TW', label: '繁體中文' },
  { value: 'zh-CN', label: '简体中文' },
  { value: 'es', label: 'Español' },
];

const en = {
  // Header, tabs, floating pill
  brand: 'Anima Bridge',
  pill: 'Anima',
  hide: 'Hide',
  tabTools: 'Tools',
  tabActivity: 'Activity',
  tabSnapshots: 'Snapshots',
  tabSettings: 'Settings',
  authBadge: 'Auth',

  // Tools tab
  searchPlaceholder: 'Search tools...',
  refresh: 'Refresh',
  all: 'All',
  none: 'None',
  enabledCount: 'Enabled',
  forgedCount: 'Forged',
  upstreamCount: 'Upstream',
  groupForged: 'Forged Tools',
  groupUpstream: 'Upstream MCP',
  groupBuiltin: 'Built-in P0',

  // Activity tab
  rescanLatest: 'Re-scan Latest Reply',
  daemonAudit: 'Daemon Audit',
  hideDaemonAudit: 'Hide Daemon Audit',
  recentDaemonAudit: 'Recent Daemon Audit',
  noAuditRecords: 'No audit records yet.',
  awaitingApproval: 'Awaiting Approval',
  highRisk: 'high-risk',
  approveAndRun: 'Approve & Run',
  approveAndAutoAllow: 'Approve & Enable Full Auto',
  deny: 'Deny',
  noToolCalls: 'No tool calls recorded in this conversation yet. Click “Insert Tools” below to equip the model.',

  // Settings tab
  transport: 'Transport',
  transportWs: 'WebSocket (ws://127.0.0.1:3006/ws)',
  transportSse: 'SSE (http://127.0.0.1:3006/sse)',
  endpointUri: 'Daemon Endpoint URI',
  authToken: 'Auth Token (optional)',
  authTokenPlaceholder: 'Matches server.auth_token',
  language: 'Language',
  theme: 'Theme',
  themeLight: 'Light (soft & airy)',
  themeDark: 'Dark',
  themeAuto: 'Auto (follow system)',
  approvalMode: 'Approval mode',
  modeManual: 'Manual — click Approve & Run for every call',
  modeCountdown: 'Countdown — auto-run unless cancelled',
  modeInstant: 'Instant — run immediately, no undo',
  countdownMs: 'Countdown before auto-run (ms)',
  highRiskCountdownMs: 'Countdown for exec / delete / forge (ms)',
  skipReadOnly: 'Skip countdown for read-only tools',
  requireHighRisk: 'Require approval for exec / delete / forge',
  autoInsert: 'Auto-insert <anima_result> into chat',
  autoSend: 'Auto-send after result insertion',
  showInlineChip: 'Show inline composer chip (⚡ MCP)',
  autoAttachLarge: 'Auto-attach large results as .txt file',
  attachmentThreshold: 'Attachment threshold (chars)',
  deferLargeUpstreams: 'Defer large upstream MCP servers (>15 tools, expand via search_tools)',
  enableProjectRules: 'Auto-load project rule files (case-insensitive)',
  projectRulesMatched: 'Matched',
  projectRulesNone: 'No selected rule file found in workspace root',
  sessionSaveProgress: 'Save Progress',
  sessionSummarize: 'Summarize Chat',
  sessionResume: 'Resume',
  sessionPromptSaveProgress:
    'Summarize the key milestone or decisions just completed in this conversation as concise Markdown bullets and call save_session with {"mode": "progress", "title": "...", "content": "..."}.',
  sessionPromptSummarize:
    'First call load_session with {"target": "progress"} to retrieve all mid-session checkpoints saved earlier, then combine them with the rest of this conversation into one concise, deduplicated final handoff summary (goal, completed changes, key findings/pitfalls, next steps) and save it via save_session with {"mode": "summary", "title": "...", "content": "..."}.',
  sessionPromptSummarizeDirect:
    'Summarize this conversation into one concise final handoff summary (goal, completed changes, key findings/pitfalls, next steps) and save it via save_session with {"mode": "summary", "title": "...", "content": "..."}.',
  sessionPromptResume:
    'Call load_session with {"target": "summary"} to read the saved final session summary for this workspace, briefly confirm the current state and next steps, then continue the work.',
  toastSessionPromptInserted: 'Inserted session action prompt into chat input',
  bm25Routing: 'BM25 intent routing before instruction insert',
  bm25TopK: 'BM25 Top-K tools',
  snapshotsEnabledToggle: 'Enable file snapshots (saved to config.toml)',
  execSnapshotsToggle: 'Snapshot exec_command changes (Git / shadow-git)',
  snapshotsConfigDisconnected: 'Connect to daemon to toggle snapshot settings',
  toastSnapshotConfigSaved: 'Snapshot setting saved to config.toml.',
  toastSnapshotConfigFailed: 'Failed to save snapshot setting: {error}',
  customInstructionsLabel: 'Custom Rules / System Prompt (optional)',
  customInstructionsPlaceholder: 'Paste your safety rules or coding conventions here. Leave empty to disable.',
  customInstructionsEveryLabel: 'Auto-remind every N tool rounds (0 = initial Insert Tools only)',
  insertCustomRules: 'Insert Rules',
  toastCustomRulesInserted: 'Inserted custom rules into input box.',
  toastCustomRulesEmpty: 'Custom rules are empty — add them in Settings first.',
  saveReconnect: 'Save & Reconnect',
  disconnect: 'Disconnect',

  // Footer
  insertTools: 'Insert Tools',
  reconnect: 'Reconnect',

  // Versions
  versionBridge: 'Bridge',
  versionDaemon: 'Daemon',
  versionUnknown: 'not connected',
  versionMismatch:
    'Bridge v{bridge} and daemon v{daemon} are different releases. Reload the extension, or run `anima restart` after updating.',
  versionsTitle: 'Versions',
  versionsInSync: 'Extension and daemon are on the same release.',
  versionsDisconnected: 'Connect to the daemon to see its version.',
  versionsReloadHint:
    'Reload at chrome://extensions/ (↻) to pick up a new extension build, and run `anima restart` to pick up a new daemon.',

  // Autonomous-loop guard
  maxAutoRounds: 'Pause automation after N consecutive auto-runs',
  maxAutoRoundsHint: '0 disables the brake and lets the loop run without limit.',
  autoRunsPausedTitle: 'Automation paused',
  autoRunsPausedBody:
    'Reached {limit} automatic rounds in a row without you stepping in. Tool calls now wait for approval again.',
  resumeAutomation: 'Resume automation',
  autoRoundsBadge: 'auto {used}/{limit}',

  // Full Auto preset & high-risk guard hint
  fullAutoTitle: 'Full Auto Mode',
  fullAutoActive: 'Active — runs all tools (including exec/delete/forge), inserts results, and sends automatically.',
  fullAutoDesc: 'One click to turn on Instant execution, allow high-risk tools (exec/delete/forge), auto-insert, and auto-send.',
  fullAutoEnable: 'Enable Full Auto',
  fullAutoDisable: 'Switch to Guided Countdown',
  highRiskStillBlockedHint:
    'High-risk tools (exec_command, delete_file, forge_tool, unforge_tool) still require manual approval while the guard below is checked.',
  disableHighRiskGuard: 'Allow high-risk tools automatically',


  // Snapshots tab
  snapshotsFilterPlaceholder: 'Filter by file path...',
  snapshotsClear: 'Clear',
  snapshotsEmpty: 'No file snapshots yet. Edits via write_file, edit_file, move_file, and delete_file are captured automatically.',
  snapshotDiffChange: 'This edit',
  snapshotDiffCurrent: 'If restored',
  snapshotDiffWrap: 'Wrap',
  snapshotTurnLabel: 'Round {round}',
  snapshotTurnUnnumbered: 'Reply batch',
  snapshotTurnFiles: '{count} file(s)',
  snapshotLocateTurn: 'Locate',
  snapshotRestoreTurn: 'Restore round',
  snapshotConfirmRestoreTurn: 'Restore all {count} file(s) from this round?',
  snapshotShowMore: 'Show more ({shown}/{total} rounds · {items} snapshots)',
  toastTurnRestored: 'Restored {count} file(s) from round.',
  toastTurnRestoredPartial: 'Restored {count} file(s) ({failed} failed).',
  snapshotViewDiff: 'Diff',
  snapshotHideDiff: 'Hide diff',
  snapshotRestore: 'Restore',
  snapshotConfirmRestore: 'Confirm restore?',
  snapshotConfirmYes: 'Restore now',
  snapshotCancel: 'Cancel',
  snapshotRestoring: 'Restoring...',
  snapshotCreated: 'created',
  snapshotNoDiff: '(no differences)',
  snapshotUnavailable: 'Diff unavailable',
  toastSnapshotRestored: 'File restored (backup snapshot: {backup})',
  toastSnapshotRestoredSimple: 'File restored.',
  toastSnapshotRestoreFailed: 'Restore failed: {error}',
  toastSnapshotsCleared: 'Snapshots cleared.',

  // Toasts
  toastSaved: 'Saved & reconnecting...',
  toastAutoSendSkipped: 'Auto-send skipped. The result was inserted into the composer.',
  toastResultLeft: 'Result left in the composer. Review it before sending.',
  toastInsertFailed: 'Could not insert tool result. Open Activity to see it.',
  toastCapabilityAuthorized: 'Capability authorized & activated',
  toastCapabilityDenied: 'Capability request denied',
  toastAutomationPaused: 'Automation paused after {limit} auto-runs. Approve to continue.',
  toastAutomationResumed: 'Automation resumed.',
  toastFullAutoEnabled: 'Full Auto enabled — running automatically now.',
  toastFullAutoDisabled: 'Switched to Countdown with high-risk confirmation.',
  toastParseErrorSent: 'Detected invalid tool call JSON — sent format correction prompt.',
};

/** Every translatable string, keyed by id. */
export type Messages = typeof en;
export type MessageKey = keyof Messages;

const zhTW: Partial<Messages> = {
  brand: 'Anima Bridge',
  hide: '收起',
  tabTools: '工具',
  tabActivity: '活動',
  tabSnapshots: '快照',
  tabSettings: '設定',
  authBadge: '待授權',

  searchPlaceholder: '搜尋工具…',
  refresh: '重新整理',
  all: '全選',
  none: '全不選',
  enabledCount: '已啟用',
  forgedCount: '鍛造',
  upstreamCount: '上游',
  groupForged: '鍛造工具',
  groupUpstream: '上游 MCP',
  groupBuiltin: '內建 P0',

  rescanLatest: '重新掃描最新回覆',
  daemonAudit: 'Daemon 審計',
  hideDaemonAudit: '隱藏 Daemon 審計',
  recentDaemonAudit: '近期 Daemon 審計',
  noAuditRecords: '尚無審計紀錄。',
  awaitingApproval: '等待審批',
  highRisk: '高風險',
  approveAndRun: '批准並執行',
  approveAndAutoAllow: '批准並開啟全自動',
  deny: '拒絕',
  noToolCalls: '這個對話還沒有工具呼叫紀錄。點下方的「Insert Tools」把工具交給模型。',

  transport: '傳輸方式',
  endpointUri: 'Daemon 端點 URI',
  authToken: '驗證權杖（選填）',
  authTokenPlaceholder: '需與 server.auth_token 相同',
  language: '語言',
  theme: '外觀主題',
  themeLight: '淺色（清淡預設）',
  themeDark: '深色',
  themeAuto: '跟隨系統',
  approvalMode: '審批模式',
  modeManual: '手動 — 每次呼叫都要按「批准並執行」',
  modeCountdown: '倒數 — 未取消就自動執行',
  modeInstant: '立即 — 偵測到就執行，無法反悔',
  countdownMs: '自動執行前的倒數（毫秒）',
  highRiskCountdownMs: 'exec / delete / forge 的倒數（毫秒）',
  skipReadOnly: '唯讀工具跳過倒數',
  requireHighRisk: 'exec / delete / forge 一律需要審批',
  autoInsert: '自動把 <anima_result> 插入對話',
  autoSend: '插入結果後自動送出',
  showInlineChip: '在輸入框顯示快捷晶片（⚡ MCP）',
  autoAttachLarge: '超長結果自動轉成 .txt 附件',
  attachmentThreshold: '附件門檻（字元數）',
  deferLargeUpstreams: '延遲載入大型上游 MCP（>15 工具時透過 search_tools 按需展開）',
  enableProjectRules: '自動讀取專案規則檔（不分大小寫）',
  projectRulesMatched: '已匹配',
  projectRulesNone: '目前工作區根目錄未找到所選規則檔',
  sessionSaveProgress: '存進度',
  sessionSummarize: '總結會話',
  sessionResume: '續接',
  sessionPromptSaveProgress:
    '請把目前階段剛完成的關鍵進展、改動與結論濃縮成精簡 Markdown 條目，呼叫 save_session（mode="progress"）追加保存。',
  sessionPromptSummarize:
    '請先呼叫 load_session（target="progress"）讀取本會話已保存的所有階段進度，再結合目前對話上下文合併去重，整理成一份精煉的最終交接總結（目標、已完成改動、關鍵結論/坑點、下一步待辦），呼叫 save_session（mode="summary"）保存。',
  sessionPromptSummarizeDirect:
    '請結合目前對話上下文整理成一份精煉的最終交接總結（目標、已完成改動、關鍵結論/坑點、下一步待辦），呼叫 save_session（mode="summary"）保存。',
  sessionPromptResume:
    '請呼叫 load_session（target="summary"）讀取本工作區上次保存的最終會話總結，簡要確認目前進度與下一步後繼續推進。',
  toastSessionPromptInserted: '已插入會話操作指令到輸入框',
  bm25Routing: '插入說明前先做 BM25 意圖路由',
  bm25TopK: 'BM25 Top-K 工具數',
  snapshotsEnabledToggle: '啟用檔案快照（永久寫入 config.toml）',
  execSnapshotsToggle: '啟用命令列快照（Git / 影子快取）',
  snapshotsConfigDisconnected: '連線至本地守護行程後可切換快照開關',
  toastSnapshotConfigSaved: '快照開關已儲存至 config.toml。',
  toastSnapshotConfigFailed: '儲存快照開關失敗：{error}',
  customInstructionsLabel: '自訂規則 / 提示詞（選填）',
  customInstructionsPlaceholder: '貼上你的安全規範或編碼要求。留空則不注入任何標籤。',
  customInstructionsEveryLabel: '每隔幾輪工具回覆自動附帶提醒（0 = 僅首次插入工具時發送）',
  insertCustomRules: '插入規則',
  toastCustomRulesInserted: '已將自訂規則插入輸入框。',
  toastCustomRulesEmpty: '尚未填寫自訂規則，請先在「設定」中新增。',
  saveReconnect: '儲存並重新連線',
  disconnect: '中斷連線',

  insertTools: '插入工具',
  reconnect: '重新連線',

  versionBridge: '擴充功能',
  versionDaemon: 'Daemon',
  versionUnknown: '未連線',
  versionMismatch:
    '擴充功能 v{bridge} 與 daemon v{daemon} 版本不一致。請重新載入擴充功能，或更新後執行 `anima restart`。',
  versionsTitle: '版本',
  versionsInSync: '擴充功能與 daemon 版本一致。',
  versionsDisconnected: '連上 daemon 後才會顯示它的版本。',
  versionsReloadHint:
    '擴充功能有新構建時，到 chrome://extensions/ 按 ↻ 重新載入；daemon 有新版時執行 `anima restart`。',

  maxAutoRounds: '連續自動執行幾輪後暫停',
  maxAutoRoundsHint: '設為 0 代表取消煞車，讓循環無限制執行。',
  autoRunsPausedTitle: '自動化已暫停',
  autoRunsPausedBody: '已連續自動執行 {limit} 輪而你都沒有介入。工具呼叫現在重新需要審批。',
  resumeAutomation: '恢復自動化',
  autoRoundsBadge: '自動 {used}/{limit}',

  fullAutoTitle: '全自動模式',
  fullAutoActive: '已啟用 — 所有工具（含 exec/delete/forge）偵測後立即執行、插入結果並自動送出。',
  fullAutoDesc: '一鍵開啟「立即執行 + 允許高風險工具（exec/delete/forge）+ 自動插入 + 自動送出」。',
  fullAutoEnable: '一鍵開啟全自動',
  fullAutoDisable: '切換回倒數確認',
  highRiskStillBlockedHint:
    '下方「高風險工具一律需要審批」仍處於勾選狀態，因此 exec_command、delete_file、forge_tool、unforge_tool 仍會停在手動批准。',
  disableHighRiskGuard: '允許高風險工具自動執行',

  snapshotsFilterPlaceholder: '依檔案路徑篩選…',
  snapshotsClear: '清空',
  snapshotsEmpty: '尚無檔案快照。透過 write_file、edit_file、batch_edit、move_file 與 delete_file 修改檔案時會自動建立快照。',
  snapshotDiffChange: '本次改動',
  snapshotDiffCurrent: '回退預覽',
  snapshotDiffWrap: '換行',
  snapshotTurnLabel: '第 {round} 輪',
  snapshotTurnUnnumbered: '同輪改動',
  snapshotTurnFiles: '{count} 個檔案',
  snapshotLocateTurn: '定位',
  snapshotRestoreTurn: '整輪回退',
  snapshotConfirmRestoreTurn: '確定將本輪改動的 {count} 個檔案全部回退？',
  snapshotShowMore: '顯示更多（已顯示 {shown}/{total} 輪 · 共 {items} 條）',
  toastTurnRestored: '已整輪回退 {count} 個檔案。',
  toastTurnRestoredPartial: '已回退 {count} 個檔案（{failed} 個失敗）。',
  snapshotViewDiff: '檢視 Diff',
  snapshotHideDiff: '收合 Diff',
  snapshotRestore: '回退',
  snapshotConfirmRestore: '確定回退到此變更前？',
  snapshotConfirmYes: '確認回退',
  snapshotCancel: '取消',
  snapshotRestoring: '回退中…',
  snapshotCreated: '新建',
  snapshotNoDiff: '（無差異）',
  snapshotUnavailable: '無法顯示 Diff',
  toastSnapshotRestored: '已回退檔案（已自動建立備份快照：{backup}）',
  toastSnapshotRestoredSimple: '已回退檔案。',
  toastSnapshotRestoreFailed: '回退失敗：{error}',
  toastSnapshotsCleared: '已清空快照紀錄。',
  toastSaved: '已儲存，重新連線中…',
  toastAutoSendSkipped: '已略過自動送出，結果已插入輸入框。',
  toastResultLeft: '結果留在輸入框，請確認後再送出。',
  toastInsertFailed: '無法插入工具結果，請到「活動」分頁查看。',
  toastCapabilityAuthorized: '能力已授權並啟用',
  toastCapabilityDenied: '能力請求已拒絕',
  toastAutomationPaused: '已連續自動執行 {limit} 輪，自動化暫停。批准後繼續。',
  toastAutomationResumed: '自動化已恢復。',
  toastFullAutoEnabled: '已開啟全自動模式，待執行的呼叫將自動繼續。',
  toastFullAutoDisabled: '已切換為倒數模式並啟用高風險確認。',
  toastParseErrorSent: '偵測到無效的工具呼叫 JSON，已回傳格式修正提示。',
};

const zhCN: Partial<Messages> = {
  brand: 'Anima Bridge',
  hide: '收起',
  tabTools: '工具',
  tabActivity: '活动',
  tabSnapshots: '快照',
  tabSettings: '设置',
  authBadge: '待授权',

  searchPlaceholder: '搜索工具…',
  refresh: '刷新',
  all: '全选',
  none: '全不选',
  enabledCount: '已启用',
  forgedCount: '锻造',
  upstreamCount: '上游',
  groupForged: '锻造工具',
  groupUpstream: '上游 MCP',
  groupBuiltin: '内置 P0',

  rescanLatest: '重新扫描最新回复',
  daemonAudit: 'Daemon 审计',
  hideDaemonAudit: '隐藏 Daemon 审计',
  recentDaemonAudit: '近期 Daemon 审计',
  noAuditRecords: '暂无审计记录。',
  awaitingApproval: '等待审批',
  highRisk: '高风险',
  approveAndRun: '批准并执行',
  approveAndAutoAllow: '批准并开启全自动',
  deny: '拒绝',
  noToolCalls: '本对话还没有工具调用记录。点下方的「Insert Tools」把工具交给模型。',

  transport: '传输方式',
  endpointUri: 'Daemon 端点 URI',
  authToken: '鉴权令牌（可选）',
  authTokenPlaceholder: '需与 server.auth_token 一致',
  language: '语言',
  theme: '外观主题',
  themeLight: '浅色（清淡默认）',
  themeDark: '深色',
  themeAuto: '跟随系统',
  approvalMode: '审批模式',
  modeManual: '手动 — 每次调用都要点「批准并执行」',
  modeCountdown: '倒计时 — 不取消就自动执行',
  modeInstant: '立即 — 检测到就执行，无法撤销',
  countdownMs: '自动执行前的倒计时（毫秒）',
  highRiskCountdownMs: 'exec / delete / forge 的倒计时（毫秒）',
  skipReadOnly: '只读工具跳过倒计时',
  requireHighRisk: 'exec / delete / forge 一律需要审批',
  autoInsert: '自动把 <anima_result> 插入对话',
  autoSend: '插入结果后自动发送',
  showInlineChip: '在输入框显示快捷标签（⚡ MCP）',
  autoAttachLarge: '超长结果自动转成 .txt 附件',
  attachmentThreshold: '附件阈值（字符数）',
  deferLargeUpstreams: '延迟加载大型上游 MCP（>15 工具时通过 search_tools 按需展开）',
  enableProjectRules: '自动读取项目规则文件（不区分大小写）',
  projectRulesMatched: '已匹配',
  projectRulesNone: '当前工作区根目录未找到所选规则文件',
  sessionSaveProgress: '存进度',
  sessionSummarize: '总结会话',
  sessionResume: '续接',
  sessionPromptSaveProgress:
    '请把当前阶段刚完成的关键进展、改动文件与结论浓缩成精简 Markdown 条目，调用 save_session（mode="progress"）追加保存。',
  sessionPromptSummarize:
    '请先调用 load_session（target="progress"）读取本会话已保存的所有阶段进度，再结合当前对话上下文合并去重，整理成一份精炼的最终交接总结（任务目标、已完成改动、关键结论/踩坑、下一步待办），调用 save_session（mode="summary"）保存。',
  sessionPromptSummarizeDirect:
    '请结合当前对话上下文整理成一份精炼的最终交接总结（任务目标、已完成改动、关键结论/踩坑、下一步待办），调用 save_session（mode="summary"）保存。',
  sessionPromptResume:
    '请调用 load_session（target="summary"）读取本工作区上次保存的最终会话总结，简要确认当前进度与下一步计划后继续推进。',
  toastSessionPromptInserted: '已插入会话指令到输入框',
  bm25Routing: '插入说明前先做 BM25 意图路由',
  bm25TopK: 'BM25 Top-K 工具数',
  snapshotsEnabledToggle: '启用文件快照（永久写入 config.toml）',
  execSnapshotsToggle: '启用命令行快照（Git / 影子缓存）',
  snapshotsConfigDisconnected: '连接本地守护进程后可切换快照开关',
  toastSnapshotConfigSaved: '快照开关已保存到 config.toml。',
  toastSnapshotConfigFailed: '保存快照开关失败：{error}',
  customInstructionsLabel: '自定义规则 / 提示词（可选）',
  customInstructionsPlaceholder: '粘贴你的安全规范或编码要求。留空则不附加任何标签。',
  customInstructionsEveryLabel: '每隔几轮工具回复自动附带提醒（0 = 仅首次插入工具时发送）',
  insertCustomRules: '插入规则',
  toastCustomRulesInserted: '已将自定义规则插入输入框。',
  toastCustomRulesEmpty: '尚未填写自定义规则，请先在「设置」中添加。',
  saveReconnect: '保存并重连',
  disconnect: '断开连接',

  insertTools: '插入工具',
  reconnect: '重新连接',

  versionBridge: '扩展',
  versionDaemon: 'Daemon',
  versionUnknown: '未连接',
  versionMismatch:
    '扩展 v{bridge} 与 daemon v{daemon} 版本不一致。请重新加载扩展，或更新后执行 `anima restart`。',
  versionsTitle: '版本',
  versionsInSync: '扩展与 daemon 版本一致。',
  versionsDisconnected: '连上 daemon 后才会显示它的版本。',
  versionsReloadHint:
    '扩展有新构建时，到 chrome://extensions/ 按 ↻ 重新加载；daemon 有新版时执行 `anima restart`。',

  maxAutoRounds: '连续自动执行几轮后暂停',
  maxAutoRoundsHint: '设为 0 表示取消刹车，让循环无限制运行。',
  autoRunsPausedTitle: '自动化已暂停',
  autoRunsPausedBody: '已连续自动执行 {limit} 轮而你都没有介入。工具调用现在重新需要审批。',
  resumeAutomation: '恢复自动化',
  autoRoundsBadge: '自动 {used}/{limit}',

  fullAutoTitle: '全自动模式',
  fullAutoActive: '已启用 — 所有工具（含 exec/delete/forge）检测后立即执行、插入结果并自动发送。',
  fullAutoDesc: '一键开启「立即执行 + 允许高风险工具（exec/delete/forge）+ 自动插入 + 自动发送」。',
  fullAutoEnable: '一键开启全自动',
  fullAutoDisable: '切换回倒计时确认',
  highRiskStillBlockedHint:
    '下方「exec / delete / forge 一律需要审批」仍处于勾选状态，因此 exec_command、delete_file、forge_tool、unforge_tool 仍需手动批准。',
  disableHighRiskGuard: '允许高风险工具自动执行',

  snapshotsFilterPlaceholder: '按路径、工具或 ID 筛选…',
  snapshotsClear: '清空',
  snapshotsEmpty: '暂无文件快照。通过 write_file、edit_file、batch_edit、move_file 或 delete_file 修改文件时会自动创建快照。',
  snapshotDiffChange: '本次改动',
  snapshotDiffCurrent: '回退预览',
  snapshotDiffWrap: '换行',
  snapshotTurnLabel: '第 {round} 轮',
  snapshotTurnUnnumbered: '同轮改动',
  snapshotTurnFiles: '{count} 个文件',
  snapshotLocateTurn: '定位',
  snapshotRestoreTurn: '整轮回退',
  snapshotConfirmRestoreTurn: '确定将本轮改动的 {count} 个文件全部回退？',
  snapshotShowMore: '显示更多（已显示 {shown}/{total} 轮 · 共 {items} 条）',
  toastTurnRestored: '已整轮回退 {count} 个文件。',
  toastTurnRestoredPartial: '已回退 {count} 个文件（{failed} 个失败）。',
  snapshotViewDiff: '查看 Diff',
  snapshotHideDiff: '收起 Diff',
  snapshotRestore: '回退',
  snapshotConfirmRestore: '确定回退到此变更前？',
  snapshotConfirmYes: '确认回退',
  snapshotCancel: '取消',
  snapshotRestoring: '回退中…',
  snapshotCreated: '新建',
  snapshotNoDiff: '（无差异）',
  snapshotUnavailable: '无法显示 Diff',
  toastSnapshotRestored: '已回退文件（已自动创建备份快照：{backup}）',
  toastSnapshotRestoredSimple: '已回退文件。',
  toastSnapshotRestoreFailed: '回退失败：{error}',
  toastSnapshotsCleared: '已清空快照记录。',
  toastSaved: '已保存，正在重连…',
  toastAutoSendSkipped: '已跳过自动发送，结果已插入输入框。',
  toastResultLeft: '结果留在输入框，请确认后再发送。',
  toastInsertFailed: '无法插入工具结果，请到「活动」标签页查看。',
  toastCapabilityAuthorized: '能力已授权并激活',
  toastCapabilityDenied: '能力请求已拒绝',
  toastAutomationPaused: '已连续自动执行 {limit} 轮，自动化暂停。批准后继续。',
  toastAutomationResumed: '自动化已恢复。',
  toastFullAutoEnabled: '已开启全自动模式，待审批的调用将自动继续执行。',
  toastFullAutoDisabled: '已切换为倒计时模式并开启高风险确认。',
  toastParseErrorSent: '检测到无效的工具调用 JSON，已反馈格式修正提示。',
};

const es: Partial<Messages> = {
  brand: 'Anima Bridge',
  hide: 'Ocultar',
  tabTools: 'Herramientas',
  tabActivity: 'Actividad',
  tabSettings: 'Ajustes',
  authBadge: 'Autorizar',

  searchPlaceholder: 'Buscar herramientas…',
  refresh: 'Actualizar',
  all: 'Todas',
  none: 'Ninguna',
  enabledCount: 'Activas',
  forgedCount: 'Forjadas',
  upstreamCount: 'Upstream',
  groupForged: 'Herramientas forjadas',
  groupUpstream: 'MCP upstream',
  groupBuiltin: 'Integradas P0',

  rescanLatest: 'Reanalizar última respuesta',
  daemonAudit: 'Auditoría del daemon',
  hideDaemonAudit: 'Ocultar auditoría',
  recentDaemonAudit: 'Auditoría reciente del daemon',
  noAuditRecords: 'Aún no hay registros de auditoría.',
  awaitingApproval: 'Esperando aprobación',
  highRisk: 'alto riesgo',
  approveAndRun: 'Aprobar y ejecutar',
  approveAndAutoAllow: 'Aprobar y activar Auto total',
  deny: 'Denegar',
  noToolCalls: 'Aún no hay llamadas en esta conversación. Pulsa «Insert Tools» abajo para equipar al modelo.',

  transport: 'Transporte',
  endpointUri: 'URI del daemon',
  authToken: 'Token de autenticación (opcional)',
  authTokenPlaceholder: 'Debe coincidir con server.auth_token',
  language: 'Idioma',
  theme: 'Tema',
  themeLight: 'Claro (suave)',
  themeDark: 'Oscuro',
  themeAuto: 'Automático (sistema)',
  approvalMode: 'Modo de aprobación',
  modeManual: 'Manual — pulsa Aprobar y ejecutar en cada llamada',
  modeCountdown: 'Cuenta atrás — se ejecuta salvo que canceles',
  modeInstant: 'Instantáneo — se ejecuta al detectarse, sin vuelta atrás',
  countdownMs: 'Cuenta atrás antes de ejecutar (ms)',
  highRiskCountdownMs: 'Cuenta atrás para exec / delete / forge (ms)',
  skipReadOnly: 'Omitir la cuenta atrás en herramientas de solo lectura',
  requireHighRisk: 'Exigir aprobación para exec / delete / forge',
  autoInsert: 'Insertar <anima_result> automáticamente',
  autoSend: 'Enviar automáticamente tras insertar el resultado',
  showInlineChip: 'Mostrar el chip en el compositor (⚡ MCP)',
  autoAttachLarge: 'Adjuntar resultados largos como archivo .txt',
  attachmentThreshold: 'Umbral de adjunto (caracteres)',
  deferLargeUpstreams: 'Diferir MCPs externos grandes (>15 herramientas, expandir con search_tools)',
  enableProjectRules: 'Cargar archivos de reglas del proyecto (sin distinción de mayúsculas)',
  projectRulesMatched: 'Coincidencias',
  projectRulesNone: 'No se encontró ningún archivo seleccionado en la raíz',
  sessionSaveProgress: 'Guardar avance',
  sessionSummarize: 'Resumir chat',
  sessionResume: 'Reanudar',
  sessionPromptSaveProgress:
    'Resume el hito recién completado en viñetas Markdown breves y llama a save_session con {"mode": "progress", "title": "...", "content": "..."}.',
  sessionPromptSummarize:
    'Primero llama a load_session con {"target": "progress"} para leer todos los avances guardados, combínalos con esta conversación en un resumen final conciso (objetivo, cambios, hallazgos, próximos pasos) y guárdalo con save_session (mode="summary").',
  sessionPromptSummarizeDirect:
    'Resume esta conversación en un resumen final conciso (objetivo, cambios, hallazgos, próximos pasos) y guárdalo con save_session (mode="summary").',
  sessionPromptResume:
    'Llama a load_session con {"target": "summary"} para leer el resumen final guardado de este espacio de trabajo, confirma brevemente el estado y continúa.',
  toastSessionPromptInserted: 'Instrucción de sesión insertada en el chat',
  bm25Routing: 'Enrutado de intención BM25 antes de insertar',
  bm25TopK: 'Herramientas Top-K de BM25',
  saveReconnect: 'Guardar y reconectar',
  disconnect: 'Desconectar',

  insertTools: 'Insertar herramientas',
  reconnect: 'Reconectar',

  versionBridge: 'Extensión',
  versionDaemon: 'Daemon',
  versionUnknown: 'sin conexión',
  versionMismatch:
    'La extensión v{bridge} y el daemon v{daemon} son versiones distintas. Recarga la extensión o ejecuta `anima restart` tras actualizar.',
  versionsTitle: 'Versiones',
  versionsInSync: 'La extensión y el daemon están en la misma versión.',
  versionsDisconnected: 'Conecta con el daemon para ver su versión.',
  versionsReloadHint:
    'Recarga en chrome://extensions/ (↻) para recoger una compilación nueva de la extensión, y ejecuta `anima restart` para el daemon.',

  maxAutoRounds: 'Pausar tras N ejecuciones automáticas seguidas',
  maxAutoRoundsHint: '0 desactiva el freno y deja que el bucle corra sin límite.',
  autoRunsPausedTitle: 'Automatización en pausa',
  autoRunsPausedBody:
    'Se alcanzaron {limit} rondas automáticas seguidas sin que intervinieras. Las llamadas vuelven a esperar aprobación.',
  resumeAutomation: 'Reanudar automatización',
  autoRoundsBadge: 'auto {used}/{limit}',

  fullAutoTitle: 'Modo automático total',
  fullAutoActive: 'Activo — ejecuta todas las herramientas (incluidas exec/delete/forge), inserta resultados y envía automáticamente.',
  fullAutoDesc: 'Activa con un clic ejecución instantánea, herramientas de alto riesgo, autoinserción y autoenvío.',
  fullAutoEnable: 'Activar Auto total',
  fullAutoDisable: 'Volver a cuenta atrás guiada',
  highRiskStillBlockedHint:
    'Las herramientas de alto riesgo (exec_command, delete_file, forge_tool, unforge_tool) siguen pidiendo aprobación manual mientras la casilla de abajo esté marcada.',
  disableHighRiskGuard: 'Permitir herramientas de alto riesgo',

  toastSaved: 'Guardado, reconectando…',
  toastAutoSendSkipped: 'Envío automático omitido. El resultado quedó en el compositor.',
  toastResultLeft: 'El resultado quedó en el compositor. Revísalo antes de enviar.',
  toastInsertFailed: 'No se pudo insertar el resultado. Ábrelo en Actividad.',
  toastCapabilityAuthorized: 'Capacidad autorizada y activada',
  toastCapabilityDenied: 'Solicitud de capacidad denegada',
  toastAutomationPaused: 'Automatización en pausa tras {limit} ejecuciones. Aprueba para continuar.',
  toastAutomationResumed: 'Automatización reanudada.',
  toastFullAutoEnabled: 'Auto total activado: ejecutando llamadas pendientes.',
  toastFullAutoDisabled: 'Cambiado a cuenta atrás con confirmación de alto riesgo.',
  toastParseErrorSent: 'JSON de herramienta inválido detectado; se envió aviso de corrección.',
};

const CATALOGUE: Record<Locale, Partial<Messages>> = {
  en,
  'zh-TW': zhTW,
  'zh-CN': zhCN,
  es,
};

/**
 * Maps a BCP-47 tag onto a locale we ship.
 *
 * Chinese is split by script rather than region: `zh-HK` and `zh-MO` are
 * traditional like `zh-TW`, while a bare `zh` or `zh-SG` is simplified. Anything
 * unrecognised falls back to English.
 */
export function resolveLocale(tag: string | undefined): Locale {
  const raw = (tag ?? '').trim().toLowerCase();
  if (!raw) return 'en';
  if (raw.startsWith('es')) return 'es';
  if (raw.startsWith('zh')) {
    if (/\b(hant|tw|hk|mo)\b/.test(raw.replace(/-/g, ' '))) return 'zh-TW';
    return 'zh-CN';
  }
  if (raw.startsWith('en')) return 'en';
  return 'en';
}

/** Turns a stored preference into the locale to actually render. */
export function effectiveLocale(pref: LanguagePreference, browserTag?: string): Locale {
  if (pref && pref !== 'auto' && (LOCALES as readonly string[]).includes(pref)) {
    return pref;
  }
  return resolveLocale(browserTag);
}

/**
 * Builds a lookup for one locale.
 *
 * `vars` fill `{placeholder}` slots. An unknown key returns the key itself so a
 * mistake shows up as a visible identifier instead of an empty element.
 */
export function createTranslator(locale: Locale) {
  const table = CATALOGUE[locale] ?? {};
  return function t(key: MessageKey, vars?: Record<string, string | number>): string {
    const template = (table[key] ?? en[key] ?? key) as string;
    if (!vars) return template;
    return template.replace(/\{(\w+)\}/g, (match, name: string) =>
      Object.prototype.hasOwnProperty.call(vars, name) ? String(vars[name]) : match,
    );
  };
}

export type Translator = ReturnType<typeof createTranslator>;
