// Shared frontend runtime state, typed JSON IPC bridge, theme sync, and toast UI.
  const state = {
    appVersion: '1.0.0',
    vaultEngine: 'SQLite WAL + FTS5',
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
  let lastSmartItems = [];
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


  const sendOp = (op, payload) => sendIpc(buildIpcEnvelope(op, payload));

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
        sendOp('open_file', { path: filePath });
        toastEl.classList.remove('show');
      });
      const dirBtn = document.createElement('button');
      dirBtn.type = 'button';
      dirBtn.className = 'wad-mini-btn';
      dirBtn.textContent = 'Folder';
      dirBtn.addEventListener('click', () => {
        sendOp('reveal_file', { path: filePath });
        toastEl.classList.remove('show');
      });
      toastEl.appendChild(openBtn);
      toastEl.appendChild(dirBtn);
    }

    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove('show'), filePath ? 4800 : 2200);
  };
