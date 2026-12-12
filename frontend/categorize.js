// Native Categorize folders, 1-step group picker modal, full category view, and reliable chat jump.
  const getChatRows = () => WA_DOM.chatRows();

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
          run: () => sendOp('portal_toggle_chat', { id: p.id, chat: cleanField(chatName) }),
        });
      });
      if (activeCatId) {
        const activeC = state.portals.find((p) => p.id === activeCatId);
        if (activeC) {
          const pinned = catIsPinned(activeC, chatName);
          items.push({ sep: true });
          items.push({
            label: pinned ? `Lepas Pin di ${activeC.name}` : `📌 Pin di atas (${activeC.name})`,
            run: () => sendOp('portal_toggle_pin', { id: activeC.id, chat: cleanField(chatName) }),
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
      const chats = Array.from(selectedSet).map(cleanField).filter(Boolean);
      const pinned = Array.from(pinnedSet).map(cleanField).filter(Boolean);
      if (catToEdit) {
        sendOp('portal_update', { id: catToEdit.id, name: n, keywords: k, chats, pinned });
      } else {
        sendOp('portal_create', { name: n, keywords: k, chats, pinned });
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
        sendOp('portal_toggle_pin', { id: activeCat.id, chat: cleanField(c.title) });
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
          sendOp('portal_toggle_chat', { id: activeCat.id, chat: cleanField(c.title) });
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
            run: () => sendOp('portal_toggle_mute', { id: cat.id }),
          },
          { sep: true },
          {
            label: 'Hapus Categorize',
            danger: true,
            run: () => sendOp('portal_delete', { id: cat.id }),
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
      muteChip.addEventListener('click', () => sendOp('portal_toggle_mute', { id: activeCat.id }));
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

  // --- Resilient Search Bar Finder & Native Sidebar Mount ---
  const findWaSearchInput = () => WA_DOM.searchInput();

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
