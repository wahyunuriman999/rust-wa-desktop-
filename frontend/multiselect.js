// Power-user message suite: Ctrl+Click multi-select, clean copy, batch ZIP, direct file open, and VN speed.
  const getMainMessageRows = () => WA_DOM.messageRows();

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

  const extractBubbleInlineMedia = (row) => {
    const vid = row.querySelector(WA_SELECTORS.inlineVideo);
    if (vid) {
      const src = vid.getAttribute('src') || (vid.closest('video') && vid.closest('video').currentSrc) || '';
      if (src) return { kind: 'video', src };
    }
    const aud = row.querySelector(WA_SELECTORS.inlineAudio);
    if (aud) {
      const src = aud.getAttribute('src') || (aud.closest('audio') && aud.closest('audio').currentSrc) || '';
      if (src) return { kind: 'audio', src };
    }
    return null;
  };

  const triggerBlobMediaDownload = async (src, fallbackPrefix, defaultExt) => {
    try {
      if (!src) return false;
      const res = await fetch(src);
      const blob = await res.blob();
      const mime = (blob.type || '').toLowerCase();
      let ext = defaultExt || 'bin';
      if (mime.includes('png')) ext = 'png';
      else if (mime.includes('webp')) ext = 'webp';
      else if (mime.includes('jpeg') || mime.includes('jpg')) ext = 'jpg';
      else if (mime.includes('mp4')) ext = 'mp4';
      else if (mime.includes('webm')) ext = 'webm';
      else if (mime.includes('ogg') || mime.includes('opus')) ext = 'ogg';
      else if (mime.includes('mpeg') || mime.includes('mp3')) ext = 'mp3';
      else if (mime.includes('wav')) ext = 'wav';
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `${fallbackPrefix}.${ext}`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 4000);
      return true;
    } catch (_) {
      return false;
    }
  };

  const triggerBlobImageDownload = async (imgEl, index) => {
    const src = imgEl && imgEl.getAttribute('src');
    return triggerBlobMediaDownload(src, `WhatsApp_Foto_${String(index).padStart(2, '0')}`, 'jpg');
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
      dateYmd: (parsed && parsed.dateYmd) || '',
      dateShort,
      timeHm,
      body,
      fileName,
      hasImg,
      isOut,
      hasDownloadable: Boolean(fileName || hasImg || extractBubbleInlineMedia(row) || findDownloadTriggerInRow(row)),
    };
  };

  const rowsToExportMessages = (rows) => {
    const chatName = cleanField(lastActiveChat || 'Chat_WhatsApp');
    return rows
      .map((row) => {
        const d = extractMessageData(row);
        let text = d.body;
        if (!text && d.hasImg) text = '[Foto]';
        return {
          chat: chatName,
          sender: cleanField(d.sender),
          date_ymd: d.dateYmd,
          time_hm: d.timeHm,
          text,
          file_name: cleanField(d.fileName),
          is_out: Boolean(d.isOut),
        };
      })
      .filter((m) => m.text || m.file_name);
  };

  const saveAsSelectedMessages = () => {
    const rows = getOrderedSelectedRows();
    const messages = rowsToExportMessages(rows);
    if (messages.length === 0) {
      showToast('Tidak ada pesan terpilih untuk disimpan');
      return;
    }
    sendOp('save_as_chat', {
      title: cleanField(lastActiveChat || 'Pesan_WhatsApp'),
      subtitle: `Pesan Terpilih (${messages.length} pesan)`,
      messages,
    });
    clearMessageSelection();
  };

  const saveAsCurrentChat = () => {
    const rows = getMainMessageRows();
    const messages = rowsToExportMessages(rows);
    if (messages.length === 0) {
      showToast('Buka salah satu chat dulu agar pesannya bisa di-Save As');
      return;
    }
    sendOp('save_as_chat', {
      title: cleanField(lastActiveChat || 'Chat_WhatsApp'),
      subtitle: `Arsip Percakapan (${messages.length} pesan termuat di chat)`,
      messages,
    });
  };

  const trySaveAsOpenMediaLightbox = () => {
    const dlBtn = WA_DOM.lightboxDownload();
    if (dlBtn) {
      sendOp('save_as_next_download');
      fireFullClick(dlBtn.closest('button, [role="button"]') || dlBtn);
      return true;
    }
    const mediaEl = WA_DOM.lightboxMedia();
    if (mediaEl) {
      const src = mediaEl.getAttribute('src') || mediaEl.currentSrc || '';
      if (src) {
        const isVid = mediaEl.tagName === 'VIDEO';
        sendOp('save_as_next_download');
        triggerBlobMediaDownload(
          src,
          `${cleanField(lastActiveChat || 'WhatsApp')}_${isVid ? 'Video' : 'Foto'}`,
          isVid ? 'mp4' : 'jpg'
        );
        return true;
      }
    }
    return false;
  };

  const triggerUniversalSaveAs = () => {
    if (selectedMsgMap.size > 0) {
      saveAsSelectedMessages();
      return;
    }
    if (smartState.open && lastSmartItems.length > 0) {
      saveAsSmartSearchResults();
      return;
    }
    if (trySaveAsOpenMediaLightbox()) {
      return;
    }
    if (WA_DOM.main()) {
      saveAsCurrentChat();
      return;
    }
    showToast('Buka chat, pilih pesan, atau klik file untuk Save As (Ctrl+S)');
  };

  const mountChatHeaderSaveBtn = () => {
    if (state.locked) return;
    const header = WA_DOM.mainHeader();
    if (!header) return;
    if (header.querySelector('#wad-chat-save-btn')) return;

    const btn = document.createElement('button');
    btn.id = 'wad-chat-save-btn';
    btn.type = 'button';
    btn.title = 'Save As chat ini ke HTML, TXT, Markdown, Excel CSV, atau JSON (Ctrl+S)';
    btn.textContent = '💾 Save As';
    btn.addEventListener('click', (ev) => {
      ev.stopPropagation();
      ev.preventDefault();
      if (selectedMsgMap.size > 0) saveAsSelectedMessages();
      else saveAsCurrentChat();
    });

    const headerChildren = Array.from(header.children).filter(
      (el) => el.nodeType === 1 && el.getBoundingClientRect().width > 0
    );
    const rightSlot = headerChildren[headerChildren.length - 1];
    if (rightSlot && rightSlot !== header) {
      header.insertBefore(btn, rightSlot);
    } else {
      header.appendChild(btn);
    }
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
    return formatMessageItems(rows.map(extractMessageData), mode);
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

  const downloadSelectedAsZip = (saveAs = false) => {
    const rows = getOrderedSelectedRows();
    const tasks = [];
    rows.forEach((row) => {
      const fileName = extractBubbleFileName(row);
      const img = extractBubbleInlineImage(row);
      const media = !fileName && !img ? extractBubbleInlineMedia(row) : null;
      const dlBtn = findDownloadTriggerInRow(row);
      if (fileName && dlBtn) {
        tasks.push({ type: 'doc', btn: dlBtn, name: fileName });
      } else if (img) {
        tasks.push({ type: 'img', img });
      } else if (media) {
        tasks.push({ type: 'media', media });
      } else if (dlBtn) {
        tasks.push({ type: 'doc', btn: dlBtn, name: '' });
      }
    });

    if (tasks.length === 0) {
      showToast('Tidak ada file/media di pesan terpilih — gunakan Save As atau Salin Rapi');
      return;
    }

    const label = `${lastActiveChat || 'WhatsApp'}_Files`;
    sendOp('zip_batch_start', {
      expected: tasks.length,
      label: cleanField(label),
      save_as: Boolean(saveAs),
    });

    tasks.forEach((task, idx) => {
      setTimeout(() => {
        if (task.type === 'doc') {
          fireFullClick(task.btn);
        } else if (task.type === 'img') {
          triggerBlobImageDownload(task.img, idx + 1);
        } else if (task.type === 'media') {
          triggerBlobMediaDownload(
            task.media.src,
            `WhatsApp_${task.media.kind}_${String(idx + 1).padStart(2, '0')}`,
            task.media.kind === 'video' ? 'mp4' : 'ogg'
          );
        }
      }, idx * 550);
    });

    clearTimeout(zipFinalizeTimer);
    zipFinalizeTimer = setTimeout(() => {
      sendOp('zip_batch_finalize');
    }, tasks.length * 950 + 5500);

    clearMessageSelection();
  };

  const bookmarkSelectedMessages = () => {
    const text = formatSelectedMessages('clean');
    if (!text) return;
    sendOp('save_bookmark', {
      chat: cleanField(lastActiveChat || 'Catatan'),
      is_group: Boolean(lastActiveIsGroup),
      text,
    });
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
    zipBtn.title = 'Unduh semua file/media terpilih dan kemas otomatis menjadi 1 file ZIP';
    zipBtn.textContent = downloadableCount > 0 ? `📦 ZIP (${downloadableCount})` : '📦 ZIP';
    zipBtn.addEventListener('click', () => downloadSelectedAsZip(false));

    const zipSaveAsBtn = document.createElement('button');
    zipSaveAsBtn.type = 'button';
    zipSaveAsBtn.className = 'wad-sel-btn';
    zipSaveAsBtn.title = 'Unduh file/media terpilih lalu pilih folder & nama file ZIP (Save As)';
    zipSaveAsBtn.textContent = '💾 ZIP Save As';
    zipSaveAsBtn.addEventListener('click', () => downloadSelectedAsZip(true));

    const saveAsMsgBtn = document.createElement('button');
    saveAsMsgBtn.type = 'button';
    saveAsMsgBtn.className = 'wad-sel-btn primary';
    saveAsMsgBtn.title = 'Simpan pesan terpilih sebagai HTML, TXT, Markdown, Excel CSV, atau JSON (Ctrl+S)';
    saveAsMsgBtn.textContent = '💾 Save As…';
    saveAsMsgBtn.addEventListener('click', saveAsSelectedMessages);

    const starBtn = document.createElement('button');
    starBtn.type = 'button';
    starBtn.className = 'wad-sel-btn';
    starBtn.title = 'Simpan ke ⭐ Ditandai di Brankas Lokal (tahan logout)';
    starBtn.textContent = '⭐ Tandai';
    starBtn.addEventListener('click', bookmarkSelectedMessages);

    const cancelBtn = document.createElement('button');
    cancelBtn.type = 'button';
    cancelBtn.className = 'wad-del';
    cancelBtn.title = 'Batalkan pilihan (Esc)';
    cancelBtn.textContent = '×';
    cancelBtn.addEventListener('click', clearMessageSelection);

    selBarEl.append(countPill, copyBtn, modeBtn, saveAsMsgBtn, zipBtn);
    if (downloadableCount > 0) selBarEl.appendChild(zipSaveAsBtn);
    selBarEl.append(starBtn, cancelBtn);
    selBarEl.classList.add('open');
  };

  // --- Direct File Open & 1-Click Save As Pills on Document, Photo, Video & Voice Note Bubbles ---
  const decorateMainFileBubbles = () => {
    if (state.locked) return;
    const rows = getMainMessageRows();
    const localMap = state.localFiles || {};

    for (const row of rows) {
      const fileName = extractBubbleFileName(row);
      const img = !fileName ? extractBubbleInlineImage(row) : null;
      const media = !fileName && !img ? extractBubbleInlineMedia(row) : null;
      if (!fileName && !img && !media) continue;

      const localPath = fileName ? localMap[fileName.toLowerCase()] || '' : '';
      const desiredState = localPath
        ? `ready:${localPath}`
        : fileName
          ? `dl:${fileName}`
          : img
            ? 'img'
            : `media:${media.kind}:${media.src.slice(-16)}`;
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
          sendOp('open_file', { path: localPath });
        });

        const saveAsCopyBtn = document.createElement('button');
        saveAsCopyBtn.type = 'button';
        saveAsCopyBtn.className = 'wad-open-pill';
        saveAsCopyBtn.title = 'Simpan salinan file ini ke lokasi lain (Save As)';
        saveAsCopyBtn.textContent = '💾 Save As';
        saveAsCopyBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendOp('save_as_file', { path: localPath });
        });

        const dirBtn = document.createElement('button');
        dirBtn.type = 'button';
        dirBtn.className = 'wad-open-pill';
        dirBtn.title = 'Tampilkan file di Windows Explorer';
        dirBtn.textContent = '📁';
        dirBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendOp('reveal_file', { path: localPath });
        });
        wrap.append(openBtn, saveAsCopyBtn, dirBtn);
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
          sendOp('open_next_download');
          fireFullClick(dlBtn);
        });

        const saveAsDocBtn = document.createElement('button');
        saveAsDocBtn.type = 'button';
        saveAsDocBtn.className = 'wad-open-pill';
        saveAsDocBtn.title = `Pilih folder & nama simpan untuk "${fileName}" (Save As)`;
        saveAsDocBtn.textContent = '💾 Save As';
        saveAsDocBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendOp('save_as_next_download');
          fireFullClick(dlBtn);
        });
        wrap.append(directBtn, saveAsDocBtn);
      } else if (img) {
        const openImgBtn = document.createElement('button');
        openImgBtn.type = 'button';
        openImgBtn.className = 'wad-open-pill';
        openImgBtn.title = 'Buka foto langsung di Windows Photos (untuk zoom & cetak)';
        openImgBtn.textContent = '↗ Buka Foto';
        openImgBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendOp('open_next_download');
          triggerBlobImageDownload(img, Date.now() % 99);
        });

        const saveAsImgBtn = document.createElement('button');
        saveAsImgBtn.type = 'button';
        saveAsImgBtn.className = 'wad-open-pill';
        saveAsImgBtn.title = 'Simpan foto ini ke folder pilihan kamu (Save As)';
        saveAsImgBtn.textContent = '💾 Save As';
        saveAsImgBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendOp('save_as_next_download');
          triggerBlobImageDownload(img, Date.now() % 99);
        });
        wrap.append(openImgBtn, saveAsImgBtn);
      } else if (media) {
        const label = media.kind === 'video' ? 'Video' : 'Voice Note';
        const saveAsMediaBtn = document.createElement('button');
        saveAsMediaBtn.type = 'button';
        saveAsMediaBtn.className = 'wad-open-pill';
        saveAsMediaBtn.title = `Simpan ${label} ini ke folder pilihan kamu (Save As)`;
        saveAsMediaBtn.textContent = `💾 Save As ${label}`;
        saveAsMediaBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          ev.preventDefault();
          sendOp('save_as_next_download');
          triggerBlobMediaDownload(
            media.src,
            `${cleanField(lastActiveChat || 'WhatsApp')}_${media.kind}`,
            media.kind === 'video' ? 'mp4' : 'ogg'
          );
        });
        wrap.appendChild(saveAsMediaBtn);
      }

      host.appendChild(wrap);
    }
  };

  // --- Voice Note Speed Controller (Alt+] faster / Alt+[ slower) ---
  const adjustVoiceNoteSpeed = (delta) => {
    vnSpeed = stepVoiceSpeed(vnSpeed, delta);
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
