// Injected into the WhatsApp Web main frame before any page script runs.
// Every DOM hook is defensive and strictly read-only on WhatsApp state.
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
    snippets: [],
    portals: [],
    vaultAccount: 'Lokal',
    vaultMessages: 0,
    vaultFiles: 0,
  };

  let activePortalId = ''; // '' = Semua
  let detectedChats = []; // known chat titles from #pane-side
  let lastBoundAccount = '';
  let lastActiveChat = '';
  let lastActiveIsGroup = false;
  let unreadCursor = 0;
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

  // Native Portal & Smart Search elements
  let portalBarEl = null;
  let smartBtnEl = null;
  let smartPanelEl = null;
  let smartInputEl = null;
  let smartChipsEl = null;
  let smartListEl = null;
  let smartFooterEl = null;
  let smartDateRowEl = null;
  let smartDateFromEl = null;
  let smartDateToEl = null;
  let smartPortalSelectEl = null;
  let smartSenderInputEl = null;
  let smartSearchTimer = null;
  let portalModalEl = null;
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

  const cleanField = (s) =>
    String(s || '')
      .replace(/[\r\n\t]+/g, ' ')
      .trim();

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
      --wad-danger: #ea0038;
      --wad-shadow: 0 10px 30px rgba(11, 20, 26, 0.16);
    }

    html.wad-privacy #pane-side,
    html.wad-privacy #main .copyable-area,
    html.wad-privacy #main header img {
      filter: blur(8px);
      transition: filter 160ms ease;
    }
    html.wad-privacy #pane-side:hover,
    html.wad-privacy #main .copyable-area:hover,
    html.wad-privacy #main header:hover img {
      filter: none;
    }

    /* Native Portal Strip integrated inside #side */
    #wad-portal-bar {
      display: flex;
      align-items: center;
      gap: 6px;
      padding: 6px 12px 7px 12px;
      background: var(--wad-bg);
      border-bottom: 1px solid var(--wad-border);
      overflow-x: auto;
      scrollbar-width: none;
      flex-shrink: 0;
      font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
      user-select: none;
    }
    #wad-portal-bar::-webkit-scrollbar { display: none; }
    .wad-ptab {
      display: inline-flex;
      align-items: center;
      gap: 5px;
      height: 29px;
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
    .wad-ptab:hover {
      background: var(--wad-hover);
      color: var(--wad-text);
    }
    .wad-ptab.active {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      font-weight: 600;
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
    .wad-ptab-icon {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      width: 27px;
      height: 27px;
      padding: 0;
      border-radius: 999px;
      border: 1px solid var(--wad-border);
      background: transparent;
      color: var(--wad-muted);
      cursor: pointer;
      font-size: 13px;
      flex-shrink: 0;
    }
    .wad-ptab-icon:hover {
      background: var(--wad-hover);
      color: var(--wad-text);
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

    /* Chat row filtering & pin marker inside active portal */
    .wad-row-hidden {
      visibility: hidden !important;
      pointer-events: none !important;
      opacity: 0 !important;
    }
    .wad-chat-pin-dot {
      position: absolute;
      left: 4px;
      top: 50%;
      transform: translateY(-50%);
      width: 4px;
      height: 24px;
      border-radius: 4px;
      background: var(--wad-accent);
      pointer-events: none;
      z-index: 3;
    }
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
    #pane-side [role="row"]:hover .wad-row-portal-btn {
      opacity: 0.92;
    }
    .wad-row-portal-btn:hover {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
      border-color: var(--wad-accent);
    }

    /* Smart Search trigger button embedded in WhatsApp search bar */
    #wad-smart-btn {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 4px;
      height: 28px;
      padding: 0 9px;
      margin-left: 4px;
      border-radius: 999px;
      border: 1px solid transparent;
      background: transparent;
      color: var(--wad-muted);
      cursor: pointer;
      font-family: "Segoe UI", system-ui, sans-serif;
      font-size: 12px;
      font-weight: 500;
      flex-shrink: 0;
      transition: background 120ms ease, color 120ms ease;
    }
    #wad-smart-btn:hover, #wad-smart-btn.active {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
    }

    /* Smart Search Popover anchored neatly to sidebar */
    #wad-smart-panel {
      position: fixed;
      top: 108px;
      left: 14px;
      width: min(460px, calc(100vw - 28px));
      max-height: calc(100vh - 130px);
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
      gap: 5px;
      overflow-x: auto;
      scrollbar-width: none;
    }
    .wad-sp-row::-webkit-scrollbar { display: none; }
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
    .wad-sp-small-input { width: 118px; }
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
    .wad-mini-btn:hover {
      border-color: var(--wad-accent);
      color: var(--wad-accent);
    }
    #wad-smart-footer {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      padding: 7px 12px;
      border-top: 1px solid var(--wad-border);
      background: var(--wad-surface-alt);
      font-size: 11px;
      color: var(--wad-muted);
    }

    /* Compact Native Context Menu */
    #wad-ctx-menu {
      position: fixed;
      z-index: 2147483644;
      min-width: 210px;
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
    .wad-ctx-sep {
      height: 1px;
      background: var(--wad-border);
      margin: 3px 6px;
    }

    /* Portal Create/Manage Modal */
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
      width: min(440px, 92vw);
      max-height: 82vh;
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
    .wad-pm-label {
      font-size: 12px;
      font-weight: 600;
      color: var(--wad-muted);
      margin-bottom: 4px;
    }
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
    .wad-pm-chat-list {
      max-height: 210px;
      overflow-y: auto;
      border: 1px solid var(--wad-border);
      border-radius: 8px;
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
      border-radius: 6px;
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
    .wad-pm-chat-left span {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .wad-pm-foot {
      display: flex;
      justify-content: flex-end;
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
    #wad-search {
      flex: 1;
      background: transparent;
      border: 0;
      outline: none;
      color: var(--wad-text);
      font-size: 14px;
    }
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
    #wad-list {
      max-height: 360px;
      overflow-y: auto;
      padding: 6px;
    }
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
    .wad-row-main {
      display: flex;
      flex-direction: column;
      gap: 2px;
      min-width: 0;
    }
    .wad-row-title {
      color: var(--wad-text);
      font-weight: 500;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .wad-row-sub {
      color: var(--wad-muted);
      font-size: 12px;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .wad-row-right {
      display: flex;
      align-items: center;
      gap: 6px;
      flex-shrink: 0;
    }
    .wad-pill {
      font-size: 11px;
      font-weight: 600;
      padding: 2px 7px;
      border-radius: 999px;
      background: var(--wad-pill-bg);
      color: var(--wad-pill-text);
    }
    .wad-pill.on {
      background: var(--wad-pill-active-bg);
      color: var(--wad-pill-active-text);
    }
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
    .wad-del:hover {
      border-color: var(--wad-danger);
      color: var(--wad-danger);
    }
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

    /* Interactive Toast (supports Buka & Folder buttons after download) */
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
    #wad-toast.show {
      opacity: 1;
      pointer-events: auto;
      transform: translateY(0);
    }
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
    toastTimer = setTimeout(() => toastEl.classList.remove('show'), filePath ? 4600 : 2100);
  };

  // --- Portal Matching Helpers ---
  const portalMatchesChat = (portal, chatName) => {
    const needle = String(chatName || '').trim().toLowerCase();
    if (!needle) return false;
    if ((portal.chats || []).some((c) => c.trim().toLowerCase() === needle)) return true;
    return (portal.keywords || []).some((kw) => {
      const k = kw.trim().toLowerCase();
      return k && needle.includes(k);
    });
  };

  const portalIsPinned = (portal, chatName) => {
    const needle = String(chatName || '').trim().toLowerCase();
    return (portal.pinned || []).some((c) => c.trim().toLowerCase() === needle);
  };

  const getChatRows = () => {
    const pane = document.getElementById('pane-side');
    if (!pane) return [];
    let rows = Array.from(pane.querySelectorAll('[role="listitem"]'));
    if (rows.length === 0) rows = Array.from(pane.querySelectorAll('[role="row"]'));
    return rows;
  };

  const extractRowInfo = (row) => {
    const titleEl =
      row.querySelector('span[dir="auto"][title]') ||
      row.querySelector('span[title]');
    const title = titleEl ? (titleEl.getAttribute('title') || titleEl.textContent || '').trim() : '';
    let unread = 0;
    const badge = row.querySelector('span[aria-label*="belum dibaca"], span[aria-label*="unread"]');
    if (badge) {
      const n = parseInt((badge.textContent || '').replace(/[^\d]/g, ''), 10);
      unread = Number.isFinite(n) && n > 0 ? n : 1;
    }
    const previewEl = row.querySelector('span[dir="ltr"], span[title]:not(:first-child)');
    const preview = previewEl ? (previewEl.textContent || '').trim() : '';
    return { title, unread, preview };
  };

  const closeCtxMenu = () => {
    if (ctxMenuEl) ctxMenuEl.classList.remove('open');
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

  const openChatAssignMenu = (chatName, x, y) => {
    if (!chatName) return;
    const items = [];
    if (state.portals.length === 0) {
      items.push({
        label: '+ Buat Portal Pertama…',
        run: () => openPortalModal(null, chatName),
      });
    } else {
      state.portals.forEach((p) => {
        const inPortal = (p.chats || []).some((c) => c.toLowerCase() === chatName.toLowerCase());
        const byRule = !inPortal && portalMatchesChat(p, chatName);
        items.push({
          label: `${inPortal ? '✓ ' : byRule ? '⚡ ' : ''}${p.name}`,
          right: inPortal ? 'Ada' : byRule ? 'Otomatis' : '',
          run: () => sendIpc(`portal_toggle_chat:${p.id}\t${cleanField(chatName)}`),
        });
      });
      if (activePortalId) {
        const activeP = state.portals.find((p) => p.id === activePortalId);
        if (activeP) {
          const pinned = portalIsPinned(activeP, chatName);
          items.push({ sep: true });
          items.push({
            label: pinned ? `Lepas Pin di ${activeP.name}` : `📌 Pin di atas (${activeP.name})`,
            run: () => sendIpc(`portal_toggle_pin:${activeP.id}\t${cleanField(chatName)}`),
          });
        }
      }
      items.push({ sep: true });
      items.push({
        label: '+ Buat Portal Baru…',
        run: () => openPortalModal(null, chatName),
      });
    }
    openCtxMenu(x, y, items);
  };

  const openPortalModal = (portalToEdit, prefillChat) => {
    ensureUi();
    if (!portalModalEl) return;
    const card = portalModalEl.querySelector('.wad-pm-card');
    card.textContent = '';

    const head = document.createElement('div');
    head.className = 'wad-pm-head';
    head.textContent = portalToEdit ? `Kelola Portal: ${portalToEdit.name}` : 'Buat Portal Grup & Chat Baru';
    const closeX = document.createElement('button');
    closeX.type = 'button';
    closeX.className = 'wad-del';
    closeX.textContent = '×';
    closeX.addEventListener('click', () => portalModalEl.classList.remove('open'));
    head.appendChild(closeX);

    const body = document.createElement('div');
    body.className = 'wad-pm-body';

    const nameLbl = document.createElement('div');
    nameLbl.className = 'wad-pm-label';
    nameLbl.textContent = 'Nama Portal (mis. Kerja, Kampus, Proyek)';
    const nameIn = document.createElement('input');
    nameIn.className = 'wad-pm-input';
    nameIn.type = 'text';
    nameIn.value = portalToEdit ? portalToEdit.name : '';
    nameIn.placeholder = 'Contoh: Kerja';

    const kwLbl = document.createElement('div');
    kwLbl.className = 'wad-pm-label';
    kwLbl.textContent = 'Kata Kunci Otomatis (opsional, pisahkan koma)';
    const kwIn = document.createElement('input');
    kwIn.className = 'wad-pm-input';
    kwIn.type = 'text';
    kwIn.value = portalToEdit ? (portalToEdit.keywords || []).join(', ') : '';
    kwIn.placeholder = 'Mis: Koordinator, Proyek, TI, Kelas, Dosen';

    body.appendChild(nameLbl);
    body.appendChild(nameIn);
    body.appendChild(kwLbl);
    body.appendChild(kwIn);

    if (portalToEdit) {
      const chatLbl = document.createElement('div');
      chatLbl.className = 'wad-pm-label';
      chatLbl.textContent = 'Pilih Chat / Grup & Pin Tanpa Batas di Portal Ini';
      body.appendChild(chatLbl);

      const chatList = document.createElement('div');
      chatList.className = 'wad-pm-chat-list';
      const mergedNames = Array.from(
        new Set([...(portalToEdit.chats || []), ...detectedChats])
      ).filter(Boolean);

      if (mergedNames.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'wad-row-sub';
        empty.style.padding = '8px';
        empty.textContent = 'Daftar chat belum terbaca. Buka WhatsApp lalu gulir daftar chat.';
        chatList.appendChild(empty);
      } else {
        mergedNames.forEach((chatName) => {
          const row = document.createElement('div');
          row.className = 'wad-pm-chat-row';

          const left = document.createElement('label');
          left.className = 'wad-pm-chat-left';
          const cb = document.createElement('input');
          cb.type = 'checkbox';
          const isManual = (portalToEdit.chats || []).some(
            (c) => c.toLowerCase() === chatName.toLowerCase()
          );
          const isAuto = !isManual && portalMatchesChat(portalToEdit, chatName);
          cb.checked = isManual || isAuto;
          cb.addEventListener('change', () => {
            sendIpc(`portal_toggle_chat:${portalToEdit.id}\t${cleanField(chatName)}`);
          });
          const sp = document.createElement('span');
          sp.textContent = isAuto ? `${chatName} (auto)` : chatName;
          left.appendChild(cb);
          left.appendChild(sp);

          const pinBtn = document.createElement('button');
          pinBtn.type = 'button';
          pinBtn.className = 'wad-mini-btn';
          const isPinned = portalIsPinned(portalToEdit, chatName);
          pinBtn.textContent = isPinned ? '📌 Pinned' : 'Pin';
          pinBtn.addEventListener('click', () => {
            sendIpc(`portal_toggle_pin:${portalToEdit.id}\t${cleanField(chatName)}`);
            pinBtn.textContent = pinBtn.textContent.includes('Pinned') ? 'Pin' : '📌 Pinned';
          });

          row.appendChild(left);
          row.appendChild(pinBtn);
          chatList.appendChild(row);
        });
      }
      body.appendChild(chatList);
    }

    const foot = document.createElement('div');
    foot.className = 'wad-pm-foot';
    const cancelBtn = document.createElement('button');
    cancelBtn.type = 'button';
    cancelBtn.className = 'wad-btn';
    cancelBtn.textContent = 'Tutup';
    cancelBtn.addEventListener('click', () => portalModalEl.classList.remove('open'));

    const saveBtn = document.createElement('button');
    saveBtn.type = 'button';
    saveBtn.className = 'wad-btn primary';
    saveBtn.textContent = portalToEdit ? 'Simpan Perubahan' : 'Buat Portal';
    saveBtn.addEventListener('click', () => {
      const n = cleanField(nameIn.value);
      const k = cleanField(kwIn.value);
      if (!n) return;
      if (portalToEdit) {
        sendIpc(`portal_update:${portalToEdit.id}\t${n}\t${k}`);
      } else {
        sendIpc(`portal_create:${n}\t${k}`);
        if (prefillChat) {
          const slug = n.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'portal';
          setTimeout(() => sendIpc(`portal_toggle_chat:${slug}\t${cleanField(prefillChat)}`), 200);
        }
      }
      portalModalEl.classList.remove('open');
    });

    nameIn.addEventListener('keydown', (ev) => {
      if (ev.key === 'Enter') saveBtn.click();
    });

    foot.appendChild(cancelBtn);
    foot.appendChild(saveBtn);
    card.appendChild(head);
    card.appendChild(body);
    card.appendChild(foot);

    portalModalEl.classList.add('open');
    setTimeout(() => nameIn.focus(), 30);
  };

  // --- Apply Portal Filtering & Unlimited Pin Stacking on #pane-side ---
  const applyPortalFilterToChatList = () => {
    const rows = getChatRows();
    if (rows.length === 0) return;

    const seenTitles = new Set(detectedChats);
    const activePortal = state.portals.find((p) => p.id === activePortalId) || null;
    const unreadByPortal = new Map();
    state.portals.forEach((p) => unreadByPortal.set(p.id, 0));

    const matchedRows = [];

    rows.forEach((row) => {
      const info = extractRowInfo(row);
      if (info.title) {
        seenTitles.add(info.title);
      }

      // Attach a subtle native hover tag button so user can assign chat to any portal in 1 click.
      if (info.title && !row.querySelector('.wad-row-portal-btn')) {
        if (getComputedStyle(row).position === 'static') {
          row.style.position = 'relative';
        }
        const tagBtn = document.createElement('button');
        tagBtn.type = 'button';
        tagBtn.className = 'wad-row-portal-btn';
        tagBtn.title = 'Masukkan ke Portal / Pin di Portal';
        tagBtn.textContent = '⊞';
        tagBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          const r = tagBtn.getBoundingClientRect();
          openChatAssignMenu(info.title, r.right - 180, r.bottom + 4);
        });
        row.appendChild(tagBtn);
      }

      if (info.title && info.unread > 0) {
        state.portals.forEach((p) => {
          if (portalMatchesChat(p, info.title)) {
            unreadByPortal.set(p.id, (unreadByPortal.get(p.id) || 0) + 1);
          }
        });
      }

      // Restore original WhatsApp virtualization transform when back to "Semua"
      if (!activePortal) {
        row.classList.remove('wad-row-hidden');
        if (row.dataset.wadOrigTransform !== undefined) {
          row.style.transform = row.dataset.wadOrigTransform;
          delete row.dataset.wadOrigTransform;
        }
        const pinDot = row.querySelector('.wad-chat-pin-dot');
        if (pinDot) pinDot.remove();
        return;
      }

      if (row.dataset.wadOrigTransform === undefined) {
        row.dataset.wadOrigTransform = row.style.transform || '';
      }

      const matches = info.title && portalMatchesChat(activePortal, info.title);
      if (matches) {
        row.classList.remove('wad-row-hidden');
        const pinned = portalIsPinned(activePortal, info.title);
        matchedRows.push({ row, pinned, origY: parseTransformY(row.dataset.wadOrigTransform) });
        let pinDot = row.querySelector('.wad-chat-pin-dot');
        if (pinned && !pinDot) {
          pinDot = document.createElement('div');
          pinDot.className = 'wad-chat-pin-dot';
          row.appendChild(pinDot);
        } else if (!pinned && pinDot) {
          pinDot.remove();
        }
      } else {
        row.classList.add('wad-row-hidden');
        const pinDot = row.querySelector('.wad-chat-pin-dot');
        if (pinDot) pinDot.remove();
      }
    });

    detectedChats = Array.from(seenTitles).slice(0, 200);

    // Restack matched rows cleanly with Pinned chats on top and zero empty gaps.
    if (activePortal && matchedRows.length > 0) {
      matchedRows.sort((a, b) => {
        if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
        return a.origY - b.origY;
      });
      const rowHeight = Math.max(66, Math.round(matchedRows[0].row.getBoundingClientRect().height || 72));
      matchedRows.forEach((entry, idx) => {
        entry.row.style.transform = `translateY(${idx * rowHeight}px)`;
      });
    }

    // Update live unread badge numbers on portal pills without rebuilding the DOM.
    if (portalBarEl) {
      portalBarEl.querySelectorAll('[data-wad-pid]').forEach((btn) => {
        const pid = btn.getAttribute('data-wad-pid');
        const count = unreadByPortal.get(pid) || 0;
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

  const parseTransformY = (transformStr) => {
    const m = String(transformStr || '').match(/translateY\(([\d.]+)px\)/i);
    return m ? parseFloat(m[1]) : 0;
  };

  const renderPortalBar = () => {
    if (!portalBarEl) return;
    if (activePortalId && !state.portals.some((p) => p.id === activePortalId)) {
      activePortalId = '';
    }
    portalBarEl.textContent = '';

    const allBtn = document.createElement('button');
    allBtn.type = 'button';
    allBtn.className = activePortalId === '' ? 'wad-ptab active' : 'wad-ptab';
    allBtn.textContent = 'Semua';
    allBtn.title = 'Tampilkan semua chat (Alt+1)';
    allBtn.addEventListener('click', () => {
      activePortalId = '';
      renderPortalBar();
      applyPortalFilterToChatList();
    });
    portalBarEl.appendChild(allBtn);

    state.portals.forEach((portal, idx) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = activePortalId === portal.id ? 'wad-ptab active' : 'wad-ptab';
      btn.setAttribute('data-wad-pid', portal.id);
      btn.title = `Portal ${portal.name} (Alt+${idx + 2}) · Klik kanan untuk opsi`;
      btn.textContent = portal.muted ? `🔕 ${portal.name}` : portal.name;
      btn.addEventListener('click', () => {
        activePortalId = portal.id;
        renderPortalBar();
        applyPortalFilterToChatList();
      });
      btn.addEventListener('contextmenu', (ev) => {
        ev.preventDefault();
        ev.stopPropagation();
        openCtxMenu(ev.clientX, ev.clientY, [
          {
            label: 'Kelola Chat, Aturan & Pin…',
            run: () => openPortalModal(portal, null),
          },
          {
            label: 'Rak File Portal (PDF/Excel/Foto)',
            run: () => openQuickFileShelf(portal.id),
          },
          {
            label: 'Lompat ke Belum Dibaca',
            right: 'Alt+U',
            run: () => {
              activePortalId = portal.id;
              renderPortalBar();
              applyPortalFilterToChatList();
              jumpToNextUnreadInActivePortal();
            },
          },
          {
            label: portal.muted ? 'Aktifkan Notifikasi Portal' : 'Senyapkan Notifikasi Portal',
            run: () => sendIpc(`portal_toggle_mute:${portal.id}`),
          },
          { sep: true },
          {
            label: 'Hapus Portal',
            danger: true,
            run: () => sendIpc(`portal_delete:${portal.id}`),
          },
        ]);
      });
      portalBarEl.appendChild(btn);
    });

    if (activePortalId) {
      const activeP = state.portals.find((p) => p.id === activePortalId);
      if (activeP) {
        const shelfBtn = document.createElement('button');
        shelfBtn.type = 'button';
        shelfBtn.className = 'wad-ptab-icon';
        shelfBtn.title = `Rak File Portal: ${activeP.name}`;
        shelfBtn.textContent = '📁';
        shelfBtn.addEventListener('click', () => openQuickFileShelf(activeP.id));
        portalBarEl.appendChild(shelfBtn);

        const editBtn = document.createElement('button');
        editBtn.type = 'button';
        editBtn.className = 'wad-ptab-icon';
        editBtn.title = `Kelola chat & pin di ${activeP.name}`;
        editBtn.textContent = '✎';
        editBtn.addEventListener('click', () => openPortalModal(activeP, null));
        portalBarEl.appendChild(editBtn);
      }
    }

    const addBtn = document.createElement('button');
    addBtn.type = 'button';
    addBtn.className = 'wad-ptab wad-ptab-add';
    addBtn.textContent = '+ Portal';
    addBtn.title = 'Buat portal grup baru (Kerja, Kampus, dll.)';
    addBtn.addEventListener('click', () => openPortalModal(null, null));
    portalBarEl.appendChild(addBtn);

    applyPortalFilterToChatList();
  };

  const jumpToNextUnreadInActivePortal = () => {
    const activePortal = state.portals.find((p) => p.id === activePortalId) || null;
    const rows = getChatRows().filter((row) => {
      const info = extractRowInfo(row);
      if (!info.title || info.unread <= 0) return false;
      return !activePortal || portalMatchesChat(activePortal, info.title);
    });
    if (rows.length === 0) {
      showToast(
        activePortal
          ? `Semua chat di portal "${activePortal.name}" sudah dibaca`
          : 'Tidak ada chat belum dibaca'
      );
      return;
    }
    const target = rows[unreadCursor % rows.length];
    unreadCursor += 1;
    target.scrollIntoView({ block: 'center', behavior: 'smooth' });
    const clickable = target.querySelector('[role="gridcell"]') || target;
    clickable.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    clickable.click();
  };

  // --- Jump to a Chat by Name cleanly using WhatsApp's native list or search ---
  const jumpToChatByName = (chatName) => {
    const targetLow = String(chatName || '').trim().toLowerCase();
    if (!targetLow) return;
    const rows = getChatRows();
    const direct = rows.find((r) => extractRowInfo(r).title.toLowerCase() === targetLow);
    if (direct) {
      if (activePortalId) {
        activePortalId = '';
        renderPortalBar();
        applyPortalFilterToChatList();
      }
      direct.scrollIntoView({ block: 'center' });
      const clickEl = direct.querySelector('[role="gridcell"]') || direct;
      clickEl.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
      clickEl.click();
      return;
    }
    // Fallback: populate WhatsApp's native search bar so user sees the chat immediately.
    const waSearch = document.querySelector('#side div[contenteditable="true"][role="textbox"]');
    if (waSearch) {
      waSearch.focus();
      try {
        document.execCommand('selectAll', false);
        document.execCommand('insertText', false, chatName);
      } catch (_) {}
      showToast(`Mencari chat "${chatName}" di WhatsApp...`);
    }
  };

  // --- Smart Search Panel (Native Popover under WhatsApp Search Bar) ---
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
    if (smartDateRowEl) {
      smartDateRowEl.classList.toggle('open', preset === 'custom');
    }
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
    if (smartPortalSelectEl) {
      const prev = smartState.portalId;
      smartPortalSelectEl.textContent = '';
      const anyOpt = document.createElement('option');
      anyOpt.value = '';
      anyOpt.textContent = 'Semua Portal';
      smartPortalSelectEl.appendChild(anyOpt);
      state.portals.forEach((p) => {
        const opt = document.createElement('option');
        opt.value = p.id;
        opt.textContent = `Portal: ${p.name}`;
        smartPortalSelectEl.appendChild(opt);
      });
      smartPortalSelectEl.value = prev;
    }
  };

  const openSmartSearch = (opts) => {
    ensureUi();
    if (!smartPanelEl) return;
    if (opts) {
      if (opts.kind !== undefined) smartState.kind = opts.kind;
      if (opts.portalId !== undefined) smartState.portalId = opts.portalId;
      if (opts.scope !== undefined) smartState.scope = opts.scope;
    }
    smartState.open = true;
    smartPanelEl.classList.add('open');
    if (smartBtnEl) smartBtnEl.classList.add('active');
    refreshSmartFilterHighlights();
    triggerSmartSearch();
    if (smartInputEl) {
      smartInputEl.value = smartState.text;
      setTimeout(() => smartInputEl.focus(), 20);
    }
  };

  const closeSmartSearch = () => {
    smartState.open = false;
    if (smartPanelEl) smartPanelEl.classList.remove('open');
    if (smartBtnEl) smartBtnEl.classList.remove('active');
  };

  const openQuickFileShelf = (portalId) => {
    smartState.text = '';
    smartState.sender = '';
    smartState.scope = 'all';
    smartState.datePreset = 'any';
    smartState.dateFrom = '';
    smartState.dateTo = '';
    if (smartSenderInputEl) smartSenderInputEl.value = '';
    openSmartSearch({ kind: 'files', portalId });
  };

  const renderSmartSearchResult = (resp) => {
    if (!smartListEl || !smartChipsEl || !smartFooterEl) return;
    smartChipsEl.textContent = '';
    (resp.chips || []).forEach((chip) => {
      const sp = document.createElement('span');
      sp.className = 'wad-sp-chip';
      sp.textContent = chip;
      smartChipsEl.appendChild(sp);
    });

    const stats = resp.stats || {};
    smartFooterEl.textContent = '';
    const leftInfo = document.createElement('span');
    leftInfo.textContent = `🔒 Brankas ${stats.account || state.vaultAccount} · ${stats.messages || 0} pesan · ${stats.files || 0} file aman lokal`;
    const dlLink = document.createElement('button');
    dlLink.type = 'button';
    dlLink.className = 'wad-mini-btn';
    dlLink.textContent = '⚙ Folder Unduhan';
    dlLink.addEventListener('click', () => {
      closeSmartSearch();
      openPalette();
      if (searchInput) {
        searchInput.value = 'unduhan';
        renderList();
      }
    });
    smartFooterEl.appendChild(leftInfo);
    smartFooterEl.appendChild(dlLink);

    smartListEl.textContent = '';
    const items = resp.items || [];
    if (items.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'wad-row-sub';
      empty.style.padding = '22px 12px';
      empty.style.textAlign = 'center';
      empty.textContent =
        'Belum ada hasil cocok di Brankas Lokal. Chat & file yang kamu buka atau unduh akan otomatis terindeks aman di nomor ini.';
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
      top.appendChild(chatEl);
      top.appendChild(metaEl);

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
        foot.appendChild(openBtn);
        foot.appendChild(revBtn);
      }

      row.appendChild(top);
      row.appendChild(body);
      row.appendChild(foot);
      smartListEl.appendChild(row);
    });
  };

  // --- Mount Native Portal Strip & Smart Search Trigger Inside WhatsApp #side ---
  const mountNativeSidebarHooks = () => {
    const side = document.getElementById('side');
    const pane = document.getElementById('pane-side');
    if (!side || !pane) return;

    if (!portalBarEl || !portalBarEl.isConnected) {
      portalBarEl = document.createElement('div');
      portalBarEl.id = 'wad-portal-bar';
      portalBarEl.addEventListener(
        'wheel',
        (ev) => {
          if (Math.abs(ev.deltaY) > Math.abs(ev.deltaX)) {
            portalBarEl.scrollLeft += ev.deltaY;
          }
        },
        { passive: true }
      );
      pane.parentNode.insertBefore(portalBarEl, pane);
      renderPortalBar();
    }

    if (!smartBtnEl || !smartBtnEl.isConnected) {
      const searchTextbox = side.querySelector('div[contenteditable="true"][role="textbox"]');
      const searchWrapper = searchTextbox ? searchTextbox.closest('div[tabindex]') || searchTextbox.parentElement : null;
      const barHost = searchWrapper && searchWrapper.parentElement ? searchWrapper.parentElement : null;
      if (barHost) {
        smartBtnEl = document.createElement('button');
        smartBtnEl.id = 'wad-smart-btn';
        smartBtnEl.type = 'button';
        smartBtnEl.title = 'Cari Pintar (Jenis file, tanggal, grup/personal, portal) · Ctrl+Shift+F';
        smartBtnEl.innerHTML =
          '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="4" y1="6" x2="20" y2="6"/><circle cx="9" cy="6" r="2" fill="currentColor"/><line x1="4" y1="12" x2="20" y2="12"/><circle cx="15" cy="12" r="2" fill="currentColor"/><line x1="4" y1="18" x2="20" y2="18"/><circle cx="11" cy="18" r="2" fill="currentColor"/></svg><span>Pintar</span>';
        smartBtnEl.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          if (smartState.open) {
            closeSmartSearch();
          } else {
            openSmartSearch();
          }
        });
        barHost.appendChild(smartBtnEl);
      }
    }
  };

  // --- Passive Account Detector, Active Chat Tracker & Local Vault Indexer ---
  const detectAccountAndActiveChat = () => {
    try {
      const rawWid =
        window.localStorage.getItem('last-wid-md') ||
        window.localStorage.getItem('last-wid') ||
        '';
      if (rawWid && rawWid !== lastBoundAccount) {
        lastBoundAccount = rawWid;
        sendIpc(`set_account:${cleanField(rawWid)}`);
      }
    } catch (_) {}

    const main = document.getElementById('main');
    if (main) {
      const header = main.querySelector('header');
      if (header) {
        const titleEl = header.querySelector('span[dir="auto"][title]') || header.querySelector('span[title]');
        const chatTitle = titleEl ? (titleEl.getAttribute('title') || titleEl.textContent || '').trim() : '';
        const headerText = (header.innerText || '').toLowerCase();
        const isGroup =
          headerText.includes(',') ||
          headerText.includes('peserta') ||
          headerText.includes('member') ||
          headerText.includes('klik di sini untuk info grup') ||
          headerText.includes('click here for group info');
        if (chatTitle && (chatTitle !== lastActiveChat || isGroup !== lastActiveIsGroup)) {
          lastActiveChat = chatTitle;
          lastActiveIsGroup = isGroup;
          sendIpc(`active_chat:${cleanField(chatTitle)}\t${isGroup ? '1' : '0'}`);
        }
      }
    }
  };

  const parsePrePlainDate = (pre) => {
    // Handles formats like "[22:15, 08/12/2026] Devira: " or "[10:05 AM, 12/8/2026] Budi: "
    const m = String(pre || '').match(/\[([^\]]+)\]\s*([^:]+):/);
    if (!m) return null;
    const stamp = m[1];
    const sender = m[2].trim();
    const timeM = stamp.match(/(\d{1,2}[:.]\d{2})/);
    const timeHm = timeM ? timeM[1].replace('.', ':').padStart(5, '0') : '';
    const dateM = stamp.match(/(\d{1,2})\/(\d{1,2})\/(\d{4})/);
    let dateYmd = '';
    if (dateM) {
      let a = parseInt(dateM[1], 10);
      let b = parseInt(dateM[2], 10);
      const y = dateM[3];
      // Indonesian locale defaults to DD/MM/YYYY; flip only when second field > 12.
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

  const passiveVaultScan = () => {
    if (state.locked) return;
    const batch = [];
    const today = localTodayYmd();

    // 1. Index open chat messages (read-only, respects view-once media)
    const main = document.getElementById('main');
    if (main && lastActiveChat) {
      const bubbles = main.querySelectorAll('[data-pre-plain-text]');
      for (const el of bubbles) {
        if (batch.length >= 40) break;
        const rawText = (el.innerText || '').trim();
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
          else if (el.querySelector('audio, span[data-icon="audio-play"], span[data-icon="ptt-status"]')) explicitKind = 'voice';
          else if (el.querySelector('video, span[data-icon="media-play"]')) explicitKind = 'video';
        }

        const key = `${lastActiveChat}|${sender}|${dateYmd}|${timeHm}|${fileName}|${rawText.slice(0, 48)}`;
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
        title: 'Cari Pintar (File, Tanggal, Grup/Personal, Portal)',
        sub: `Brankas ${state.vaultAccount} · ${state.vaultMessages} pesan & ${state.vaultFiles} file terindeks lokal`,
        kbd: 'Ctrl+Shift+F',
        run: () => {
          closePalette();
          openSmartSearch();
        },
      },
      {
        title: '+ Buat Portal Grup & Chat Baru',
        sub: 'Kelompokkan grup Kerja, Kampus, Proyek ke satu portal rapi',
        run: () => {
          closePalette();
          openPortalModal(null, null);
        },
      },
      {
        title: 'Lompat ke Chat Belum Dibaca di Portal Aktif',
        sub: 'Pindah satu per satu ke chat unread tanpa tercampur portal lain',
        kbd: 'Alt+U',
        run: () => {
          closePalette();
          jumpToNextUnreadInActivePortal();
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
        title: 'Unduhan: Auto-Rapi Folder per Portal & Chat',
        sub: 'Simpan otomatis ke <Folder>\\<Portal>\\<Nama Chat>\\file',
        pill: state.downloadOrganize ? 'ON' : 'OFF',
        pillOn: state.downloadOrganize,
        run: () => sendIpc('toggle_download_organize'),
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
      empty.className = 'wad-row-sub';
      empty.style.padding = '16px 12px';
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
      main.appendChild(title);
      main.appendChild(sub);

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

      row.appendChild(main);
      row.appendChild(right);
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
    const closeBtn = document.createElement('button');
    closeBtn.type = 'button';
    closeBtn.className = 'wad-del';
    closeBtn.textContent = '×';
    closeBtn.addEventListener('click', closeSmartSearch);
    head.appendChild(smartInputEl);
    head.appendChild(closeBtn);

    smartChipsEl = document.createElement('div');
    smartChipsEl.className = 'wad-sp-chips';

    const filters = document.createElement('div');
    filters.className = 'wad-sp-filters';

    // Row 1: File Kinds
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

    // Row 2: Date Presets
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

    // Row 3: Scope + Portal + Sender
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

    smartPortalSelectEl = document.createElement('select');
    smartPortalSelectEl.className = 'wad-sp-select';
    smartPortalSelectEl.addEventListener('change', () => {
      smartState.portalId = smartPortalSelectEl.value;
      triggerSmartSearch();
    });
    scopeRow.appendChild(smartPortalSelectEl);

    smartSenderInputEl = document.createElement('input');
    smartSenderInputEl.type = 'text';
    smartSenderInputEl.className = 'wad-sp-small-input';
    smartSenderInputEl.placeholder = 'Pengirim…';
    smartSenderInputEl.addEventListener('input', () => {
      smartState.sender = smartSenderInputEl.value;
      scheduleSmartSearch();
    });
    scopeRow.appendChild(smartSenderInputEl);

    filters.appendChild(kindRow);
    filters.appendChild(datePresetRow);
    filters.appendChild(smartDateRowEl);
    filters.appendChild(scopeRow);

    smartListEl = document.createElement('div');
    smartListEl.id = 'wad-smart-list';

    smartFooterEl = document.createElement('div');
    smartFooterEl.id = 'wad-smart-footer';

    smartPanelEl.appendChild(head);
    smartPanelEl.appendChild(smartChipsEl);
    smartPanelEl.appendChild(filters);
    smartPanelEl.appendChild(smartListEl);
    smartPanelEl.appendChild(smartFooterEl);
    document.body.appendChild(smartPanelEl);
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
    searchInput.placeholder = 'Ketik perintah, unduhan, portal, template, atau nomor HP (08xx / +62...)';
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

    head.appendChild(searchInput);
    head.appendChild(escHint);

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

    addActions.appendChild(cancelBtn);
    addActions.appendChild(saveBtn);
    addForm.appendChild(titleInput);
    addForm.appendChild(bodyInput);
    addForm.appendChild(addActions);

    const foot = document.createElement('div');
    foot.id = 'wad-foot';
    foot.textContent = 'Ctrl+Shift+F Cari Pintar · Alt+1..9 Portal · Alt+U Unread Portal · 08xx Chat Langsung';

    modal.appendChild(head);
    modal.appendChild(listEl);
    modal.appendChild(addForm);
    modal.appendChild(foot);
    overlay.appendChild(modal);
    document.body.appendChild(overlay);

    toastEl = document.createElement('div');
    toastEl.id = 'wad-toast';
    document.body.appendChild(toastEl);

    ctxMenuEl = document.createElement('div');
    ctxMenuEl.id = 'wad-ctx-menu';
    document.body.appendChild(ctxMenuEl);

    portalModalEl = document.createElement('div');
    portalModalEl.id = 'wad-portal-modal-bg';
    portalModalEl.addEventListener('click', (ev) => {
      if (ev.target === portalModalEl) portalModalEl.classList.remove('open');
    });
    const pmCard = document.createElement('div');
    pmCard.className = 'wad-pm-card';
    portalModalEl.appendChild(pmCard);
    document.body.appendChild(portalModalEl);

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
    lockOverlay.appendChild(badge);
    lockOverlay.appendChild(lTitle);
    lockOverlay.appendChild(lockMsgEl);
    lockOverlay.appendChild(unlockBtn);
    document.body.appendChild(lockOverlay);

    document.addEventListener('click', (ev) => {
      if (ctxMenuEl && ctxMenuEl.classList.contains('open') && !ctxMenuEl.contains(ev.target)) {
        closeCtxMenu();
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
    setInterval(() => {
      syncTheme();
      mountNativeSidebarHooks();
      applyPortalFilterToChatList();
      detectAccountAndActiveChat();
    }, 900);
    setInterval(passiveVaultScan, 2500);
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', bootLoops, { once: true });
  } else {
    bootLoops();
  }

  document.addEventListener(
    'keydown',
    (ev) => {
      if (ev.ctrlKey && !ev.altKey && !ev.shiftKey && ev.key.toLowerCase() === 'k') {
        ev.preventDefault();
        ev.stopPropagation();
        if (overlay && overlay.classList.contains('open')) {
          closePalette();
        } else {
          openPalette();
        }
        return;
      }
      if (ev.ctrlKey && ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === 'f') {
        ev.preventDefault();
        ev.stopPropagation();
        if (smartState.open) {
          closeSmartSearch();
        } else {
          openSmartSearch();
        }
        return;
      }
      if (ev.altKey && !ev.ctrlKey && !ev.shiftKey) {
        if (ev.key >= '1' && ev.key <= '9') {
          ev.preventDefault();
          const idx = Number(ev.key) - 1;
          if (idx === 0) {
            activePortalId = '';
          } else if (state.portals[idx - 1]) {
            activePortalId = state.portals[idx - 1].id;
          } else {
            return;
          }
          renderPortalBar();
          applyPortalFilterToChatList();
          return;
        }
        if (ev.key.toLowerCase() === 'u') {
          ev.preventDefault();
          jumpToNextUnreadInActivePortal();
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
      renderPortalBar();
      refreshSmartFilterHighlights();
      if (lockOverlay) {
        lockOverlay.classList.toggle('open', Boolean(state.locked));
        if (state.locked && lockMsgEl) {
          lockMsgEl.textContent = 'Verifikasi dengan Windows Hello (sidik jari / wajah / PIN) untuk melanjutkan.';
        }
      }
      if (overlay && overlay.classList.contains('open')) {
        renderList();
      }
    }
  };

  window.__wadOpenPalette = () => openPalette();
  window.__wadOpenSmartSearch = () => openSmartSearch();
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
      const rawTitle = String(args[0] || 'WhatsApp');
      const rawBody = args.length > 1 && args[1] && args[1].body ? String(args[1].body) : 'Pesan baru';
      const safeTitle = rawTitle.replace(/[\r\n\t]+/g, ' ').slice(0, 100);
      const safeBody = (state.privacy ? 'Pesan baru' : rawBody).replace(/[\r\n\t]+/g, ' ').slice(0, 220);
      sendIpc(`native_notify:${safeTitle}\t${safeBody}`);
      return silentNotification();
    },
  });
})();
