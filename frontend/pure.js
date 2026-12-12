// Pure, DOM-free helpers shared by the WebView bundle and the Node.js unit test suite.

const DOC_EXT_RE =
  /[^\n\r]{1,120}\.(pdf|xlsx|xls|xlsm|csv|docx|doc|pptx|ppt|zip|rar|7z|txt|mp4|mp3|ogg|jpg|jpeg|png|webp)\b/i;

const VN_SPEED_STEPS = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5];

const stripBidi = (s) =>
  String(s || '').replace(/[\u200E\u200F\u202A-\u202E\u2066-\u2069\uFEFF]/g, '');

const cleanField = (s) =>
  stripBidi(s)
    .replace(/[\r\n\t]+/g, ' ')
    .trim();

const cleanPipeItem = (s) => cleanField(s).replace(/\|/g, ' ');

const isJunkTitle = (s) => {
  const low = cleanField(s).toLowerCase();
  return (
    !low ||
    low.startsWith('klik di sini untuk') ||
    low.startsWith('click here for') ||
    low === 'diarsipkan' ||
    low === 'archived' ||
    low === 'whatsapp' ||
    low === 'online' ||
    low.startsWith('terakhir dilihat') ||
    low.startsWith('last seen') ||
    low.startsWith('mengetik') ||
    low.startsWith('typing') ||
    /^\d{1,2}[:.]\d{2}(\s*[ap]m)?$/i.test(low)
  );
};

const looksLikePhone = (raw) => {
  const cleaned = String(raw || '').trim().replace(/[\s\-().]/g, '');
  return /^\+?\d{7,15}$/.test(cleaned);
};

const parsePrePlainDate = (pre) => {
  const m = String(pre || '').match(/\[([^\]]+)\]\s*([^:]+):/);
  if (!m) return null;
  const stamp = m[1];
  const sender = cleanField(m[2]);
  const timeM = stamp.match(/(\d{1,2}[:.]\d{2})/);
  const timeHm = timeM ? timeM[1].replace('.', ':').padStart(5, '0') : '';
  const dateM = stamp.match(/(\d{1,2})\/(\d{1,2})\/(\d{4})/);
  let dateYmd = '';
  if (dateM) {
    const a = parseInt(dateM[1], 10);
    const b = parseInt(dateM[2], 10);
    const y = dateM[3];
    let day = a;
    let month = b;
    if (b > 12 && a <= 12) {
      month = a;
      day = b;
    }
    if (month >= 1 && month <= 12 && day >= 1 && day <= 31) {
      dateYmd = `${y}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
    }
  }
  return { sender, timeHm, dateYmd };
};

const catMatchesChat = (cat, chatName, community) => {
  const needle = cleanField(chatName).toLowerCase();
  const commLow = cleanField(community).toLowerCase();
  if (!needle) return false;
  if ((cat.chats || []).some((c) => c.trim().toLowerCase() === needle)) return true;
  return (cat.keywords || []).some((kw) => {
    const k = kw.trim().toLowerCase();
    return Boolean(k && (needle.includes(k) || (commLow && commLow.includes(k))));
  });
};

const catIsPinned = (cat, chatName) => {
  const needle = cleanField(chatName).toLowerCase();
  return (cat.pinned || []).some((c) => c.trim().toLowerCase() === needle);
};

const formatMessageItems = (items, mode) => {
  if (!Array.isArray(items) || items.length === 0) return '';
  if (mode === 'plain') {
    return items
      .map((it) => {
        const line = it.body || (it.fileName ? `[File: ${it.fileName}]` : it.hasImg ? '[Foto]' : '');
        return String(line || '').trim();
      })
      .filter(Boolean)
      .join('\n\n');
  }

  const blocks = [];
  let lastSender = '';
  for (const it of items) {
    const stamp = [it.dateShort, it.timeHm].filter(Boolean).join(' ');
    let text = it.body || '';
    if (it.fileName && !text.toLowerCase().includes(it.fileName.toLowerCase())) {
      text = text ? `${text}\n[File: ${it.fileName}]` : `[File: ${it.fileName}]`;
    } else if (!text && it.hasImg) {
      text = '[Foto]';
    }
    if (!text) continue;

    if (it.sender === lastSender && blocks.length > 0) {
      const prefix = it.timeHm ? `(${it.timeHm}) ` : '';
      blocks[blocks.length - 1] += `\n${prefix}${text}`;
    } else {
      const head = stamp ? `[${stamp}] ${it.sender}:` : `${it.sender}:`;
      const sep = text.includes('\n') ? '\n' : ' ';
      blocks.push(`${head}${sep}${text}`);
      lastSender = it.sender;
    }
  }
  return blocks.join('\n\n');
};

const stepVoiceSpeed = (current, delta) => {
  let idx = VN_SPEED_STEPS.findIndex((s) => Math.abs(s - current) < 0.01);
  if (idx < 0) idx = 1;
  const nextIdx = Math.max(0, Math.min(VN_SPEED_STEPS.length - 1, idx + delta));
  return VN_SPEED_STEPS[nextIdx];
};

const buildIpcEnvelope = (op, payload) =>
  JSON.stringify(payload ? Object.assign({ op }, payload) : { op });

if (typeof module !== 'undefined' && module.exports) {
  module.exports = {
    DOC_EXT_RE,
    VN_SPEED_STEPS,
    stripBidi,
    cleanField,
    cleanPipeItem,
    isJunkTitle,
    looksLikePhone,
    parsePrePlainDate,
    catMatchesChat,
    catIsPinned,
    formatMessageItems,
    stepVoiceSpeed,
    buildIpcEnvelope,
  };
}
