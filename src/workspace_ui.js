// Desktop Workspace UI for wa-desktop-rust v0.4.0
// Provides all 10 integrated productivity panels, live WhatsApp Web DOM indexing,
// inline message quick-actions, Send Guard interception, drag-and-drop, and focus isolation.
(() => {
  if (window.__wadWsReady) return;
  window.__wadWsReady = true;

  const ws = {
    open: false,
    tab: 'boards',
    selectedBoardId: null,
    boardSearch: '',
    store: {
      chats: [],
      messages: [],
      boards: [],
      promises: [],
      guard: { enabled: true, sensitive_keywords: [], sensitive_file_patterns: [], guarded_groups: [], warn_sensitive_to_any_group: true },
      dual_chat: { enabled: false, panel_b_chat_id: '', panel_b_draft: '', panel_b_scroll_top: 0, tray_items: [] },
      revisions: [],
      asr_model: 'tiny',
      allow_model_download: false,
      storage_budget_mb: 500,
    },
    revisionGroups: [],
    lastSearch: null,
    lastCatchup: null,
    lastDiff: null,
    lastRecap: null,
    voiceJob: { active: false, pct: 0, status: '', transcript: null, audioUrl: null, query: '' },
    ocrJob: { active: false, status: '' },
    redactor: {
      dataUrl: null,
      rawBase64: null,
      width: 0,
      height: 0,
      boxes: [], // {x,y,w,h,kind,text,enabled}
      style: 'solid',
      redactedDataUrl: null,
      redactedPath: null,
      dragging: null,
    },
    recapSelectedIds: new Set(),
    pendingGuardBypass: false,
    guardModal: null,
  };

  const sendJsonIpc = (type, payload = {}) => {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage('ws:' + JSON.stringify({ type, payload }));
      }
    } catch (_) {}
  };

  const fmtTime = (ms) => {
    if (!ms) return '';
    try {
      return new Date(ms).toLocaleString('id-ID', {
        day: '2-digit',
        month: 'short',
        hour: '2-digit',
        minute: '2-digit',
      });
    } catch (_) {
      return '';
    }
  };

  const fmtSec = (s) => {
    const t = Math.max(0, Math.floor(s || 0));
    const m = String(Math.floor(t / 60)).padStart(2, '0');
    const sec = String(t % 60).padStart(2, '0');
    return `${m}:${sec}`;
  };

  const el = (tag, cls, text) => {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined && text !== null) node.textContent = String(text);
    return node;
  };

  const wsCss = `
    #wad-ws-fab {
      position: fixed;
      right: 0;
      top: 50%;
      transform: translateY(-50%);
      z-index: 2147483630;
      background: #182229;
      color: #e9edef;
      border: 1px solid #2a3942;
      border-right: 0;
      border-radius: 10px 0 0 10px;
      padding: 10px 8px;
      cursor: pointer;
      font-family: "Segoe UI", system-ui, sans-serif;
      font-size: 12px;
      font-weight: 600;
      writing-mode: vertical-rl;
      letter-spacing: 0.4px;
      box-shadow: -4px 4px 18px rgba(0,0,0,0.35);
    }
    #wad-ws-fab:hover { background: #202c33; border-color: #00a884; color: #00a884; }
    #wad-ws-drawer {
      position: fixed;
      top: 0;
      right: 0;
      bottom: 0;
      width: min(560px, 52vw);
      min-width: 390px;
      z-index: 2147483635;
      background: #111b21;
      color: #e9edef;
      border-left: 1px solid #2a3942;
      display: none;
      flex-direction: column;
      font-family: "Segoe UI", system-ui, sans-serif;
      font-size: 13px;
      box-shadow: -12px 0 36px rgba(0,0,0,0.48);
    }
    #wad-ws-drawer.open { display: flex; }
    #wad-ws-drawer.split-wide { width: min(640px, 50vw); }
    .wad-ws-top {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 10px 14px;
      background: #182229;
      border-bottom: 1px solid #222e35;
      gap: 8px;
    }
    .wad-ws-title { font-weight: 600; font-size: 14px; color: #e9edef; }
    .wad-ws-tabs {
      display: flex;
      flex-wrap: wrap;
      gap: 4px;
      padding: 8px 10px;
      background: #141f26;
      border-bottom: 1px solid #222e35;
    }
    .wad-ws-tab {
      background: #182229;
      color: #aebac1;
      border: 1px solid #222e35;
      border-radius: 7px;
      padding: 5px 9px;
      font-size: 12px;
      cursor: pointer;
    }
    .wad-ws-tab:hover { background: #202c33; color: #e9edef; }
    .wad-ws-tab.active { background: #005c4b; border-color: #00a884; color: #e9edef; font-weight: 600; }
    .wad-ws-body {
      flex: 1;
      overflow-y: auto;
      padding: 12px 14px;
      display: flex;
      flex-direction: column;
      gap: 10px;
    }
    .wad-card {
      background: #182229;
      border: 1px solid #26343d;
      border-radius: 9px;
      padding: 10px 12px;
      display: flex;
      flex-direction: column;
      gap: 6px;
    }
    .wad-card.drag-over { border-color: #00a884; background: #1d2d34; }
    .wad-row-flex { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
    .wad-between { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
    .wad-in {
      background: #202c33;
      color: #e9edef;
      border: 1px solid #2f3d46;
      border-radius: 7px;
      padding: 7px 10px;
      font-size: 12.5px;
      font-family: inherit;
      outline: none;
    }
    .wad-in:focus { border-color: #00a884; }
    .wad-btn2 {
      background: #202c33;
      color: #e9edef;
      border: 1px solid #2f3d46;
      border-radius: 7px;
      padding: 5px 10px;
      font-size: 12px;
      cursor: pointer;
    }
    .wad-btn2:hover { background: #2a3942; }
    .wad-btn2.primary { background: #00a884; border-color: #00a884; color: #111b21; font-weight: 600; }
    .wad-btn2.danger { background: #3b2327; border-color: #f15c6d; color: #f8b4bc; }
    .wad-badge {
      font-size: 10.5px;
      font-weight: 600;
      padding: 2px 7px;
      border-radius: 999px;
      background: #222e35;
      color: #aebac1;
    }
    .wad-badge.green { background: #005c4b; color: #e9edef; }
    .wad-badge.amber { background: #4a3812; color: #ffd670; }
    .wad-badge.red { background: #4a1f25; color: #f8b4bc; }
    .wad-badge.blue { background: #17364c; color: #9ad1ff; }
    .wad-muted { color: #8696a0; font-size: 12px; }
    .wad-dropzone {
      border: 1.5px dashed #374a56;
      border-radius: 9px;
      padding: 14px;
      text-align: center;
      color: #aebac1;
      background: #141f26;
      cursor: pointer;
    }
    .wad-dropzone.over { border-color: #00a884; background: #162b27; color: #e9edef; }
    .wad-msg-actions {
      position: absolute;
      top: 2px;
      right: 6px;
      z-index: 20;
      display: none;
      gap: 4px;
      background: #182229;
      border: 1px solid #2a3942;
      border-radius: 7px;
      padding: 2px 4px;
      box-shadow: 0 4px 12px rgba(0,0,0,0.35);
    }
    [data-id]:hover > .wad-msg-actions,
    [data-id]:hover .wad-msg-actions { display: flex; }
    .wad-msg-act-btn {
      background: #202c33;
      color: #e9edef;
      border: 0;
      border-radius: 5px;
      padding: 2px 6px;
      font-size: 11px;
      cursor: pointer;
      font-family: "Segoe UI", system-ui, sans-serif;
    }
    .wad-msg-act-btn:hover { background: #00a884; color: #111b21; font-weight: 600; }
    .wad-highlight-flash {
      outline: 2px solid #00a884 !important;
      background: rgba(0, 168, 132, 0.16) !important;
      transition: background 0.6s ease;
    }
    #wad-guard-modal {
      position: fixed;
      inset: 0;
      z-index: 2147483645;
      background: rgba(11, 20, 26, 0.78);
      display: none;
      align-items: center;
      justify-content: center;
      font-family: "Segoe UI", system-ui, sans-serif;
    }
    #wad-guard-modal.open { display: flex; }
    .wad-guard-box {
      width: min(460px, 92vw);
      background: #182229;
      border: 1.5px solid #f15c6d;
      border-radius: 12px;
      padding: 16px 18px;
      color: #e9edef;
      display: flex;
      flex-direction: column;
      gap: 10px;
      box-shadow: 0 20px 50px rgba(0,0,0,0.6);
    }
    .wad-table { width: 100%; border-collapse: collapse; font-size: 12px; }
    .wad-table th, .wad-table td {
      border: 1px solid #26343d;
      padding: 5px 6px;
      text-align: left;
      vertical-align: top;
    }
    .wad-table th { background: #141f26; color: #aebac1; }
    .wad-canvas-wrap {
      position: relative;
      overflow: auto;
      max-height: 280px;
      background: #0b141a;
      border: 1px solid #26343d;
      border-radius: 8px;
    }
  `;

  let drawer = null;
  let tabsEl = null;
  let bodyEl = null;
  let guardModalEl = null;
  let guardBoxEl = null;
  let lastIndexedCount = 0;

  // Read active chat header & group status from WhatsApp Web DOM.
  const getActiveChatInfo = () => {
    const header = document.querySelector('#main header');
    if (!header) return null;
    const titleEl =
      header.querySelector('span[dir="auto"][title]') ||
      header.querySelector('span[dir="auto"]');
    const title = (titleEl && (titleEl.getAttribute('title') || titleEl.textContent || '')).trim();
    if (!title) return null;
    const subtitle = (header.textContent || '').toLowerCase();
    const isGroup =
      subtitle.includes('anda') ||
      subtitle.includes('you') ||
      subtitle.includes(',') ||
      title.toLowerCase().includes('grup') ||
      title.toLowerCase().includes('group');
    const ephemeral =
      Boolean(header.querySelector('[data-icon*="disappearing"], [data-icon*="ephemeral"]')) ||
      subtitle.includes('pesan sementara');
    return {
      chat_id: 'chat:' + title.toLowerCase().replace(/\s+/g, '_'),
      title,
      is_group: isGroup,
      ephemeral,
    };
  };

  // Extract metadata from a rendered WhatsApp Web message node.
  const extractMessageFromNode = (node, chatInfo) => {
    const msgId = node.getAttribute('data-id');
    if (!msgId) return null;

    // Strictly respect view-once media: never index or save.
    const rawHtml = (node.innerHTML || '').toLowerCase();
    const isViewOnce =
      rawHtml.includes('view-once') ||
      rawHtml.includes('sekali lihat') ||
      Boolean(node.querySelector('[data-icon*="view-once"]'));
    if (isViewOnce) return null;

    const copyable = node.querySelector('[data-pre-plain-text]');
    const prePlain = copyable ? copyable.getAttribute('data-pre-plain-text') || '' : '';
    let sender = msgId.startsWith('true_') ? 'Saya' : chatInfo.title;
    let timestampMs = Date.now();

    const m = prePlain.match(/^\[(\d{1,2})[.:](\d{2}),\s*(\d{1,2})\/(\d{1,2})\/(\d{4})\]\s*(.+?):\s*$/);
    if (m) {
      const [, hh, mm, dd, mo, yy, who] = m;
      const parsed = new Date(Number(yy), Number(mo) - 1, Number(dd), Number(hh), Number(mm)).getTime();
      if (!Number.isNaN(parsed)) timestampMs = parsed;
      if (who && who.trim()) sender = who.trim();
    }

    const textParts = Array.from(node.querySelectorAll('.selectable-text span, span.copyable-text'))
      .map((s) => s.textContent || '')
      .filter((t) => t.trim().length > 0);
    const text = textParts.join(' ').replace(/\s+/g, ' ').trim();
    const isDeleted =
      text.toLowerCase().includes('pesan ini telah dihapus') ||
      text.toLowerCase().includes('pesan ini dihapus') ||
      text.toLowerCase().includes('this message was deleted');

    let attachmentKind = 'none';
    let attachmentName = '';
    if (node.querySelector('audio, [data-icon="audio-play"], [data-icon="ptt"]')) {
      attachmentKind = 'voice_note';
      attachmentName = 'Voice Note';
    } else if (node.querySelector('img[src^="blob:"]')) {
      attachmentKind = 'photo';
      attachmentName = 'Foto Chat';
    } else {
      const docMatch = (node.textContent || '').match(/[\w\-. ]+\.(xlsx|xls|pdf|docx|doc|csv|zip)/i);
      if (docMatch) {
        attachmentName = docMatch[0].trim();
        const ext = docMatch[1].toLowerCase();
        attachmentKind = ext === 'xlsx' || ext === 'xls' || ext === 'csv' ? 'excel' : ext === 'pdf' ? 'pdf' : 'document';
      }
    }

    return {
      msg_id: msgId,
      chat_id: chatInfo.chat_id,
      chat_title: chatInfo.title,
      is_group: chatInfo.is_group,
      sender,
      timestamp_ms: timestampMs,
      text: isDeleted ? 'Pesan ini telah dihapus' : text,
      attachment_kind: attachmentKind,
      attachment_name: attachmentName,
      source_status: isDeleted ? 'deleted' : 'available',
      ephemeral: chatInfo.ephemeral,
      is_view_once: false,
    };
  };

  // Attach hover quick-action buttons (+ Papan, + Janji, + Baki) onto visible WA messages.
  const scanVisibleMessages = () => {
    const chatInfo = getActiveChatInfo();
    if (!chatInfo) return;
    const nodes = document.querySelectorAll('#main [data-id]');
    const batch = [];
    nodes.forEach((node) => {
      if (node.dataset.wadBound !== '1') {
        node.dataset.wadBound = '1';
        if (getComputedStyle(node).position === 'static') {
          node.style.position = 'relative';
        }
        const bar = el('div', 'wad-msg-actions');
        const bBoard = el('button', 'wad-msg-act-btn', '+ Papan');
        bBoard.type = 'button';
        bBoard.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const info = getActiveChatInfo();
          const msg = info && extractMessageFromNode(node, info);
          if (!msg) {
            window.__wadToast && window.__wadToast('Media sekali lihat tidak disimpan');
            return;
          }
          sendJsonIpc('quick_add_board', msg);
          openDrawer('boards');
        });
        const bPromise = el('button', 'wad-msg-act-btn', '+ Janji');
        bPromise.type = 'button';
        bPromise.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const info = getActiveChatInfo();
          const msg = info && extractMessageFromNode(node, info);
          if (!msg) return;
          sendJsonIpc('create_promise', {
            msg,
            tz_offset_min: -new Date().getTimezoneOffset(),
          });
          openDrawer('promises');
        });
        const bTray = el('button', 'wad-msg-act-btn', '+ Baki');
        bTray.type = 'button';
        bTray.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const info = getActiveChatInfo();
          const msg = info && extractMessageFromNode(node, info);
          if (!msg) return;
          sendJsonIpc('dual_add_tray', {
            source_chat_title: msg.chat_title,
            sender: msg.sender,
            text: msg.text || msg.attachment_name,
            attachment_name: msg.attachment_name,
            attachment_path: '',
          });
          openDrawer('dual');
        });
        bar.appendChild(bBoard);
        bar.appendChild(bPromise);
        bar.appendChild(bTray);
        node.appendChild(bar);
      }

      if (node.dataset.wadIndexed !== '1') {
        const msg = extractMessageFromNode(node, chatInfo);
        if (msg && (msg.text || msg.attachment_name)) {
          node.dataset.wadIndexed = '1';
          batch.push(msg);
        }
      }
    });

    if (batch.length > 0) {
      lastIndexedCount += batch.length;
      sendJsonIpc('index_messages', { messages: batch });
    }
  };

  // Navigate to message in live DOM if present ("Buka pesan"), or open chat via search ("Buka chat").
  const jumpToSource = (msgId, chatTitle) => {
    const exact = msgId && document.querySelector(`[data-id="${CSS.escape(msgId)}"]`);
    if (exact) {
      exact.scrollIntoView({ behavior: 'smooth', block: 'center' });
      exact.classList.add('wad-highlight-flash');
      setTimeout(() => exact.classList.remove('wad-highlight-flash'), 1600);
      window.__wadToast && window.__wadToast('Pesan ditemukan di chat aktif');
      return;
    }
    const searchBox =
      document.querySelector('#side div[contenteditable="true"][data-tab="3"]') ||
      document.querySelector('#side div[contenteditable="true"]');
    if (searchBox && chatTitle) {
      searchBox.focus();
      document.execCommand('selectAll', false, null);
      document.execCommand('insertText', false, chatTitle);
      window.__wadToast && window.__wadToast(`Membuka pencarian chat: ${chatTitle}`);
    } else {
      window.__wadToast && window.__wadToast(`Chat "${chatTitle}" belum terbuka di WA Web`);
    }
  };

  // Feature 5: Send Guard interception on WhatsApp Web composer Enter & Send button.
  const checkComposerWithGuard = (onAllow) => {
    const chatInfo = getActiveChatInfo();
    if (!chatInfo || !ws.store.guard.enabled) {
      onAllow();
      return;
    }
    const composer =
      document.querySelector('footer div[contenteditable="true"][role="textbox"]') ||
      document.querySelector('footer div[contenteditable="true"]');
    const text = composer ? (composer.innerText || composer.textContent || '').trim() : '';
    const attNames = [];
    document.querySelectorAll('[title*="."], span').forEach((s) => {
      const t = (s.textContent || '').trim();
      if (t.length < 90 && /\.(xlsx|xls|pdf|docx|doc|csv|env|png|jpg|zip)$/i.test(t) && !attNames.includes(t)) {
        attNames.push(t);
      }
    });
    ws.pendingGuardCallback = onAllow;
    sendJsonIpc('guard_check', {
      destination_title: chatInfo.title,
      is_group: chatInfo.is_group,
      text,
      attachment_names: attNames.slice(0, 5),
    });
  };

  const showGuardModal = (verdict) => {
    ensureDrawer();
    if (!guardModalEl || !guardBoxEl) return;
    guardBoxEl.textContent = '';
    const h = el('div', 'wad-ws-title', 'Peringatan Penjaga Salah Kirim');
    h.style.color = '#f8b4bc';
    const dest = el('div', '', `Tujuan: ${verdict.destination} ${verdict.is_group ? '(Grup)' : '(Pribadi)'}`);
    dest.style.fontWeight = '600';
    const ul = el('ul');
    ul.style.margin = '4px 0 4px 18px';
    (verdict.reasons || []).forEach((r) => ul.appendChild(el('li', '', r)));
    const scope = el(
      'div',
      'wad-muted',
      'Cakupan: melindungi kiriman lewat komposer desktop, baki dua chat, dan editor sensor screenshot.'
    );
    const actions = el('div', 'wad-row-flex');
    actions.style.justifyContent = 'flex-end';
    const backBtn = el('button', 'wad-btn2 primary', 'Kembali (Batal Kirim)');
    backBtn.type = 'button';
    backBtn.addEventListener('click', () => {
      guardModalEl.classList.remove('open');
      ws.pendingGuardCallback = null;
    });
    const sendBtn = el('button', 'wad-btn2 danger', 'Tetap Kirim');
    sendBtn.type = 'button';
    sendBtn.addEventListener('click', () => {
      guardModalEl.classList.remove('open');
      const cb = ws.pendingGuardCallback;
      ws.pendingGuardCallback = null;
      if (cb) {
        ws.pendingGuardBypass = true;
        cb();
        setTimeout(() => {
          ws.pendingGuardBypass = false;
        }, 300);
      }
    });
    actions.appendChild(backBtn);
    actions.appendChild(sendBtn);
    guardBoxEl.appendChild(h);
    guardBoxEl.appendChild(dest);
    guardBoxEl.appendChild(ul);
    guardBoxEl.appendChild(scope);
    guardBoxEl.appendChild(actions);
    guardModalEl.classList.add('open');
    backBtn.focus();
  };

  const hookSendGuardDom = () => {
    document.addEventListener(
      'keydown',
      (ev) => {
        if (ws.pendingGuardBypass) return;
        if (ev.key === 'Enter' && !ev.shiftKey && !ev.ctrlKey && !ev.altKey) {
          const target = ev.target;
          if (target && target.closest && target.closest('#main footer [contenteditable="true"]')) {
            if (!ws.store.guard.enabled) return;
            const text = (target.innerText || '').trim();
            if (!text) return;
            // Fast client pre-check to avoid slowing down ordinary messages.
            const lower = text.toLowerCase();
            const kws = ws.store.guard.sensitive_keywords || [];
            const mightTrigger = kws.some((k) => k && lower.includes(k.toLowerCase()));
            if (!mightTrigger) return;
            ev.preventDefault();
            ev.stopPropagation();
            checkComposerWithGuard(() => {
              const btn = document.querySelector('footer button[aria-label*="Kirim" i], footer button[aria-label*="Send" i], [data-icon="send"]');
              if (btn) btn.click();
            });
          }
        }
      },
      true
    );
  };

  const TABS = [
    ['boards', '1. Papan'],
    ['search', '2. Cari Ingatan'],
    ['catchup', '3. Sampai Mana?'],
    ['voice', '4. Voice Note'],
    ['dual', '6. Dua Chat'],
    ['promises', '7. Janji'],
    ['revisions', '8. Revisi XLSX'],
    ['redaction', '9. Sensor'],
    ['recap', '10. Rekap Excel'],
    ['guard', '5. Penjaga & Setelan'],
  ];

  const ensureDrawer = () => {
    if (!document.getElementById('wad-ws-style')) {
      const style = document.createElement('style');
      style.id = 'wad-ws-style';
      style.textContent = wsCss;
      (document.head || document.documentElement).appendChild(style);
    }
    if (drawer || !document.body) return;

    const fab = el('button', '', 'WORKSPACE');
    fab.id = 'wad-ws-fab';
    fab.type = 'button';
    fab.title = 'Buka Workspace Kerja (Ctrl+Shift+W)';
    fab.addEventListener('click', () => toggleDrawer());
    document.body.appendChild(fab);

    drawer = el('aside');
    drawer.id = 'wad-ws-drawer';

    const top = el('div', 'wad-ws-top');
    const title = el('div', 'wad-ws-title', 'Workspace Kerja WA Rust');
    const right = el('div', 'wad-row-flex');

    const demoBtn = el('button', 'wad-btn2', 'Muat Contoh');
    demoBtn.type = 'button';
    demoBtn.title = 'Muat contoh data realistis (Kunjungan Bekasi, PJP.xlsx, dll.) untuk mencoba semua fitur';
    demoBtn.addEventListener('click', () => sendJsonIpc('load_demo_fixture'));

    const closeBtn = el('button', 'wad-btn2', 'Tutup');
    closeBtn.type = 'button';
    closeBtn.addEventListener('click', () => closeDrawer());

    right.appendChild(demoBtn);
    right.appendChild(closeBtn);
    top.appendChild(title);
    top.appendChild(right);

    tabsEl = el('div', 'wad-ws-tabs');
    bodyEl = el('div', 'wad-ws-body');

    drawer.appendChild(top);
    drawer.appendChild(tabsEl);
    drawer.appendChild(bodyEl);
    document.body.appendChild(drawer);

    guardModalEl = el('div');
    guardModalEl.id = 'wad-guard-modal';
    guardBoxEl = el('div', 'wad-guard-box');
    guardModalEl.appendChild(guardBoxEl);
    document.body.appendChild(guardModalEl);
  };

  const openDrawer = (tabName) => {
    ensureDrawer();
    if (tabName) ws.tab = tabName;
    ws.open = true;
    drawer.classList.add('open');
    drawer.classList.toggle('split-wide', ws.tab === 'dual');
    sendJsonIpc('request_state');
    renderWorkspace();
  };

  const closeDrawer = () => {
    ws.open = false;
    if (drawer) drawer.classList.remove('open');
  };

  const toggleDrawer = () => {
    if (ws.open) closeDrawer();
    else openDrawer(ws.tab);
  };

  const renderWorkspace = () => {
    if (!ws.open || !tabsEl || !bodyEl) return;
    drawer.classList.toggle('split-wide', ws.tab === 'dual');

    tabsEl.textContent = '';
    TABS.forEach(([id, label]) => {
      const btn = el('button', id === ws.tab ? 'wad-ws-tab active' : 'wad-ws-tab', label);
      btn.type = 'button';
      btn.addEventListener('click', () => {
        ws.tab = id;
        renderWorkspace();
      });
      tabsEl.appendChild(btn);
    });

    bodyEl.textContent = '';
    switch (ws.tab) {
      case 'boards': renderBoardsTab(bodyEl); break;
      case 'search': renderSearchTab(bodyEl); break;
      case 'catchup': renderCatchupTab(bodyEl); break;
      case 'voice': renderVoiceTab(bodyEl); break;
      case 'dual': renderDualChatTab(bodyEl); break;
      case 'promises': renderPromisesTab(bodyEl); break;
      case 'revisions': renderRevisionsTab(bodyEl); break;
      case 'redaction': renderRedactionTab(bodyEl); break;
      case 'recap': renderRecapTab(bodyEl); break;
      case 'guard': renderGuardTab(bodyEl); break;
    }
  };

  // --- TAB 1: PAPAN KERJA LINTAS CHAT ---
  const renderBoardsTab = (root) => {
    const boards = ws.store.boards || [];
    if (!ws.selectedBoardId && boards.length > 0) ws.selectedBoardId = boards[0].id;
    const current = boards.find((b) => b.id === ws.selectedBoardId) || boards[0] || null;

    const topCard = el('div', 'wad-card');
    const createRow = el('div', 'wad-row-flex');
    const nameIn = el('input', 'wad-in');
    nameIn.style.flex = '1';
    nameIn.placeholder = 'Nama papan baru (mis. Kunjungan Bekasi)';
    const createBtn = el('button', 'wad-btn2 primary', '+ Buat Papan');
    createBtn.type = 'button';
    createBtn.addEventListener('click', () => {
      if (!nameIn.value.trim()) return;
      sendJsonIpc('create_board', { name: nameIn.value.trim() });
      nameIn.value = '';
    });
    createRow.appendChild(nameIn);
    createRow.appendChild(createBtn);
    topCard.appendChild(createRow);

    if (boards.length > 0) {
      const chipRow = el('div', 'wad-row-flex');
      boards.forEach((b) => {
        const chip = el('button', current && b.id === current.id ? 'wad-btn2 primary' : 'wad-btn2', `${b.name} (${b.items.length})`);
        chip.type = 'button';
        chip.addEventListener('click', () => {
          ws.selectedBoardId = b.id;
          renderWorkspace();
        });
        chipRow.appendChild(chip);
      });
      topCard.appendChild(chipRow);
    }
    root.appendChild(topCard);

    if (!current) {
      root.appendChild(el('div', 'wad-muted', 'Belum ada papan. Buat papan di atas atau arahkan kursor ke pesan WhatsApp lalu klik "+ Papan".'));
      return;
    }

    const searchRow = el('div', 'wad-row-flex');
    const qIn = el('input', 'wad-in');
    qIn.style.flex = '1';
    qIn.value = ws.boardSearch;
    qIn.placeholder = `Cari di dalam papan "${current.name}"...`;
    qIn.addEventListener('input', () => {
      ws.boardSearch = qIn.value;
      renderWorkspace();
    });
    const catchBtn = el('button', 'wad-btn2', 'Sampai Mana?');
    catchBtn.type = 'button';
    catchBtn.addEventListener('click', () => {
      sendJsonIpc('catchup_board', { board_id: current.id });
      ws.tab = 'catchup';
      renderWorkspace();
    });
    searchRow.appendChild(qIn);
    searchRow.appendChild(catchBtn);
    root.appendChild(searchRow);

    const q = ws.boardSearch.trim().toLowerCase();
    const filtered = current.items.filter((it) => {
      if (!q) return true;
      return `${it.excerpt} ${it.note} ${it.sender} ${it.chat_title} ${it.attachment_name}`.toLowerCase().includes(q);
    });

    if (filtered.length === 0) {
      root.appendChild(el('div', 'wad-muted', 'Papan masih kosong atau tidak ada item yang cocok.'));
      return;
    }

    filtered.forEach((item, idx) => {
      const realIdx = current.items.findIndex((x) => x.id === item.id);
      const card = el('div', 'wad-card');
      card.draggable = true;
      card.addEventListener('dragstart', (ev) => {
        ev.dataTransfer.setData('text/plain', String(realIdx));
      });
      card.addEventListener('dragover', (ev) => {
        ev.preventDefault();
        card.classList.add('drag-over');
      });
      card.addEventListener('dragleave', () => card.classList.remove('drag-over'));
      card.addEventListener('drop', (ev) => {
        ev.preventDefault();
        card.classList.remove('drag-over');
        const fromIdx = Number(ev.dataTransfer.getData('text/plain'));
        if (!Number.isNaN(fromIdx) && fromIdx !== realIdx) {
          sendJsonIpc('reorder_board', { board_id: current.id, from: fromIdx, to: realIdx });
        }
      });

      const head = el('div', 'wad-between');
      const src = el('div', 'wad-row-flex');
      src.appendChild(el('span', 'wad-badge green', item.chat_title || 'Chat'));
      src.appendChild(el('span', '', item.sender));
      src.appendChild(el('span', 'wad-muted', fmtTime(item.timestamp_ms)));
      if (item.source_status === 'deleted') {
        src.appendChild(el('span', 'wad-badge red', 'Pesan dihapus'));
      } else if (item.source_status === 'missing_attachment') {
        src.appendChild(el('span', 'wad-badge amber', 'Lampiran hilang'));
      }
      head.appendChild(src);

      const ctrls = el('div', 'wad-row-flex');
      const upBtn = el('button', 'wad-btn2', '↑');
      upBtn.type = 'button';
      upBtn.disabled = realIdx <= 0;
      upBtn.addEventListener('click', () => sendJsonIpc('reorder_board', { board_id: current.id, from: realIdx, to: realIdx - 1 }));
      const dnBtn = el('button', 'wad-btn2', '↓');
      dnBtn.type = 'button';
      dnBtn.disabled = realIdx >= current.items.length - 1;
      dnBtn.addEventListener('click', () => sendJsonIpc('reorder_board', { board_id: current.id, from: realIdx, to: realIdx + 1 }));
      const delBtn = el('button', 'wad-btn2 danger', '×');
      delBtn.type = 'button';
      delBtn.addEventListener('click', () => sendJsonIpc('remove_board_item', { board_id: current.id, item_id: item.id }));
      ctrls.appendChild(upBtn);
      ctrls.appendChild(dnBtn);
      ctrls.appendChild(delBtn);
      head.appendChild(ctrls);

      card.appendChild(head);
      card.appendChild(el('div', '', item.excerpt || item.attachment_name));
      if (item.attachment_name) {
        card.appendChild(el('div', 'wad-muted', `Lampiran (${item.kind}): ${item.attachment_name}`));
      }

      const noteIn = el('input', 'wad-in');
      noteIn.placeholder = 'Catatan pribadi...';
      noteIn.value = item.note || '';
      noteIn.addEventListener('change', () => {
        sendJsonIpc('update_board_note', { board_id: current.id, item_id: item.id, note: noteIn.value });
      });
      card.appendChild(noteIn);

      const foot = el('div', 'wad-row-flex');
      const exactInDom = item.msg_id && Boolean(document.querySelector(`[data-id="${CSS.escape(item.msg_id)}"]`));
      if (item.source_status === 'deleted') {
        foot.appendChild(el('span', 'wad-muted', 'Sumber pesan sudah tidak tersedia'));
      } else {
        const jumpBtn = el('button', 'wad-btn2', exactInDom ? 'Buka pesan' : 'Buka chat');
        jumpBtn.type = 'button';
        jumpBtn.addEventListener('click', () => jumpToSource(item.msg_id, item.chat_title));
        foot.appendChild(jumpBtn);
      }
      card.appendChild(foot);
      root.appendChild(card);
    });
  };

  // --- TAB 2: CARI PAKAI INGATAN ---
  const renderSearchTab = (root) => {
    const box = el('div', 'wad-card');
    const row = el('div', 'wad-row-flex');
    const qIn = el('input', 'wad-in');
    qIn.style.flex = '1';
    qIn.placeholder = 'Coba: "Excel dari Devira minggu lalu" atau "foto rak kuning"';
    qIn.value = (ws.lastSearch && ws.lastSearch.filters && ws.lastSearch.filters.raw) || '';
    const goBtn = el('button', 'wad-btn2 primary', 'Cari');
    goBtn.type = 'button';
    const runSearch = () => sendJsonIpc('memory_search', { query: qIn.value, tz_offset_min: -new Date().getTimezoneOffset() });
    goBtn.addEventListener('click', runSearch);
    qIn.addEventListener('keydown', (ev) => {
      if (ev.key === 'Enter') runSearch();
    });
    row.appendChild(qIn);
    row.appendChild(goBtn);
    box.appendChild(row);

    const res = ws.lastSearch;
    if (res && res.coverage) {
      const c = res.coverage;
      box.appendChild(
        el(
          'div',
          'wad-muted',
          `Cakupan indeks lokal: ${c.total_messages} pesan · ${c.total_chats} chat · ${c.ocr_images} gambar OCR · ${c.visual_images} visual · ${c.transcribed_vns} transkrip VN`
        )
      );
    }

    // Editable visible filters derived from the natural-language query.
    if (res && res.filters) {
      const f = res.filters;
      const filterRow = el('div', 'wad-row-flex');
      const mkChip = (label, key, val) => {
        if (!val) return;
        const c = el('button', 'wad-badge blue', `${label}: ${val} ×`);
        c.style.border = '0';
        c.style.cursor = 'pointer';
        c.addEventListener('click', () => {
          const next = Object.assign({}, f);
          next[key] = null;
          sendJsonIpc('memory_search_structured', next);
        });
        filterRow.appendChild(c);
      };
      mkChip('Pengirim', 'sender', f.sender);
      mkChip('Chat', 'chat', f.chat);
      mkChip('Lampiran', 'attachment_kind', f.attachment_kind);
      mkChip('Waktu', 'date_label', f.date_label);
      if (f.text) mkChip('Teks', 'text', f.text);
      if (filterRow.children.length > 0) box.appendChild(filterRow);
    }
    root.appendChild(box);

    if (res && res.hits) {
      if (res.hits.length === 0) {
        root.appendChild(el('div', 'wad-muted', 'Tidak ditemukan pesan yang cocok di riwayat terindeks.'));
      }
      res.hits.forEach((h) => {
        const card = el('div', 'wad-card');
        const head = el('div', 'wad-between');
        const left = el('div', 'wad-row-flex');
        left.appendChild(el('span', 'wad-badge green', h.chat_title));
        left.appendChild(el('span', '', h.sender));
        left.appendChild(el('span', 'wad-muted', fmtTime(h.timestamp_ms)));
        const right = el('div', 'wad-row-flex');
        (h.match_sources || []).forEach((ms) => {
          const cls = ms === 'ocr' ? 'wad-badge amber' : ms === 'visual' ? 'wad-badge blue' : ms === 'transcript' ? 'wad-badge green' : 'wad-badge';
          right.appendChild(el('span', cls, ms.toUpperCase()));
        });
        head.appendChild(left);
        head.appendChild(right);
        card.appendChild(head);
        card.appendChild(el('div', '', h.snippet));
        const act = el('div', 'wad-row-flex');
        const jBtn = el('button', 'wad-btn2', 'Buka chat');
        jBtn.type = 'button';
        jBtn.addEventListener('click', () => jumpToSource(h.msg_id, h.chat_title));
        act.appendChild(jBtn);
        card.appendChild(act);
        root.appendChild(card);
      });
    }
  };

  // --- TAB 3: TERAKHIR SAMPAI MANA? ---
  const renderCatchupTab = (root) => {
    const ctrl = el('div', 'wad-card');
    const row = el('div', 'wad-row-flex');
    const sel = el('select', 'wad-in');
    sel.style.flex = '1';
    (ws.store.chats || []).forEach((c) => {
      const opt = el('option', '', `Chat: ${c.title}`);
      opt.value = `chat:${c.chat_id}`;
      sel.appendChild(opt);
    });
    (ws.store.boards || []).forEach((b) => {
      const opt = el('option', '', `Papan: ${b.name}`);
      opt.value = `board:${b.id}`;
      sel.appendChild(opt);
    });
    const runBtn = el('button', 'wad-btn2 primary', 'Ringkas Perubahan');
    runBtn.type = 'button';
    runBtn.addEventListener('click', () => {
      const val = sel.value || '';
      if (val.startsWith('board:')) sendJsonIpc('catchup_board', { board_id: val.slice(6) });
      else if (val.startsWith('chat:')) sendJsonIpc('catchup_chat', { chat_id: val.slice(5) });
    });
    row.appendChild(sel);
    row.appendChild(runBtn);
    ctrl.appendChild(row);
    root.appendChild(ctrl);

    const r = ws.lastCatchup;
    if (!r) {
      root.appendChild(el('div', 'wad-muted', 'Pilih chat atau papan lalu klik "Ringkas Perubahan".'));
      return;
    }
    if (r.is_empty) {
      const emptyCard = el('div', 'wad-card');
      emptyCard.appendChild(el('div', '', `Tidak ada perubahan penting di "${r.scope_title}" sejak titik baca terakhir.`));
      emptyCard.appendChild(el('div', 'wad-muted', `Pesan baru sejak titik baca: ${r.total_new_messages}`));
      root.appendChild(emptyCard);
      return;
    }

    if (r.timeline && r.timeline.length > 0) {
      const c = el('div', 'wad-card');
      c.appendChild(el('div', 'wad-ws-title', 'Usulan, Keputusan & Perubahan (Kronologis)'));
      r.timeline.forEach((e) => {
        const line = el('div', 'wad-card');
        const cls = e.kind === 'cancellation' || e.kind === 'conflict' ? 'wad-badge red' : e.kind === 'decision' ? 'wad-badge green' : 'wad-badge amber';
        const top = el('div', 'wad-row-flex');
        top.appendChild(el('span', cls, e.kind.toUpperCase()));
        top.appendChild(el('span', '', `${e.sender} · ${e.chat_title}`));
        top.appendChild(el('span', 'wad-muted', fmtTime(e.timestamp_ms)));
        line.appendChild(top);
        line.appendChild(el('div', '', e.summary));
        c.appendChild(line);
      });
      root.appendChild(c);
    }

    if (r.unanswered_questions && r.unanswered_questions.length > 0) {
      const c = el('div', 'wad-card');
      c.appendChild(el('div', 'wad-ws-title', 'Pertanyaan Menunggu Jawaban'));
      r.unanswered_questions.forEach((q) => {
        const rowQ = el('div', 'wad-between');
        rowQ.appendChild(el('div', '', `${q.sender}: ${q.text}`));
        const btn = el('button', 'wad-btn2', 'Buka chat');
        btn.type = 'button';
        btn.addEventListener('click', () => jumpToSource(q.msg_id, q.chat_title));
        rowQ.appendChild(btn);
        c.appendChild(rowQ);
      });
      root.appendChild(c);
    }

    if (r.revised_files && r.revised_files.length > 0) {
      const c = el('div', 'wad-card');
      c.appendChild(el('div', 'wad-ws-title', 'File Baru / Direvisi'));
      r.revised_files.forEach((f) => {
        c.appendChild(el('div', '', `${f.file_name} — ${f.sender} (${fmtTime(f.timestamp_ms)})`));
      });
      root.appendChild(c);
    }
  };

  // --- TAB 4: VOICE NOTE DENGAN BAB ---
  const renderVoiceTab = (root) => {
    const card = el('div', 'wad-card');
    card.appendChild(el('div', 'wad-ws-title', 'Transkripsi Lokal Voice Note (faster-whisper)'));

    const modelRow = el('div', 'wad-row-flex');
    const modelSel = el('select', 'wad-in');
    ['tiny', 'base', 'small'].forEach((m) => {
      const o = el('option', '', `Model lokal: ${m}`);
      o.value = m;
      if (ws.store.asr_model === m) o.selected = true;
      modelSel.appendChild(o);
    });
    modelSel.addEventListener('change', () => sendJsonIpc('set_asr_model', { model: modelSel.value }));
    modelRow.appendChild(modelSel);

    const fileIn = el('input');
    fileIn.type = 'file';
    fileIn.accept = 'audio/*,.ogg,.opus,.wav,.mp3,.m4a';
    fileIn.style.display = 'none';
    fileIn.addEventListener('change', () => {
      const file = fileIn.files && fileIn.files[0];
      if (!file) return;
      if (ws.voiceJob.audioUrl) URL.revokeObjectURL(ws.voiceJob.audioUrl);
      ws.voiceJob.audioUrl = URL.createObjectURL(file);
      const reader = new FileReader();
      reader.onload = () => {
        const b64 = String(reader.result || '');
        ws.voiceJob.active = true;
        ws.voiceJob.pct = 5;
        ws.voiceJob.status = `Mengirim ${file.name} ke worker lokal...`;
        renderWorkspace();
        sendJsonIpc('transcribe_audio_base64', { name: file.name, data_url: b64 });
      };
      reader.readAsDataURL(file);
    });

    const pickBtn = el('button', 'wad-btn2 primary', 'Pilih / Seret Audio VN');
    pickBtn.type = 'button';
    pickBtn.addEventListener('click', () => fileIn.click());
    modelRow.appendChild(pickBtn);
    modelRow.appendChild(fileIn);

    if (ws.voiceJob.active) {
      const cancelBtn = el('button', 'wad-btn2 danger', 'Batalkan');
      cancelBtn.type = 'button';
      cancelBtn.addEventListener('click', () => sendJsonIpc('cancel_voice'));
      modelRow.appendChild(cancelBtn);
    }
    card.appendChild(modelRow);

    if (ws.voiceJob.active || ws.voiceJob.status) {
      card.appendChild(el('div', 'wad-muted', `${ws.voiceJob.pct}% — ${ws.voiceJob.status}`));
    }
    root.appendChild(card);

    let audioPlayer = null;
    if (ws.voiceJob.audioUrl) {
      audioPlayer = el('audio');
      audioPlayer.controls = true;
      audioPlayer.src = ws.voiceJob.audioUrl;
      audioPlayer.style.width = '100%';
      root.appendChild(audioPlayer);
    }

    const tr = ws.voiceJob.transcript;
    if (tr) {
      const sIn = el('input', 'wad-in');
      sIn.placeholder = 'Cari kata dalam transkrip...';
      sIn.value = ws.voiceJob.query;
      sIn.addEventListener('input', () => {
        ws.voiceJob.query = sIn.value;
        renderWorkspace();
      });
      root.appendChild(sIn);

      if (tr.chapters && tr.chapters.length > 0) {
        const chapCard = el('div', 'wad-card');
        chapCard.appendChild(el('div', 'wad-ws-title', `Bab (${tr.chapters.length})`));
        tr.chapters.forEach((ch) => {
          const btn = el('button', 'wad-btn2', `[${fmtSec(ch.start_s)}] ${ch.title}`);
          btn.type = 'button';
          btn.style.textAlign = 'left';
          btn.addEventListener('click', () => {
            if (audioPlayer) {
              audioPlayer.currentTime = ch.start_s;
              audioPlayer.play().catch(() => {});
            }
          });
          chapCard.appendChild(btn);
        });
        root.appendChild(chapCard);
      }

      const q = ws.voiceJob.query.trim().toLowerCase();
      (tr.segments || [])
        .filter((s) => !q || s.text.toLowerCase().includes(q))
        .forEach((seg) => {
          const rowS = el('div', 'wad-card');
          const top = el('div', 'wad-between');
          const playBtn = el('button', 'wad-badge green', `▶ ${fmtSec(seg.start_s)}`);
          playBtn.style.border = '0';
          playBtn.style.cursor = 'pointer';
          playBtn.addEventListener('click', () => {
            if (audioPlayer) {
              audioPlayer.currentTime = seg.start_s;
              audioPlayer.play().catch(() => {});
            }
          });
          const copyBtn = el('button', 'wad-btn2', 'Salin Kutipan');
          copyBtn.type = 'button';
          copyBtn.addEventListener('click', () => {
            const quote = `[${fmtSec(seg.start_s)}] "${seg.text}"`;
            navigator.clipboard && navigator.clipboard.writeText(quote).catch(() => {});
            window.__wadToast && window.__wadToast('Kutipan + timestamp disalin');
          });
          top.appendChild(playBtn);
          top.appendChild(copyBtn);
          rowS.appendChild(top);
          rowS.appendChild(el('div', '', seg.text));
          root.appendChild(rowS);
        });
    }
  };

  // --- TAB 6: MEJA KERJA DUA CHAT ---
  const renderDualChatTab = (root) => {
    const dc = ws.store.dual_chat || { tray_items: [] };
    const chats = ws.store.chats || [];

    const info = el(
      'div',
      'wad-muted',
      'Panel Kiri: WhatsApp Web Live. Panel Kanan: Chat pendamping independen + Baki Sementara (drag-and-drop ke draf). Fokus ketik dipisahkan agar tidak saling menimpa.'
    );
    root.appendChild(info);

    const headCard = el('div', 'wad-card');
    const selRow = el('div', 'wad-row-flex');
    const sel = el('select', 'wad-in');
    sel.style.flex = '1';
    chats.forEach((c) => {
      const o = el('option', '', `${c.title} ${c.is_group ? '(Grup)' : '(Pribadi)'}`);
      o.value = c.chat_id;
      if (dc.panel_b_chat_id === c.chat_id) o.selected = true;
      sel.appendChild(o);
    });
    if (!dc.panel_b_chat_id && chats.length > 0) dc.panel_b_chat_id = chats[0].chat_id;
    sel.addEventListener('change', () => {
      dc.panel_b_chat_id = sel.value;
      sendJsonIpc('dual_set_panel_b', { chat_id: sel.value, draft: dc.panel_b_draft || '' });
      renderWorkspace();
    });
    selRow.appendChild(sel);
    headCard.appendChild(selRow);

    const selectedChat = chats.find((c) => c.chat_id === dc.panel_b_chat_id);
    const activeA = getActiveChatInfo();
    const recRow = el('div', 'wad-row-flex');
    recRow.appendChild(el('span', 'wad-badge green', `Panel A (Live): ${activeA ? activeA.title : 'Belum terbuka'}`));
    recRow.appendChild(el('span', 'wad-badge blue', `Panel B: ${selectedChat ? selectedChat.title : 'Pilih chat'}`));
    headCard.appendChild(recRow);
    root.appendChild(headCard);

    // Baki Sementara (Transfer Tray)
    const trayCard = el('div', 'wad-card');
    trayCard.appendChild(el('div', 'wad-ws-title', `Baki Sementara (${(dc.tray_items || []).length}) — seret item ke draf`));
    (dc.tray_items || []).forEach((it) => {
      const rowT = el('div', 'wad-between');
      rowT.draggable = true;
      rowT.style.padding = '5px 8px';
      rowT.style.background = '#202c33';
      rowT.style.borderRadius = '6px';
      rowT.style.cursor = 'grab';
      rowT.addEventListener('dragstart', (ev) => {
        ev.dataTransfer.setData('text/plain', it.text || it.attachment_name);
      });
      rowT.appendChild(el('span', '', `${it.source_chat_title}: ${it.text || it.attachment_name}`));
      const act = el('div', 'wad-row-flex');
      const toABtn = el('button', 'wad-btn2', '→ Draf A');
      toABtn.type = 'button';
      toABtn.addEventListener('click', () => {
        const comp = document.querySelector('footer div[contenteditable="true"]');
        if (comp) {
          comp.focus();
          document.execCommand('insertText', false, it.text || it.attachment_name);
          window.__wadToast && window.__wadToast('Dimasukkan ke draf Panel A (periksa sebelum kirim)');
        }
      });
      const rmBtn = el('button', 'wad-btn2 danger', '×');
      rmBtn.type = 'button';
      rmBtn.addEventListener('click', () => sendJsonIpc('dual_remove_tray', { id: it.id }));
      act.appendChild(toABtn);
      act.appendChild(rmBtn);
      rowT.appendChild(act);
      trayCard.appendChild(rowT);
    });
    root.appendChild(trayCard);

    // Panel B message stream (independent scroll)
    const stream = el('div', 'wad-card');
    stream.style.maxHeight = '190px';
    stream.style.overflowY = 'auto';
    const bMsgs = (ws.store.messages || []).filter((m) => m.chat_id === dc.panel_b_chat_id && m.source_status !== 'deleted');
    if (bMsgs.length === 0) {
      stream.appendChild(el('div', 'wad-muted', 'Belum ada pesan terindeks untuk chat ini.'));
    } else {
      bMsgs.forEach((m) => {
        const line = el('div', 'wad-between');
        line.style.borderBottom = '1px solid #222e35';
        line.style.padding = '4px 0';
        line.appendChild(el('span', '', `${m.sender}: ${m.text || m.attachment_name}`));
        const addB = el('button', 'wad-btn2', '+ Baki');
        addB.type = 'button';
        addB.addEventListener('click', () =>
          sendJsonIpc('dual_add_tray', {
            source_chat_title: m.chat_title,
            sender: m.sender,
            text: m.text || m.attachment_name,
            attachment_name: m.attachment_name,
            attachment_path: m.attachment_path,
          })
        );
        line.appendChild(addB);
        stream.appendChild(line);
      });
    }
    root.appendChild(stream);

    // Panel B independent draft with drop support and Send Guard check
    const draftCard = el('div', 'wad-card');
    const draftBox = el('textarea', 'wad-in');
    draftBox.rows = 3;
    draftBox.placeholder = `Draf independen untuk ${selectedChat ? selectedChat.title : 'Panel B'} (seret item dari Baki ke sini)...`;
    draftBox.value = dc.panel_b_draft || '';
    draftBox.addEventListener('input', () => {
      dc.panel_b_draft = draftBox.value;
      sendJsonIpc('dual_set_panel_b', { chat_id: dc.panel_b_chat_id, draft: draftBox.value });
    });
    draftBox.addEventListener('dragover', (ev) => {
      ev.preventDefault();
      draftCard.classList.add('drag-over');
    });
    draftBox.addEventListener('dragleave', () => draftCard.classList.remove('drag-over'));
    draftBox.addEventListener('drop', (ev) => {
      ev.preventDefault();
      draftCard.classList.remove('drag-over');
      const dropped = ev.dataTransfer.getData('text/plain');
      if (dropped) {
        draftBox.value = draftBox.value ? `${draftBox.value}\n${dropped}` : dropped;
        dc.panel_b_draft = draftBox.value;
        sendJsonIpc('dual_set_panel_b', { chat_id: dc.panel_b_chat_id, draft: draftBox.value });
      }
    });
    const sendRow = el('div', 'wad-between');
    const handoffBtn = el('button', 'wad-btn2 primary', 'Periksa Penjaga & Pindah ke WA Live');
    handoffBtn.type = 'button';
    handoffBtn.addEventListener('click', () => {
      const destTitle = selectedChat ? selectedChat.title : 'Chat Tujuan';
      ws.pendingGuardCallback = () => {
        jumpToSource('', destTitle);
        navigator.clipboard && navigator.clipboard.writeText(draftBox.value).catch(() => {});
        window.__wadToast && window.__wadToast(`Draf siap untuk "${destTitle}" — tempel (Ctrl+V) lalu periksa sebelum kirim`);
      };
      sendJsonIpc('guard_check', {
        destination_title: destTitle,
        is_group: selectedChat ? selectedChat.is_group : false,
        text: draftBox.value,
        attachment_names: [],
      });
    });
    sendRow.appendChild(el('span', 'wad-muted', 'Penerima diverifikasi sebelum dikirim'));
    sendRow.appendChild(handoffBtn);
    draftCard.appendChild(draftBox);
    draftCard.appendChild(sendRow);
    root.appendChild(draftCard);
  };

  // --- TAB 7: PELACAK JANJI & TINDAK LANJUT ---
  const renderPromisesTab = (root) => {
    const addCard = el('div', 'wad-card');
    const row = el('div', 'wad-row-flex');
    const txtIn = el('input', 'wad-in');
    txtIn.style.flex = '1';
    txtIn.placeholder = 'Contoh: "Besok saya kirim revisinya"';
    const addBtn = el('button', 'wad-btn2 primary', '+ Buat Pengingat');
    addBtn.type = 'button';
    addBtn.addEventListener('click', () => {
      if (!txtIn.value.trim()) return;
      const active = getActiveChatInfo() || { chat_id: 'manual', title: 'Catatan Pribadi', is_group: false };
      sendJsonIpc('create_promise', {
        msg: {
          msg_id: 'manual-' + Date.now(),
          chat_id: active.chat_id,
          chat_title: active.title,
          sender: 'Saya',
          timestamp_ms: Date.now(),
          text: txtIn.value.trim(),
        },
        tz_offset_min: -new Date().getTimezoneOffset(),
      });
      txtIn.value = '';
    });
    row.appendChild(txtIn);
    row.appendChild(addBtn);
    addCard.appendChild(row);
    root.appendChild(addCard);

    const list = ws.store.promises || [];
    if (list.length === 0) {
      root.appendChild(el('div', 'wad-muted', 'Belum ada janji / tindak lanjut. Klik "+ Janji" pada pesan WhatsApp atau tambah di atas.'));
      return;
    }
    list.forEach((p) => {
      const card = el('div', 'wad-card');
      const top = el('div', 'wad-between');
      const left = el('div', 'wad-row-flex');
      const stCls = p.status === 'done' ? 'wad-badge green' : p.status === 'snoozed' ? 'wad-badge amber' : 'wad-badge blue';
      left.appendChild(el('span', stCls, p.status.toUpperCase()));
      left.appendChild(el('span', 'wad-badge', p.chat_title));
      top.appendChild(left);
      top.appendChild(el('span', 'wad-muted', `Tenggat: ${fmtTime(p.due_at_ms)}`));
      card.appendChild(top);
      card.appendChild(el('div', '', p.title));

      if (p.suggested_fulfillment_msg_id && p.status !== 'done') {
        const sug = el('div', 'wad-card');
        sug.style.borderColor = '#00a884';
        sug.appendChild(el('div', 'wad-muted', `Kemungkinan sudah terpenuhi: "${p.suggested_fulfillment_text}"`));
        const confBtn = el('button', 'wad-btn2 primary', 'Konfirmasi Selesai');
        confBtn.type = 'button';
        confBtn.addEventListener('click', () => sendJsonIpc('promise_done', { id: p.id }));
        sug.appendChild(confBtn);
        card.appendChild(sug);
      }

      const act = el('div', 'wad-row-flex');
      if (p.status !== 'done') {
        const sn1 = el('button', 'wad-btn2', 'Tunda +1 jam');
        sn1.type = 'button';
        sn1.addEventListener('click', () => sendJsonIpc('promise_snooze', { id: p.id, add_ms: 3600000 }));
        const sn2 = el('button', 'wad-btn2', 'Tunda +1 hari');
        sn2.type = 'button';
        sn2.addEventListener('click', () => sendJsonIpc('promise_snooze', { id: p.id, add_ms: 86400000 }));
        const dn = el('button', 'wad-btn2 primary', 'Selesai');
        dn.type = 'button';
        dn.addEventListener('click', () => sendJsonIpc('promise_done', { id: p.id }));
        act.appendChild(sn1);
        act.appendChild(sn2);
        act.appendChild(dn);
      }
      const jmp = el('button', 'wad-btn2', 'Buka chat');
      jmp.type = 'button';
      jmp.addEventListener('click', () => jumpToSource(p.msg_id, p.chat_title));
      act.appendChild(jmp);
      card.appendChild(act);
      root.appendChild(card);
    });
  };

  // --- TAB 8: RIWAYAT & PERBANDINGAN REVISI XLSX ---
  const renderRevisionsTab = (root) => {
    const upCard = el('div', 'wad-card');
    const fileIn = el('input');
    fileIn.type = 'file';
    fileIn.accept = '.xlsx';
    fileIn.multiple = true;
    fileIn.style.display = 'none';
    fileIn.addEventListener('change', () => {
      Array.from(fileIn.files || []).forEach((file) => {
        const reader = new FileReader();
        reader.onload = () => {
          sendJsonIpc('register_xlsx_base64', {
            file_name: file.name,
            data_url: String(reader.result || ''),
            chat_title: (getActiveChatInfo() && getActiveChatInfo().title) || 'Lokal',
            sender: 'Saya',
          });
        };
        reader.readAsDataURL(file);
      });
    });
    const addBtn = el('button', 'wad-btn2 primary', '+ Tambah File .xlsx (mis. PJP.xlsx, PJP_fix.xlsx)');
    addBtn.type = 'button';
    addBtn.addEventListener('click', () => fileIn.click());
    upCard.appendChild(addBtn);
    upCard.appendChild(fileIn);
    root.appendChild(upCard);

    (ws.revisionGroups || []).forEach((grp) => {
      const card = el('div', 'wad-card');
      card.appendChild(el('div', 'wad-ws-title', `Kelompok: ${grp.display_name} (${grp.versions.length} versi)`));
      grp.versions.forEach((v, idx) => {
        const r = el('div', 'wad-between');
        const left = el('div', 'wad-row-flex');
        const relCls = v.relation === 'identical_copy' ? 'wad-badge amber' : v.relation === 'revision' ? 'wad-badge green' : 'wad-badge';
        left.appendChild(el('span', relCls, v.relation === 'identical_copy' ? 'Salinan Identik' : v.relation === 'revision' ? 'Revisi' : 'Awal'));
        left.appendChild(el('span', '', v.file_name));
        left.appendChild(el('span', 'wad-muted', `${v.sender} · ${v.chat_title}`));
        r.appendChild(left);

        const right = el('div', 'wad-row-flex');
        if (idx > 0) {
          const cmpBtn = el('button', 'wad-btn2 primary', 'Bandingkan');
          cmpBtn.type = 'button';
          cmpBtn.addEventListener('click', () =>
            sendJsonIpc('diff_revisions', { old_path: grp.versions[0].file_path, new_path: v.file_path })
          );
          right.appendChild(cmpBtn);
        }
        const regroupBtn = el('button', 'wad-btn2', 'Ubah Grup');
        regroupBtn.type = 'button';
        regroupBtn.addEventListener('click', () => {
          const nextGrp = prompt('Nama kelompok revisi baru (kosongkan untuk otomatis):', grp.display_name);
          if (nextGrp !== null) sendJsonIpc('regroup_revision', { id: v.id, group_name: nextGrp });
        });
        right.appendChild(regroupBtn);
        r.appendChild(right);
        card.appendChild(r);
      });
      root.appendChild(card);
    });

    if (ws.lastDiff) {
      const d = ws.lastDiff;
      const dc = el('div', 'wad-card');
      dc.appendChild(el('div', 'wad-ws-title', `Perbandingan: ${d.old_file} → ${d.new_file}`));
      if (d.identical_bytes) {
        dc.appendChild(el('div', 'wad-badge amber', 'Kedua file identik (SHA-256 sama, tidak ada perubahan)'));
      } else {
        (d.sheet_diffs || []).forEach((sd) => {
          dc.appendChild(
            el(
              'div',
              'wad-muted',
              `Sheet "${sd.sheet}" · Kunci: ${sd.key_column || 'Posisi Baris'} · ${sd.modified_cells} sel berubah · +${sd.added_rows} baris · -${sd.removed_rows} baris`
            )
          );
        });
        if ((d.cell_changes || []).length > 0) {
          const tbl = el('table', 'wad-table');
          const thead = el('tr');
          ['Sheet', 'Kunci/Baris', 'Kolom', 'Lama', 'Baru'].forEach((h) => thead.appendChild(el('th', '', h)));
          tbl.appendChild(thead);
          d.cell_changes.slice(0, 40).forEach((ch) => {
            const tr = el('tr');
            [ch.sheet, `${ch.row_key} (B${ch.row_old}→B${ch.row_new})`, ch.column_name, ch.old_value, ch.new_value].forEach((v) =>
              tr.appendChild(el('td', '', v))
            );
            tbl.appendChild(tr);
          });
          dc.appendChild(tbl);
        }
      }
      root.appendChild(dc);
    }
  };

  // --- TAB 9: SENSOR SCREENSHOT SEBELUM DIKIRIM ---
  const renderRedactionTab = (root) => {
    const card = el('div', 'wad-card');
    card.appendChild(el('div', 'wad-ws-title', 'Sensor Screenshot (Redaksi Piksel Permanen)'));

    const drop = el('div', 'wad-dropzone', 'Tempel gambar (Ctrl+V di area ini) atau klik / seret file PNG di sini');
    drop.tabIndex = 0;
    const fileIn = el('input');
    fileIn.type = 'file';
    fileIn.accept = 'image/png,image/jpeg';
    fileIn.style.display = 'none';

    const loadImgFile = (file) => {
      const reader = new FileReader();
      reader.onload = () => {
        const img = new Image();
        img.onload = () => {
          // Normalize any PNG/JPEG into clean PNG data URL via offscreen canvas so Rust PNG decoder handles it directly.
          const c = document.createElement('canvas');
          c.width = img.naturalWidth;
          c.height = img.naturalHeight;
          c.getContext('2d').drawImage(img, 0, 0);
          const pngUrl = c.toDataURL('image/png');
          ws.redactor.dataUrl = pngUrl;
          ws.redactor.rawBase64 = pngUrl;
          ws.redactor.width = c.width;
          ws.redactor.height = c.height;
          ws.redactor.boxes = [];
          ws.redactor.redactedDataUrl = null;
          ws.redactor.redactedPath = null;
          renderWorkspace();
        };
        img.src = String(reader.result || '');
      };
      reader.readAsDataURL(file);
    };

    fileIn.addEventListener('change', () => fileIn.files[0] && loadImgFile(fileIn.files[0]));
    drop.addEventListener('click', () => fileIn.click());
    drop.addEventListener('dragover', (ev) => { ev.preventDefault(); drop.classList.add('over'); });
    drop.addEventListener('dragleave', () => drop.classList.remove('over'));
    drop.addEventListener('drop', (ev) => {
      ev.preventDefault();
      drop.classList.remove('over');
      if (ev.dataTransfer.files[0]) loadImgFile(ev.dataTransfer.files[0]);
    });
    drop.addEventListener('paste', (ev) => {
      const item = Array.from((ev.clipboardData && ev.clipboardData.items) || []).find((i) => i.type.startsWith('image/'));
      if (item) {
        const file = item.getAsFile();
        if (file) loadImgFile(file);
      }
    });

    card.appendChild(drop);
    card.appendChild(fileIn);

    if (ws.redactor.dataUrl) {
      const tools = el('div', 'wad-row-flex');
      const ocrBtn = el('button', 'wad-btn2 primary', ws.ocrJob.active ? 'Memindai OCR...' : 'Deteksi Otomatis (OCR)');
      ocrBtn.type = 'button';
      ocrBtn.disabled = ws.ocrJob.active;
      ocrBtn.addEventListener('click', () => {
        ws.ocrJob.active = true;
        ws.ocrJob.status = 'Menjalankan Windows OCR lokal...';
        renderWorkspace();
        sendJsonIpc('ocr_detect_redaction', { data_url: ws.redactor.rawBase64 });
      });

      const styleSel = el('select', 'wad-in');
      [['solid', 'Hitam Pekat'], ['mosaic', 'Mosaik Permanen']].forEach(([v, l]) => {
        const o = el('option', '', l);
        o.value = v;
        if (ws.redactor.style === v) o.selected = true;
        styleSel.appendChild(o);
      });
      styleSel.addEventListener('change', () => {
        ws.redactor.style = styleSel.value;
      });

      const applyBtn = el('button', 'wad-btn2 primary', 'Terapkan Redaksi Permanen');
      applyBtn.type = 'button';
      applyBtn.addEventListener('click', () => {
        const rects = ws.redactor.boxes.filter((b) => b.enabled).map(({ x, y, w, h }) => ({ x, y, w, h }));
        sendJsonIpc('apply_redaction', {
          data_url: ws.redactor.rawBase64,
          style: ws.redactor.style,
          rects,
        });
      });

      tools.appendChild(ocrBtn);
      tools.appendChild(styleSel);
      tools.appendChild(applyBtn);
      card.appendChild(tools);
      card.appendChild(el('div', 'wad-muted', 'Seret pada gambar di bawah untuk menambah kotak sensor manual.'));

      const wrap = el('div', 'wad-canvas-wrap');
      const canvas = el('canvas');
      canvas.width = ws.redactor.width;
      canvas.height = ws.redactor.height;
      canvas.style.maxWidth = '100%';
      canvas.style.cursor = 'crosshair';
      wrap.appendChild(canvas);
      card.appendChild(wrap);

      const drawCanvas = () => {
        const ctx = canvas.getContext('2d');
        const img = new Image();
        img.onload = () => {
          ctx.clearRect(0, 0, canvas.width, canvas.height);
          ctx.drawImage(img, 0, 0);
          ws.redactor.boxes.forEach((b) => {
            if (!b.enabled) return;
            ctx.fillStyle = 'rgba(0, 0, 0, 0.78)';
            ctx.fillRect(b.x, b.y, b.w, b.h);
            ctx.strokeStyle = '#00a884';
            ctx.lineWidth = 2;
            ctx.strokeRect(b.x, b.y, b.w, b.h);
          });
        };
        img.src = ws.redactor.dataUrl;
      };
      drawCanvas();

      let dragStart = null;
      canvas.addEventListener('mousedown', (ev) => {
        const rect = canvas.getBoundingClientRect();
        const sx = canvas.width / rect.width;
        const sy = canvas.height / rect.height;
        dragStart = { x: Math.round((ev.clientX - rect.left) * sx), y: Math.round((ev.clientY - rect.top) * sy) };
      });
      canvas.addEventListener('mouseup', (ev) => {
        if (!dragStart) return;
        const rect = canvas.getBoundingClientRect();
        const sx = canvas.width / rect.width;
        const sy = canvas.height / rect.height;
        const ex = Math.round((ev.clientX - rect.left) * sx);
        const ey = Math.round((ev.clientY - rect.top) * sy);
        const x = Math.min(dragStart.x, ex);
        const y = Math.min(dragStart.y, ey);
        const w = Math.abs(ex - dragStart.x);
        const h = Math.abs(ey - dragStart.y);
        dragStart = null;
        if (w >= 8 && h >= 8) {
          ws.redactor.boxes.push({ x, y, w, h, kind: 'manual', text: 'Area manual', enabled: true });
          renderWorkspace();
        }
      });

      if (ws.redactor.boxes.length > 0) {
        const bList = el('div', 'wad-row-flex');
        ws.redactor.boxes.forEach((b, idx) => {
          const btn = el('button', b.enabled ? 'wad-badge green' : 'wad-badge', `${b.kind}: ${b.text} (${b.enabled ? 'ON' : 'OFF'})`);
          btn.style.border = '0';
          btn.style.cursor = 'pointer';
          btn.addEventListener('click', () => {
            ws.redactor.boxes[idx].enabled = !ws.redactor.boxes[idx].enabled;
            renderWorkspace();
          });
          bList.appendChild(btn);
        });
        card.appendChild(bList);
      }

      if (ws.redactor.redactedDataUrl) {
        const outCard = el('div', 'wad-card');
        outCard.style.borderColor = '#00a884';
        outCard.appendChild(el('div', 'wad-ws-title', 'Hasil Redaksi Permanen (Terverifikasi)'));
        outCard.appendChild(el('div', 'wad-muted', `File tersimpan: ${ws.redactor.redactedPath}`));
        const preview = el('img');
        preview.src = ws.redactor.redactedDataUrl;
        preview.style.maxWidth = '100%';
        preview.style.borderRadius = '6px';
        outCard.appendChild(preview);

        const copyBtn = el('button', 'wad-btn2 primary', 'Salin Hasil Redaksi ke Clipboard / Draf');
        copyBtn.type = 'button';
        copyBtn.addEventListener('click', async () => {
          try {
            const resp = await fetch(ws.redactor.redactedDataUrl);
            const blob = await resp.blob();
            if (navigator.clipboard && window.ClipboardItem) {
              await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
              window.__wadToast && window.__wadToast('Gambar hasil redaksi disalin — tekan Ctrl+V di chat WA');
            }
          } catch (_) {
            window.__wadToast && window.__wadToast('Gunakan file tersimpan untuk dilampirkan');
          }
        });
        outCard.appendChild(copyBtn);
        card.appendChild(outCard);
      }
    }
    root.appendChild(card);
  };

  // --- TAB 10: CHAT JADI REKAP EXCEL ---
  const renderRecapTab = (root) => {
    const selCard = el('div', 'wad-card');
    selCard.appendChild(el('div', 'wad-ws-title', 'Pilih Pesan untuk Rekap Laporan Lapangan'));
    const msgs = (ws.store.messages || []).filter((m) => m.source_status !== 'deleted' && m.text);
    const listWrap = el('div');
    listWrap.style.maxHeight = '150px';
    listWrap.style.overflowY = 'auto';
    msgs.slice(-25).forEach((m) => {
      const lbl = el('label', 'wad-row-flex');
      lbl.style.padding = '3px 0';
      const cb = el('input');
      cb.type = 'checkbox';
      cb.checked = ws.recapSelectedIds.has(m.msg_id);
      cb.addEventListener('change', () => {
        if (cb.checked) ws.recapSelectedIds.add(m.msg_id);
        else ws.recapSelectedIds.delete(m.msg_id);
      });
      lbl.appendChild(cb);
      lbl.appendChild(el('span', 'wad-badge', m.sender));
      lbl.appendChild(el('span', '', m.text.slice(0, 75)));
      listWrap.appendChild(lbl);
    });
    selCard.appendChild(listWrap);

    const prevBtn = el('button', 'wad-btn2 primary', 'Tinjau Rekap (Template Laporan Lapangan)');
    prevBtn.type = 'button';
    prevBtn.addEventListener('click', () => {
      const ids = Array.from(ws.recapSelectedIds);
      sendJsonIpc('build_recap', { msg_ids: ids, tz_offset_min: -new Date().getTimezoneOffset() });
    });
    selCard.appendChild(prevBtn);
    root.appendChild(selCard);

    if (ws.lastRecap) {
      const rc = ws.lastRecap;
      const revCard = el('div', 'wad-card');
      revCard.appendChild(el('div', 'wad-ws-title', `Pratinjau (${rc.rows.length} baris · ${rc.skipped_duplicate_ids} duplikat dicegah)`));

      const tbl = el('table', 'wad-table');
      const hdr = el('tr');
      ['Tanggal', 'SPG/MD', 'Outlet', 'Kendala', 'Tindak Lanjut', 'Status'].forEach((h) => hdr.appendChild(el('th', '', h)));
      tbl.appendChild(hdr);
      rc.rows.forEach((r, idx) => {
        const tr = el('tr');
        ['tanggal', 'nama_spg_md', 'outlet', 'kendala', 'tindak_lanjut'].forEach((field) => {
          const td = el('td');
          const inp = el('input', 'wad-in');
          inp.style.width = '100%';
          inp.style.padding = '3px 5px';
          inp.value = r[field] || '';
          inp.addEventListener('input', () => {
            rc.rows[idx][field] = inp.value;
          });
          td.appendChild(inp);
          tr.appendChild(td);
        });
        const stTd = el('td');
        if (r.empty_fields && r.empty_fields.length) stTd.appendChild(el('span', 'wad-badge amber', `Kosong: ${r.empty_fields.join(',')}`));
        if (r.ambiguous_fields && r.ambiguous_fields.length) stTd.appendChild(el('span', 'wad-badge blue', 'Ambigu'));
        if (r.duplicate_candidate_of) stTd.appendChild(el('span', 'wad-badge red', 'Kandidat Duplikat'));
        if (r.lampiran_foto) stTd.appendChild(el('span', 'wad-badge green', `Foto: ${r.lampiran_foto}`));
        tr.appendChild(stTd);
        tbl.appendChild(tr);
      });
      revCard.appendChild(tbl);

      const expBtn = el('button', 'wad-btn2 primary', 'Ekspor ke Excel (.xlsx) & Verifikasi');
      expBtn.type = 'button';
      expBtn.addEventListener('click', () => sendJsonIpc('export_recap_xlsx', { rows: rc.rows }));
      revCard.appendChild(expBtn);
      root.appendChild(revCard);
    }
  };

  // --- TAB 5: PENJAGA SALAH KIRIM & SETELAN ---
  const renderGuardTab = (root) => {
    const g = ws.store.guard;
    const card = el('div', 'wad-card');
    card.appendChild(el('div', 'wad-ws-title', 'Penjaga Salah Kirim'));
    card.appendChild(
      el(
        'div',
        'wad-muted',
        'Cakupan perlindungan: memeriksa penerima & lampiran pada komposer WhatsApp Desktop (Enter/kirim), Meja Kerja Dua Chat, dan alur Sensor Screenshot. Tidak mencegat pengiriman dari ponsel tertaut.'
      )
    );

    const kwIn = el('input', 'wad-in');
    kwIn.value = (g.sensitive_keywords || []).join(', ');
    const patIn = el('input', 'wad-in');
    patIn.value = (g.sensitive_file_patterns || []).join(', ');
    const grpIn = el('input', 'wad-in');
    grpIn.value = (g.guarded_groups || []).join(', ');

    card.appendChild(el('div', 'wad-muted', 'Kata sensitif (pisahkan koma):'));
    card.appendChild(kwIn);
    card.appendChild(el('div', 'wad-muted', 'Pola nama file sensitif (mis. *payroll*, *gaji*):'));
    card.appendChild(patIn);
    card.appendChild(el('div', 'wad-muted', 'Grup yang dijaga ketat:'));
    card.appendChild(grpIn);

    const saveBtn = el('button', 'wad-btn2 primary', 'Simpan Aturan Penjaga');
    saveBtn.type = 'button';
    saveBtn.addEventListener('click', () => {
      sendJsonIpc('save_guard_rules', {
        enabled: true,
        sensitive_keywords: kwIn.value.split(',').map((s) => s.trim()).filter(Boolean),
        sensitive_file_patterns: patIn.value.split(',').map((s) => s.trim()).filter(Boolean),
        guarded_groups: grpIn.value.split(',').map((s) => s.trim()).filter(Boolean),
      });
    });
    card.appendChild(saveBtn);
    root.appendChild(card);

    // Storage & Model Download Controls
    const stCard = el('div', 'wad-card');
    stCard.appendChild(el('div', 'wad-ws-title', 'Kontrol Model Lokal & Penyimpanan'));
    const dlLabel = el('label', 'wad-row-flex');
    const dlCb = el('input');
    dlCb.type = 'checkbox';
    dlCb.checked = Boolean(ws.store.allow_model_download);
    dlCb.addEventListener('change', () => sendJsonIpc('set_storage_prefs', { allow_model_download: dlCb.checked, storage_budget_mb: ws.store.storage_budget_mb }));
    dlLabel.appendChild(dlCb);
    dlLabel.appendChild(el('span', '', 'Izinkan unduh model ASR baru jika belum ada di cache lokal'));
    stCard.appendChild(dlLabel);
    stCard.appendChild(el('div', 'wad-muted', `Batas penyimpanan cache lokal: ${ws.store.storage_budget_mb} MB · Indeks tersimpan lokal di %LOCALAPPDATA%\\WaDesktopRust`));
    root.appendChild(stCard);
  };

  // Expose host -> UI callbacks
  window.__wadWsReceive = (msg) => {
    if (!msg || !msg.type) return;
    switch (msg.type) {
      case 'state':
        ws.store = msg.store || ws.store;
        ws.revisionGroups = msg.revision_groups || ws.revisionGroups;
        // Preserve keyboard focus when background indexing arrives while the user is typing in Panel B / notes / recap cells.
        if (!window.__wadIsTypingInWorkspace || !window.__wadIsTypingInWorkspace()) {
          renderWorkspace();
        }
        break;
      case 'search_result':
        ws.lastSearch = msg.result;
        renderWorkspace();
        break;
      case 'catchup_result':
        ws.lastCatchup = msg.result;
        renderWorkspace();
        break;
      case 'guard_verdict':
        if (msg.verdict && msg.verdict.action === 'warn') {
          showGuardModal(msg.verdict);
        } else if (ws.pendingGuardCallback) {
          const cb = ws.pendingGuardCallback;
          ws.pendingGuardCallback = null;
          cb();
        }
        break;
      case 'diff_result':
        ws.lastDiff = msg.result;
        renderWorkspace();
        break;
      case 'recap_preview':
        ws.lastRecap = msg.result;
        renderWorkspace();
        break;
      case 'voice_progress':
        ws.voiceJob.active = msg.pct < 100;
        ws.voiceJob.pct = msg.pct;
        ws.voiceJob.status = msg.status;
        renderWorkspace();
        break;
      case 'voice_done':
        ws.voiceJob.active = false;
        ws.voiceJob.pct = 100;
        ws.voiceJob.status = 'Selesai';
        ws.voiceJob.transcript = msg.transcript;
        renderWorkspace();
        break;
      case 'voice_error':
        ws.voiceJob.active = false;
        ws.voiceJob.status = msg.error;
        renderWorkspace();
        break;
      case 'ocr_done':
        ws.ocrJob.active = false;
        ws.ocrJob.status = '';
        ws.redactor.boxes = (msg.result && msg.result.sensitive_boxes ? msg.result.sensitive_boxes : []).map((b) =>
          Object.assign({}, b, { enabled: true })
        );
        window.__wadToast && window.__wadToast(`OCR menemukan ${ws.redactor.boxes.length} kandidat sensitif`);
        renderWorkspace();
        break;
      case 'ocr_error':
        ws.ocrJob.active = false;
        ws.ocrJob.status = msg.error;
        window.__wadToast && window.__wadToast(msg.error);
        renderWorkspace();
        break;
      case 'redaction_done':
        ws.redactor.redactedDataUrl = msg.data_url;
        ws.redactor.redactedPath = msg.path;
        window.__wadToast && window.__wadToast('Redaksi permanen selesai & terverifikasi');
        renderWorkspace();
        break;
      case 'open_tab':
        openDrawer(msg.tab || 'boards');
        break;
    }
  };

  window.__wadWsOpen = (tab) => openDrawer(tab);
  window.__wadWsToggle = () => toggleDrawer();

  // Keyboard shortcuts for Workspace Drawer (Ctrl+Shift+W) & Focus Isolation guard.
  document.addEventListener(
    'keydown',
    (ev) => {
      if (ev.ctrlKey && ev.shiftKey && !ev.altKey) {
        const k = ev.key.toLowerCase();
        if (k === 'w') {
          ev.preventDefault();
          toggleDrawer();
        } else if (k === 'f') {
          ev.preventDefault();
          openDrawer('search');
        } else if (k === 'd') {
          ev.preventDefault();
          openDrawer('dual');
        }
      }
    },
    true
  );

  // Prevent window focus restoration from stealing keyboard focus while typing inside the Workspace Drawer.
  window.__wadIsTypingInWorkspace = () => {
    const ae = document.activeElement;
    return Boolean(ae && drawer && drawer.contains(ae));
  };

  const start = () => {
    ensureDrawer();
    hookSendGuardDom();
    setInterval(scanVisibleMessages, 2500);
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', start, { once: true });
  } else {
    start();
  }
})();
