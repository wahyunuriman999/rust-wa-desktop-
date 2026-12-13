import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const frontendDir = path.resolve(import.meta.dirname, '..');

const pure = require(path.join(frontendDir, 'pure.js'));
const selectors = require(path.join(frontendDir, 'selectors.js'));

test('stripBidi and cleanField remove invisible bidi controls and whitespace', () => {
  assert.equal(pure.stripBidi('\u200E+62 812\u202A\t\n'), '+62 812\t\n');
  assert.equal(pure.cleanField('  Tim\tProyek\r\nUtama  '), 'Tim Proyek Utama');
});

test('isJunkTitle filters WhatsApp UI placeholders and timestamps', () => {
  assert.equal(pure.isJunkTitle('klik di sini untuk melihat info grup'), true);
  assert.equal(pure.isJunkTitle('Click here for contact info'), true);
  assert.equal(pure.isJunkTitle('14:25'), true);
  assert.equal(pure.isJunkTitle('terakhir dilihat hari ini'), true);
  assert.equal(pure.isJunkTitle('Tim Produk'), false);
});

test('catMatchesChat matches explicit members, keywords, and community names', () => {
  const cat = {
    id: 'kerja',
    name: 'Kerja',
    keywords: ['proyek', 'koordinasi'],
    chats: ['Tim Inti'],
    pinned: ['Tim Inti'],
  };
  assert.equal(pure.catMatchesChat(cat, 'tim inti', ''), true);
  assert.equal(pure.catMatchesChat(cat, 'Laporan Proyek 2026', ''), true);
  assert.equal(pure.catMatchesChat(cat, 'Grup Harian', 'Komunitas Koordinasi'), true);
  assert.equal(pure.catMatchesChat(cat, 'Keluarga Besar', ''), false);
  assert.equal(pure.catIsPinned(cat, 'TIM INTI'), true);
});

test('parsePrePlainDate extracts sender, time, and normalized YYYY-MM-DD date', () => {
  const idStyle = pure.parsePrePlainDate('[09:15, 28/12/2026] Rina: ');
  assert.deepEqual(idStyle, { sender: 'Rina', timeHm: '09:15', dateYmd: '2026-12-28' });

  const usStyle = pure.parsePrePlainDate('[8.05, 12/28/2026] Budi Santoso: ');
  assert.deepEqual(usStyle, { sender: 'Budi Santoso', timeHm: '08:05', dateYmd: '2026-12-28' });

  assert.equal(pure.parsePrePlainDate('invalid'), null);
});

test('formatMessageItems merges consecutive messages from same sender in clean mode', () => {
  const items = [
    { sender: 'Rina', dateShort: '10/12', timeHm: '09:00', body: 'Halo tim', fileName: '', hasImg: false },
    { sender: 'Rina', dateShort: '10/12', timeHm: '09:01', body: 'Revisi sudah naik', fileName: 'Laporan.xlsx', hasImg: false },
    { sender: 'Budi', dateShort: '10/12', timeHm: '09:02', body: 'Siap dicek', fileName: '', hasImg: false },
  ];

  const clean = pure.formatMessageItems(items, 'clean');
  assert.match(clean, /\[10\/12 09:00\] Rina: Halo tim/);
  assert.match(clean, /\(09:01\) Revisi sudah naik\n\[File: Laporan\.xlsx\]/);
  assert.match(clean, /\[10\/12 09:02\] Budi: Siap dicek/);

  const plain = pure.formatMessageItems(items, 'plain');
  assert.equal(plain, 'Halo tim\n\nRevisi sudah naik\n\nSiap dicek');
});

test('stepVoiceSpeed clamps between 0.75x and 2.5x', () => {
  assert.equal(pure.stepVoiceSpeed(1.0, 1), 1.25);
  assert.equal(pure.stepVoiceSpeed(0.75, -1), 0.75);
  assert.equal(pure.stepVoiceSpeed(2.5, 1), 2.5);
});

test('buildIpcEnvelope produces valid Typed JSON v1 payloads', () => {
  const raw = pure.buildIpcEnvelope('portal_create', {
    name: 'Kerja | 2026',
    chats: ['Grup A\tB'],
  });
  const parsed = JSON.parse(raw);
  assert.equal(parsed.op, 'portal_create');
  assert.equal(parsed.name, 'Kerja | 2026');
  assert.deepEqual(parsed.chats, ['Grup A\tB']);

  const saveChat = JSON.parse(
    pure.buildIpcEnvelope('save_as_chat', {
      title: 'Tim Proyek',
      messages: [{ sender: 'Rina', text: 'Halo' }],
    })
  );
  assert.equal(saveChat.op, 'save_as_chat');
  assert.equal(saveChat.messages.length, 1);
  assert.ok(selectors.WA_SELECTORS.inlineVideo.includes('video'));
  assert.ok(selectors.WA_SELECTORS.inlineAudio.includes('audio'));
});

test('getDomHealth accurately diagnoses present and missing WhatsApp DOM mount points', () => {
  const makeMockDoc = (present) => ({
    querySelector(sel) {
      if (sel === '#side' && present.side) {
        return {
          querySelector(inner) {
            return present.search && inner.includes('Cari') ? {} : null;
          },
        };
      }
      if (sel === '#pane-side' && present.paneSide) return {};
      if (sel === '#main' && present.main) return {};
      if (sel.includes('contenteditable') && present.composer) return {};
      return null;
    },
  });

  const healthy = selectors.getDomHealth(
    makeMockDoc({ side: true, paneSide: true, search: true, main: true, composer: true })
  );
  assert.equal(healthy.ok, true);
  assert.equal(healthy.foundCount, 5);

  const degraded = selectors.getDomHealth(makeMockDoc({ side: true, paneSide: false, search: false }));
  assert.equal(degraded.ok, false);
  assert.deepEqual(degraded.missingCritical, ['chatList', 'searchBox']);
});

test('all frontend modules assemble into syntactically valid JS with zero legacy IPC strings', () => {
  const order = [
    'pure.js',
    'selectors.js',
    'core.js',
    'vault_idb.js',
    'categorize.js',
    'smart_search.js',
    'multiselect.js',
    'palette.js',
    'bootstrap.js',
  ];
  const css = fs.readFileSync(path.join(frontendDir, 'styles.css'), 'utf8');
  let combined = `(() => {\nconst css = ${JSON.stringify(css)};\n`;
  for (const file of order) {
    const src = fs.readFileSync(path.join(frontendDir, file), 'utf8');
    if (file !== 'core.js') {
      assert.equal(
        src.includes('sendIpc('),
        false,
        `${file} should use typed sendOp() instead of legacy sendIpc()`
      );
    }
    combined += `\n// ${file}\n${src}\n`;
  }
  combined += '})();\n';

  // Throws SyntaxError if any module has duplicate consts, mismatched braces, or syntax bugs.
  assert.doesNotThrow(() => new Function(combined));
});
