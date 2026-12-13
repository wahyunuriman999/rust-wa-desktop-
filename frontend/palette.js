// Command Palette, quick direct chat, quick reply templates, and diagnostics.
  const insertSnippetText = (text) => {
    const composer = WA_DOM.composer();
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
          sendOp('open_phone', { phone: raw });
          closePalette();
        },
      });
    }

    const actions = [
      {
        title: '💾 Save As Chat / Pesan / Media (HTML, TXT, Markdown, Excel CSV, JSON)',
        sub: 'Simpan percakapan chat aktif, pesan terpilih, atau media yang terbuka via dialog Windows Save As',
        kbd: 'Ctrl+S',
        run: () => {
          closePalette();
          triggerUniversalSaveAs();
        },
      },
      {
        title: 'Cari Pintar (File, Tanggal, Grup/Personal, Categorize)',
        sub: `Brankas ${state.vaultAccount} · ${state.vaultMessages} pesan & ${state.vaultFiles} file terindeks lokal`,
        kbd: 'Ctrl+Shift+F',
        run: () => {
          closePalette();
          openSmartSearch();
        },
      },
      {
        title: '+ Buat Categorize & Pilih Grup / Chat',
        sub: 'Kelompokkan grup Kerja, Kampus, Tugas ke satu tab rapi',
        run: () => {
          closePalette();
          openCategorizeModal(null, null);
        },
      },
      {
        title: 'Sinkron Ulang Indeks Chat & File Lokal (Brankas)',
        sub: 'Pindai ulang daftar grup, pesan, dan lampiran dari cache lokal WhatsApp',
        run: () => {
          closePalette();
          scanWhatsAppIndexedDb(true);
        },
      },
      {
        title: 'Lompat ke Chat Belum Dibaca di Categorize Aktif',
        sub: 'Pindah satu per satu ke chat unread tanpa tercampur grup lain',
        kbd: 'Alt+U',
        run: () => {
          closePalette();
          jumpToNextUnreadInActiveCat();
        },
      },
      {
        title: 'Pilih Folder Unduhan Default…',
        sub: `Saat ini: ${state.downloadDir || 'Downloads\\WhatsApp'}`,
        run: () => {
          closePalette();
          sendOp('pick_download_dir');
        },
      },
      {
        title: 'Unduhan: Tanya Lokasi Simpan Setiap Kali (Save As)',
        sub: 'Jika OFF, langsung simpan ke folder default + notifikasi berhasil',
        pill: state.downloadAsk ? 'ON' : 'OFF',
        pillOn: state.downloadAsk,
        run: () => sendOp('toggle_download_ask'),
      },
      {
        title: 'Unduhan: Auto-Rapi Folder per Categorize & Chat',
        sub: 'Simpan otomatis ke <Folder>\\<Categorize>\\<Nama Chat>\\file',
        pill: state.downloadOrganize ? 'ON' : 'OFF',
        pillOn: state.downloadOrganize,
        run: () => sendOp('toggle_download_organize'),
      },
      {
        title: 'Unduhan: Buka File Otomatis Setelah Unduh',
        sub: 'Langsung buka PDF/Excel/Word/Foto di aplikasi default Windows begitu tersimpan',
        pill: state.downloadAutoOpen ? 'ON' : 'OFF',
        pillOn: state.downloadAutoOpen,
        run: () => sendOp('toggle_download_auto_open'),
      },
      {
        title: 'Lihat Pesan ⭐ Ditandai (Bookmark Lokal)',
        sub: 'Pilih pesan dengan Ctrl+Klik lalu klik ⭐ Tandai untuk menyimpan permanen',
        run: () => {
          closePalette();
          openSmartSearch({ kind: 'note' });
        },
      },
      {
        title: 'Buka Folder Unduhan Sekarang',
        sub: state.downloadDir || 'Lihat file yang baru diunduh dari WhatsApp',
        run: () => {
          closePalette();
          sendOp('open_downloads');
        },
      },
      {
        title: 'Buka Folder Brankas Lokal Akun Ini',
        sub: `Data Categorize & arsip nomor ${state.vaultAccount} (${state.vaultEngine || 'SQLite WAL + FTS5'})`,
        run: () => {
          closePalette();
          sendOp('open_vault_dir');
        },
      },
      {
        title: 'Reset Folder Unduhan ke Default',
        sub: 'Kembalikan lokasi simpan ke Downloads\\WhatsApp',
        run: () => sendOp('reset_download_dir'),
      },
      {
        title: 'Kedipkan Taskbar saat Chat Masuk',
        sub: 'Default OFF agar taskbar auto-hide Windows tidak ikut muncul terus',
        pill: state.taskbarFlash ? 'ON' : 'OFF',
        pillOn: state.taskbarFlash,
        run: () => sendOp('toggle_taskbar_flash'),
      },
      {
        title: 'Privacy Shield (Blur Chat)',
        sub: 'Samarkan chat & notifikasi saat di tempat umum',
        pill: state.privacy ? 'ON' : 'OFF',
        pillOn: state.privacy,
        kbd: 'Ctrl+Alt+P',
        run: () => sendOp('toggle_privacy'),
      },
      {
        title: 'Anti-Screenshot / Share Screen Shield',
        sub: 'Sembunyikan jendela WhatsApp dari Zoom, Meet, OBS & Snipping Tool',
        pill: state.captureShield ? 'ON' : 'OFF',
        pillOn: state.captureShield,
        run: () => sendOp('toggle_capture_shield'),
      },
      {
        title: 'Mode Fokus (Senyapkan Notifikasi)',
        sub: 'Matikan suara WebView2 dan pop-up pesan sementara',
        pill: state.focus ? 'ON' : 'OFF',
        pillOn: state.focus,
        run: () => sendOp('toggle_focus'),
      },
      {
        title: 'Always on Top (Pin di Atas)',
        sub: 'Tahan jendela WhatsApp di atas aplikasi lain',
        pill: state.aot ? 'ON' : 'OFF',
        pillOn: state.aot,
        kbd: 'Ctrl+Alt+T',
        run: () => sendOp('toggle_aot'),
      },
      {
        title: 'Mini Floating Mode',
        sub: 'Ubah ke ukuran ramping di pojok kanan + Always on Top',
        pill: state.mini ? 'ON' : 'OFF',
        pillOn: state.mini,
        run: () => sendOp('toggle_mini'),
      },
      {
        title: 'Kunci Aplikasi Sekarang (Windows Hello)',
        sub: 'Tutup layar dan buka kembali dengan sidik jari, wajah, atau PIN Windows',
        pill: state.appLock ? 'ON' : 'OFF',
        pillOn: state.appLock,
        kbd: 'Ctrl+Alt+L',
        run: () => {
          closePalette();
          sendOp('lock_now');
        },
      },
      {
        title: 'Buka Akun ke-2 (Multi-Akun)',
        sub: 'Jalankan akun WhatsApp kedua di jendela terpisah dengan runtime bersama',
        run: () => {
          closePalette();
          sendOp('open_second_account');
        },
      },
      {
        title: 'Hemat RAM Sekarang (Trim Memori WebView2)',
        sub: 'Pangkas memori idle pada proses WebView2 secara instan',
        run: () => {
          closePalette();
          sendOp('trim_ram');
        },
      },
      {
        title: 'Boss Panic Hide',
        sub: 'Sembunyikan seketika + aktifkan Privacy Shield, Fokus & Anti-Screenshot',
        kbd: 'Ctrl+Alt+X',
        run: () => {
          closePalette();
          sendOp('panic_boss');
        },
      },
      {
        title: `Zoom Tampilan (${state.zoom}%) — Reset ke 100%`,
        sub: 'Atau gunakan Ctrl++ / Ctrl+- / Ctrl+0',
        kbd: 'Ctrl+0',
        run: () => sendOp('zoom_reset'),
      },
      {
        title: '+ Tambah Template Balasan Cepat',
        sub: 'Simpan teks balasan yang sering dipakai',
        run: () => openAddSnippetForm(),
      },
      {
        title: 'Diagnostik DOM WhatsApp (Health Check)',
        sub: 'Periksa kompatibilitas selektor Sidebar, Search, Chat & Composer',
        run: () => {
          closePalette();
          const h = getDomHealth();
          showToast(h.summary);
        },
      },
      {
        title: `Cek Pembaruan Aplikasi (v${state.appVersion || '1.0.0'})`,
        sub: 'Periksa rilis terbaru di GitHub Releases (manual, tanpa telemetry)',
        run: () => {
          closePalette();
          sendOp('check_updates');
        },
      },
      {
        title: 'Muat Ulang WhatsApp Web',
        sub: 'Segarkan halaman jika koneksi tersendat',
        run: () => {
          closePalette();
          sendOp('reload');
        },
      },
    ];

    state.snippets.forEach((snip, idx) => {
      const snipTitle = snip.title || snip.t || '';
      const snipBody = snip.body || snip.b || '';
      const hay = `${snipTitle} ${snipBody} template balasan`.toLowerCase();
      if (!q || hay.includes(q)) {
        entries.push({
          title: `Template: ${snipTitle}`,
          sub: snipBody,
          snippetIndex: idx,
          run: () => {
            closePalette();
            insertSnippetText(snipBody);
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
      empty.className = 'wad-empty-msg';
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
      main.append(title, sub);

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
          sendOp('delete_snippet', { index: entry.snippetIndex });
        });
        right.appendChild(del);
      }

      row.append(main, right);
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
    closeDlPopover();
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

