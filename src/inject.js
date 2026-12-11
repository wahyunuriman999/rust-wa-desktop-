// Injected into the WhatsApp Web main frame before any page script runs.
// Every DOM and IndexedDB hook is strictly read-only on WhatsApp state.
(() => {
  if (window.__wadReady) return;
  window.__wadReady = true;

  const state = {
    privacy: false,
    focus: false,
    aot: false,
    captureShield: false,
    mini: false,
    locked: false,
    appLock: false,
    zoom: 100,
    taskbarFlash: false,
    downloadDir: '',
    downloadAsk: false,
    downloadOrganize: true,
    downloadAutoOpen: false,
    snippets: [],
    portals: [],
    vaultChats: [],
    localFiles: {},
    vaultAccount: 'Lokal',
    vaultMessages: 0,
    vaultFiles: 0,
  };

  let activeCatId = ''; // '' = Semua
  let detectedChats = []; // [{ title, isGroup, community, preview, time, ts, unread }]
  let lastBoundAccount = '';
  let lastActiveChat = '';
  let lastActiveIsGroup = false;
  let unreadCursor = 0;
  let idbScanInFlight = false;
  let lastIdbScanAt = 0;
  let jumpInFlight = false;
  let activeChatTitleInCat = '';
  let selBarEl = null;
  let selCopyMode = 'clean'; // 'clean' | 'plain'
  let lastSelectedMsgEl = null;
  let zipFinalizeTimer = null;
  let vnSpeed = 1.0;
  const selectedMsgMap = new Map(); // key -> Element
  const ingestedKeys = new Set();

  // Palette & core elements
  let overlay = null;
  let lockOverlay = null;
  let lockMsgEl = null;
  let searchInput = null;
  let listEl = null;
  let addForm = null;
  let titleInput = null;
  let bodyInput = null;
  let toastEl = null;
  let toastTimer = null;
  let activeIndex = 0;
  let currentEntries = [];

  // Native Categorize, Full Categorize View, Smart Search & Settings Popover elements
  let catWrapEl = null;
  let catBarEl = null;
  let catToolsEl = null;
  let catListOverlayEl = null;
  let smartBtnEl = null;
  let smartPanelEl = null;
  let smartInputEl = null;
  let smartChipsEl = null;
  let smartListEl = null;
  let smartFooterEl = null;
  let smartDateRowEl = null;
  let smartDateFromEl = null;
  let smartDateToEl = null;
  let smartCatSelectEl = null;
  let smartSenderInputEl = null;
  let smartSearchTimer = null;
  let catModalEl = null;
  let dlVaultPopoverEl = null;
  let ctxMenuEl = null;

  const smartState = {
    open: false,
    text: '',
    kind: 'all',
    scope: 'all',
    portalId: '',
    sender: '',
    datePreset: 'any',
    dateFrom: '',
    dateTo: '',
  };

  const sendIpc = (msg) => {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(msg);
      }
    } catch (_) {}
  };

  const stripBidi = (s) =>
    String(s || '').replace(/[\u200E\u200F\u202A-\u202E\u2066-\u2069\uFEFF]/g, '');

  const cleanField = (s) =>
    stripBidi(s)
      .replace(/[\r\n\t]+/g, ' ')
      .trim();

  const cleanPipeItem = (s) => cleanField(s).replace(/\|/g, ' ');

  const isJunkTitle = (s) => {
    const low = cleanField(s).toLowerCase();
    return (
      !low ||
      low.startsWith('klik di sini untuk') ||
      low.startsWith('click here for') ||
      low === 'diarsipkan' ||
      low === 'archived' ||
      low === 'whatsapp' ||
      low === 'online' ||
      low.startsWith('terakhir dilihat') ||
      low.startsWith('last seen') ||
      low.startsWith('mengetik') ||
      low.startsWith('typing') ||
      /^\d{1,2}[:.]\d{2}(\s*[ap]m)?$/i.test(low)
    );
  };

  const css = `
    :root {
      --wad-bg: #111b21;
      --wad-surface: #202c33;
      --wad-surface-alt: #182229;
      --wad-hover: #2a3942;
      --wad-border: #222e35;
      --wad-text: #e9edef;
      --wad-muted: #8696a0;
      --wad-accent: #00a884;
      --wad-accent-text: #111b21;
      --wad-pill-bg: #202c33;
      --wad-pill-text: #aebac1;
      --wad-pill-active-bg: #0a332c;
      --wad-pill-active-text: #00a884;
      --wad-warn-bg: #3b2a14;
      --wad-warn-text: #f5b942;
      --wad-danger: #f15c6d;
      --wad-shadow: 0 14px 38px rgba(0, 0, 0, 0.52);
    }
    html.wad-light {
      --wad-bg: #ffffff;
      --wad-surface: #f0f2f5;
      --wad-surface-alt: #f7f8fa;
      --wad-hover: #f5f6f6;
      --wad-border: #e9edef;
      --wad-text: #111b21;
      --wad-muted: #54656f;
      --wad-accent: #00a884;
      --wad-accent-text: #ffffff;
      --wad-pill-bg: #f0f2f5;
      --wad-pill-text: #54656f;
      --wad-pill-active-bg: #d9fdd3;
      --wad-pill-active-text: #008069;
      --wad-warn-bg: #fff4e5;
      --wad-warn-text: #b25e09;
      --wad-danger: #ea0038;
      --wad-shadow: 0 10px 30px rgba(11, 20, 26, 0.16);
    }

    html.wad-privacy #pane-side,
    html.wad-privacy #wad-cat-list,
    html.wad-privacy #main .copyable-area,
    html.wad-privacy #main header img {
      filter: blur(8px);
      transition: filter 160ms ease;
    }
    html.wad-privacy #pane-side:hover,
    html.wad-privacy #wad-cat-list:hover,
    html.wad-privacy #main .copyable-area:hover,
    html.wad-privacy #main header:hover img {
      filter: none;
    }

    /* Native Categorize Strip integrated inside #side */
    #wad-cat-wrap {
      display: flex;
      flex-direction: column;
      background: var(--wad-bg);
      border-bottom: 1px solid var(--wad-border);
      flex-shrink: 0;
      font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
      user-select: none;
    }
    #wad-portal-bar {
      display: flex;
      align-items: center;
      gap: 6px;
      padding: 6px 12px 4px 12px;
      overflow-x: auto;
      scrollbar-width: none;
    }
    #wad-portal-bar::-webkit-scrollbar { display: none; }
    #wad-cat-tools {
      display: flex;
      align-items: center;
      gap: 5px;
      padding: 2px 12px 7px 12px;
      overflow-x: auto;
      scrollbar-width: none;
    }
    #wad-cat-tools::-webkit-scrollbar { display: none; }
    .wad-ptab {
      display: inline-flex;
      align-items: center;
      gap: 5px;
      height: 28px;
      padding: 0 11px;
      border-radius: 999px;
      border: 1px solid transparent;
      background: var(--wad-pill-bg);
      color: var(--wad-pill-text);
      font-size: 12.5px;
      font-weight: 500;
      cursor: pointer;
      white-space: nowrap;
      transition: background 120ms ease, color 120ms ease;
    }
    .wad-ptab:hover { background: var(--wad-hover); color: var(--wad-text); }
    .wad-ptab.active {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      font-weight: 600;
    }
    .wad-ptab.muted-pill {
      background: var(--wad-warn-bg);
      color: var(--wad-warn-text);
    }
    .wad-ptab-badge {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      min-width: 17px;
      height: 17px;
      padding: 0 5px;
      border-radius: 999px;
      background: var(--wad-accent);
      color: var(--wad-accent-text);
      font-size: 10.5px;
      font-weight: 700;
      line-height: 1;
    }
    .wad-ptab-add {
      background: transparent;
      border: 1px dashed var(--wad-border);
      color: var(--wad-muted);
      padding: 0 10px;
    }
    .wad-ptab-add:hover {
      border-color: var(--wad-accent);
      color: var(--wad-accent);
      background: transparent;
    }
    .wad-tool-chip {
      display: inline-flex;
      align-items: center;
      gap: 4px;
      height: 24px;
      padding: 0 8px;
      border-radius: 999px;
      border: 1px solid var(--wad-border);
      background: transparent;
      color: var(--wad-muted);
      font-size: 11.5px;
      font-weight: 500;
      cursor: pointer;
      white-space: nowrap;
      flex-shrink: 0;
      transition: background 120ms ease, color 120ms ease, border-color 120ms ease;
    }
    .wad-tool-chip:hover {
      background: var(--wad-hover);
      color: var(--wad-text);
      border-color: var(--wad-accent);
    }
    .wad-tool-chip.active {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      border-color: transparent;
      font-weight: 600;
    }
    .wad-tool-chip.muted-on {
      background: var(--wad-warn-bg);
      color: var(--wad-warn-text);
      border-color: transparent;
      font-weight: 600;
    }

    /* Full Native Categorize Chat List Overlay (shows ALL chats in Categorize regardless of scroll) */
    #wad-cat-list {
      display: none;
      flex: 1 1 auto;
      overflow-y: auto;
      background: var(--wad-bg);
      color: var(--wad-text);
      font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
    }
    #wad-cat-list.open { display: block; }
    .wad-cl-row {
      position: relative;
      display: flex;
      align-items: center;
      gap: 12px;
      padding: 10px 14px;
      border-bottom: 1px solid var(--wad-border);
      cursor: pointer;
      transition: background 100ms ease;
    }
    .wad-cl-row:hover { background: var(--wad-hover); }
    .wad-cl-row.active-chat { background: var(--wad-hover); }
    .wad-cl-row.pinned { border-left: 3px solid var(--wad-accent); padding-left: 11px; }
    .wad-cl-avatar {
      width: 44px;
      height: 44px;
      border-radius: 50%;
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      display: flex;
      align-items: center;
      justify-content: center;
      font-weight: 700;
      font-size: 14px;
      flex-shrink: 0;
    }
    .wad-cl-main {
      flex: 1;
      min-width: 0;
      display: flex;
      flex-direction: column;
      gap: 2px;
    }
    .wad-cl-top {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }
    .wad-cl-name {
      font-size: 14px;
      font-weight: 500;
      color: var(--wad-text);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .wad-cl-time {
      font-size: 11px;
      color: var(--wad-muted);
      flex-shrink: 0;
    }
    .wad-cl-comm {
      font-size: 11px;
      color: var(--wad-muted);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .wad-cl-bot {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }
    .wad-cl-prev {
      font-size: 12.5px;
      color: var(--wad-muted);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .wad-cl-actions {
      display: flex;
      align-items: center;
      gap: 4px;
      flex-shrink: 0;
    }
    .wad-cl-empty {
      padding: 28px 18px;
      text-align: center;
      font-size: 13px;
      color: var(--wad-muted);
      line-height: 1.5;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 10px;
    }

    /* Quick Categorize assign hover button on native #pane-side rows */
    .wad-row-portal-btn {
      position: absolute;
      right: 10px;
      top: 8px;
      z-index: 6;
      width: 22px;
      height: 22px;
      border-radius: 999px;
      border: 1px solid var(--wad-border);
      background: var(--wad-bg);
      color: var(--wad-muted);
      font-size: 12px;
      line-height: 1;
      display: flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      opacity: 0;
      transition: opacity 120ms ease, background 120ms ease;
    }
    #pane-side [role="listitem"]:hover .wad-row-portal-btn,
    #pane-side [role="row"]:hover .wad-row-portal-btn { opacity: 0.94; }
    .wad-row-portal-btn:hover {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      border-color: var(--wad-accent);
    }

    /* Smart Search trigger button embedded inside WhatsApp search bar */
    #wad-smart-btn {
      position: absolute;
      right: 8px;
      top: 50%;
      transform: translateY(-50%);
      z-index: 10;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 4px;
      height: 26px;
      padding: 0 9px;
      border-radius: 999px;
      border: 1px solid var(--wad-border);
      background: var(--wad-bg);
      color: var(--wad-muted);
      cursor: pointer;
      font-family: "Segoe UI", system-ui, sans-serif;
      font-size: 11.5px;
      font-weight: 600;
      transition: background 120ms ease, color 120ms ease, border-color 120ms ease;
    }
    #wad-smart-btn:hover, #wad-smart-btn.active {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      border-color: var(--wad-accent);
    }

    /* Smart Search Popover */
    #wad-smart-panel {
      position: fixed;
      top: 104px;
      left: 14px;
      width: min(490px, calc(100vw - 28px));
      max-height: calc(100vh - 124px);
      z-index: 2147483635;
      background: var(--wad-bg);
      color: var(--wad-text);
      border: 1px solid var(--wad-border);
      border-radius: 14px;
      box-shadow: var(--wad-shadow);
      display: none;
      flex-direction: column;
      overflow: hidden;
      font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
    }
    #wad-smart-panel.open { display: flex; }
    .wad-sp-head {
      display: flex;
      align-items: center;
      gap: 8px;
      padding: 10px 12px;
      border-bottom: 1px solid var(--wad-border);
      background: var(--wad-surface-alt);
    }
    #wad-smart-input {
      flex: 1;
      border: 0;
      outline: none;
      background: transparent;
      color: var(--wad-text);
      font-size: 13.5px;
      font-family: inherit;
    }
    #wad-smart-input::placeholder { color: var(--wad-muted); }
    .wad-sp-chips {
      display: flex;
      flex-wrap: wrap;
      gap: 5px;
      padding: 6px 12px 0 12px;
    }
    .wad-sp-chip {
      font-size: 11px;
      font-weight: 600;
      padding: 2px 8px;
      border-radius: 999px;
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
    }
    .wad-sp-filters {
      display: flex;
      flex-direction: column;
      gap: 7px;
      padding: 8px 12px 10px 12px;
      border-bottom: 1px solid var(--wad-border);
    }
    .wad-sp-row {
      display: flex;
      align-items: center;
      flex-wrap: wrap;
      gap: 5px;
    }
    .wad-fchip {
      height: 25px;
      padding: 0 9px;
      border-radius: 999px;
      border: 1px solid var(--wad-border);
      background: var(--wad-pill-bg);
      color: var(--wad-pill-text);
      font-size: 11.5px;
      cursor: pointer;
      white-space: nowrap;
      flex-shrink: 0;
    }
    .wad-fchip.active {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      border-color: var(--wad-accent);
      font-weight: 600;
    }
    .wad-sp-select, .wad-sp-small-input {
      height: 26px;
      padding: 0 8px;
      border-radius: 7px;
      border: 1px solid var(--wad-border);
      background: var(--wad-surface);
      color: var(--wad-text);
      font-size: 11.5px;
      font-family: inherit;
      outline: none;
    }
    .wad-sp-small-input { width: 122px; }
    .wad-sp-dates {
      display: none;
      align-items: center;
      gap: 6px;
      font-size: 11.5px;
      color: var(--wad-muted);
    }
    .wad-sp-dates.open { display: flex; }
    #wad-smart-list {
      flex: 1;
      overflow-y: auto;
      padding: 6px;
      min-height: 110px;
      max-height: 360px;
    }
    .wad-empty-msg {
      padding: 20px 14px;
      text-align: center;
      font-size: 12.5px;
      color: var(--wad-muted);
      line-height: 1.5;
      white-space: normal;
    }
    .wad-res-item {
      display: flex;
      flex-direction: column;
      gap: 4px;
      padding: 9px 10px;
      border-radius: 9px;
      cursor: pointer;
      border: 1px solid transparent;
    }
    .wad-res-item:hover {
      background: var(--wad-hover);
      border-color: var(--wad-border);
    }
    .wad-res-top {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }
    .wad-res-chat {
      font-size: 13px;
      font-weight: 600;
      color: var(--wad-text);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .wad-res-meta {
      font-size: 11px;
      color: var(--wad-muted);
      white-space: nowrap;
      flex-shrink: 0;
    }
    .wad-res-body {
      font-size: 12.5px;
      color: var(--wad-muted);
      display: -webkit-box;
      -webkit-line-clamp: 2;
      -webkit-box-orient: vertical;
      overflow: hidden;
    }
    .wad-res-foot {
      display: flex;
      align-items: center;
      flex-wrap: wrap;
      gap: 5px;
      margin-top: 2px;
    }
    .wad-tag {
      font-size: 10.5px;
      padding: 1px 7px;
      border-radius: 999px;
      background: var(--wad-surface);
      color: var(--wad-muted);
      border: 1px solid var(--wad-border);
    }
    .wad-tag.accent {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      border-color: transparent;
      font-weight: 600;
    }
    .wad-mini-btn {
      font-size: 11px;
      padding: 2px 8px;
      border-radius: 6px;
      border: 1px solid var(--wad-border);
      background: var(--wad-bg);
      color: var(--wad-text);
      cursor: pointer;
    }
    .wad-mini-btn:hover { border-color: var(--wad-accent); color: var(--wad-accent); }
    .wad-mini-btn.pinned {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      border-color: var(--wad-accent);
      font-weight: 600;
    }
    #wad-smart-footer {
      display: flex;
      align-items: center;
      justify-content: space-between;
      flex-wrap: wrap;
      gap: 6px;
      padding: 7px 12px;
      border-top: 1px solid var(--wad-border);
      background: var(--wad-surface-alt);
      font-size: 11px;
      color: var(--wad-muted);
    }

    /* Downloads & Local Vault Popover */
    #wad-dl-popover {
      position: fixed;
      top: 138px;
      left: 14px;
      width: min(410px, calc(100vw - 28px));
      z-index: 2147483638;
      background: var(--wad-bg);
      color: var(--wad-text);
      border: 1px solid var(--wad-border);
      border-radius: 14px;
      box-shadow: var(--wad-shadow);
      display: none;
      flex-direction: column;
      overflow: hidden;
      font-family: "Segoe UI", system-ui, sans-serif;
    }
    #wad-dl-popover.open { display: flex; }
    .wad-dlp-sec {
      padding: 12px 14px;
      border-bottom: 1px solid var(--wad-border);
      display: flex;
      flex-direction: column;
      gap: 8px;
    }
    .wad-dlp-sec:last-child { border-bottom: 0; }
    .wad-dlp-title { font-size: 13px; font-weight: 600; }
    .wad-dlp-sub { font-size: 11.5px; color: var(--wad-muted); line-height: 1.45; }
    .wad-dlp-path {
      font-size: 11.5px;
      padding: 6px 8px;
      border-radius: 7px;
      background: var(--wad-surface);
      color: var(--wad-text);
      word-break: break-all;
    }
    .wad-dlp-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      font-size: 12.5px;
    }
    .wad-dlp-actions { display: flex; flex-wrap: wrap; gap: 6px; }

    /* Context Menu */
    #wad-ctx-menu {
      position: fixed;
      z-index: 2147483644;
      min-width: 225px;
      background: var(--wad-bg);
      color: var(--wad-text);
      border: 1px solid var(--wad-border);
      border-radius: 10px;
      box-shadow: var(--wad-shadow);
      padding: 5px;
      display: none;
      flex-direction: column;
      gap: 2px;
      font-family: "Segoe UI", system-ui, sans-serif;
    }
    #wad-ctx-menu.open { display: flex; }
    .wad-ctx-item {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      padding: 7px 10px;
      border-radius: 7px;
      font-size: 12.5px;
      cursor: pointer;
      border: 0;
      background: transparent;
      color: var(--wad-text);
      text-align: left;
    }
    .wad-ctx-item:hover { background: var(--wad-hover); }
    .wad-ctx-item.danger { color: var(--wad-danger); }
    .wad-ctx-sep { height: 1px; background: var(--wad-border); margin: 3px 6px; }

    /* Categorize Create/Manage Modal */
    #wad-portal-modal-bg {
      position: fixed;
      inset: 0;
      z-index: 2147483642;
      background: rgba(11, 20, 26, 0.48);
      display: none;
      align-items: center;
      justify-content: center;
      font-family: "Segoe UI", system-ui, sans-serif;
    }
    #wad-portal-modal-bg.open { display: flex; }
    .wad-pm-card {
      width: min(480px, 92vw);
      max-height: 85vh;
      display: flex;
      flex-direction: column;
      background: var(--wad-bg);
      color: var(--wad-text);
      border: 1px solid var(--wad-border);
      border-radius: 14px;
      box-shadow: var(--wad-shadow);
      overflow: hidden;
    }
    .wad-pm-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 13px 16px;
      border-bottom: 1px solid var(--wad-border);
      font-weight: 600;
      font-size: 14.5px;
    }
    .wad-pm-body {
      padding: 14px 16px;
      display: flex;
      flex-direction: column;
      gap: 10px;
      overflow-y: auto;
    }
    .wad-pm-label { font-size: 12px; font-weight: 600; color: var(--wad-muted); margin-bottom: 2px; }
    .wad-pm-input {
      width: 100%;
      box-sizing: border-box;
      padding: 8px 10px;
      border-radius: 8px;
      border: 1px solid var(--wad-border);
      background: var(--wad-surface);
      color: var(--wad-text);
      font-size: 13px;
      font-family: inherit;
      outline: none;
    }
    .wad-pm-input:focus { border-color: var(--wad-accent); }
    .wad-pm-filter-bar { display: flex; align-items: center; gap: 6px; }
    .wad-pm-chat-list {
      max-height: 240px;
      overflow-y: auto;
      border: 1px solid var(--wad-border);
      border-radius: 9px;
      padding: 4px;
      display: flex;
      flex-direction: column;
      gap: 2px;
    }
    .wad-pm-chat-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      padding: 6px 8px;
      border-radius: 7px;
      font-size: 12.5px;
    }
    .wad-pm-chat-row:hover { background: var(--wad-hover); }
    .wad-pm-chat-left {
      display: flex;
      align-items: center;
      gap: 8px;
      min-width: 0;
      cursor: pointer;
      flex: 1;
    }
    .wad-pm-chat-text { display: flex; flex-direction: column; min-width: 0; }
    .wad-pm-chat-name {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      font-weight: 500;
    }
    .wad-pm-chat-comm {
      font-size: 10.5px;
      color: var(--wad-muted);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .wad-pm-foot {
      display: flex;
      justify-content: space-between;
      align-items: center;
      gap: 8px;
      padding: 11px 16px;
      border-top: 1px solid var(--wad-border);
      background: var(--wad-surface-alt);
    }

    /* Command Palette */
    #wad-overlay {
      position: fixed;
      inset: 0;
      z-index: 2147483640;
      background: rgba(11, 20, 26, 0.56);
      display: none;
      align-items: flex-start;
      justify-content: center;
      padding-top: 10vh;
      font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
    }
    #wad-overlay.open { display: flex; }
    #wad-modal {
      width: min(560px, 92vw);
      background: var(--wad-bg);
      color: var(--wad-text);
      border: 1px solid var(--wad-border);
      border-radius: 12px;
      box-shadow: var(--wad-shadow);
      overflow: hidden;
    }
    #wad-head {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 12px 14px;
      border-bottom: 1px solid var(--wad-border);
      background: var(--wad-surface-alt);
    }
    #wad-search { flex: 1; background: transparent; border: 0; outline: none; color: var(--wad-text); font-size: 14px; }
    #wad-search::placeholder { color: var(--wad-muted); }
    .wad-kbd {
      font-size: 11px;
      color: var(--wad-muted);
      background: var(--wad-surface);
      border: 1px solid var(--wad-border);
      border-radius: 5px;
      padding: 2px 6px;
      white-space: nowrap;
    }
    #wad-list { max-height: 360px; overflow-y: auto; padding: 6px; }
    .wad-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      padding: 9px 12px;
      border-radius: 8px;
      cursor: pointer;
      font-size: 13.5px;
    }
    .wad-row:hover, .wad-row.active { background: var(--wad-hover); }
    .wad-row-main { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
    .wad-row-title { color: var(--wad-text); font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .wad-row-sub { color: var(--wad-muted); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .wad-row-right { display: flex; align-items: center; gap: 6px; flex-shrink: 0; }
    .wad-pill {
      font-size: 11px;
      font-weight: 600;
      padding: 2px 7px;
      border-radius: 999px;
      background: var(--wad-pill-bg);
      color: var(--wad-pill-text);
    }
    .wad-pill.on { background: var(--wad-pill-active-bg); color: var(--wad-pill-active-text); }
    .wad-del {
      background: transparent;
      border: 1px solid var(--wad-border);
      color: var(--wad-muted);
      border-radius: 5px;
      width: 22px;
      height: 22px;
      cursor: pointer;
      font-size: 12px;
      line-height: 1;
    }
    .wad-del:hover { border-color: var(--wad-danger); color: var(--wad-danger); }
    #wad-add-form {
      display: none;
      flex-direction: column;
      gap: 8px;
      padding: 12px 14px;
      border-top: 1px solid var(--wad-border);
      background: var(--wad-surface-alt);
    }
    #wad-add-form.open { display: flex; }
    #wad-add-form input, #wad-add-form textarea {
      background: var(--wad-surface);
      color: var(--wad-text);
      border: 1px solid var(--wad-border);
      border-radius: 7px;
      padding: 8px 10px;
      font-size: 13px;
      font-family: inherit;
      outline: none;
    }
    #wad-add-form input:focus, #wad-add-form textarea:focus { border-color: var(--wad-accent); }
    #wad-add-actions { display: flex; justify-content: flex-end; gap: 8px; }
    .wad-btn {
      padding: 6px 12px;
      border-radius: 7px;
      border: 1px solid var(--wad-border);
      background: var(--wad-surface);
      color: var(--wad-text);
      font-size: 12.5px;
      cursor: pointer;
    }
    .wad-btn.primary {
      background: var(--wad-accent);
      border-color: var(--wad-accent);
      color: var(--wad-accent-text);
      font-weight: 600;
    }
    #wad-foot {
      display: flex;
      justify-content: space-between;
      align-items: center;
      padding: 8px 14px;
      border-top: 1px solid var(--wad-border);
      font-size: 11.5px;
      color: var(--wad-muted);
      background: var(--wad-surface-alt);
    }

    /* Interactive Toast */
    #wad-toast {
      position: fixed;
      right: 18px;
      bottom: 18px;
      z-index: 2147483645;
      background: var(--wad-bg);
      color: var(--wad-text);
      border: 1px solid var(--wad-accent);
      border-radius: 10px;
      padding: 9px 13px;
      font-family: "Segoe UI", system-ui, sans-serif;
      font-size: 12.5px;
      box-shadow: var(--wad-shadow);
      display: flex;
      align-items: center;
      gap: 10px;
      opacity: 0;
      pointer-events: none;
      transform: translateY(6px);
      transition: opacity 160ms ease, transform 160ms ease;
    }
    #wad-toast.show { opacity: 1; pointer-events: auto; transform: translateY(0); }
    #wad-lock-screen {
      position: fixed;
      inset: 0;
      z-index: 2147483646;
      background: var(--wad-bg);
      color: var(--wad-text);
      display: none;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 14px;
      font-family: "Segoe UI", system-ui, sans-serif;
      text-align: center;
      padding: 24px;
    }
    #wad-lock-screen.open { display: flex; }
    #wad-lock-badge {
      width: 58px;
      height: 58px;
      border-radius: 50%;
      background: var(--wad-surface);
      border: 2px solid var(--wad-accent);
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 24px;
    }
    #wad-lock-title { font-size: 18px; font-weight: 600; }
    #wad-lock-sub { font-size: 13px; color: var(--wad-muted); max-width: 340px; }

    /* Ctrl+Click Multi-Select Highlight & Floating Action Bar */
    .wad-msg-selected {
      position: relative !important;
      outline: 2px solid var(--wad-accent) !important;
      outline-offset: -2px;
      border-radius: 10px !important;
      background: rgba(0, 168, 132, 0.11) !important;
    }
    .wad-msg-selected::before {
      content: "✓";
      position: absolute;
      left: 6px;
      top: 6px;
      z-index: 8;
      width: 18px;
      height: 18px;
      border-radius: 50%;
      background: var(--wad-accent);
      color: var(--wad-accent-text);
      font-size: 11px;
      font-weight: 700;
      display: flex;
      align-items: center;
      justify-content: center;
      pointer-events: none;
    }
    #wad-sel-bar {
      position: fixed;
      bottom: 74px;
      right: 24px;
      z-index: 2147483636;
      display: none;
      align-items: center;
      flex-wrap: wrap;
      gap: 6px;
      max-width: min(680px, calc(100vw - 40px));
      padding: 8px 12px;
      border-radius: 999px;
      background: var(--wad-bg);
      color: var(--wad-text);
      border: 1px solid var(--wad-accent);
      box-shadow: var(--wad-shadow);
      font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
      font-size: 12.5px;
    }
    #wad-sel-bar.open { display: flex; }
    .wad-sel-count {
      font-weight: 600;
      color: var(--wad-pill-active-text);
      background: var(--wad-pill-active-bg);
      padding: 3px 9px;
      border-radius: 999px;
      font-size: 12px;
      white-space: nowrap;
    }
    .wad-sel-btn {
      display: inline-flex;
      align-items: center;
      gap: 4px;
      height: 28px;
      padding: 0 10px;
      border-radius: 999px;
      border: 1px solid var(--wad-border);
      background: var(--wad-surface);
      color: var(--wad-text);
      font-size: 12px;
      font-weight: 500;
      cursor: pointer;
      white-space: nowrap;
    }
    .wad-sel-btn:hover {
      border-color: var(--wad-accent);
      color: var(--wad-accent);
    }
    .wad-sel-btn.primary {
      background: var(--wad-accent);
      border-color: var(--wad-accent);
      color: var(--wad-accent-text);
      font-weight: 600;
    }
    .wad-sel-btn.primary:hover { opacity: 0.92; color: var(--wad-accent-text); }

    /* Inline Direct-Open Pill on Chat Documents & Photos */
    .wad-open-wrap {
      display: inline-flex;
      align-items: center;
      gap: 4px;
      margin-top: 4px;
      padding: 2px;
      font-family: "Segoe UI", system-ui, sans-serif;
    }
    .wad-open-pill {
      display: inline-flex;
      align-items: center;
      gap: 3px;
      height: 22px;
      padding: 0 8px;
      border-radius: 999px;
      border: 1px solid var(--wad-border);
      background: var(--wad-bg);
      color: var(--wad-text);
      font-size: 11px;
      font-weight: 600;
      cursor: pointer;
      opacity: 0.88;
      transition: opacity 120ms ease, border-color 120ms ease, background 120ms ease;
    }
    .wad-open-pill.ready {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      border-color: transparent;
    }
    .wad-open-pill:hover {
      opacity: 1;
      border-color: var(--wad-accent);
      color: var(--wad-accent);
    }
  `;

  const syncTheme = () => {
    if (!document.documentElement || !document.body) return;
    let isDark = document.body.classList.contains('dark');
    if (!isDark) {
      const target = document.getElementById('side') || document.body;
      const bg = getComputedStyle(target).backgroundColor || '';
      const m = bg.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
      if (m) {
        const lum = 0.299 * Number(m[1]) + 0.587 * Number(m[2]) + 0.114 * Number(m[3]);
        isDark = lum < 128;
      }
    }
    document.documentElement.classList.toggle('wad-light', !isDark);
  };

  const applyPrivacyClass = () => {
    if (document.documentElement) {
      document.documentElement.classList.toggle('wad-privacy', state.privacy);
    }
  };

  const showToast = (msg, filePath) => {
    ensureUi();
    if (!toastEl) return;
    toastEl.textContent = '';
    const textSpan = document.createElement('span');
    textSpan.textContent = msg;
    toastEl.appendChild(textSpan);

    if (filePath) {
      const openBtn = document.createElement('button');
      openBtn.type = 'button';
      openBtn.className = 'wad-mini-btn';
      openBtn.textContent = 'Buka';
      openBtn.addEventListener('click', () => {
        sendIpc(`open_file:${filePath}`);
        toastEl.classList.remove('show');
      });
      const dirBtn = document.createElement('button');
      dirBtn.type = 'button';
      dirBtn.className = 'wad-mini-btn';
      dirBtn.textContent = 'Folder';
      dirBtn.addEventListener('click', () => {
        sendIpc(`reveal_file:${filePath}`);
        toastEl.classList.remove('show');
      });
      toastEl.appendChild(openBtn);
      toastEl.appendChild(dirBtn);
    }

    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove('show'), filePath ? 4800 : 2200);
  };

  // --- Read-Only IndexedDB Scanner (WhatsApp Web local model-storage cache) ---
  // Fast read-only IndexedDB readers: getAll() finishes in <25ms for contacts/chats,
  // and timestamp/rowId index cursor reads the newest messages first without blocking UI.
  const idbGetAllFast = (db, storeName, maxItems) =>
    new Promise((resolve) => {
      try {
        if (!db.objectStoreNames.contains(storeName)) return resolve([]);
        const tx = db.transaction(storeName, 'readonly');
        const store = tx.objectStore(storeName);
        const req = typeof store.getAll === 'function' ? store.getAll(null, maxItems) : null;
        if (req) {
          req.onsuccess = () => resolve(req.result || []);
          req.onerror = () => resolve([]);
          return;
        }
        resolve([]);
      } catch (_) {
        resolve([]);
      }
    });

  const idbReadRecentMessages = (db, storeName, maxItems) =>
    new Promise((resolve) => {
      try {
        if (!db.objectStoreNames.contains(storeName)) return resolve([]);
        const tx = db.transaction(storeName, 'readonly');
        const store = tx.objectStore(storeName);
        let source = store;
        if (store.indexNames.contains('t')) source = store.index('t');
        else if (store.indexNames.contains('rowId')) source = store.index('rowId');
        const out = [];
        const req = source.openCursor(null, 'prev');
        req.onsuccess = (ev) => {
          const cursor = ev.target.result;
          if (!cursor || out.length >= maxItems) {
            resolve(out);
            return;
          }
          out.push(cursor.value);
          cursor.continue();
        };
        req.onerror = () => resolve(out);
      } catch (_) {
        resolve([]);
      }
    });

  const openReadOnlyIdb = (name) =>
    new Promise((resolve) => {
      try {
        const req = window.indexedDB.open(name);
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => resolve(null);
        req.onblocked = () => resolve(null);
      } catch (_) {
        resolve(null);
      }
    });

  const jidStr = (v) => {
    if (!v) return '';
    if (typeof v === 'string') return v;
    if (typeof v._serialized === 'string') return v._serialized;
    if (typeof v.user === 'string' && typeof v.server === 'string') return `${v.user}@${v.server}`;
    return '';
  };

  const epochToYmdHm = (sec) => {
    const n = Number(sec || 0);
    if (!Number.isFinite(n) || n < 946684800) return { ymd: localTodayYmd(), hm: '' };
    const d = new Date(n * 1000);
    const ymd = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    const hm = `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
    return { ymd, hm };
  };

  const classifyIdbMessage = (m) => {
    const tp = String(m.type || '').toLowerCase();
    const mt = String(m.mimetype || '').toLowerCase();
    const fn = cleanField(m.filename || m.fileName || '');
    const caption = cleanField(m.caption || '');
    const body = cleanField(tp === 'chat' || tp === 'extendedtext' ? m.body || '' : caption || m.title || '');

    if (
      tp === 'document' ||
      Boolean(m.isDocMsg) ||
      mt.includes('pdf') ||
      mt.includes('excel') ||
      mt.includes('spreadsheet') ||
      mt.includes('csv') ||
      mt.includes('word') ||
      mt.includes('msword') ||
      mt.includes('powerpoint') ||
      mt.includes('presentation') ||
      fn
    ) {
      let kind = 'file';
      const fnLow = fn.toLowerCase();
      if (mt.includes('pdf') || fnLow.endsWith('.pdf')) kind = 'pdf';
      else if (
        mt.includes('spreadsheet') ||
        mt.includes('excel') ||
        mt.includes('csv') ||
        /\.(xlsx|xls|xlsm|csv|ods)$/.test(fnLow)
      )
        kind = 'excel';
      else if (mt.includes('word') || /\.(docx|doc|rtf|odt)$/.test(fnLow)) kind = 'word';
      else if (mt.includes('presentation') || mt.includes('powerpoint') || /\.(pptx|ppt|odp)$/.test(fnLow))
        kind = 'ppt';
      return { kind, fileName: fn || body || 'Dokumen', text: body || fn || 'Dokumen terlampir' };
    }
    if (tp === 'image') {
      return { kind: 'image', fileName: fn, text: body || 'Foto' };
    }
    if (tp === 'video') {
      return { kind: 'video', fileName: fn, text: body || 'Video' };
    }
    if (tp === 'ptt' || tp === 'audio') {
      return { kind: 'voice', fileName: fn, text: body || 'Voice Note' };
    }
    if (Boolean(m.hasLink)) {
      return { kind: 'link', fileName: '', text: body || 'Pesan berisi tautan (link)' };
    }
    if (tp === 'chat' || tp === 'extendedtext') {
      if (!body) return null;
      const lower = body.toLowerCase();
      const kind =
        lower.includes('http://') || lower.includes('https://') || lower.includes('www.')
          ? 'link'
          : 'text';
      return { kind, fileName: '', text: body };
    }
    return null;
  };

  const scanWhatsAppIndexedDb = async (forceToast) => {
    if (idbScanInFlight || state.locked || !window.indexedDB) return;
    idbScanInFlight = true;
    lastIdbScanAt = Date.now();
    try {
      const db = await openReadOnlyIdb('model-storage');
      if (!db) return;

      const contactMap = new Map();
      const contacts = await idbGetAllFast(db, 'contact', 4000);
      for (const c of contacts) {
        const id = jidStr(c.id);
        const name = cleanField(c.name || c.verifiedName || c.pushname || c.shortName || c.formattedName);
        if (id && name) contactMap.set(id, name);
      }
      const lidNames = await idbGetAllFast(db, 'lid-display-name-mapping', 3000);
      for (const ln of lidNames) {
        const id = jidStr(ln.id || ln.lid);
        const name = cleanField(ln.displayName || ln.name || ln.pushname);
        if (id && name && !contactMap.has(id)) contactMap.set(id, name);
      }
      const lidPnMap = new Map();
      const lidPns = await idbGetAllFast(db, 'lid-pn-mapping', 4000);
      for (const lp of lidPns) {
        const lid = jidStr(lp.id || lp.lid);
        const pnRaw = String(lp.phoneNumber || lp.pn || lp.phone || '').replace(/\D/g, '');
        if (!lid || !pnRaw) continue;
        const pnJid = `${pnRaw}@c.us`;
        lidPnMap.set(lid, pnJid);
        if (!lid.includes('@')) lidPnMap.set(`${lid}@lid`, pnJid);
        const resolvedName = contactMap.get(pnJid);
        if (resolvedName) {
          contactMap.set(lid, resolvedName);
          if (!lid.includes('@')) contactMap.set(`${lid}@lid`, resolvedName);
        }
      }

      const chats = await idbGetAllFast(db, 'chat', 1500);
      const chatMap = new Map();
      const chatLines = [];
      const mergedDetected = new Map();
      detectedChats.forEach((c) => mergedDetected.set(c.title.toLowerCase(), c));

      for (const ch of chats) {
        const id = jidStr(ch.id);
        if (!id || id.includes('@broadcast') || id.includes('@newsletter')) continue;
        const isGroup = id.endsWith('@g.us');
        let title = cleanField(ch.name || ch.formattedTitle || contactMap.get(id) || '');
        if (!title && !isGroup) {
          const digits = id.split('@')[0].replace(/\D/g, '');
          if (digits.length >= 7) title = `+${digits}`;
        }
        if (!title || isJunkTitle(title)) continue;
        const ts = Number(ch.t || 0);
        const { hm } = epochToYmdHm(ts);
        const unread = Math.max(0, Number(ch.unreadCount || 0));
        chatMap.set(id, { title, isGroup });

        const existing = mergedDetected.get(title.toLowerCase());
        const entry = {
          title,
          isGroup,
          community: existing ? existing.community || '' : '',
          preview: existing ? existing.preview || '' : '',
          time: hm || (existing ? existing.time || '' : ''),
          ts: Math.max(ts, existing ? existing.ts || 0 : 0),
          unread,
        };
        mergedDetected.set(title.toLowerCase(), entry);

        chatLines.push(
          [
            cleanField(entry.title),
            entry.isGroup ? '1' : '0',
            cleanField(entry.community),
            cleanField(entry.preview).slice(0, 100),
            entry.time,
            String(entry.ts),
            String(entry.unread),
          ].join('\t')
        );
      }

      detectedChats = Array.from(mergedDetected.values())
        .sort((a, b) => (b.ts || 0) - (a.ts || 0) || a.title.localeCompare(b.title))
        .slice(0, 1200);

      for (let i = 0; i < chatLines.length; i += 80) {
        sendIpc(`vault_chats:${chatLines.slice(i, i + 80).join('\n')}`);
      }

      const msgStoreName = ['message', 'msg', 'messages'].find((n) =>
        db.objectStoreNames.contains(n)
      );
      const messages = msgStoreName ? await idbReadRecentMessages(db, msgStoreName, 2500) : [];
      const msgLines = [];
      for (const m of messages) {
        if (!m || m.isViewOnce || m.invis || m.revokeTimestamp || Number(m.viewMode || 0) > 0) continue;
        const classified = classifyIdbMessage(m);
        if (!classified) continue;

        const idStr = typeof m.id === 'string' ? m.id : '';
        const fromMe = Boolean(m.fromMe) || idStr.startsWith('true_');
        let remote = jidStr(m.chatId);
        if (!remote && idStr) {
          const parts = idStr.split('_');
          if (parts.length >= 2 && parts[1].includes('@')) remote = parts[1];
        } else if (!remote && m.id && m.id.remote) {
          remote = jidStr(m.id.remote);
        }
        if (!remote) remote = jidStr(fromMe ? m.to : m.from);
        if (!remote || remote.includes('@broadcast') || remote.includes('@newsletter')) continue;

        const resolvedRemote = lidPnMap.get(remote) || remote;
        const chatMeta = chatMap.get(remote) || chatMap.get(resolvedRemote);
        const isGroup = chatMeta ? chatMeta.isGroup : resolvedRemote.endsWith('@g.us');
        let chatTitle = chatMeta
          ? chatMeta.title
          : contactMap.get(remote) || contactMap.get(resolvedRemote) || '';
        if (!chatTitle && !isGroup) {
          const digits = resolvedRemote.split('@')[0].replace(/\D/g, '');
          if (digits.length >= 7) chatTitle = `+${digits}`;
        }
        if (!chatTitle || isJunkTitle(chatTitle)) continue;

        const authorJid = jidStr(m.author || m.from);
        const resolvedAuthor = lidPnMap.get(authorJid) || authorJid;
        const sender = fromMe
          ? 'Anda'
          : contactMap.get(authorJid) ||
            contactMap.get(resolvedAuthor) ||
            (isGroup ? resolvedAuthor.split('@')[0] : chatTitle);
        const { ymd, hm } = epochToYmdHm(m.t);

        const key = `idb|${chatTitle}|${sender}|${ymd}|${hm}|${classified.kind}|${classified.fileName}|${classified.text.slice(0, 40)}`;
        if (ingestedKeys.has(key)) continue;
        ingestedKeys.add(key);

        msgLines.push(
          [
            cleanField(chatTitle),
            isGroup ? '1' : '0',
            cleanField(sender),
            ymd,
            hm,
            classified.kind,
            cleanField(classified.fileName).slice(0, 150),
            cleanField(classified.text).slice(0, 340),
          ].join('\t')
        );
      }

      for (let i = 0; i < msgLines.length; i += 45) {
        sendIpc(`vault_ingest:${msgLines.slice(i, i + 45).join('\n')}`);
      }

      db.close();
      renderCategorizeBar();
      renderCategorizeListOverlay();
      if (smartState.open) triggerSmartSearch();
      if (forceToast) {
        showToast(`Sinkron selesai: ${detectedChats.length} chat & grup terbaca`);
      }
    } catch (_) {
    } finally {
      idbScanInFlight = false;
    }
  };

  // --- Categorize Matching Helpers ---
  const catMatchesChat = (cat, chatName, community) => {
    const needle = cleanField(chatName).toLowerCase();
    const commLow = cleanField(community).toLowerCase();
    if (!needle) return false;
    if ((cat.chats || []).some((c) => c.trim().toLowerCase() === needle)) return true;
    return (cat.keywords || []).some((kw) => {
      const k = kw.trim().toLowerCase();
      return k && (needle.includes(k) || (commLow && commLow.includes(k)));
    });
  };

  const catIsPinned = (cat, chatName) => {
    const needle = cleanField(chatName).toLowerCase();
    return (cat.pinned || []).some((c) => c.trim().toLowerCase() === needle);
  };

  const getChatRows = () => {
    const pane = document.getElementById('pane-side');
    if (!pane) return [];
    let rows = Array.from(pane.querySelectorAll('[role="listitem"]'));
    if (rows.length === 0) rows = Array.from(pane.querySelectorAll('[role="row"]'));
    return rows;
  };

  const extractRowInfo = (row) => {
    const rowRect = row.getBoundingClientRect();
    const midY = rowRect.top + rowRect.height * 0.62;
    const titledSpans = Array.from(row.querySelectorAll('span[title]'))
      .map((el) => ({
        el,
        text: cleanField(el.getAttribute('title') || el.textContent || ''),
        rect: el.getBoundingClientRect(),
      }))
      .filter((x) => x.text && !isJunkTitle(x.text));

    const upperSpans = titledSpans.filter((x) => x.rect.height > 0 && x.rect.top <= midY);
    let title = '';
    let community = '';
    if (upperSpans.length >= 2) {
      community = upperSpans[0].text;
      title = upperSpans[1].text;
    } else if (upperSpans.length === 1) {
      title = upperSpans[0].text;
    } else if (titledSpans.length > 0) {
      title = titledSpans[0].text;
    }

    const lowerSpans = titledSpans.filter(
      (x) => x.rect.top > midY && x.text !== title && x.text !== community
    );
    const preview = lowerSpans.length > 0 ? lowerSpans[lowerSpans.length - 1].text : '';

    let unread = 0;
    const badge = row.querySelector('span[aria-label*="belum dibaca"], span[aria-label*="unread"]');
    if (badge) {
      const n = parseInt((badge.textContent || '').replace(/[^\d]/g, ''), 10);
      unread = Number.isFinite(n) && n > 0 ? n : 1;
    }

    const timeEl = Array.from(row.querySelectorAll('div, span')).find((el) => {
      const t = (el.textContent || '').trim();
      return el.children.length === 0 && /^\d{1,2}[:.]\d{2}$/.test(t);
    });
    const timeHm = timeEl ? timeEl.textContent.trim().replace('.', ':') : '';

    const hasGroupIcon = Boolean(
      community ||
        row.querySelector('[data-icon*="group"], [data-icon*="community"]') ||
        (preview && /^[^:]{2,32}:\s/.test(preview) && !preview.startsWith('Anda:'))
    );

    // Broad icon detection for modern WhatsApp Web SVG icons inside chat preview
    const iconNames = Array.from(row.querySelectorAll('[data-icon], svg title'))
      .map((el) => (el.getAttribute('data-icon') || el.textContent || '').toLowerCase())
      .join(' ');
    let rowMediaKind = '';
    if (/(doc|description|pdf|file)/.test(iconNames)) rowMediaKind = 'file';
    else if (/(image|photo|camera|pic)/.test(iconNames)) rowMediaKind = 'image';
    else if (/(video|movie)/.test(iconNames)) rowMediaKind = 'video';
    else if (/(ptt|mic|audio|voice)/.test(iconNames)) rowMediaKind = 'voice';

    return { title, community, unread, preview, timeHm, isGroup: hasGroupIcon, rowMediaKind };
  };

  const isPaneSideVisible = () => {
    const pane = document.getElementById('pane-side');
    return Boolean(pane && pane.style.display !== 'none' && pane.getBoundingClientRect().height > 40);
  };

  const mergeChatsFromDomAndVault = () => {
    const map = new Map();
    const put = (c) => {
      if (!c || !c.title || isJunkTitle(c.title)) return;
      const key = c.title.toLowerCase();
      const prev = map.get(key);
      if (!prev) {
        map.set(key, {
          title: c.title,
          isGroup: Boolean(c.isGroup),
          community: c.community || '',
          preview: c.preview || '',
          time: c.time || '',
          ts: Number(c.ts || 0),
          unread: Number(c.unread || 0),
        });
      } else {
        if (c.isGroup) prev.isGroup = true;
        if (!prev.community && c.community) prev.community = c.community;
        if (c.preview) prev.preview = c.preview;
        if (c.time) prev.time = c.time;
        if (Number(c.ts || 0) > prev.ts) prev.ts = Number(c.ts || 0);
        if (typeof c.unread === 'number') prev.unread = c.unread;
      }
    };

    (state.vaultChats || []).forEach(put);
    detectedChats.forEach(put);
    if (isPaneSideVisible()) {
      getChatRows().forEach((row) => {
        if (row.getBoundingClientRect().height < 40) return;
        const info = extractRowInfo(row);
        if (info.title) {
          put({
            title: info.title,
            isGroup: info.isGroup,
            community: info.community,
            preview: info.preview,
            time: info.timeHm,
            ts: Math.floor(Date.now() / 1000),
            unread: info.unread,
          });
        }
      });
    }

    detectedChats = Array.from(map.values())
      .sort((a, b) => (b.ts || 0) - (a.ts || 0) || a.title.localeCompare(b.title))
      .slice(0, 1200);
  };

  const closeCtxMenu = () => {
    if (ctxMenuEl) ctxMenuEl.classList.remove('open');
  };

  const closeDlPopover = () => {
    if (dlVaultPopoverEl) dlVaultPopoverEl.classList.remove('open');
  };

  const openCtxMenu = (x, y, items) => {
    ensureUi();
    if (!ctxMenuEl) return;
    ctxMenuEl.textContent = '';
    items.forEach((it) => {
      if (it.sep) {
        const sep = document.createElement('div');
        sep.className = 'wad-ctx-sep';
        ctxMenuEl.appendChild(sep);
        return;
      }
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = it.danger ? 'wad-ctx-item danger' : 'wad-ctx-item';
      const lbl = document.createElement('span');
      lbl.textContent = it.label;
      btn.appendChild(lbl);
      if (it.right) {
        const r = document.createElement('span');
        r.style.fontSize = '11px';
        r.style.opacity = '0.75';
        r.textContent = it.right;
        btn.appendChild(r);
      }
      btn.addEventListener('click', (ev) => {
        ev.stopPropagation();
        closeCtxMenu();
        it.run();
      });
      ctxMenuEl.appendChild(btn);
    });
    ctxMenuEl.classList.add('open');
    const rect = ctxMenuEl.getBoundingClientRect();
    const left = Math.min(x, window.innerWidth - rect.width - 10);
    const top = Math.min(y, window.innerHeight - rect.height - 10);
    ctxMenuEl.style.left = `${Math.max(8, left)}px`;
    ctxMenuEl.style.top = `${Math.max(8, top)}px`;
  };

  const openChatAssignMenu = (chatName, community, x, y) => {
    if (!chatName) return;
    const items = [];
    if (state.portals.length === 0) {
      items.push({
        label: '+ Buat Categorize & Masukkan Chat Ini…',
        run: () => openCategorizeModal(null, chatName),
      });
    } else {
      state.portals.forEach((p) => {
        const inCat = (p.chats || []).some((c) => c.toLowerCase() === chatName.toLowerCase());
        const byRule = !inCat && catMatchesChat(p, chatName, community);
        items.push({
          label: `${inCat ? '✓ ' : byRule ? '⚡ ' : ''}${p.name}`,
          right: inCat ? 'Ada' : byRule ? 'Otomatis' : '',
          run: () => sendIpc(`portal_toggle_chat:${p.id}\t${cleanField(chatName)}`),
        });
      });
      if (activeCatId) {
        const activeC = state.portals.find((p) => p.id === activeCatId);
        if (activeC) {
          const pinned = catIsPinned(activeC, chatName);
          items.push({ sep: true });
          items.push({
            label: pinned ? `Lepas Pin di ${activeC.name}` : `📌 Pin di atas (${activeC.name})`,
            run: () => sendIpc(`portal_toggle_pin:${activeC.id}\t${cleanField(chatName)}`),
          });
        }
      }
      items.push({ sep: true });
      items.push({
        label: '+ Buat Categorize Baru…',
        run: () => openCategorizeModal(null, chatName),
      });
    }
    openCtxMenu(x, y, items);
  };

  // --- One-Step Categorize Modal (Instant Full Chat & Group Picker!) ---
  const openCategorizeModal = (catToEdit, prefillChat) => {
    ensureUi();
    mergeChatsFromDomAndVault();
    if (detectedChats.length < 15 && Date.now() - lastIdbScanAt > 4000) {
      scanWhatsAppIndexedDb(false);
    }
    if (!catModalEl) return;
    const card = catModalEl.querySelector('.wad-pm-card');
    card.textContent = '';

    const selectedSet = new Set(
      (catToEdit ? catToEdit.chats || [] : prefillChat ? [prefillChat] : []).map((s) => s.trim())
    );
    const pinnedSet = new Set((catToEdit ? catToEdit.pinned || [] : []).map((s) => s.trim()));
    let filterMode = 'all';

    const head = document.createElement('div');
    head.className = 'wad-pm-head';
    head.textContent = catToEdit
      ? `Kelola Categorize: ${catToEdit.name}`
      : 'Buat Categorize & Pilih Grup / Chat';
    const closeX = document.createElement('button');
    closeX.type = 'button';
    closeX.className = 'wad-del';
    closeX.textContent = '×';
    closeX.addEventListener('click', () => catModalEl.classList.remove('open'));
    head.appendChild(closeX);

    const body = document.createElement('div');
    body.className = 'wad-pm-body';

    const nameLbl = document.createElement('div');
    nameLbl.className = 'wad-pm-label';
    nameLbl.textContent = 'Nama Categorize (mis. Kerja, Kampus, Keluarga, Komunitas)';
    const nameIn = document.createElement('input');
    nameIn.className = 'wad-pm-input';
    nameIn.type = 'text';
    nameIn.value = catToEdit ? catToEdit.name : '';
    nameIn.placeholder = 'Contoh: Kerja';

    const kwLbl = document.createElement('div');
    kwLbl.className = 'wad-pm-label';
    kwLbl.textContent = 'Kata Kunci Otomatis (opsional, pisahkan koma)';
    const kwIn = document.createElement('input');
    kwIn.className = 'wad-pm-input';
    kwIn.type = 'text';
    kwIn.value = catToEdit ? (catToEdit.keywords || []).join(', ') : '';
    kwIn.placeholder = 'Mis: Proyek, Kantor, Kelas, Dosen, Keluarga';

    const pickLbl = document.createElement('div');
    pickLbl.className = 'wad-pm-label';
    pickLbl.textContent = `Pilih Grup / Chat & Pin Tanpa Batas (${detectedChats.length} chat terbaca)`;

    const filterBar = document.createElement('div');
    filterBar.className = 'wad-pm-filter-bar';
    const filterInput = document.createElement('input');
    filterInput.className = 'wad-pm-input';
    filterInput.style.flex = '1';
    filterInput.type = 'text';
    filterInput.placeholder = 'Cari nama grup atau chat…';

    const grpOnlyBtn = document.createElement('button');
    grpOnlyBtn.type = 'button';
    grpOnlyBtn.className = 'wad-fchip';
    grpOnlyBtn.textContent = 'Grup saja';
    grpOnlyBtn.addEventListener('click', () => {
      filterMode = filterMode === 'group' ? 'all' : 'group';
      grpOnlyBtn.classList.toggle('active', filterMode === 'group');
      renderChecklist();
    });
    filterBar.appendChild(filterInput);
    filterBar.appendChild(grpOnlyBtn);

    const chatList = document.createElement('div');
    chatList.className = 'wad-pm-chat-list';

    const countSpan = document.createElement('span');
    countSpan.style.fontSize = '12px';
    countSpan.style.color = 'var(--wad-muted)';

    const renderChecklist = () => {
      mergeChatsFromDomAndVault();
      const mergedMap = new Map();
      detectedChats.forEach((c) => mergedMap.set(c.title.toLowerCase(), c));
      selectedSet.forEach((name) => {
        if (!mergedMap.has(name.toLowerCase())) {
          mergedMap.set(name.toLowerCase(), { title: name, isGroup: false, community: '' });
        }
      });
      const allCandidates = Array.from(mergedMap.values());
      pickLbl.textContent = `Pilih Grup / Chat & Pin Tanpa Batas (${allCandidates.length} chat terbaca)`;

      const q = filterInput.value.trim().toLowerCase();
      const kwList = kwIn.value
        .split(/[,;|]/)
        .map((s) => s.trim().toLowerCase())
        .filter(Boolean);
      chatList.textContent = '';

      const filtered = allCandidates
        .filter((item) => {
          if (filterMode === 'group' && !item.isGroup) return false;
          if (q) {
            const hay = `${item.title} ${item.community || ''}`.toLowerCase();
            if (!hay.includes(q)) return false;
          }
          return true;
        })
        .sort((a, b) => {
          const rank = (it) => {
            const low = it.title.toLowerCase();
            if (Array.from(pinnedSet).some((p) => p.toLowerCase() === low)) return 0;
            if (Array.from(selectedSet).some((s) => s.toLowerCase() === low)) return 1;
            const auto = kwList.some(
              (k) => low.includes(k) || (it.community && it.community.toLowerCase().includes(k))
            );
            return auto ? 2 : 3;
          };
          const diff = rank(a) - rank(b);
          return diff !== 0 ? diff : (b.ts || 0) - (a.ts || 0);
        });

      countSpan.textContent = `${selectedSet.size} dipilih · ${pinnedSet.size} di-pin`;

      if (filtered.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'wad-empty-msg';
        empty.textContent =
          'Tidak ada grup/chat cocok dengan pencarian ini. Kamu bisa pakai kolom "Kata Kunci Otomatis" di atas atau klik Sinkron.';
        chatList.appendChild(empty);
        return;
      }

      filtered.slice(0, 160).forEach((item) => {
        const row = document.createElement('div');
        row.className = 'wad-pm-chat-row';

        const left = document.createElement('label');
        left.className = 'wad-pm-chat-left';
        const cb = document.createElement('input');
        cb.type = 'checkbox';
        const isManual = Array.from(selectedSet).some(
          (s) => s.toLowerCase() === item.title.toLowerCase()
        );
        const isAuto =
          !isManual &&
          kwList.some(
            (k) =>
              item.title.toLowerCase().includes(k) ||
              (item.community && item.community.toLowerCase().includes(k))
          );
        cb.checked = isManual || isAuto;
        if (isAuto) {
          cb.disabled = true;
          cb.title = 'Masuk otomatis karena cocok dengan Kata Kunci Otomatis di atas';
        } else {
          cb.addEventListener('change', () => {
            if (cb.checked) {
              selectedSet.add(item.title);
            } else {
              for (const s of Array.from(selectedSet)) {
                if (s.toLowerCase() === item.title.toLowerCase()) selectedSet.delete(s);
              }
              for (const p of Array.from(pinnedSet)) {
                if (p.toLowerCase() === item.title.toLowerCase()) pinnedSet.delete(p);
              }
            }
            renderChecklist();
          });
        }

        const textWrap = document.createElement('div');
        textWrap.className = 'wad-pm-chat-text';
        const nm = document.createElement('span');
        nm.className = 'wad-pm-chat-name';
        nm.textContent = isAuto ? `${item.title} ⚡ Auto` : item.title;
        textWrap.appendChild(nm);
        if (item.community || item.isGroup) {
          const cm = document.createElement('span');
          cm.className = 'wad-pm-chat-comm';
          cm.textContent = item.community ? `Grup · ${item.community}` : 'Grup';
          textWrap.appendChild(cm);
        }

        left.appendChild(cb);
        left.appendChild(textWrap);

        const pinBtn = document.createElement('button');
        pinBtn.type = 'button';
        const isPinned = Array.from(pinnedSet).some(
          (p) => p.toLowerCase() === item.title.toLowerCase()
        );
        pinBtn.className = isPinned ? 'wad-mini-btn pinned' : 'wad-mini-btn';
        pinBtn.textContent = isPinned ? '📌 Pinned' : 'Pin';
        pinBtn.addEventListener('click', () => {
          if (isPinned) {
            for (const p of Array.from(pinnedSet)) {
              if (p.toLowerCase() === item.title.toLowerCase()) pinnedSet.delete(p);
            }
          } else {
            selectedSet.add(item.title);
            pinnedSet.add(item.title);
          }
          renderChecklist();
        });

        row.appendChild(left);
        row.appendChild(pinBtn);
        chatList.appendChild(row);
      });
    };

    filterInput.addEventListener('input', renderChecklist);
    kwIn.addEventListener('input', renderChecklist);
    renderChecklist();

    body.appendChild(nameLbl);
    body.appendChild(nameIn);
    body.appendChild(kwLbl);
    body.appendChild(kwIn);
    body.appendChild(pickLbl);
    body.appendChild(filterBar);
    body.appendChild(chatList);

    const foot = document.createElement('div');
    foot.className = 'wad-pm-foot';
    const footRight = document.createElement('div');
    footRight.style.display = 'flex';
    footRight.style.gap = '8px';

    const cancelBtn = document.createElement('button');
    cancelBtn.type = 'button';
    cancelBtn.className = 'wad-btn';
    cancelBtn.textContent = 'Batal';
    cancelBtn.addEventListener('click', () => catModalEl.classList.remove('open'));

    const saveBtn = document.createElement('button');
    saveBtn.type = 'button';
    saveBtn.className = 'wad-btn primary';
    saveBtn.textContent = catToEdit ? 'Simpan Perubahan' : 'Simpan Categorize';
    saveBtn.addEventListener('click', () => {
      const n = cleanField(nameIn.value);
      const k = cleanField(kwIn.value);
      if (!n) {
        nameIn.focus();
        showToast('Isi nama Categorize dulu (mis. Kerja atau Kampus)');
        return;
      }
      const chatsPipe = Array.from(selectedSet).map(cleanPipeItem).filter(Boolean).join('|');
      const pinsPipe = Array.from(pinnedSet).map(cleanPipeItem).filter(Boolean).join('|');
      if (catToEdit) {
        sendIpc(`portal_update_full:${catToEdit.id}\t${n}\t${k}\t${chatsPipe}\t${pinsPipe}`);
      } else {
        sendIpc(`portal_create_full:${n}\t${k}\t${chatsPipe}\t${pinsPipe}`);
      }
      catModalEl.classList.remove('open');
    });

    nameIn.addEventListener('keydown', (ev) => {
      if (ev.key === 'Enter') saveBtn.click();
    });

    footRight.appendChild(cancelBtn);
    footRight.appendChild(saveBtn);
    foot.appendChild(countSpan);
    foot.appendChild(footRight);

    card.appendChild(head);
    card.appendChild(body);
    card.appendChild(foot);

    catModalEl.classList.add('open');
    setTimeout(() => nameIn.focus(), 30);
  };

  // --- Downloads & Local Vault Quick Popover ---
  const renderDlVaultPopover = () => {
    if (!dlVaultPopoverEl) return;
    dlVaultPopoverEl.textContent = '';

    const head = document.createElement('div');
    head.className = 'wad-pm-head';
    head.textContent = 'Unduhan & Brankas Lokal';
    const cx = document.createElement('button');
    cx.type = 'button';
    cx.className = 'wad-del';
    cx.textContent = '×';
    cx.addEventListener('click', closeDlPopover);
    head.appendChild(cx);

    const secDl = document.createElement('div');
    secDl.className = 'wad-dlp-sec';
    const dlT = document.createElement('div');
    dlT.className = 'wad-dlp-title';
    dlT.textContent = 'Lokasi Penyimpanan Unduhan';
    const dlPath = document.createElement('div');
    dlPath.className = 'wad-dlp-path';
    dlPath.textContent = state.downloadDir || 'Downloads\\WhatsApp';

    const dlBtns = document.createElement('div');
    dlBtns.className = 'wad-dlp-actions';
    const pickBtn = document.createElement('button');
    pickBtn.type = 'button';
    pickBtn.className = 'wad-btn primary';
    pickBtn.textContent = 'Pilih Folder…';
    pickBtn.addEventListener('click', () => {
      closeDlPopover();
      sendIpc('pick_download_dir');
    });
    const openDlBtn = document.createElement('button');
    openDlBtn.type = 'button';
    openDlBtn.className = 'wad-btn';
    openDlBtn.textContent = 'Buka Folder';
    openDlBtn.addEventListener('click', () => sendIpc('open_downloads'));
    const resetDlBtn = document.createElement('button');
    resetDlBtn.type = 'button';
    resetDlBtn.className = 'wad-btn';
    resetDlBtn.textContent = 'Default';
    resetDlBtn.addEventListener('click', () => sendIpc('reset_download_dir'));
    dlBtns.append(pickBtn, openDlBtn, resetDlBtn);

    const askRow = document.createElement('div');
    askRow.className = 'wad-dlp-row';
    const askLbl = document.createElement('span');
    askLbl.textContent = 'Tanya lokasi setiap unduh (Save As)';
    const askBtn = document.createElement('button');
    askBtn.type = 'button';
    askBtn.className = state.downloadAsk ? 'wad-fchip active' : 'wad-fchip';
    askBtn.textContent = state.downloadAsk ? 'ON' : 'OFF';
    askBtn.addEventListener('click', () => sendIpc('toggle_download_ask'));
    askRow.append(askLbl, askBtn);

    const orgRow = document.createElement('div');
    orgRow.className = 'wad-dlp-row';
    const orgLbl = document.createElement('span');
    orgLbl.textContent = 'Auto-rapi per Categorize & Nama Chat';
    const orgBtn = document.createElement('button');
    orgBtn.type = 'button';
    orgBtn.className = state.downloadOrganize ? 'wad-fchip active' : 'wad-fchip';
    orgBtn.textContent = state.downloadOrganize ? 'ON' : 'OFF';
    orgBtn.addEventListener('click', () => sendIpc('toggle_download_organize'));
    orgRow.append(orgLbl, orgBtn);

    const autoOpenRow = document.createElement('div');
    autoOpenRow.className = 'wad-dlp-row';
    const autoOpenLbl = document.createElement('span');
    autoOpenLbl.textContent = 'Buka file otomatis setelah selesai unduh';
    const autoOpenBtn = document.createElement('button');
    autoOpenBtn.type = 'button';
    autoOpenBtn.className = state.downloadAutoOpen ? 'wad-fchip active' : 'wad-fchip';
    autoOpenBtn.textContent = state.downloadAutoOpen ? 'ON' : 'OFF';
    autoOpenBtn.addEventListener('click', () => sendIpc('toggle_download_auto_open'));
    autoOpenRow.append(autoOpenLbl, autoOpenBtn);

    secDl.append(dlT, dlPath, dlBtns, askRow, orgRow, autoOpenRow);

    const secVault = document.createElement('div');
    secVault.className = 'wad-dlp-sec';
    const vTitle = document.createElement('div');
    vTitle.className = 'wad-dlp-title';
    vTitle.textContent = `🔒 Brankas Akun: ${state.vaultAccount}`;
    const vSub = document.createElement('div');
    vSub.className = 'wad-dlp-sub';
    vSub.textContent = `Tersimpan lokal: ${detectedChats.length} chat · ${state.vaultMessages} pesan · ${state.vaultFiles} file terindeks. Selama login ulang di nomor yang sama, Categorize, riwayat Cari Pintar, dan file unduhan tetap utuh.`;
    const vBtns = document.createElement('div');
    vBtns.className = 'wad-dlp-actions';
    const syncBtn = document.createElement('button');
    syncBtn.type = 'button';
    syncBtn.className = 'wad-btn';
    syncBtn.textContent = '↻ Sinkron Indeks Sekarang';
    syncBtn.addEventListener('click', () => scanWhatsAppIndexedDb(true));
    const openVaultBtn = document.createElement('button');
    openVaultBtn.type = 'button';
    openVaultBtn.className = 'wad-btn';
    openVaultBtn.textContent = 'Buka Folder Brankas';
    openVaultBtn.addEventListener('click', () => sendIpc('open_vault_dir'));
    vBtns.append(syncBtn, openVaultBtn);
    secVault.append(vTitle, vSub, vBtns);

    dlVaultPopoverEl.append(head, secDl, secVault);
  };

  const toggleDlPopover = () => {
    ensureUi();
    if (!dlVaultPopoverEl) return;
    closeSmartSearch();
    if (dlVaultPopoverEl.classList.contains('open')) {
      closeDlPopover();
    } else {
      renderDlVaultPopover();
      dlVaultPopoverEl.classList.add('open');
    }
  };

  // --- Full Native Categorize Chat List View (Displays ALL chats in Categorize, Pinned first!) ---
  const initialsFor = (name) => {
    const words = cleanField(name)
      .replace(/[^a-zA-Z0-9\s]/g, ' ')
      .trim()
      .split(/\s+/)
      .filter(Boolean);
    if (words.length >= 2) return (words[0][0] + words[1][0]).toUpperCase();
    if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
    return 'WA';
  };

  const renderCategorizeListOverlay = () => {
    const pane = document.getElementById('pane-side');
    if (!pane || !catListOverlayEl || jumpInFlight) return;

    const activeCat = state.portals.find((p) => p.id === activeCatId) || null;
    if (!activeCat) {
      catListOverlayEl.classList.remove('open');
      pane.style.display = '';
      return;
    }

    pane.style.display = 'none';
    catListOverlayEl.classList.add('open');
    mergeChatsFromDomAndVault();

    // Combine matching known chats + any manually added chats not yet in detectedChats
    const matchedMap = new Map();
    detectedChats.forEach((c) => {
      if (catMatchesChat(activeCat, c.title, c.community)) {
        matchedMap.set(c.title.toLowerCase(), c);
      }
    });
    (activeCat.chats || []).forEach((name) => {
      const low = name.trim().toLowerCase();
      if (low && !matchedMap.has(low)) {
        matchedMap.set(low, {
          title: name.trim(),
          isGroup: false,
          community: '',
          preview: '',
          time: '',
          ts: 0,
          unread: 0,
        });
      }
    });

    const items = Array.from(matchedMap.values()).sort((a, b) => {
      const pa = catIsPinned(activeCat, a.title);
      const pb = catIsPinned(activeCat, b.title);
      if (pa !== pb) return pa ? -1 : 1;
      if ((b.unread > 0) !== (a.unread > 0)) return b.unread > 0 ? 1 : -1;
      return (b.ts || 0) - (a.ts || 0) || a.title.localeCompare(b.title);
    });

    catListOverlayEl.textContent = '';
    if (items.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'wad-cl-empty';
      const msg = document.createElement('div');
      msg.textContent = `Belum ada grup atau chat di Categorize "${activeCat.name}".`;
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'wad-btn primary';
      btn.textContent = '+ Pilih Grup & Chat Sekarang';
      btn.addEventListener('click', () => openCategorizeModal(activeCat, null));
      empty.append(msg, btn);
      catListOverlayEl.appendChild(empty);
      return;
    }

    items.forEach((c) => {
      const pinned = catIsPinned(activeCat, c.title);
      const isCurrent =
        activeChatTitleInCat && activeChatTitleInCat.toLowerCase() === c.title.toLowerCase();
      const row = document.createElement('div');
      row.className = `wad-cl-row${pinned ? ' pinned' : ''}${isCurrent ? ' active-chat' : ''}`;
      row.addEventListener('click', () => {
        activeChatTitleInCat = c.title;
        jumpToChatByName(c.title);
      });

      const avatar = document.createElement('div');
      avatar.className = 'wad-cl-avatar';
      avatar.textContent = initialsFor(c.title);

      const main = document.createElement('div');
      main.className = 'wad-cl-main';

      if (c.community) {
        const comm = document.createElement('div');
        comm.className = 'wad-cl-comm';
        comm.textContent = c.community;
        main.appendChild(comm);
      }

      const top = document.createElement('div');
      top.className = 'wad-cl-top';
      const nm = document.createElement('div');
      nm.className = 'wad-cl-name';
      nm.textContent = pinned ? `📌 ${c.title}` : c.title;
      const tm = document.createElement('div');
      tm.className = 'wad-cl-time';
      tm.textContent = c.time || '';
      top.append(nm, tm);

      const bot = document.createElement('div');
      bot.className = 'wad-cl-bot';
      const prev = document.createElement('div');
      prev.className = 'wad-cl-prev';
      prev.textContent = c.preview || (c.isGroup ? 'Grup WhatsApp' : 'Chat WhatsApp');

      const actions = document.createElement('div');
      actions.className = 'wad-cl-actions';
      if (c.unread > 0) {
        const b = document.createElement('span');
        b.className = 'wad-ptab-badge';
        b.textContent = String(c.unread);
        actions.appendChild(b);
      }
      const pinBtn = document.createElement('button');
      pinBtn.type = 'button';
      pinBtn.className = pinned ? 'wad-mini-btn pinned' : 'wad-mini-btn';
      pinBtn.title = pinned ? 'Lepas pin di Categorize ini' : 'Pin di paling atas Categorize ini';
      pinBtn.textContent = pinned ? '📌' : 'Pin';
      pinBtn.addEventListener('click', (ev) => {
        ev.stopPropagation();
        sendIpc(`portal_toggle_pin:${activeCat.id}\t${cleanField(c.title)}`);
      });
      actions.appendChild(pinBtn);

      const isManualMember = (activeCat.chats || []).some(
        (m) => m.trim().toLowerCase() === c.title.toLowerCase()
      );
      if (isManualMember) {
        const rmBtn = document.createElement('button');
        rmBtn.type = 'button';
        rmBtn.className = 'wad-del';
        rmBtn.title = `Keluarkan "${c.title}" dari ${activeCat.name}`;
        rmBtn.textContent = '×';
        rmBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          sendIpc(`portal_toggle_chat:${activeCat.id}\t${cleanField(c.title)}`);
        });
        actions.appendChild(rmBtn);
      }

      bot.append(prev, actions);
      main.append(top, bot);
      row.append(avatar, main);
      catListOverlayEl.appendChild(row);
    });
  };

  // --- Attach hover assign buttons on native #pane-side rows & update unread badges ---
  const syncPaneSideDecorations = () => {
    if (isPaneSideVisible()) {
      const rows = getChatRows();
      rows.forEach((row) => {
        if (row.getBoundingClientRect().height < 40) return;
        const info = extractRowInfo(row);
        if (info.title && !row.querySelector('.wad-row-portal-btn')) {
          if (getComputedStyle(row).position === 'static') {
            row.style.position = 'relative';
          }
          const tagBtn = document.createElement('button');
          tagBtn.type = 'button';
          tagBtn.className = 'wad-row-portal-btn';
          tagBtn.title = 'Masukkan ke Categorize / Pin di Categorize';
          tagBtn.textContent = '⊞';
          tagBtn.addEventListener('click', (ev) => {
            ev.stopPropagation();
            ev.preventDefault();
            const cur = extractRowInfo(row);
            const r = tagBtn.getBoundingClientRect();
            openChatAssignMenu(cur.title || info.title, cur.community, r.right - 190, r.bottom + 4);
          });
          row.appendChild(tagBtn);
        }
      });
    }

    mergeChatsFromDomAndVault();
    if (catBarEl) {
      const unreadByCat = new Map();
      state.portals.forEach((p) => unreadByCat.set(p.id, 0));
      detectedChats.forEach((c) => {
        if (c.unread > 0) {
          state.portals.forEach((p) => {
            if (catMatchesChat(p, c.title, c.community)) {
              unreadByCat.set(p.id, (unreadByCat.get(p.id) || 0) + 1);
            }
          });
        }
      });
      catBarEl.querySelectorAll('[data-wad-pid]').forEach((btn) => {
        const pid = btn.getAttribute('data-wad-pid');
        const count = unreadByCat.get(pid) || 0;
        let badge = btn.querySelector('.wad-ptab-badge');
        if (count > 0) {
          if (!badge) {
            badge = document.createElement('span');
            badge.className = 'wad-ptab-badge';
            btn.appendChild(badge);
          }
          badge.textContent = String(count);
        } else if (badge) {
          badge.remove();
        }
      });
    }
  };

  const renderCategorizeBar = () => {
    if (!catBarEl || !catToolsEl) return;
    if (activeCatId && !state.portals.some((p) => p.id === activeCatId)) {
      activeCatId = '';
    }
    catBarEl.textContent = '';

    const allBtn = document.createElement('button');
    allBtn.type = 'button';
    allBtn.className = activeCatId === '' ? 'wad-ptab active' : 'wad-ptab';
    allBtn.textContent = 'Semua';
    allBtn.title = 'Tampilkan semua chat (Alt+1)';
    allBtn.addEventListener('click', () => {
      activeCatId = '';
      renderCategorizeBar();
      renderCategorizeListOverlay();
    });
    catBarEl.appendChild(allBtn);

    state.portals.forEach((cat, idx) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className =
        activeCatId === cat.id
          ? 'wad-ptab active'
          : cat.muted
            ? 'wad-ptab muted-pill'
            : 'wad-ptab';
      btn.setAttribute('data-wad-pid', cat.id);
      btn.title = `Categorize ${cat.name} (Alt+${idx + 2}) · Klik kanan untuk opsi`;
      btn.textContent = cat.muted ? `🔕 ${cat.name}` : cat.name;
      btn.addEventListener('click', () => {
        activeCatId = cat.id;
        renderCategorizeBar();
        renderCategorizeListOverlay();
      });
      btn.addEventListener('contextmenu', (ev) => {
        ev.preventDefault();
        ev.stopPropagation();
        openCtxMenu(ev.clientX, ev.clientY, [
          {
            label: 'Pilih Grup, Aturan & Pin…',
            run: () => openCategorizeModal(cat, null),
          },
          {
            label: 'Rak File Categorize (PDF/Excel/Foto)',
            run: () => openQuickFileShelf(cat.id),
          },
          {
            label: 'Lompat ke Belum Dibaca',
            right: 'Alt+U',
            run: () => {
              activeCatId = cat.id;
              renderCategorizeBar();
              renderCategorizeListOverlay();
              jumpToNextUnreadInActiveCat();
            },
          },
          {
            label: cat.muted ? 'Aktifkan Notifikasi Categorize' : 'Senyapkan Notifikasi Categorize',
            run: () => sendIpc(`portal_toggle_mute:${cat.id}`),
          },
          { sep: true },
          {
            label: 'Hapus Categorize',
            danger: true,
            run: () => sendIpc(`portal_delete:${cat.id}`),
          },
        ]);
      });
      catBarEl.appendChild(btn);
    });

    const addBtn = document.createElement('button');
    addBtn.type = 'button';
    addBtn.className = 'wad-ptab wad-ptab-add';
    addBtn.textContent = '+ Categorize';
    addBtn.title = 'Buat Categorize baru & langsung pilih grup/chat';
    addBtn.addEventListener('click', () => openCategorizeModal(null, null));
    catBarEl.appendChild(addBtn);

    catToolsEl.textContent = '';
    const activeCat = state.portals.find((p) => p.id === activeCatId) || null;

    const smartChip = document.createElement('button');
    smartChip.type = 'button';
    smartChip.className = smartState.open ? 'wad-tool-chip active' : 'wad-tool-chip';
    smartChip.title = 'Cari Pintar: Jenis File, Rentang Tanggal, Grup/Personal, Categorize (Ctrl+Shift+F)';
    smartChip.textContent = '🔍 Cari Pintar';
    smartChip.addEventListener('click', (ev) => {
      ev.stopPropagation();
      if (smartState.open) closeSmartSearch();
      else openSmartSearch({ portalId: activeCatId });
    });
    catToolsEl.appendChild(smartChip);

    const shelfChip = document.createElement('button');
    shelfChip.type = 'button';
    shelfChip.className = 'wad-tool-chip';
    shelfChip.title = activeCat
      ? `Quick File Shelf: seluruh dokumen & foto di ${activeCat.name}`
      : 'Quick File Shelf: seluruh dokumen & foto tersimpan';
    shelfChip.textContent = activeCat ? `📁 File ${activeCat.name}` : '📁 Rak File';
    shelfChip.addEventListener('click', (ev) => {
      ev.stopPropagation();
      openQuickFileShelf(activeCatId);
    });
    catToolsEl.appendChild(shelfChip);

    const unreadChip = document.createElement('button');
    unreadChip.type = 'button';
    unreadChip.className = 'wad-tool-chip';
    unreadChip.title = 'Lompat cepat ke chat belum dibaca di Categorize aktif (Alt+U)';
    unreadChip.textContent = '↓ Unread';
    unreadChip.addEventListener('click', () => jumpToNextUnreadInActiveCat());
    catToolsEl.appendChild(unreadChip);

    if (activeCat) {
      const muteChip = document.createElement('button');
      muteChip.type = 'button';
      muteChip.className = activeCat.muted ? 'wad-tool-chip muted-on' : 'wad-tool-chip';
      muteChip.title = activeCat.muted
        ? `Notifikasi ${activeCat.name} sedang disenyapkan — klik untuk aktifkan`
        : `Senyapkan notifikasi semua chat di ${activeCat.name}`;
      muteChip.textContent = activeCat.muted ? '🔕 Senyap' : '🔔 Mute';
      muteChip.addEventListener('click', () => sendIpc(`portal_toggle_mute:${activeCat.id}`));
      catToolsEl.appendChild(muteChip);

      const editChip = document.createElement('button');
      editChip.type = 'button';
      editChip.className = 'wad-tool-chip';
      editChip.title = `Pilih grup & Pin tanpa batas di ${activeCat.name}`;
      editChip.textContent = '📌 Kelola';
      editChip.addEventListener('click', () => openCategorizeModal(activeCat, null));
      catToolsEl.appendChild(editChip);
    }

    const dlChip = document.createElement('button');
    dlChip.type = 'button';
    dlChip.className = 'wad-tool-chip';
    dlChip.title = 'Atur folder unduhan (Default / Save As / Auto-Rapi) & status Brankas Lokal';
    dlChip.textContent = '⚙ Unduhan';
    dlChip.addEventListener('click', (ev) => {
      ev.stopPropagation();
      toggleDlPopover();
    });
    catToolsEl.appendChild(dlChip);

    syncPaneSideDecorations();
  };

  const jumpToNextUnreadInActiveCat = () => {
    mergeChatsFromDomAndVault();
    const activeCat = state.portals.find((p) => p.id === activeCatId) || null;
    const unreadChats = detectedChats.filter(
      (c) => c.unread > 0 && (!activeCat || catMatchesChat(activeCat, c.title, c.community))
    );
    if (unreadChats.length === 0) {
      showToast(
        activeCat
          ? `Semua chat di Categorize "${activeCat.name}" sudah dibaca`
          : 'Tidak ada chat belum dibaca'
      );
      return;
    }
    const target = unreadChats[unreadCursor % unreadChats.length];
    unreadCursor += 1;
    jumpToChatByName(target.title);
  };

  // --- Reliable 1-Click Jump to Any Chat (Handles active "Belum dibaca" filter, emojis, & Lexical search) ---
  const fireFullClick = (el) => {
    if (!el) return;
    const r = el.getBoundingClientRect();
    const cx = r.left + Math.min(28, Math.max(4, r.width / 2));
    const cy = r.top + Math.min(24, Math.max(4, r.height / 2));
    const opts = { bubbles: true, cancelable: true, view: window, clientX: cx, clientY: cy, button: 0 };
    try {
      el.dispatchEvent(new PointerEvent('pointerdown', { ...opts, pointerId: 1, pointerType: 'mouse', isPrimary: true }));
    } catch (_) {}
    el.dispatchEvent(new MouseEvent('mousedown', opts));
    try {
      el.dispatchEvent(new PointerEvent('pointerup', { ...opts, pointerId: 1, pointerType: 'mouse', isPrimary: true }));
    } catch (_) {}
    el.dispatchEvent(new MouseEvent('mouseup', opts));
    el.dispatchEvent(new MouseEvent('click', opts));
  };

  const normalizeForSearch = (name) =>
    cleanField(name)
      .replace(/[^\p{L}\p{N}\s&.,\-()/]/gu, ' ')
      .replace(/\s+/g, ' ')
      .trim() || cleanField(name);

  const resetWaNativeFilterToAll = () => {
    const side = document.getElementById('side');
    if (!side) return false;
    const buttons = Array.from(side.querySelectorAll('button, [role="tab"]')).filter(
      (b) => !catWrapEl || !catWrapEl.contains(b)
    );
    const allBtn = buttons.find((b) => {
      const t = cleanField(b.textContent || '').toLowerCase();
      return (t === 'semua' || t === 'all') && b.getAttribute('aria-pressed') !== 'true' && b.getAttribute('aria-selected') !== 'true';
    });
    if (allBtn) {
      fireFullClick(allBtn);
      return true;
    }
    return false;
  };

  const setWaSearchQuery = (waSearch, text) => {
    if (!waSearch) return;
    fireFullClick(waSearch);
    waSearch.focus();
    try {
      if (waSearch.tagName === 'INPUT' || waSearch.tagName === 'TEXTAREA') {
        const proto = waSearch.tagName === 'INPUT' ? window.HTMLInputElement.prototype : window.HTMLTextAreaElement.prototype;
        const setter = Object.getOwnPropertyDescriptor(proto, 'value')?.set;
        if (setter) setter.call(waSearch, text);
        else waSearch.value = text;
        waSearch.dispatchEvent(new InputEvent('input', { bubbles: true, data: text, inputType: text ? 'insertText' : 'deleteContentBackward' }));
        waSearch.dispatchEvent(new Event('change', { bubbles: true }));
        return;
      }
      // Place DOM Selection explicitly inside WhatsApp Web's Lexical contenteditable node.
      const sel = window.getSelection();
      if (sel) {
        const range = document.createRange();
        range.selectNodeContents(waSearch);
        sel.removeAllRanges();
        sel.addRange(range);
      }
      if (text) {
        const ok = document.execCommand('insertText', false, text);
        const curTxt = cleanField(waSearch.textContent).toLowerCase();
        if (!ok || !curTxt.includes(text.toLowerCase().slice(0, 8))) {
          const dt = new DataTransfer();
          dt.setData('text/plain', text);
          waSearch.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, cancelable: true, clipboardData: dt }));
        }
      } else {
        document.execCommand('delete', false);
      }
    } catch (_) {}
  };

  const clickMatchingDomRow = (targetLow, searchLow) => {
    const rows = getChatRows()
      .map((r) => ({ row: r, rect: r.getBoundingClientRect() }))
      .filter((x) => x.rect.height >= 48 && x.rect.width > 120)
      .sort((a, b) => a.rect.top - b.rect.top);

    const scoreRow = (row) => {
      const info = extractRowInfo(row);
      const t = info.title.toLowerCase();
      const tNorm = normalizeForSearch(info.title).toLowerCase();
      if (!t) return 0;
      if (t === targetLow || (searchLow && tNorm === searchLow)) return 4;
      if (t.includes(targetLow) || targetLow.includes(t)) return 3;
      if (searchLow && (tNorm.includes(searchLow) || searchLow.includes(tNorm))) return 2;
      const tokens = searchLow.split(/\s+/).filter((w) => w.length >= 2);
      if (tokens.length > 0 && tokens.every((w) => tNorm.includes(w))) return 1;
      return 0;
    };
    let bestRow = null;
    let bestScore = 0;
    for (const { row } of rows) {
      const s = scoreRow(row);
      if (s > bestScore) {
        bestScore = s;
        bestRow = row;
      }
    }
    if (!bestRow) return false;
    const clickTarget =
      bestRow.querySelector('span[title]') ||
      bestRow.querySelector('[role="gridcell"]') ||
      bestRow.firstElementChild ||
      bestRow;
    fireFullClick(clickTarget);
    return true;
  };

  const clearWaSearchAndRestoreView = (usedSearch) => {
    if (usedSearch) {
      const waSearch = findWaSearchInput();
      const searchBox = waSearch ? waSearch.closest('div[tabindex]') || waSearch.parentElement?.parentElement : null;
      const clearBtn = searchBox
        ? searchBox.querySelector(
            'button[aria-label*="Batalkan"], button[aria-label*="Cancel"], button[aria-label*="Bersihkan"], button[aria-label*="Clear"], button[aria-label*="Kembali"], button[aria-label*="Back"]'
          )
        : null;
      if (clearBtn && (!catWrapEl || !catWrapEl.contains(clearBtn)) && (!smartBtnEl || clearBtn !== smartBtnEl)) {
        fireFullClick(clearBtn);
      } else if (waSearch) {
        setWaSearchQuery(waSearch, '');
        waSearch.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      }
    }
    setTimeout(() => {
      jumpInFlight = false;
      renderCategorizeListOverlay();
    }, 180);
  };

  let jumpTimer = null;
  const jumpToChatByName = (chatName) => {
    const targetLow = cleanField(chatName).toLowerCase();
    const searchTerm = normalizeForSearch(chatName);
    const searchLow = searchTerm.toLowerCase();
    if (!targetLow) return;

    clearInterval(jumpTimer);
    jumpInFlight = true;
    const pane = document.getElementById('pane-side');
    if (catListOverlayEl) catListOverlayEl.classList.remove('open');
    if (pane) pane.style.display = '';

    // 1. Try immediate direct click if row is already rendered in #pane-side
    if (clickMatchingDomRow(targetLow, searchLow)) {
      clearWaSearchAndRestoreView(false);
      return;
    }

    // 2. Reset WhatsApp's native filter (e.g. "Belum dibaca") so all chats are searchable
    const resetFilter = resetWaNativeFilterToAll();
    const startSearch = () => {
      if (clickMatchingDomRow(targetLow, searchLow)) {
        clearWaSearchAndRestoreView(false);
        return;
      }
      const waSearch = findWaSearchInput();
      if (!waSearch) {
        clearWaSearchAndRestoreView(false);
        return;
      }
      setWaSearchQuery(waSearch, searchTerm);
      let attempts = 0;
      jumpTimer = setInterval(() => {
        attempts += 1;
        if (clickMatchingDomRow(targetLow, searchLow)) {
          clearInterval(jumpTimer);
          jumpTimer = null;
          setTimeout(() => clearWaSearchAndRestoreView(true), 240);
        } else if (attempts >= 18) {
          clearInterval(jumpTimer);
          jumpTimer = null;
          showToast(`Chat "${chatName}" tidak ditemukan — coba cek di tab Semua`);
          setTimeout(() => clearWaSearchAndRestoreView(true), 220);
        }
      }, 120);
    };

    setTimeout(startSearch, resetFilter ? 240 : 40);
  };

  // --- Smart Search Panel ---
  const triggerSmartSearch = () => {
    const payload = [
      cleanField(smartState.text),
      smartState.kind === 'all' ? '' : smartState.kind,
      smartState.scope === 'all' ? '' : smartState.scope,
      smartState.portalId,
      cleanField(smartState.sender),
      smartState.dateFrom,
      smartState.dateTo,
    ].join('\t');
    sendIpc(`vault_search:${payload}`);
  };

  const scheduleSmartSearch = () => {
    clearTimeout(smartSearchTimer);
    smartSearchTimer = setTimeout(triggerSmartSearch, 90);
  };

  const resetSmartFilters = () => {
    smartState.text = '';
    smartState.kind = 'all';
    smartState.scope = 'all';
    smartState.portalId = '';
    smartState.sender = '';
    smartState.datePreset = 'any';
    smartState.dateFrom = '';
    smartState.dateTo = '';
    if (smartInputEl) smartInputEl.value = '';
    if (smartSenderInputEl) smartSenderInputEl.value = '';
    if (smartDateRowEl) smartDateRowEl.classList.remove('open');
    refreshSmartFilterHighlights();
    triggerSmartSearch();
  };

  const applyDatePreset = (preset) => {
    smartState.datePreset = preset;
    const now = new Date();
    const fmt = (d) =>
      `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    const today = fmt(now);
    if (preset === 'any') {
      smartState.dateFrom = '';
      smartState.dateTo = '';
    } else if (preset === 'today') {
      smartState.dateFrom = today;
      smartState.dateTo = today;
    } else if (preset === '7d') {
      const d = new Date(now);
      d.setDate(d.getDate() - 7);
      smartState.dateFrom = fmt(d);
      smartState.dateTo = today;
    } else if (preset === 'month') {
      smartState.dateFrom = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-01`;
      smartState.dateTo = today;
    }
    if (smartDateRowEl) smartDateRowEl.classList.toggle('open', preset === 'custom');
    if (smartDateFromEl) smartDateFromEl.value = smartState.dateFrom;
    if (smartDateToEl) smartDateToEl.value = smartState.dateTo;
    refreshSmartFilterHighlights();
    triggerSmartSearch();
  };

  const refreshSmartFilterHighlights = () => {
    if (!smartPanelEl) return;
    smartPanelEl.querySelectorAll('[data-wad-kind]').forEach((b) => {
      b.classList.toggle('active', b.getAttribute('data-wad-kind') === smartState.kind);
    });
    smartPanelEl.querySelectorAll('[data-wad-date]').forEach((b) => {
      b.classList.toggle('active', b.getAttribute('data-wad-date') === smartState.datePreset);
    });
    smartPanelEl.querySelectorAll('[data-wad-scope]').forEach((b) => {
      b.classList.toggle('active', b.getAttribute('data-wad-scope') === smartState.scope);
    });
    if (smartCatSelectEl) {
      const prev = smartState.portalId;
      smartCatSelectEl.textContent = '';
      const anyOpt = document.createElement('option');
      anyOpt.value = '';
      anyOpt.textContent = 'Semua Categorize';
      smartCatSelectEl.appendChild(anyOpt);
      state.portals.forEach((p) => {
        const opt = document.createElement('option');
        opt.value = p.id;
        opt.textContent = `Categorize: ${p.name}`;
        smartCatSelectEl.appendChild(opt);
      });
      smartCatSelectEl.value = prev;
    }
  };

  const openSmartSearch = (opts) => {
    ensureUi();
    closeDlPopover();
    if (!smartPanelEl) return;
    if (opts) {
      if (opts.kind !== undefined) smartState.kind = opts.kind;
      if (opts.portalId !== undefined) smartState.portalId = opts.portalId;
      if (opts.scope !== undefined) smartState.scope = opts.scope;
    }
    smartState.open = true;
    smartPanelEl.classList.add('open');
    if (smartBtnEl) smartBtnEl.classList.add('active');
    renderCategorizeBar();
    refreshSmartFilterHighlights();
    passiveDomVaultScan();
    if (Date.now() - lastIdbScanAt > 8000) scanWhatsAppIndexedDb(false);
    triggerSmartSearch();
    if (smartInputEl) {
      smartInputEl.value = smartState.text;
      setTimeout(() => smartInputEl.focus(), 25);
    }
  };

  const closeSmartSearch = () => {
    smartState.open = false;
    if (smartPanelEl) smartPanelEl.classList.remove('open');
    if (smartBtnEl) smartBtnEl.classList.remove('active');
    renderCategorizeBar();
  };

  const openQuickFileShelf = (catId) => {
    smartState.text = '';
    smartState.sender = '';
    smartState.scope = 'all';
    smartState.datePreset = 'any';
    smartState.dateFrom = '';
    smartState.dateTo = '';
    if (smartSenderInputEl) smartSenderInputEl.value = '';
    openSmartSearch({ kind: 'files', portalId: catId || '' });
  };

  const renderSmartSearchResult = (resp) => {
    if (!smartListEl || !smartChipsEl || !smartFooterEl) return;
    smartChipsEl.textContent = '';
    (resp.chips || []).forEach((chip) => {
      const sp = document.createElement('span');
      sp.className = 'wad-sp-chip';
      sp.textContent = chip.replace('Portal:', 'Categorize:');
      smartChipsEl.appendChild(sp);
    });

    const stats = resp.stats || {};
    state.vaultMessages = stats.messages || state.vaultMessages;
    state.vaultFiles = stats.files || state.vaultFiles;
    smartFooterEl.textContent = '';
    const leftInfo = document.createElement('span');
    leftInfo.textContent = `🔒 Brankas ${stats.account || state.vaultAccount} · ${stats.messages || 0} pesan · ${stats.files || 0} file`;

    const rightBtns = document.createElement('div');
    rightBtns.style.display = 'flex';
    rightBtns.style.gap = '5px';

    const syncBtn = document.createElement('button');
    syncBtn.type = 'button';
    syncBtn.className = 'wad-mini-btn';
    syncBtn.textContent = '↻ Sinkron';
    syncBtn.addEventListener('click', (ev) => {
      ev.stopPropagation();
      scanWhatsAppIndexedDb(true);
    });

    const dlLink = document.createElement('button');
    dlLink.type = 'button';
    dlLink.className = 'wad-mini-btn';
    dlLink.textContent = '⚙ Unduhan';
    dlLink.addEventListener('click', (ev) => {
      ev.stopPropagation();
      toggleDlPopover();
    });
    rightBtns.append(syncBtn, dlLink);
    smartFooterEl.append(leftInfo, rightBtns);

    smartListEl.textContent = '';
    const items = resp.items || [];
    if (items.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'wad-empty-msg';
      empty.textContent =
        'Belum ada hasil cocok untuk filter ini. Klik "↻ Sinkron" di bawah untuk memindai riwayat lokal WhatsApp, atau ubah filter.';
      smartListEl.appendChild(empty);
      return;
    }

    const kindLabel = {
      pdf: 'PDF',
      excel: 'Excel',
      word: 'Word',
      ppt: 'PPT',
      image: 'Foto',
      video: 'Video',
      voice: 'Voice Note',
      link: 'Link',
      file: 'File',
      note: '⭐ Ditandai',
    };

    items.forEach((it) => {
      const row = document.createElement('div');
      row.className = 'wad-res-item';
      row.addEventListener('click', () => {
        closeSmartSearch();
        jumpToChatByName(it.chat);
      });

      const top = document.createElement('div');
      top.className = 'wad-res-top';
      const chatEl = document.createElement('div');
      chatEl.className = 'wad-res-chat';
      chatEl.textContent = it.chat;
      const metaEl = document.createElement('div');
      metaEl.className = 'wad-res-meta';
      metaEl.textContent = `${it.date}${it.time ? ' · ' + it.time : ''}`;
      top.append(chatEl, metaEl);

      const body = document.createElement('div');
      body.className = 'wad-res-body';
      const prefix = it.sender && it.sender !== it.chat ? `${it.sender}: ` : '';
      body.textContent = `${prefix}${it.fileName || it.text}`;

      const foot = document.createElement('div');
      foot.className = 'wad-res-foot';

      const scopeTag = document.createElement('span');
      scopeTag.className = 'wad-tag';
      scopeTag.textContent = it.isGroup ? 'Grup' : 'Personal';
      foot.appendChild(scopeTag);

      if (it.portal) {
        const pTag = document.createElement('span');
        pTag.className = 'wad-tag accent';
        pTag.textContent = it.portal;
        foot.appendChild(pTag);
      }

      if (it.kind && it.kind !== 'text') {
        const kTag = document.createElement('span');
        kTag.className = 'wad-tag accent';
        kTag.textContent = it.fileName
          ? `${kindLabel[it.kind] || 'File'} · ${it.fileName}`
          : kindLabel[it.kind] || 'File';
        foot.appendChild(kTag);
      }

      if (it.localExists && it.localPath) {
        const openBtn = document.createElement('button');
        openBtn.type = 'button';
        openBtn.className = 'wad-mini-btn';
        openBtn.textContent = 'Buka File';
        openBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          sendIpc(`open_file:${it.localPath}`);
        });
        const revBtn = document.createElement('button');
        revBtn.type = 'button';
        revBtn.className = 'wad-mini-btn';
        revBtn.textContent = 'Folder';
        revBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          sendIpc(`reveal_file:${it.localPath}`);
        });
        foot.append(openBtn, revBtn);
      }

      row.append(top, body, foot);
      smartListEl.appendChild(row);
    });
  };

  // --- Resilient Search Bar Finder & Native Sidebar Mount ---
  const findWaSearchInput = () => {
    const side = document.getElementById('side');
    if (!side) return null;
    return (
      side.querySelector('input[aria-label*="Cari"], input[aria-label*="Search"]') ||
      side.querySelector('input[placeholder*="Cari"], input[placeholder*="Search"]') ||
      side.querySelector('[role="textbox"][aria-label*="Cari"], [role="textbox"][aria-label*="Search"]') ||
      side.querySelector('[data-tab="3"]') ||
      side.querySelector('input[type="text"]') ||
      side.querySelector('div[contenteditable="true"]')
    );
  };

  const mountNativeSidebarHooks = () => {
    const side = document.getElementById('side');
    const pane = document.getElementById('pane-side');
    if (!side || !pane) return;

    if (!catWrapEl || !catWrapEl.isConnected) {
      catWrapEl = document.createElement('div');
      catWrapEl.id = 'wad-cat-wrap';

      catBarEl = document.createElement('div');
      catBarEl.id = 'wad-portal-bar';
      catBarEl.addEventListener(
        'wheel',
        (ev) => {
          if (Math.abs(ev.deltaY) > Math.abs(ev.deltaX)) catBarEl.scrollLeft += ev.deltaY;
        },
        { passive: true }
      );

      catToolsEl = document.createElement('div');
      catToolsEl.id = 'wad-cat-tools';

      catWrapEl.append(catBarEl, catToolsEl);
      pane.parentNode.insertBefore(catWrapEl, pane);

      catListOverlayEl = document.createElement('div');
      catListOverlayEl.id = 'wad-cat-list';
      pane.parentNode.insertBefore(catListOverlayEl, pane.nextSibling);

      renderCategorizeBar();
      renderCategorizeListOverlay();
    }

    if (!smartBtnEl || !smartBtnEl.isConnected) {
      const searchIn = findWaSearchInput();
      if (searchIn) {
        let host = searchIn.parentElement;
        while (host && host !== side) {
          const r = host.getBoundingClientRect();
          if (r.width >= 180 && r.height >= 30 && r.height <= 56) break;
          host = host.parentElement;
        }
        if (host && host !== side) {
          if (getComputedStyle(host).position === 'static') host.style.position = 'relative';
          smartBtnEl = document.createElement('button');
          smartBtnEl.id = 'wad-smart-btn';
          smartBtnEl.type = 'button';
          smartBtnEl.title = 'Cari Pintar (Jenis file, tanggal, grup/personal, Categorize) · Ctrl+Shift+F';
          smartBtnEl.innerHTML =
            '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><line x1="4" y1="6" x2="20" y2="6"/><circle cx="9" cy="6" r="2" fill="currentColor"/><line x1="4" y1="12" x2="20" y2="12"/><circle cx="15" cy="12" r="2" fill="currentColor"/><line x1="4" y1="18" x2="20" y2="18"/><circle cx="11" cy="18" r="2" fill="currentColor"/></svg><span>Pintar</span>';
          smartBtnEl.addEventListener('click', (ev) => {
            ev.stopPropagation();
            ev.preventDefault();
            if (smartState.open) closeSmartSearch();
            else openSmartSearch({ portalId: activeCatId });
          });
          host.appendChild(smartBtnEl);
        }
      }
    }
  };

  // --- Accurate Account Detector & Fixed #main Header Active Chat Tracker ---
  const extractMainHeaderChatTitle = () => {
    if (isPaneSideVisible()) {
      const selectedRow = document.querySelector('#pane-side [aria-selected="true"]');
      if (selectedRow && selectedRow.getBoundingClientRect().height >= 40) {
        const info = extractRowInfo(selectedRow);
        if (info.title && !isJunkTitle(info.title)) return info.title;
      }
    }
    const header = document.querySelector('#main header');
    if (!header) return '';
    const candidates = Array.from(header.querySelectorAll('span[dir="auto"], span[title], div[role="button"] span'))
      .map((el) => ({
        text: cleanField(el.getAttribute('title') || el.textContent || ''),
        rect: el.getBoundingClientRect(),
        inBtn: Boolean(el.closest('button')),
      }))
      .filter((x) => x.text && !x.inBtn && x.rect.height > 0 && !isJunkTitle(x.text))
      .sort((a, b) => a.rect.top - b.rect.top);
    return candidates.length > 0 ? candidates[0].text : '';
  };

  const detectAccountAndActiveChat = () => {
    try {
      let rawWid =
        window.localStorage.getItem('last-wid-md') ||
        window.localStorage.getItem('last-wid') ||
        '';
      if (!rawWid) {
        const selfChat = detectedChats.find(
          (c) => /\((anda|you)\)\s*$/i.test(c.title) && /\d{7,}/.test(c.title.replace(/\D/g, ''))
        );
        if (selfChat) rawWid = selfChat.title.replace(/\D/g, '');
      }
      if (rawWid && rawWid !== lastBoundAccount) {
        lastBoundAccount = rawWid;
        sendIpc(`set_account:${cleanField(rawWid)}`);
      }
    } catch (_) {}

    const main = document.getElementById('main');
    if (main) {
      const header = main.querySelector('header');
      if (header) {
        const chatTitle = extractMainHeaderChatTitle();
        const headerText = (header.innerText || '').toLowerCase();
        const isGroup =
          headerText.includes(',') ||
          headerText.includes('peserta') ||
          headerText.includes('member') ||
          headerText.includes('info grup') ||
          headerText.includes('group info');
        if (chatTitle && (chatTitle !== lastActiveChat || isGroup !== lastActiveIsGroup)) {
          if (chatTitle !== lastActiveChat && selectedMsgMap.size > 0) {
            clearMessageSelection();
          }
          lastActiveChat = chatTitle;
          lastActiveIsGroup = isGroup;
          sendIpc(`active_chat:${cleanField(chatTitle)}\t${isGroup ? '1' : '0'}`);
        }
      }
    }
  };

  const parsePrePlainDate = (pre) => {
    const m = String(pre || '').match(/\[([^\]]+)\]\s*([^:]+):/);
    if (!m) return null;
    const stamp = m[1];
    const sender = cleanField(m[2]);
    const timeM = stamp.match(/(\d{1,2}[:.]\d{2})/);
    const timeHm = timeM ? timeM[1].replace('.', ':').padStart(5, '0') : '';
    const dateM = stamp.match(/(\d{1,2})\/(\d{1,2})\/(\d{4})/);
    let dateYmd = '';
    if (dateM) {
      const a = parseInt(dateM[1], 10);
      const b = parseInt(dateM[2], 10);
      const y = dateM[3];
      let day = a;
      let month = b;
      if (b > 12 && a <= 12) {
        month = a;
        day = b;
      }
      if (month >= 1 && month <= 12 && day >= 1 && day <= 31) {
        dateYmd = `${y}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
      }
    }
    return { sender, timeHm, dateYmd };
  };

  const localTodayYmd = () => {
    const d = new Date();
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  };

  const passiveDomVaultScan = () => {
    if (state.locked) return;
    const batch = [];
    const today = localTodayYmd();

    if (isPaneSideVisible()) {
      const rows = getChatRows();
      for (const row of rows) {
        if (batch.length >= 25) break;
        if (row.getBoundingClientRect().height < 40) continue;
        const info = extractRowInfo(row);
        if (!info.title || isJunkTitle(info.title) || !info.preview) continue;
        const lower = info.preview.toLowerCase();
        if (lower.includes('sekali lihat') || lower.includes('view once')) continue;

        let sender = info.title;
        let body = info.preview;
        const colonIdx = info.preview.indexOf(':');
        if (info.isGroup && colonIdx > 0 && colonIdx < 36) {
          sender = info.preview.slice(0, colonIdx).trim();
          body = info.preview.slice(colonIdx + 1).trim();
        }
        const fileM = body.match(
          /[^\n\r]{1,120}\.(pdf|xlsx|xls|csv|docx|doc|pptx|ppt|zip|rar|mp4|mp3|ogg|jpg|jpeg|png|webp)\b/i
        );
        const fileName = fileM ? fileM[0].trim() : info.rowMediaKind === 'file' ? body.slice(0, 90) : '';
        const explicitKind = fileM ? '' : info.rowMediaKind;

        const key = `row|${info.title}|${sender}|${info.timeHm}|${explicitKind}|${fileName}|${body.slice(0, 44)}`;
        if (ingestedKeys.has(key)) continue;
        ingestedKeys.add(key);

        batch.push(
          [
            cleanField(info.title),
            info.isGroup ? '1' : '0',
            cleanField(sender),
            today,
            info.timeHm,
            explicitKind,
            cleanField(fileName),
            cleanField(body).slice(0, 320),
          ].join('\t')
        );
      }
    }

    const main = document.getElementById('main');
    if (main && lastActiveChat && !isJunkTitle(lastActiveChat)) {
      const bubbles = main.querySelectorAll('[data-pre-plain-text]');
      for (const el of bubbles) {
        if (batch.length >= 60) break;
        const rawText = cleanField(el.innerText || '');
        const lower = rawText.toLowerCase();
        if (!rawText || lower.includes('sekali lihat') || lower.includes('view once')) continue;

        const pre = el.getAttribute('data-pre-plain-text') || '';
        const parsed = parsePrePlainDate(pre);
        const sender = parsed ? parsed.sender : lastActiveChat;
        const dateYmd = (parsed && parsed.dateYmd) || today;
        const timeHm = (parsed && parsed.timeHm) || '';

        const fileMatch = rawText.match(
          /[^\n\r]{1,120}\.(pdf|xlsx|xls|csv|docx|doc|pptx|ppt|zip|rar|mp4|mp3|ogg|jpg|jpeg|png|webp)\b/i
        );
        const fileName = fileMatch ? fileMatch[0].trim() : '';
        let explicitKind = '';
        if (!fileName) {
          if (el.querySelector('img[src^="blob:"], img[src^="data:image"]')) explicitKind = 'image';
          else if (el.querySelector('audio, span[data-icon*="audio"], span[data-icon*="ptt"]')) explicitKind = 'voice';
          else if (el.querySelector('video, span[data-icon*="video"], span[data-icon*="media-play"]')) explicitKind = 'video';
          else if (el.querySelector('[data-icon*="doc"], [data-icon*="description"]')) explicitKind = 'file';
        }

        const key = `msg|${lastActiveChat}|${sender}|${dateYmd}|${timeHm}|${explicitKind}|${fileName}|${rawText.slice(0, 48)}`;
        if (ingestedKeys.has(key)) continue;
        ingestedKeys.add(key);

        batch.push(
          [
            cleanField(lastActiveChat),
            lastActiveIsGroup ? '1' : '0',
            cleanField(sender),
            dateYmd,
            timeHm,
            explicitKind,
            cleanField(fileName),
            cleanField(rawText).slice(0, 360),
          ].join('\t')
        );
      }
    }

    if (batch.length > 0) {
      sendIpc(`vault_ingest:${batch.join('\n')}`);
    }
  };

  // --- Command Palette Helpers ---
  const looksLikePhone = (raw) => {
    const cleaned = raw.trim().replace(/[\s\-().]/g, '');
    return /^\+?\d{7,15}$/.test(cleaned);
  };

  const insertSnippetText = (text) => {
    const composer =
      document.querySelector('footer div[contenteditable="true"][role="textbox"]') ||
      document.querySelector('footer div[contenteditable="true"]');
    if (composer) {
      composer.focus();
      try {
        document.execCommand('insertText', false, text);
        showToast('Template dimasukkan ke kotak chat');
        return;
      } catch (_) {}
    }
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).catch(() => {});
    }
    showToast('Buka chat dulu — template disalin ke clipboard');
  };

  const buildEntries = (query) => {
    const q = query.trim().toLowerCase();
    const entries = [];

    if (looksLikePhone(query)) {
      const raw = query.trim();
      entries.push({
        title: `Chat langsung ke ${raw}`,
        sub: 'Buka obrolan WhatsApp tanpa menyimpan nomor ke kontak',
        kbd: 'Enter',
        run: () => {
          sendIpc(`open_phone:${raw}`);
          closePalette();
        },
      });
    }

    const actions = [
      {
        title: 'Cari Pintar (File, Tanggal, Grup/Personal, Categorize)',
        sub: `Brankas ${state.vaultAccount} · ${state.vaultMessages} pesan & ${state.vaultFiles} file terindeks lokal`,
        kbd: 'Ctrl+Shift+F',
        run: () => {
          closePalette();
          openSmartSearch();
        },
      },
      {
        title: '+ Buat Categorize & Pilih Grup / Chat',
        sub: 'Kelompokkan grup Kerja, Kampus, Tugas ke satu tab rapi',
        run: () => {
          closePalette();
          openCategorizeModal(null, null);
        },
      },
      {
        title: 'Sinkron Ulang Indeks Chat & File Lokal (Brankas)',
        sub: 'Pindai ulang daftar grup, pesan, dan lampiran dari cache lokal WhatsApp',
        run: () => {
          closePalette();
          scanWhatsAppIndexedDb(true);
        },
      },
      {
        title: 'Lompat ke Chat Belum Dibaca di Categorize Aktif',
        sub: 'Pindah satu per satu ke chat unread tanpa tercampur grup lain',
        kbd: 'Alt+U',
        run: () => {
          closePalette();
          jumpToNextUnreadInActiveCat();
        },
      },
      {
        title: 'Pilih Folder Unduhan Default…',
        sub: `Saat ini: ${state.downloadDir || 'Downloads\\WhatsApp'}`,
        run: () => {
          closePalette();
          sendIpc('pick_download_dir');
        },
      },
      {
        title: 'Unduhan: Tanya Lokasi Simpan Setiap Kali (Save As)',
        sub: 'Jika OFF, langsung simpan ke folder default + notifikasi berhasil',
        pill: state.downloadAsk ? 'ON' : 'OFF',
        pillOn: state.downloadAsk,
        run: () => sendIpc('toggle_download_ask'),
      },
      {
        title: 'Unduhan: Auto-Rapi Folder per Categorize & Chat',
        sub: 'Simpan otomatis ke <Folder>\\<Categorize>\\<Nama Chat>\\file',
        pill: state.downloadOrganize ? 'ON' : 'OFF',
        pillOn: state.downloadOrganize,
        run: () => sendIpc('toggle_download_organize'),
      },
      {
        title: 'Unduhan: Buka File Otomatis Setelah Unduh',
        sub: 'Langsung buka PDF/Excel/Word/Foto di aplikasi default Windows begitu tersimpan',
        pill: state.downloadAutoOpen ? 'ON' : 'OFF',
        pillOn: state.downloadAutoOpen,
        run: () => sendIpc('toggle_download_auto_open'),
      },
      {
        title: 'Lihat Pesan ⭐ Ditandai (Bookmark Lokal)',
        sub: 'Pilih pesan dengan Ctrl+Klik lalu klik ⭐ Tandai untuk menyimpan permanen',
        run: () => {
          closePalette();
          openSmartSearch({ kind: 'note' });
        },
      },
      {
        title: 'Buka Folder Unduhan Sekarang',
        sub: state.downloadDir || 'Lihat file yang baru diunduh dari WhatsApp',
        run: () => {
          closePalette();
          sendIpc('open_downloads');
        },
      },
      {
        title: 'Buka Folder Brankas Lokal Akun Ini',
        sub: `Data Categorize & arsip nomor ${state.vaultAccount}`,
        run: () => {
          closePalette();
          sendIpc('open_vault_dir');
        },
      },
      {
        title: 'Reset Folder Unduhan ke Default',
        sub: 'Kembalikan lokasi simpan ke Downloads\\WhatsApp',
        run: () => sendIpc('reset_download_dir'),
      },
      {
        title: 'Kedipkan Taskbar saat Chat Masuk',
        sub: 'Default OFF agar taskbar auto-hide Windows tidak ikut muncul terus',
        pill: state.taskbarFlash ? 'ON' : 'OFF',
        pillOn: state.taskbarFlash,
        run: () => sendIpc('toggle_taskbar_flash'),
      },
      {
        title: 'Privacy Shield (Blur Chat)',
        sub: 'Samarkan chat & notifikasi saat di tempat umum',
        pill: state.privacy ? 'ON' : 'OFF',
        pillOn: state.privacy,
        kbd: 'Ctrl+Alt+P',
        run: () => sendIpc('toggle_privacy'),
      },
      {
        title: 'Anti-Screenshot / Share Screen Shield',
        sub: 'Sembunyikan jendela WhatsApp dari Zoom, Meet, OBS & Snipping Tool',
        pill: state.captureShield ? 'ON' : 'OFF',
        pillOn: state.captureShield,
        run: () => sendIpc('toggle_capture_shield'),
      },
      {
        title: 'Mode Fokus (Senyapkan Notifikasi)',
        sub: 'Matikan suara WebView2 dan pop-up pesan sementara',
        pill: state.focus ? 'ON' : 'OFF',
        pillOn: state.focus,
        run: () => sendIpc('toggle_focus'),
      },
      {
        title: 'Always on Top (Pin di Atas)',
        sub: 'Tahan jendela WhatsApp di atas aplikasi lain',
        pill: state.aot ? 'ON' : 'OFF',
        pillOn: state.aot,
        kbd: 'Ctrl+Alt+T',
        run: () => sendIpc('toggle_aot'),
      },
      {
        title: 'Mini Floating Mode',
        sub: 'Ubah ke ukuran ramping di pojok kanan + Always on Top',
        pill: state.mini ? 'ON' : 'OFF',
        pillOn: state.mini,
        run: () => sendIpc('toggle_mini'),
      },
      {
        title: 'Kunci Aplikasi Sekarang (Windows Hello)',
        sub: 'Tutup layar dan buka kembali dengan sidik jari, wajah, atau PIN Windows',
        pill: state.appLock ? 'ON' : 'OFF',
        pillOn: state.appLock,
        kbd: 'Ctrl+Alt+L',
        run: () => {
          closePalette();
          sendIpc('lock_now');
        },
      },
      {
        title: 'Buka Akun ke-2 (Multi-Akun)',
        sub: 'Jalankan akun WhatsApp kedua di jendela terpisah dengan runtime bersama',
        run: () => {
          closePalette();
          sendIpc('open_second_account');
        },
      },
      {
        title: 'Hemat RAM Sekarang (Trim Memori WebView2)',
        sub: 'Pangkas memori idle pada proses WebView2 secara instan',
        run: () => {
          closePalette();
          sendIpc('trim_ram');
        },
      },
      {
        title: 'Boss Panic Hide',
        sub: 'Sembunyikan seketika + aktifkan Privacy Shield, Fokus & Anti-Screenshot',
        kbd: 'Ctrl+Alt+X',
        run: () => {
          closePalette();
          sendIpc('panic_boss');
        },
      },
      {
        title: `Zoom Tampilan (${state.zoom}%) — Reset ke 100%`,
        sub: 'Atau gunakan Ctrl++ / Ctrl+- / Ctrl+0',
        kbd: 'Ctrl+0',
        run: () => sendIpc('zoom_reset'),
      },
      {
        title: '+ Tambah Template Balasan Cepat',
        sub: 'Simpan teks balasan yang sering dipakai',
        run: () => openAddSnippetForm(),
      },
      {
        title: 'Muat Ulang WhatsApp Web',
        sub: 'Segarkan halaman jika koneksi tersendat',
        run: () => {
          closePalette();
          sendIpc('reload');
        },
      },
    ];

    state.snippets.forEach((snip, idx) => {
      const hay = `${snip.t} ${snip.b} template balasan`.toLowerCase();
      if (!q || hay.includes(q)) {
        entries.push({
          title: `Template: ${snip.t}`,
          sub: snip.b,
          snippetIndex: idx,
          run: () => {
            closePalette();
            insertSnippetText(snip.b);
          },
        });
      }
    });

    actions.forEach((act) => {
      const hay = `${act.title} ${act.sub}`.toLowerCase();
      if (!q || hay.includes(q)) {
        entries.push(act);
      }
    });

    return entries;
  };

  const renderList = () => {
    if (!listEl || !searchInput) return;
    currentEntries = buildEntries(searchInput.value);
    if (activeIndex >= currentEntries.length) activeIndex = 0;

    listEl.textContent = '';
    if (currentEntries.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'wad-empty-msg';
      empty.textContent = 'Tidak ada hasil. Ketik nomor HP (mis. 0812...) untuk chat langsung.';
      listEl.appendChild(empty);
      return;
    }

    currentEntries.forEach((entry, idx) => {
      const row = document.createElement('div');
      row.className = idx === activeIndex ? 'wad-row active' : 'wad-row';
      row.addEventListener('mouseenter', () => {
        activeIndex = idx;
        updateActiveClass();
      });
      row.addEventListener('click', () => entry.run());

      const main = document.createElement('div');
      main.className = 'wad-row-main';
      const title = document.createElement('div');
      title.className = 'wad-row-title';
      title.textContent = entry.title;
      const sub = document.createElement('div');
      sub.className = 'wad-row-sub';
      sub.textContent = entry.sub;
      main.append(title, sub);

      const right = document.createElement('div');
      right.className = 'wad-row-right';
      if (entry.pill) {
        const pill = document.createElement('span');
        pill.className = entry.pillOn ? 'wad-pill on' : 'wad-pill';
        pill.textContent = entry.pill;
        right.appendChild(pill);
      }
      if (entry.kbd) {
        const kbd = document.createElement('span');
        kbd.className = 'wad-kbd';
        kbd.textContent = entry.kbd;
        right.appendChild(kbd);
      }
      if (typeof entry.snippetIndex === 'number') {
        const del = document.createElement('button');
        del.type = 'button';
        del.className = 'wad-del';
        del.title = 'Hapus template';
        del.textContent = '×';
        del.addEventListener('click', (ev) => {
          ev.stopPropagation();
          sendIpc(`delete_snippet:${entry.snippetIndex}`);
        });
        right.appendChild(del);
      }

      row.append(main, right);
      listEl.appendChild(row);
    });
  };

  const updateActiveClass = () => {
    if (!listEl) return;
    Array.from(listEl.children).forEach((el, i) => {
      el.classList.toggle('active', i === activeIndex);
    });
  };

  const openAddSnippetForm = () => {
    if (!addForm || !titleInput) return;
    addForm.classList.add('open');
    titleInput.focus();
  };

  const closeAddSnippetForm = () => {
    if (!addForm) return;
    addForm.classList.remove('open');
    if (titleInput) titleInput.value = '';
    if (bodyInput) bodyInput.value = '';
  };

  const openPalette = () => {
    ensureUi();
    if (!overlay || !searchInput) return;
    closeSmartSearch();
    closeDlPopover();
    closeAddSnippetForm();
    overlay.classList.add('open');
    searchInput.value = '';
    activeIndex = 0;
    renderList();
    searchInput.focus();
  };

  const closePalette = () => {
    if (!overlay) return;
    closeAddSnippetForm();
    overlay.classList.remove('open');
  };

  const buildSmartPanel = () => {
    smartPanelEl = document.createElement('div');
    smartPanelEl.id = 'wad-smart-panel';

    const head = document.createElement('div');
    head.className = 'wad-sp-head';
    smartInputEl = document.createElement('input');
    smartInputEl.id = 'wad-smart-input';
    smartInputEl.type = 'text';
    smartInputEl.placeholder = 'Cari pintar (mis. excel dari budi minggu lalu di kerja)';
    smartInputEl.addEventListener('input', () => {
      smartState.text = smartInputEl.value;
      scheduleSmartSearch();
    });
    smartInputEl.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        closeSmartSearch();
      }
    });
    const resetBtn = document.createElement('button');
    resetBtn.type = 'button';
    resetBtn.className = 'wad-mini-btn';
    resetBtn.textContent = 'Reset';
    resetBtn.addEventListener('click', resetSmartFilters);
    const closeBtn = document.createElement('button');
    closeBtn.type = 'button';
    closeBtn.className = 'wad-del';
    closeBtn.textContent = '×';
    closeBtn.addEventListener('click', closeSmartSearch);
    head.append(smartInputEl, resetBtn, closeBtn);

    smartChipsEl = document.createElement('div');
    smartChipsEl.className = 'wad-sp-chips';

    const filters = document.createElement('div');
    filters.className = 'wad-sp-filters';

    const kindRow = document.createElement('div');
    kindRow.className = 'wad-sp-row';
    [
      ['all', 'Semua'],
      ['files', 'Semua File'],
      ['pdf', 'PDF'],
      ['excel', 'Excel'],
      ['word', 'Word'],
      ['ppt', 'PPT'],
      ['image', 'Foto'],
      ['video', 'Video'],
      ['voice', 'VN'],
      ['link', 'Link'],
      ['note', '⭐ Ditandai'],
    ].forEach(([val, lbl]) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'wad-fchip';
      b.setAttribute('data-wad-kind', val);
      b.textContent = lbl;
      b.addEventListener('click', () => {
        smartState.kind = val;
        refreshSmartFilterHighlights();
        triggerSmartSearch();
      });
      kindRow.appendChild(b);
    });

    const datePresetRow = document.createElement('div');
    datePresetRow.className = 'wad-sp-row';
    [
      ['any', 'Kapan saja'],
      ['today', 'Hari ini'],
      ['7d', '7 hari'],
      ['month', 'Bulan ini'],
      ['custom', 'Rentang tanggal…'],
    ].forEach(([val, lbl]) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'wad-fchip';
      b.setAttribute('data-wad-date', val);
      b.textContent = lbl;
      b.addEventListener('click', () => applyDatePreset(val));
      datePresetRow.appendChild(b);
    });

    smartDateRowEl = document.createElement('div');
    smartDateRowEl.className = 'wad-sp-dates';
    smartDateFromEl = document.createElement('input');
    smartDateFromEl.type = 'date';
    smartDateFromEl.className = 'wad-sp-select';
    smartDateToEl = document.createElement('input');
    smartDateToEl.type = 'date';
    smartDateToEl.className = 'wad-sp-select';
    const onDateChange = () => {
      smartState.dateFrom = smartDateFromEl.value;
      smartState.dateTo = smartDateToEl.value;
      triggerSmartSearch();
    };
    smartDateFromEl.addEventListener('change', onDateChange);
    smartDateToEl.addEventListener('change', onDateChange);
    smartDateRowEl.append('Dari', smartDateFromEl, 's/d', smartDateToEl);

    const scopeRow = document.createElement('div');
    scopeRow.className = 'wad-sp-row';
    [
      ['all', 'Semua'],
      ['group', 'Grup'],
      ['personal', 'Personal'],
    ].forEach(([val, lbl]) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'wad-fchip';
      b.setAttribute('data-wad-scope', val);
      b.textContent = lbl;
      b.addEventListener('click', () => {
        smartState.scope = val;
        refreshSmartFilterHighlights();
        triggerSmartSearch();
      });
      scopeRow.appendChild(b);
    });

    smartCatSelectEl = document.createElement('select');
    smartCatSelectEl.className = 'wad-sp-select';
    smartCatSelectEl.addEventListener('change', () => {
      smartState.portalId = smartCatSelectEl.value;
      triggerSmartSearch();
    });
    scopeRow.appendChild(smartCatSelectEl);

    smartSenderInputEl = document.createElement('input');
    smartSenderInputEl.type = 'text';
    smartSenderInputEl.className = 'wad-sp-small-input';
    smartSenderInputEl.placeholder = 'Pengirim…';
    smartSenderInputEl.addEventListener('input', () => {
      smartState.sender = smartSenderInputEl.value;
      scheduleSmartSearch();
    });
    scopeRow.appendChild(smartSenderInputEl);

    filters.append(kindRow, datePresetRow, smartDateRowEl, scopeRow);

    smartListEl = document.createElement('div');
    smartListEl.id = 'wad-smart-list';

    smartFooterEl = document.createElement('div');
    smartFooterEl.id = 'wad-smart-footer';

    smartPanelEl.append(head, smartChipsEl, filters, smartListEl, smartFooterEl);
    document.body.appendChild(smartPanelEl);
  };

  // --- v0.8.0 Power-User Suite: Ctrl+Click Multi-Select, Clean Copy, Multi-Download ZIP, Direct File Open & VN Speed ---
  const DOC_EXT_RE =
    /[^\n\r]{1,120}\.(pdf|xlsx|xls|xlsm|csv|docx|doc|pptx|ppt|zip|rar|7z|txt|mp4|mp3|ogg|jpg|jpeg|png|webp)\b/i;

  const getMainMessageRows = () => {
    const main = document.getElementById('main');
    if (!main) return [];
    const list = Array.from(main.querySelectorAll('[data-id]')).filter(
      (el) => el.querySelector('.message-in, .message-out, [data-pre-plain-text]') || el.classList.contains('message-in') || el.classList.contains('message-out')
    );
    if (list.length > 0) return list;
    return Array.from(main.querySelectorAll('.message-in, .message-out'));
  };

  const findMessageRowFromTarget = (target) => {
    const main = document.getElementById('main');
    if (!main || !main.contains(target)) return null;
    if (target.closest('header, footer, #wad-sel-bar, .wad-open-wrap')) return null;
    const byId = target.closest('[data-id]');
    if (byId && main.contains(byId)) return byId;
    const byClass = target.closest('.message-in, .message-out');
    return byClass && main.contains(byClass) ? byClass : null;
  };

  let wadMidSeq = 1;
  const msgKeyOf = (el) => {
    const did = el.getAttribute('data-id');
    if (did) return did;
    if (!el.dataset.wadMid) {
      el.dataset.wadMid = `wadm_${wadMidSeq++}`;
    }
    return el.dataset.wadMid;
  };

  const extractBubbleFileName = (row) => {
    const clone = row.cloneNode(true);
    clone.querySelectorAll('.wad-open-wrap').forEach((n) => n.remove());
    const text = cleanField(clone.innerText || '');
    const m = text.match(DOC_EXT_RE);
    if (m) return cleanField(m[0]);
    const titleSpan = row.querySelector('span[title*="."]');
    if (titleSpan) {
      const t = cleanField(titleSpan.getAttribute('title') || '');
      if (DOC_EXT_RE.test(t)) return t;
    }
    return '';
  };

  const extractBubbleInlineImage = (row) => {
    const imgs = Array.from(row.querySelectorAll('img[src^="blob:"], img[src^="data:image"]'));
    return imgs.find((img) => {
      const r = img.getBoundingClientRect();
      return Math.max(img.naturalWidth || 0, r.width) >= 110 && Math.max(img.naturalHeight || 0, r.height) >= 80;
    }) || null;
  };

  const findDownloadTriggerInRow = (row) => {
    const candidates = Array.from(row.querySelectorAll('button, [role="button"]')).filter(
      (b) => !b.closest('.wad-open-wrap')
    );
    const byLabel = candidates.find((b) => {
      const lbl = `${b.getAttribute('aria-label') || ''} ${b.getAttribute('title') || ''} ${b.textContent || ''}`.toLowerCase();
      return /unduh|download|simpan|save/.test(lbl);
    });
    if (byLabel) return byLabel;
    const byIcon = candidates.find((b) =>
      Boolean(b.querySelector('[data-icon*="download"], [data-icon*="doc"], svg'))
    );
    return byIcon || null;
  };

  const triggerBlobImageDownload = async (imgEl, index) => {
    try {
      const src = imgEl.getAttribute('src');
      if (!src) return false;
      const res = await fetch(src);
      const blob = await res.blob();
      const ext = blob.type.includes('png') ? 'png' : blob.type.includes('webp') ? 'webp' : 'jpg';
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `WhatsApp_Foto_${String(index).padStart(2, '0')}.${ext}`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 4000);
      return true;
    } catch (_) {
      return false;
    }
  };

  const extractMessageData = (row) => {
    const preEl = row.querySelector('[data-pre-plain-text]');
    const pre = preEl ? preEl.getAttribute('data-pre-plain-text') || '' : '';
    const parsed = parsePrePlainDate(pre);
    const isOut = Boolean(row.classList.contains('message-out') || row.querySelector('.message-out'));
    const sender = parsed
      ? parsed.sender
      : isOut
        ? 'Anda'
        : lastActiveChat || 'Pengirim';
    const timeHm = (parsed && parsed.timeHm) || '';
    const dateShort =
      parsed && parsed.dateYmd
        ? `${parsed.dateYmd.slice(8, 10)}/${parsed.dateYmd.slice(5, 7)}`
        : '';

    const selectableParts = Array.from(row.querySelectorAll('.selectable-text'))
      .filter((el) => !el.closest('.wad-open-wrap'))
      .map((el) => stripBidi(el.innerText || '').trim())
      .filter(Boolean);

    let body = selectableParts.join('\n').trim();
    const fileName = extractBubbleFileName(row);
    const hasImg = Boolean(extractBubbleInlineImage(row));

    if (!body) {
      const clone = row.cloneNode(true);
      clone.querySelectorAll('.wad-open-wrap').forEach((n) => n.remove());
      body = stripBidi(clone.innerText || '')
        .replace(/\b\d{1,2}[:.]\d{2}\s*$/gm, '')
        .trim();
    }

    return {
      sender,
      dateShort,
      timeHm,
      body,
      fileName,
      hasImg,
      hasDownloadable: Boolean(fileName || hasImg || findDownloadTriggerInRow(row)),
    };
  };

  const getOrderedSelectedRows = () => {
    const all = getMainMessageRows();
    const ordered = [];
    for (const row of all) {
      const k = msgKeyOf(row);
      if (selectedMsgMap.has(k)) {
        ordered.push(row);
      }
    }
    return ordered;
  };

  const formatSelectedMessages = (mode) => {
    const rows = getOrderedSelectedRows();
    if (rows.length === 0) return '';
    const items = rows.map(extractMessageData);

    if (mode === 'plain') {
      return items
        .map((it) => {
          const line = it.body || (it.fileName ? `[File: ${it.fileName}]` : it.hasImg ? '[Foto]' : '');
          return line.trim();
        })
        .filter(Boolean)
        .join('\n\n');
    }

    // "Rapi" mode: merges consecutive messages from the same sender cleanly.
    const blocks = [];
    let lastSender = '';
    for (const it of items) {
      const stamp = [it.dateShort, it.timeHm].filter(Boolean).join(' ');
      let text = it.body;
      if (it.fileName && !text.toLowerCase().includes(it.fileName.toLowerCase())) {
        text = text ? `${text}\n[File: ${it.fileName}]` : `[File: ${it.fileName}]`;
      } else if (!text && it.hasImg) {
        text = '[Foto]';
      }
      if (!text) continue;

      if (it.sender === lastSender && blocks.length > 0) {
        blocks[blocks.length - 1] += `\n${text}`;
      } else {
        const header = stamp ? `[${stamp}] ${it.sender}:` : `${it.sender}:`;
        blocks.push(`${header}\n${text}`);
        lastSender = it.sender;
      }
    }
    return blocks.join('\n\n');
  };

  const clearMessageSelection = () => {
    for (const el of selectedMsgMap.values()) {
      el.classList.remove('wad-msg-selected');
    }
    selectedMsgMap.clear();
    lastSelectedMsgEl = null;
    renderSelectionBar();
  };

  const copySelectedMessagesClean = () => {
    const text = formatSelectedMessages(selCopyMode);
    if (!text) {
      showToast('Tidak ada teks yang bisa disalin dari pesan terpilih');
      return;
    }
    const done = () => {
      const count = selectedMsgMap.size;
      showToast(
        selCopyMode === 'plain'
          ? `${count} pesan disalin (teks polos rapi)`
          : `${count} pesan disalin rapi dengan pengirim & waktu`
      );
      clearMessageSelection();
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard
        .writeText(text)
        .then(done)
        .catch(() => {
          fallbackCopyText(text);
          done();
        });
    } else {
      fallbackCopyText(text);
      done();
    }
  };

  const fallbackCopyText = (text) => {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.select();
    try {
      document.execCommand('copy');
    } catch (_) {}
    ta.remove();
  };

  const downloadSelectedAsZip = () => {
    const rows = getOrderedSelectedRows();
    const tasks = [];
    rows.forEach((row) => {
      const fileName = extractBubbleFileName(row);
      const img = extractBubbleInlineImage(row);
      const dlBtn = findDownloadTriggerInRow(row);
      if (fileName && dlBtn) {
        tasks.push({ type: 'doc', btn: dlBtn, name: fileName });
      } else if (img) {
        tasks.push({ type: 'img', img });
      } else if (dlBtn) {
        tasks.push({ type: 'doc', btn: dlBtn, name: '' });
      }
    });

    if (tasks.length === 0) {
      showToast('Tidak ada file/foto di pesan terpilih — gunakan Salin Rapi atau .TXT');
      return;
    }

    const label = `${lastActiveChat || 'WhatsApp'}_Files`;
    sendIpc(`zip_batch_start:${tasks.length}\t${cleanField(label)}`);

    tasks.forEach((task, idx) => {
      setTimeout(() => {
        if (task.type === 'doc') {
          fireFullClick(task.btn);
        } else if (task.type === 'img') {
          triggerBlobImageDownload(task.img, idx + 1);
        }
      }, idx * 550);
    });

    clearTimeout(zipFinalizeTimer);
    zipFinalizeTimer = setTimeout(() => {
      sendIpc('zip_batch_finalize');
    }, tasks.length * 950 + 5500);

    clearMessageSelection();
  };

  const exportSelectedAsTxt = () => {
    const text = formatSelectedMessages(selCopyMode);
    if (!text) return;
    const escaped = text.replace(/\r/g, '').replace(/\t/g, ' ').replace(/\n/g, '\\n');
    sendIpc(`export_text:${cleanField(lastActiveChat || 'WhatsApp')}\t${escaped}`);
    clearMessageSelection();
  };

  const bookmarkSelectedMessages = () => {
    const text = formatSelectedMessages('clean');
    if (!text) return;
    const escaped = text.replace(/\r/g, '').replace(/\t/g, ' ').replace(/\n/g, '\\n');
    sendIpc(
      `save_bookmark:${cleanField(lastActiveChat || 'Catatan')}\t${lastActiveIsGroup ? '1' : '0'}\t${escaped}`
    );
    clearMessageSelection();
  };

  const renderSelectionBar = () => {
    if (!selBarEl) return;
    const rows = getOrderedSelectedRows();
    if (rows.length === 0) {
      selBarEl.classList.remove('open');
      return;
    }

    let downloadableCount = 0;
    rows.forEach((r) => {
      if (extractBubbleFileName(r) || extractBubbleInlineImage(r) || findDownloadTriggerInRow(r)) {
        downloadableCount += 1;
      }
    });

    selBarEl.textContent = '';
    const countPill = document.createElement('span');
    countPill.className = 'wad-sel-count';
    countPill.textContent =
      downloadableCount > 0
        ? `${rows.length} dipilih · ${downloadableCount} file`
        : `${rows.length} pesan dipilih`;

    const copyBtn = document.createElement('button');
    copyBtn.type = 'button';
    copyBtn.className = 'wad-sel-btn primary';
    copyBtn.title = 'Salin semua pesan terpilih dengan format rapi (Ctrl+Shift+C)';
    copyBtn.textContent = selCopyMode === 'plain' ? '📋 Salin Teks' : '📋 Salin Rapi';
    copyBtn.addEventListener('click', copySelectedMessagesClean);

    const modeBtn = document.createElement('button');
    modeBtn.type = 'button';
    modeBtn.className = 'wad-sel-btn';
    modeBtn.title = 'Ganti gaya salin: Rapi (pengirim + waktu) atau Teks Polos saja';
    modeBtn.textContent = selCopyMode === 'plain' ? 'Mode: Polos' : 'Mode: Rapi';
    modeBtn.addEventListener('click', () => {
      selCopyMode = selCopyMode === 'plain' ? 'clean' : 'plain';
      renderSelectionBar();
    });

    const zipBtn = document.createElement('button');
    zipBtn.type = 'button';
    zipBtn.className = downloadableCount > 0 ? 'wad-sel-btn primary' : 'wad-sel-btn';
    zipBtn.title = 'Unduh semua file/foto terpilih dan kemas otomatis menjadi 1 file ZIP';
    zipBtn.textContent = downloadableCount > 0 ? `📦 Unduh & ZIP (${downloadableCount})` : '📦 Unduh & ZIP';
    zipBtn.addEventListener('click', downloadSelectedAsZip);

    const starBtn = document.createElement('button');
    starBtn.type = 'button';
    starBtn.className = 'wad-sel-btn';
    starBtn.title = 'Simpan ke ⭐ Ditandai di Brankas Lokal (tahan logout)';
    starBtn.textContent = '⭐ Tandai';
    starBtn.addEventListener('click', bookmarkSelectedMessages);

    const txtBtn = document.createElement('button');
    txtBtn.type = 'button';
    txtBtn.className = 'wad-sel-btn';
    txtBtn.title = 'Simpan pesan terpilih menjadi file .TXT di folder unduhan';
    txtBtn.textContent = '📄 .TXT';
    txtBtn.addEventListener('click', exportSelectedAsTxt);

    const cancelBtn = document.createElement('button');
    cancelBtn.type = 'button';
    cancelBtn.className = 'wad-del';
    cancelBtn.title = 'Batalkan pilihan (Esc)';
    cancelBtn.textContent = '×';
    cancelBtn.addEventListener('click', clearMessageSelection);

    selBarEl.append(countPill, copyBtn, modeBtn, zipBtn, starBtn, txtBtn, cancelBtn);
    selBarEl.classList.add('open');
  };

  // --- Direct File Open Pill right on Document & Photo Bubbles inside #main ---
  const decorateMainFileBubbles = () => {
    if (state.locked) return;
    const rows = getMainMessageRows();
    const localMap = state.localFiles || {};

    for (const row of rows) {
      const fileName = extractBubbleFileName(row);
      const img = !fileName ? extractBubbleInlineImage(row) : null;
      if (!fileName && !img) continue;

      const localPath = fileName ? localMap[fileName.toLowerCase()] || '' : '';
      const desiredState = localPath ? `ready:${localPath}` : fileName ? `dl:${fileName}` : 'img';
      const existing = row.querySelector('.wad-open-wrap');
      if (existing && existing.dataset.wadState === desiredState) continue;
      if (existing) existing.remove();

      const host =
        row.querySelector('.copyable-text') ||
        row.querySelector('.message-in > div, .message-out > div') ||
        row;
      if (!host) continue;

      const wrap = document.createElement('div');
      wrap.className = 'wad-open-wrap';
      wrap.dataset.wadState = desiredState;

      if (localPath) {
        const openBtn = document.createElement('button');
        openBtn.type = 'button';
        openBtn.className = 'wad-open-pill ready';
        openBtn.title = `Buka langsung dari disk: ${localPath}`;
        openBtn.textContent = '↗ Buka File';
        openBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendIpc(`open_file:${localPath}`);
        });

        const dirBtn = document.createElement('button');
        dirBtn.type = 'button';
        dirBtn.className = 'wad-open-pill';
        dirBtn.title = 'Tampilkan file di Windows Explorer';
        dirBtn.textContent = '📁';
        dirBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendIpc(`reveal_file:${localPath}`);
        });
        wrap.append(openBtn, dirBtn);
      } else if (fileName) {
        const dlBtn = findDownloadTriggerInRow(row);
        if (!dlBtn) continue;
        const directBtn = document.createElement('button');
        directBtn.type = 'button';
        directBtn.className = 'wad-open-pill';
        directBtn.title = `Unduh & langsung buka "${fileName}" di aplikasi Windows`;
        directBtn.textContent = '↗ Buka Langsung';
        directBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendIpc('open_next_download');
          fireFullClick(dlBtn);
        });
        wrap.appendChild(directBtn);
      } else if (img) {
        const openImgBtn = document.createElement('button');
        openImgBtn.type = 'button';
        openImgBtn.className = 'wad-open-pill';
        openImgBtn.title = 'Buka foto langsung di Windows Photos (untuk zoom & cetak)';
        openImgBtn.textContent = '↗ Buka Foto';
        openImgBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendIpc('open_next_download');
          triggerBlobImageDownload(img, Date.now() % 99);
        });
        wrap.appendChild(openImgBtn);
      }

      host.appendChild(wrap);
    }
  };

  // --- Voice Note Speed Controller (Alt+] faster / Alt+[ slower) ---
  const adjustVoiceNoteSpeed = (delta) => {
    const steps = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5];
    let idx = steps.findIndex((s) => Math.abs(s - vnSpeed) < 0.05);
    if (idx < 0) idx = 1;
    idx = Math.max(0, Math.min(steps.length - 1, idx + delta));
    vnSpeed = steps[idx];
    document.querySelectorAll('audio').forEach((a) => {
      try {
        a.playbackRate = vnSpeed;
      } catch (_) {}
    });
    showToast(`Kecepatan Voice Note: ${vnSpeed}x (Alt+[ / Alt+])`);
  };

  const scrollMainToBottom = () => {
    const main = document.getElementById('main');
    if (!main) return;
    const downBtn = main.querySelector('button[aria-label*="Gulir ke bawah"], button[aria-label*="Scroll to bottom"]');
    if (downBtn) {
      fireFullClick(downBtn);
      return;
    }
    const scroller = Array.from(main.querySelectorAll('div')).find(
      (d) => d.scrollHeight > d.clientHeight + 120 && getComputedStyle(d).overflowY !== 'hidden'
    );
    if (scroller) scroller.scrollTo({ top: scroller.scrollHeight, behavior: 'smooth' });
  };

  const ensureUi = () => {
    if (!document.getElementById('wad-style')) {
      const style = document.createElement('style');
      style.id = 'wad-style';
      style.textContent = css;
      (document.head || document.documentElement).appendChild(style);
    }
    syncTheme();
    applyPrivacyClass();
    if (overlay || !document.body) return;

    overlay = document.createElement('div');
    overlay.id = 'wad-overlay';
    overlay.addEventListener('click', (ev) => {
      if (ev.target === overlay) closePalette();
    });

    const modal = document.createElement('div');
    modal.id = 'wad-modal';

    const head = document.createElement('div');
    head.id = 'wad-head';

    searchInput = document.createElement('input');
    searchInput.id = 'wad-search';
    searchInput.type = 'text';
    searchInput.placeholder = 'Ketik perintah, unduhan, categorize, template, atau nomor HP (08xx / +62...)';
    searchInput.addEventListener('input', () => {
      activeIndex = 0;
      renderList();
    });
    searchInput.addEventListener('keydown', (ev) => {
      if (ev.key === 'ArrowDown') {
        ev.preventDefault();
        if (currentEntries.length > 0) {
          activeIndex = (activeIndex + 1) % currentEntries.length;
          updateActiveClass();
        }
      } else if (ev.key === 'ArrowUp') {
        ev.preventDefault();
        if (currentEntries.length > 0) {
          activeIndex = (activeIndex - 1 + currentEntries.length) % currentEntries.length;
          updateActiveClass();
        }
      } else if (ev.key === 'Enter') {
        ev.preventDefault();
        if (currentEntries[activeIndex]) currentEntries[activeIndex].run();
      } else if (ev.key === 'Escape') {
        ev.preventDefault();
        closePalette();
      }
    });

    const escHint = document.createElement('span');
    escHint.className = 'wad-kbd';
    escHint.textContent = 'ESC';

    head.append(searchInput, escHint);

    listEl = document.createElement('div');
    listEl.id = 'wad-list';

    addForm = document.createElement('form');
    addForm.id = 'wad-add-form';
    addForm.addEventListener('submit', (ev) => {
      ev.preventDefault();
      const t = titleInput.value.trim();
      const b = bodyInput.value.trim();
      if (!t || !b) return;
      const safeTitle = t.replace(/[\r\n\t]/g, ' ');
      const safeBody = b.replace(/\r/g, '').replace(/\t/g, ' ').replace(/\n/g, '\\n');
      sendIpc(`add_snippet:${safeTitle}\t${safeBody}`);
      closeAddSnippetForm();
      showToast('Template disimpan');
      searchInput.focus();
    });

    titleInput = document.createElement('input');
    titleInput.type = 'text';
    titleInput.placeholder = 'Judul singkat (mis. Info Rekening)';

    bodyInput = document.createElement('textarea');
    bodyInput.rows = 3;
    bodyInput.placeholder = 'Isi pesan template (akan dimasukkan ke kotak ketik, tidak otomatis terkirim)';

    const addActions = document.createElement('div');
    addActions.id = 'wad-add-actions';

    const cancelBtn = document.createElement('button');
    cancelBtn.type = 'button';
    cancelBtn.className = 'wad-btn';
    cancelBtn.textContent = 'Batal';
    cancelBtn.addEventListener('click', () => {
      closeAddSnippetForm();
      searchInput.focus();
    });

    const saveBtn = document.createElement('button');
    saveBtn.type = 'submit';
    saveBtn.className = 'wad-btn primary';
    saveBtn.textContent = 'Simpan Template';

    addActions.append(cancelBtn, saveBtn);
    addForm.append(titleInput, bodyInput, addActions);

    const foot = document.createElement('div');
    foot.id = 'wad-foot';
    foot.textContent = 'Ctrl+Shift+F Cari Pintar · Alt+1..9 Categorize · Alt+U Unread · 08xx Chat Langsung';

    modal.append(head, listEl, addForm, foot);
    overlay.appendChild(modal);
    document.body.appendChild(overlay);

    toastEl = document.createElement('div');
    toastEl.id = 'wad-toast';
    document.body.appendChild(toastEl);

    selBarEl = document.createElement('div');
    selBarEl.id = 'wad-sel-bar';
    document.body.appendChild(selBarEl);

    // Ctrl+Click (toggle) & Shift+Click (range) multi-select on message bubbles inside #main
    document.addEventListener(
      'click',
      (ev) => {
        if (ev.altKey || (!ev.ctrlKey && !ev.shiftKey)) return;
        const row = findMessageRowFromTarget(ev.target);
        if (!row) return;
        ev.preventDefault();
        ev.stopPropagation();

        if (ev.shiftKey && lastSelectedMsgEl && document.contains(lastSelectedMsgEl)) {
          const all = getMainMessageRows();
          const a = all.indexOf(lastSelectedMsgEl);
          const b = all.indexOf(row);
          if (a !== -1 && b !== -1) {
            const [start, end] = a <= b ? [a, b] : [b, a];
            for (let i = start; i <= end; i += 1) {
              const r = all[i];
              selectedMsgMap.set(msgKeyOf(r), r);
              r.classList.add('wad-msg-selected');
            }
            lastSelectedMsgEl = row;
            renderSelectionBar();
            return;
          }
        }

        const key = msgKeyOf(row);
        if (selectedMsgMap.has(key)) {
          selectedMsgMap.delete(key);
          row.classList.remove('wad-msg-selected');
        } else {
          selectedMsgMap.set(key, row);
          row.classList.add('wad-msg-selected');
          lastSelectedMsgEl = row;
        }
        renderSelectionBar();
      },
      true
    );

    // Apply preferred Voice Note playback speed automatically whenever an audio element plays.
    document.addEventListener(
      'play',
      (ev) => {
        if (ev.target && ev.target.tagName === 'AUDIO' && vnSpeed !== 1.0) {
          try {
            ev.target.playbackRate = vnSpeed;
          } catch (_) {}
        }
      },
      true
    );

    ctxMenuEl = document.createElement('div');
    ctxMenuEl.id = 'wad-ctx-menu';
    document.body.appendChild(ctxMenuEl);

    catModalEl = document.createElement('div');
    catModalEl.id = 'wad-portal-modal-bg';
    catModalEl.addEventListener('click', (ev) => {
      if (ev.target === catModalEl) catModalEl.classList.remove('open');
    });
    const pmCard = document.createElement('div');
    pmCard.className = 'wad-pm-card';
    catModalEl.appendChild(pmCard);
    document.body.appendChild(catModalEl);

    dlVaultPopoverEl = document.createElement('div');
    dlVaultPopoverEl.id = 'wad-dl-popover';
    document.body.appendChild(dlVaultPopoverEl);

    buildSmartPanel();

    lockOverlay = document.createElement('div');
    lockOverlay.id = 'wad-lock-screen';
    const badge = document.createElement('div');
    badge.id = 'wad-lock-badge';
    badge.textContent = '🔒';
    const lTitle = document.createElement('div');
    lTitle.id = 'wad-lock-title';
    lTitle.textContent = 'WhatsApp Desktop Terkunci';
    lockMsgEl = document.createElement('div');
    lockMsgEl.id = 'wad-lock-sub';
    lockMsgEl.textContent = 'Verifikasi dengan Windows Hello (sidik jari / wajah / PIN) untuk melanjutkan.';
    const unlockBtn = document.createElement('button');
    unlockBtn.type = 'button';
    unlockBtn.className = 'wad-btn primary';
    unlockBtn.style.padding = '9px 18px';
    unlockBtn.textContent = 'Buka dengan Windows Hello';
    unlockBtn.addEventListener('click', () => {
      if (lockMsgEl) lockMsgEl.textContent = 'Meminta verifikasi Windows Hello...';
      sendIpc('unlock_hello');
    });
    lockOverlay.append(badge, lTitle, lockMsgEl, unlockBtn);
    document.body.appendChild(lockOverlay);

    document.addEventListener('click', (ev) => {
      if (ctxMenuEl && ctxMenuEl.classList.contains('open') && !ctxMenuEl.contains(ev.target)) {
        closeCtxMenu();
      }
      if (
        dlVaultPopoverEl &&
        dlVaultPopoverEl.classList.contains('open') &&
        !dlVaultPopoverEl.contains(ev.target)
      ) {
        closeDlPopover();
      }
      if (
        smartPanelEl &&
        smartState.open &&
        !smartPanelEl.contains(ev.target) &&
        (!smartBtnEl || !smartBtnEl.contains(ev.target))
      ) {
        closeSmartSearch();
      }
    });
  };

  const bootLoops = () => {
    ensureUi();
    mountNativeSidebarHooks();
    detectAccountAndActiveChat();
    setTimeout(() => scanWhatsAppIndexedDb(false), 1800);
    setTimeout(() => scanWhatsAppIndexedDb(false), 5500);
    setInterval(() => {
      syncTheme();
      mountNativeSidebarHooks();
      syncPaneSideDecorations();
      detectAccountAndActiveChat();
      decorateMainFileBubbles();
    }, 900);
    setInterval(passiveDomVaultScan, 2500);
    setInterval(() => scanWhatsAppIndexedDb(false), 25000);
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', bootLoops, { once: true });
  } else {
    bootLoops();
  }

  document.addEventListener(
    'keydown',
    (ev) => {
      if (ev.key === 'Escape' && selectedMsgMap.size > 0) {
        ev.preventDefault();
        clearMessageSelection();
        return;
      }
      if (ev.ctrlKey && ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === 'c' && selectedMsgMap.size > 0) {
        ev.preventDefault();
        ev.stopPropagation();
        copySelectedMessagesClean();
        return;
      }
      if (ev.ctrlKey && ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === 'v') {
        const composer =
          document.querySelector('footer div[contenteditable="true"][role="textbox"]') ||
          document.querySelector('footer div[contenteditable="true"]');
        if (composer && (document.activeElement === composer || composer.contains(document.activeElement))) {
          ev.preventDefault();
          ev.stopPropagation();
          if (navigator.clipboard && navigator.clipboard.readText) {
            navigator.clipboard
              .readText()
              .then((txt) => {
                if (txt) {
                  document.execCommand('insertText', false, txt.replace(/\r\n/g, '\n'));
                  showToast('Teks polos ditempel bersih');
                }
              })
              .catch(() => {});
          }
          return;
        }
      }
      if (ev.ctrlKey && !ev.altKey && !ev.shiftKey && ev.key.toLowerCase() === 'k') {
        ev.preventDefault();
        ev.stopPropagation();
        if (overlay && overlay.classList.contains('open')) closePalette();
        else openPalette();
        return;
      }
      if (ev.ctrlKey && ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === 'f') {
        ev.preventDefault();
        ev.stopPropagation();
        if (smartState.open) closeSmartSearch();
        else openSmartSearch({ portalId: activeCatId });
        return;
      }
      if (ev.altKey && !ev.ctrlKey && !ev.shiftKey) {
        if (ev.key >= '1' && ev.key <= '9') {
          ev.preventDefault();
          const idx = Number(ev.key) - 1;
          if (idx === 0) activeCatId = '';
          else if (state.portals[idx - 1]) activeCatId = state.portals[idx - 1].id;
          else return;
          renderCategorizeBar();
          renderCategorizeListOverlay();
          return;
        }
        if (ev.key.toLowerCase() === 'u') {
          ev.preventDefault();
          jumpToNextUnreadInActiveCat();
          return;
        }
        if (ev.key === ']') {
          ev.preventDefault();
          adjustVoiceNoteSpeed(1);
          return;
        }
        if (ev.key === '[') {
          ev.preventDefault();
          adjustVoiceNoteSpeed(-1);
          return;
        }
        if (ev.key === 'ArrowDown') {
          ev.preventDefault();
          scrollMainToBottom();
          return;
        }
      }
      if (ev.ctrlKey && !ev.altKey) {
        if (ev.key === '=' || ev.key === '+') {
          ev.preventDefault();
          sendIpc('zoom_in');
        } else if (ev.key === '-') {
          ev.preventDefault();
          sendIpc('zoom_out');
        } else if (ev.key === '0') {
          ev.preventDefault();
          sendIpc('zoom_reset');
        }
      }
    },
    true
  );

  window.__wadSync = (next) => {
    Object.assign(state, next);
    if (document.readyState !== 'loading') {
      ensureUi();
      syncTheme();
      applyPrivacyClass();
      mountNativeSidebarHooks();
      mergeChatsFromDomAndVault();
      renderCategorizeBar();
      renderCategorizeListOverlay();
      refreshSmartFilterHighlights();
      decorateMainFileBubbles();
      if (dlVaultPopoverEl && dlVaultPopoverEl.classList.contains('open')) {
        renderDlVaultPopover();
      }
      if (lockOverlay) {
        lockOverlay.classList.toggle('open', Boolean(state.locked));
        if (state.locked && lockMsgEl) {
          lockMsgEl.textContent = 'Verifikasi dengan Windows Hello (sidik jari / wajah / PIN) untuk melanjutkan.';
        }
      }
      if (overlay && overlay.classList.contains('open')) renderList();
    }
  };

  window.__wadVaultStats = (account, msgs, files) => {
    state.vaultAccount = account;
    state.vaultMessages = msgs;
    state.vaultFiles = files;
    if (dlVaultPopoverEl && dlVaultPopoverEl.classList.contains('open')) renderDlVaultPopover();
  };

  window.__wadChatsSync = (chats) => {
    state.vaultChats = chats || [];
    mergeChatsFromDomAndVault();
    if (activeCatId) renderCategorizeListOverlay();
  };

  window.__wadSelectCategory = (id) => {
    activeCatId = id || '';
    renderCategorizeBar();
    renderCategorizeListOverlay();
  };
  window.__wadOpenPalette = () => openPalette();
  window.__wadOpenSmartSearch = () => openSmartSearch({ portalId: activeCatId });
  window.__wadSearchResult = (resp) => renderSmartSearchResult(resp);
  window.__wadToast = (msg, filePath) => showToast(msg, filePath);

  // Track active voice/video calls via getUserMedia so Rust never throttles CPU/RAM mid-call.
  let activeMediaStreams = 0;
  const trackStream = (stream) => {
    if (!stream || typeof stream.getTracks !== 'function') return;
    const tracks = stream.getTracks();
    if (tracks.length === 0) return;
    activeMediaStreams += 1;
    if (activeMediaStreams === 1) sendIpc('call_state:1');
    let endedCount = 0;
    const onEnded = () => {
      endedCount += 1;
      if (endedCount >= tracks.length) {
        activeMediaStreams = Math.max(0, activeMediaStreams - 1);
        if (activeMediaStreams === 0) sendIpc('call_state:0');
      }
    };
    tracks.forEach((t) => t.addEventListener('ended', onEnded, { once: true }));
  };
  if (navigator.mediaDevices && typeof navigator.mediaDevices.getUserMedia === 'function') {
    const origGUM = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
    navigator.mediaDevices.getUserMedia = function (...args) {
      return origGUM(...args).then((stream) => {
        trackStream(stream);
        return stream;
      });
    };
  }

  // Reconnect watchdog when laptop wakes from Sleep/Hibernate and network returns.
  window.addEventListener('online', () => {
    showToast('Koneksi kembali aktif — menyinkronkan WhatsApp...');
  });

  const NativeNotification = window.Notification;
  if (typeof NativeNotification !== 'function') return;

  const silentNotification = () => ({
    close() {},
    addEventListener() {},
    removeEventListener() {},
    dispatchEvent() {
      return false;
    },
    onclick: null,
    onclose: null,
    onerror: null,
    onshow: null,
  });

  // Proxy keeps Notification.permission / requestPermission intact for WhatsApp's checks
  // while forwarding alerts to Windows Action Center Native Toast via Rust.
  window.Notification = new Proxy(NativeNotification, {
    construct(target, args) {
      if (state.focus || state.locked) return silentNotification();
      const rawTitle = cleanField(args[0] || 'WhatsApp');
      const rawBody = args.length > 1 && args[1] && args[1].body ? cleanField(args[1].body) : 'Pesan baru';
      const safeTitle = rawTitle.slice(0, 100);
      const safeBody = (state.privacy ? 'Pesan baru' : rawBody).slice(0, 220);
      sendIpc(`native_notify:${safeTitle}\t${safeBody}`);
      return silentNotification();
    },
  });
})();
