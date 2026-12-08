// Injected into the WhatsApp Web main frame before any page script runs.
// Every hook is defensive: if WhatsApp changes its DOM, the page keeps working and only
// the cosmetic part (blur) stops matching.
(() => {
  if (window.__wadReady) return;
  window.__wadReady = true;
  window.__wadPrivacy = false;
  window.__wadFocus = false;

  // #pane-side (chat list) and #main (open chat) have been stable WhatsApp Web ids for years.
  const css = `
    html.wad-privacy #pane-side,
    html.wad-privacy #main .copyable-area,
    html.wad-privacy #main header img {
      filter: blur(8px);
      transition: filter 160ms ease;
    }
    html.wad-privacy #pane-side:hover,
    html.wad-privacy #main .copyable-area:hover,
    html.wad-privacy #main header:hover img {
      filter: none;
    }
  `;

  const applyClass = () => {
    const root = document.documentElement;
    if (root) root.classList.toggle('wad-privacy', window.__wadPrivacy);
  };

  const installStyle = () => {
    if (!document.getElementById('wad-style')) {
      const style = document.createElement('style');
      style.id = 'wad-style';
      style.textContent = css;
      (document.head || document.documentElement).appendChild(style);
    }
    applyClass();
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', installStyle, { once: true });
  } else {
    installStyle();
  }

  window.__wadSet = (privacy, focus) => {
    window.__wadPrivacy = !!privacy;
    window.__wadFocus = !!focus;
    if (document.readyState !== 'loading') installStyle();
  };

  const NativeNotification = window.Notification;
  if (typeof NativeNotification !== 'function') return;

  const silentNotification = () => ({
    close() {},
    addEventListener() {},
    removeEventListener() {},
    dispatchEvent() { return false; },
    onclick: null,
    onclose: null,
    onerror: null,
    onshow: null,
  });

  // Proxy keeps Notification.permission / requestPermission untouched for WhatsApp's checks.
  window.Notification = new Proxy(NativeNotification, {
    construct(target, args) {
      if (window.__wadFocus) return silentNotification();
      if (window.__wadPrivacy && args.length > 1 && args[1]) {
        args = [args[0], Object.assign({}, args[1], { body: 'Pesan baru', image: undefined })];
      }
      return Reflect.construct(target, args);
    },
  });
})();
