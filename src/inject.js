// Injected into the WhatsApp Web main frame before any page script runs.
// Every DOM hook is defensive: if WhatsApp changes its markup, chat keeps working.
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
    snippets: [],
  };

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

  const sendIpc = (msg) => {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(msg);
      }
    } catch (_) {}
  };

  const css = `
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
    #wad-overlay {
      position: fixed;
      inset: 0;
      z-index: 2147483640;
      background: rgba(11, 20, 26, 0.68);
      display: none;
      align-items: flex-start;
      justify-content: center;
      padding-top: 11vh;
      font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
    }
    #wad-overlay.open { display: flex; }
    #wad-modal {
      width: min(560px, 92vw);
      background: #111b21;
      color: #e9edef;
      border: 1px solid #2a3942;
      border-radius: 12px;
      box-shadow: 0 20px 50px rgba(0, 0, 0, 0.55);
      overflow: hidden;
    }
    #wad-head {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 12px 14px;
      border-bottom: 1px solid #222e35;
      background: #182229;
    }
    #wad-search {
      flex: 1;
      background: transparent;
      border: 0;
      outline: none;
      color: #e9edef;
      font-size: 14px;
    }
    #wad-search::placeholder { color: #8696a0; }
    .wad-kbd {
      font-size: 11px;
      color: #aebac1;
      background: #202c33;
      border: 1px solid #2f3d46;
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
    .wad-row:hover, .wad-row.active {
      background: #202c33;
    }
    .wad-row-main {
      display: flex;
      flex-direction: column;
      gap: 2px;
      min-width: 0;
    }
    .wad-row-title {
      color: #e9edef;
      font-weight: 500;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .wad-row-sub {
      color: #8696a0;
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
      background: #222e35;
      color: #8696a0;
    }
    .wad-pill.on {
      background: #005c4b;
      color: #e9edef;
    }
    .wad-del {
      background: transparent;
      border: 1px solid #2f3d46;
      color: #aebac1;
      border-radius: 5px;
      width: 22px;
      height: 22px;
      cursor: pointer;
      font-size: 12px;
      line-height: 1;
    }
    .wad-del:hover {
      background: #3b2327;
      border-color: #f15c6d;
      color: #f15c6d;
    }
    #wad-add-form {
      display: none;
      flex-direction: column;
      gap: 8px;
      padding: 12px 14px;
      border-top: 1px solid #222e35;
      background: #182229;
    }
    #wad-add-form.open { display: flex; }
    #wad-add-form input, #wad-add-form textarea {
      background: #202c33;
      color: #e9edef;
      border: 1px solid #2f3d46;
      border-radius: 7px;
      padding: 8px 10px;
      font-size: 13px;
      font-family: inherit;
      outline: none;
    }
    #wad-add-form input:focus, #wad-add-form textarea:focus {
      border-color: #00a884;
    }
    #wad-add-actions {
      display: flex;
      justify-content: flex-end;
      gap: 8px;
    }
    .wad-btn {
      padding: 6px 12px;
      border-radius: 7px;
      border: 1px solid #2f3d46;
      background: #202c33;
      color: #e9edef;
      font-size: 12.5px;
      cursor: pointer;
    }
    .wad-btn.primary {
      background: #00a884;
      border-color: #00a884;
      color: #111b21;
      font-weight: 600;
    }
    #wad-foot {
      display: flex;
      justify-content: space-between;
      align-items: center;
      padding: 8px 14px;
      border-top: 1px solid #222e35;
      font-size: 11.5px;
      color: #8696a0;
      background: #141f26;
    }
    #wad-toast {
      position: fixed;
      right: 18px;
      bottom: 18px;
      z-index: 2147483641;
      background: #182229;
      color: #e9edef;
      border: 1px solid #00a884;
      border-radius: 8px;
      padding: 8px 13px;
      font-family: "Segoe UI", system-ui, sans-serif;
      font-size: 12.5px;
      box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
      opacity: 0;
      pointer-events: none;
      transform: translateY(6px);
      transition: opacity 160ms ease, transform 160ms ease;
    }
    #wad-toast.show {
      opacity: 1;
      transform: translateY(0);
    }
    #wad-lock-screen {
      position: fixed;
      inset: 0;
      z-index: 2147483646;
      background: #111b21;
      color: #e9edef;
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
      background: #182229;
      border: 2px solid #00a884;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 24px;
    }
    #wad-lock-title { font-size: 18px; font-weight: 600; }
    #wad-lock-sub { font-size: 13px; color: #8696a0; max-width: 340px; }
  `;

  const applyPrivacyClass = () => {
    if (document.documentElement) {
      document.documentElement.classList.toggle('wad-privacy', state.privacy);
    }
  };

  const showToast = (msg) => {
    ensureUi();
    if (!toastEl) return;
    toastEl.textContent = msg;
    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove('show'), 1900);
  };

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
        title: 'Buka Folder Downloads',
        sub: 'Lihat file yang baru diunduh dari WhatsApp',
        run: () => {
          closePalette();
          sendIpc('open_downloads');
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

  const ensureUi = () => {
    if (!document.getElementById('wad-style')) {
      const style = document.createElement('style');
      style.id = 'wad-style';
      style.textContent = css;
      (document.head || document.documentElement).appendChild(style);
    }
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
    searchInput.placeholder = 'Ketik perintah, template balasan, atau nomor HP (08xx / +62...)';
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
    foot.textContent = '↑↓ Pilih · Enter Jalankan · Ketik 08xx untuk chat tanpa simpan nomor';

    modal.appendChild(head);
    modal.appendChild(listEl);
    modal.appendChild(addForm);
    modal.appendChild(foot);
    overlay.appendChild(modal);
    document.body.appendChild(overlay);

    toastEl = document.createElement('div');
    toastEl.id = 'wad-toast';
    document.body.appendChild(toastEl);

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
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', ensureUi, { once: true });
  } else {
    ensureUi();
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
      applyPrivacyClass();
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
  window.__wadToast = (msg) => showToast(msg);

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

  // Reconnect toast when laptop wakes from Sleep/Hibernate and network returns.
  window.addEventListener('online', () => {
    showToast('Koneksi kembali aktif — menyinkronkan WhatsApp...');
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
