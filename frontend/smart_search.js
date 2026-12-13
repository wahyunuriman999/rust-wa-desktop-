// Smart Search panel and Downloads & Local Vault quick settings popover.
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
      sendOp('pick_download_dir');
    });
    const openDlBtn = document.createElement('button');
    openDlBtn.type = 'button';
    openDlBtn.className = 'wad-btn';
    openDlBtn.textContent = 'Buka Folder';
    openDlBtn.addEventListener('click', () => sendOp('open_downloads'));
    const resetDlBtn = document.createElement('button');
    resetDlBtn.type = 'button';
    resetDlBtn.className = 'wad-btn';
    resetDlBtn.textContent = 'Default';
    resetDlBtn.addEventListener('click', () => sendOp('reset_download_dir'));
    dlBtns.append(pickBtn, openDlBtn, resetDlBtn);

    const askRow = document.createElement('div');
    askRow.className = 'wad-dlp-row';
    const askLbl = document.createElement('span');
    askLbl.textContent = 'Tanya lokasi setiap unduh (Save As)';
    const askBtn = document.createElement('button');
    askBtn.type = 'button';
    askBtn.className = state.downloadAsk ? 'wad-fchip active' : 'wad-fchip';
    askBtn.textContent = state.downloadAsk ? 'ON' : 'OFF';
    askBtn.addEventListener('click', () => sendOp('toggle_download_ask'));
    askRow.append(askLbl, askBtn);

    const orgRow = document.createElement('div');
    orgRow.className = 'wad-dlp-row';
    const orgLbl = document.createElement('span');
    orgLbl.textContent = 'Auto-rapi per Categorize & Nama Chat';
    const orgBtn = document.createElement('button');
    orgBtn.type = 'button';
    orgBtn.className = state.downloadOrganize ? 'wad-fchip active' : 'wad-fchip';
    orgBtn.textContent = state.downloadOrganize ? 'ON' : 'OFF';
    orgBtn.addEventListener('click', () => sendOp('toggle_download_organize'));
    orgRow.append(orgLbl, orgBtn);

    const autoOpenRow = document.createElement('div');
    autoOpenRow.className = 'wad-dlp-row';
    const autoOpenLbl = document.createElement('span');
    autoOpenLbl.textContent = 'Buka file otomatis setelah selesai unduh';
    const autoOpenBtn = document.createElement('button');
    autoOpenBtn.type = 'button';
    autoOpenBtn.className = state.downloadAutoOpen ? 'wad-fchip active' : 'wad-fchip';
    autoOpenBtn.textContent = state.downloadAutoOpen ? 'ON' : 'OFF';
    autoOpenBtn.addEventListener('click', () => sendOp('toggle_download_auto_open'));
    autoOpenRow.append(autoOpenLbl, autoOpenBtn);

    secDl.append(dlT, dlPath, dlBtns, askRow, orgRow, autoOpenRow);

    const secVault = document.createElement('div');
    secVault.className = 'wad-dlp-sec';
    const vTitle = document.createElement('div');
    vTitle.className = 'wad-dlp-title';
    vTitle.textContent = `🔒 Brankas Akun: ${state.vaultAccount} · ${state.vaultEngine || 'SQLite WAL + FTS5'}`;
    const vSub = document.createElement('div');
    vSub.className = 'wad-dlp-sub';
    vSub.textContent = `Tersimpan lokal: ${detectedChats.length} chat · ${state.vaultMessages} pesan · ${state.vaultFiles} file terindeks (v${state.appVersion || '1.0.0'}). Selama login ulang di nomor yang sama, Categorize, riwayat Cari Pintar, dan file unduhan tetap utuh.`;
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
    openVaultBtn.addEventListener('click', () => sendOp('open_vault_dir'));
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

  // --- Smart Search Panel ---
  const triggerSmartSearch = () => {
    sendOp('vault_search', {
      text: cleanField(smartState.text),
      kind: smartState.kind === 'all' ? '' : smartState.kind,
      scope: smartState.scope === 'all' ? '' : smartState.scope,
      portal_id: smartState.portalId,
      sender: cleanField(smartState.sender),
      date_from: smartState.dateFrom,
      date_to: smartState.dateTo,
    });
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

    const items = resp.items || [];
    lastSmartItems = items;

    const saveResBtn = document.createElement('button');
    saveResBtn.type = 'button';
    saveResBtn.className = 'wad-mini-btn';
    saveResBtn.title = 'Simpan seluruh hasil Cari Pintar sebagai Excel CSV / HTML / TXT / Markdown / JSON (Ctrl+S)';
    saveResBtn.textContent = '💾 Save As';
    saveResBtn.addEventListener('click', (ev) => {
      ev.stopPropagation();
      saveAsSmartSearchResults();
    });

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
    if (items.length > 0) rightBtns.appendChild(saveResBtn);
    rightBtns.append(syncBtn, dlLink);
    smartFooterEl.append(leftInfo, rightBtns);

    smartListEl.textContent = '';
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
          sendOp('open_file', { path: it.localPath });
        });
        const saveAsBtn = document.createElement('button');
        saveAsBtn.type = 'button';
        saveAsBtn.className = 'wad-mini-btn';
        saveAsBtn.title = 'Simpan salinan file ini ke folder lain (Save As)';
        saveAsBtn.textContent = '💾 Save As';
        saveAsBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          sendOp('save_as_file', { path: it.localPath });
        });
        const revBtn = document.createElement('button');
        revBtn.type = 'button';
        revBtn.className = 'wad-mini-btn';
        revBtn.textContent = 'Folder';
        revBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          sendOp('reveal_file', { path: it.localPath });
        });
        foot.append(openBtn, saveAsBtn, revBtn);
      }

      row.append(top, body, foot);
      smartListEl.appendChild(row);
    });
  };

  const saveAsSmartSearchResults = () => {
    if (!lastSmartItems || lastSmartItems.length === 0) {
      showToast('Belum ada hasil Cari Pintar untuk disimpan');
      return;
    }
    const messages = lastSmartItems.map((it) => ({
      chat: cleanField(it.chat || ''),
      sender: cleanField(it.sender || it.chat || ''),
      date_ymd: cleanField(it.date || ''),
      time_hm: cleanField(it.time || ''),
      text: stripBidi(it.text || '').trim(),
      file_name: cleanField(it.fileName || ''),
      is_out: false,
    }));
    const queryLabel = cleanField(smartState.text || 'Hasil_Cari_Pintar');
    sendOp('save_as_chat', {
      title: `Cari_Pintar_${queryLabel}`,
      subtitle: `Ekspor Hasil Cari Pintar (${messages.length} item)`,
      messages,
    });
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
