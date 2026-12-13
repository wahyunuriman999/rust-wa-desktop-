// DOM mount, keyboard shortcuts, Rust -> WebView sync hooks, WebRTC call guard, and Notification proxy.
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
      sendOp('add_snippet', { title: t, body: b });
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
      sendOp('unlock_hello');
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
      mountChatHeaderSaveBtn();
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
      if (ev.ctrlKey && !ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === 's') {
        ev.preventDefault();
        ev.stopPropagation();
        triggerUniversalSaveAs();
        return;
      }
      if (ev.ctrlKey && ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === 'c' && selectedMsgMap.size > 0) {
        ev.preventDefault();
        ev.stopPropagation();
        copySelectedMessagesClean();
        return;
      }
      if (ev.ctrlKey && ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === 'v') {
        const composer = WA_DOM.composer();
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
          sendOp('zoom_in');
        } else if (ev.key === '-') {
          ev.preventDefault();
          sendOp('zoom_out');
        } else if (ev.key === '0') {
          ev.preventDefault();
          sendOp('zoom_reset');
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
      mountChatHeaderSaveBtn();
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
    if (activeMediaStreams === 1) sendOp('call_state', { active: true });
    let endedCount = 0;
    const onEnded = () => {
      endedCount += 1;
      if (endedCount >= tracks.length) {
        activeMediaStreams = Math.max(0, activeMediaStreams - 1);
        if (activeMediaStreams === 0) sendOp('call_state', { active: false });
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
      sendOp('native_notify', { title: safeTitle, body: safeBody });
      return silentNotification();
    },
  });
