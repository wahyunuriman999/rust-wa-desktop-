// Centralized WhatsApp Web DOM Selector Adapter.
// Every selector that depends on WhatsApp Web markup lives in this single file so
// upstream UI changes only require updating one location, backed by getDomHealth().

const WA_SELECTORS = Object.freeze({
  side: '#side',
  paneSide: '#pane-side',
  main: '#main',
  mainHeader: '#main header',
  composerCandidates: [
    'footer div[contenteditable="true"][role="textbox"]',
    'footer div[contenteditable="true"]',
  ],
  searchInputCandidates: [
    'input[aria-label*="Cari"], input[aria-label*="Search"]',
    'input[placeholder*="Cari"], input[placeholder*="Search"]',
    '[role="textbox"][aria-label*="Cari"], [role="textbox"][aria-label*="Search"]',
    '[data-tab="3"]',
    'input[type="text"]',
    'div[contenteditable="true"]',
  ],
  chatRowCandidates: ['[role="listitem"]', '[role="row"]'],
  selectedChatRow: '#pane-side [aria-selected="true"]',
  messageIdSelector: '[data-id]',
  messageBubbleSelector: '.message-in, .message-out',
  prePlainText: '[data-pre-plain-text]',
  selectableText: '.selectable-text',
  inlineImages: 'img[src^="blob:"], img[src^="data:image"]',
  inlineVideo: 'video[src^="blob:"], video source[src^="blob:"]',
  inlineAudio: 'audio[src^="blob:"], audio source[src^="blob:"]',
  mediaLightboxDownload: '[data-animate-modal-popup="true"] button[aria-label*="Unduh"], [data-animate-modal-popup="true"] button[aria-label*="Download"], [data-animate-modal-popup="true"] [data-icon="download"]',
  mediaLightboxMedia: '[data-animate-modal-popup="true"] img[src^="blob:"], [data-animate-modal-popup="true"] video[src^="blob:"], [role="dialog"] img[src^="blob:"], [role="dialog"] video[src^="blob:"]',
  voiceAudio: 'audio, span[data-icon*="audio"], span[data-icon*="ptt"]',
  videoIcon: 'video, span[data-icon*="video"], span[data-icon*="media-play"]',
  docIcon: '[data-icon*="doc"], [data-icon*="description"]',
  scrollContainerCandidates: [
    '[data-testid="conversation-panel-messages"]',
    '[role="application"]',
    '.copyable-area',
  ],
});

const WA_DOM = {
  side(doc = document) {
    return doc.querySelector(WA_SELECTORS.side);
  },
  paneSide(doc = document) {
    return doc.querySelector(WA_SELECTORS.paneSide);
  },
  main(doc = document) {
    return doc.querySelector(WA_SELECTORS.main);
  },
  mainHeader(doc = document) {
    return doc.querySelector(WA_SELECTORS.mainHeader);
  },
  composer(doc = document) {
    for (const sel of WA_SELECTORS.composerCandidates) {
      const el = doc.querySelector(sel);
      if (el) return el;
    }
    return null;
  },
  searchInput(doc = document) {
    const side = this.side(doc);
    if (!side) return null;
    for (const sel of WA_SELECTORS.searchInputCandidates) {
      const el = side.querySelector(sel);
      if (el) return el;
    }
    return null;
  },
  chatRows(doc = document) {
    const pane = this.paneSide(doc);
    if (!pane) return [];
    for (const sel of WA_SELECTORS.chatRowCandidates) {
      const rows = Array.from(pane.querySelectorAll(sel));
      if (rows.length > 0) return rows;
    }
    return [];
  },
  messageRows(doc = document) {
    const main = this.main(doc);
    if (!main) return [];
    const list = Array.from(main.querySelectorAll(WA_SELECTORS.messageIdSelector)).filter(
      (el) =>
        el.querySelector(`${WA_SELECTORS.messageBubbleSelector}, ${WA_SELECTORS.prePlainText}`) ||
        el.classList.contains('message-in') ||
        el.classList.contains('message-out')
    );
    if (list.length > 0) return list;
    return Array.from(main.querySelectorAll(WA_SELECTORS.messageBubbleSelector));
  },
  lightboxDownload(doc = document) {
    return doc.querySelector(WA_SELECTORS.mediaLightboxDownload);
  },
  lightboxMedia(doc = document) {
    const main = this.main(doc);
    const items = Array.from(doc.querySelectorAll(WA_SELECTORS.mediaLightboxMedia)).filter(
      (el) => !main || !main.contains(el)
    );
    return items[0] || null;
  },
};

const getDomHealth = (doc = document) => {
  const checks = {
    sidebar: Boolean(WA_DOM.side(doc)),
    chatList: Boolean(WA_DOM.paneSide(doc)),
    searchBox: Boolean(WA_DOM.searchInput(doc)),
    activeChatPane: Boolean(WA_DOM.main(doc)),
    messageComposer: Boolean(WA_DOM.composer(doc)),
  };
  const critical = ['sidebar', 'chatList', 'searchBox'];
  const missingCritical = critical.filter((k) => !checks[k]);
  const foundCount = Object.values(checks).filter(Boolean).length;
  const totalCount = Object.keys(checks).length;
  const ok = missingCritical.length === 0;
  const summary = ok
    ? `DOM WhatsApp sehat (${foundCount}/${totalCount} titik aktif)`
    : `Peringatan DOM: ${missingCritical.join(', ')} belum ditemukan (mungkin masih loading/QR)`;
  return { ok, checks, missingCritical, foundCount, totalCount, summary };
};

if (typeof module !== 'undefined' && module.exports) {
  module.exports = {
    WA_SELECTORS,
    WA_DOM,
    getDomHealth,
  };
}
