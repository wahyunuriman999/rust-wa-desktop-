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
    sendOp('zip_batch_start', { expected: tasks.length, label: cleanField(label) });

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
      sendOp('zip_batch_finalize');
    }, tasks.length * 950 + 5500);

    clearMessageSelection();
  };

  const exportSelectedAsTxt = () => {
    const text = formatSelectedMessages(selCopyMode);
    if (!text) return;
    sendOp('export_text', { chat: cleanField(lastActiveChat || 'WhatsApp'), text });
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
          sendOp('open_file', { path: localPath });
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
          sendOp('open_next_download');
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
          sendOp('open_next_download');
          triggerBlobImageDownload(img, Date.now() % 99);
        });
        wrap.appendChild(openImgBtn);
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
