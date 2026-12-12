// Read-only WhatsApp Web IndexedDB scanner and passive DOM Vault indexer.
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

        chatLines.push({
          title: cleanField(entry.title),
          is_group: Boolean(entry.isGroup),
          community: cleanField(entry.community),
          preview: cleanField(entry.preview).slice(0, 100),
          time_hm: entry.time,
          last_ts: Number(entry.ts || 0),
          unread: Number(entry.unread || 0),
        });
      }

      detectedChats = Array.from(mergedDetected.values())
        .sort((a, b) => (b.ts || 0) - (a.ts || 0) || a.title.localeCompare(b.title))
        .slice(0, 1200);

      for (let i = 0; i < chatLines.length; i += 80) {
        sendOp('vault_chats', { chats: chatLines.slice(i, i + 80) });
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

        msgLines.push({
          chat: cleanField(chatTitle),
          is_group: Boolean(isGroup),
          sender: cleanField(sender),
          date_ymd: ymd,
          time_hm: hm,
          kind: classified.kind,
          file_name: cleanField(classified.fileName).slice(0, 150),
          text: cleanField(classified.text).slice(0, 340),
        });
      }

      for (let i = 0; i < msgLines.length; i += 45) {
        sendOp('vault_ingest', { items: msgLines.slice(i, i + 45) });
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

  // --- Accurate Account Detector & Fixed #main Header Active Chat Tracker ---
  const extractMainHeaderChatTitle = () => {
    if (isPaneSideVisible()) {
      const selectedRow = document.querySelector(WA_SELECTORS.selectedChatRow);
      if (selectedRow && selectedRow.getBoundingClientRect().height >= 40) {
        const info = extractRowInfo(selectedRow);
        if (info.title && !isJunkTitle(info.title)) return info.title;
      }
    }
    const header = WA_DOM.mainHeader();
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
        sendOp('set_account', { wid: cleanField(rawWid) });
      }
    } catch (_) {}

    const main = WA_DOM.main();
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
          sendOp('active_chat', { chat: cleanField(chatTitle), is_group: isGroup });
        }
      }
    }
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

        batch.push({
          chat: cleanField(info.title),
          is_group: Boolean(info.isGroup),
          sender: cleanField(sender),
          date_ymd: today,
          time_hm: info.timeHm,
          kind: explicitKind,
          file_name: cleanField(fileName),
          text: cleanField(body).slice(0, 320),
        });
      }
    }

    const main = WA_DOM.main();
    if (main && lastActiveChat && !isJunkTitle(lastActiveChat)) {
      const bubbles = main.querySelectorAll(WA_SELECTORS.prePlainText);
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

        const fileMatch = rawText.match(DOC_EXT_RE);
        const fileName = fileMatch ? fileMatch[0].trim() : '';
        let explicitKind = '';
        if (!fileName) {
          if (el.querySelector(WA_SELECTORS.inlineImages)) explicitKind = 'image';
          else if (el.querySelector(WA_SELECTORS.voiceAudio)) explicitKind = 'voice';
          else if (el.querySelector(WA_SELECTORS.videoIcon)) explicitKind = 'video';
          else if (el.querySelector(WA_SELECTORS.docIcon)) explicitKind = 'file';
        }

        const key = `msg|${lastActiveChat}|${sender}|${dateYmd}|${timeHm}|${explicitKind}|${fileName}|${rawText.slice(0, 48)}`;
        if (ingestedKeys.has(key)) continue;
        ingestedKeys.add(key);

        batch.push({
          chat: cleanField(lastActiveChat),
          is_group: Boolean(lastActiveIsGroup),
          sender: cleanField(sender),
          date_ymd: dateYmd,
          time_hm: timeHm,
          kind: explicitKind,
          file_name: cleanField(fileName),
          text: cleanField(rawText).slice(0, 360),
        });
      }
    }

    if (batch.length > 0) {
      sendOp('vault_ingest', { items: batch });
    }
  };
