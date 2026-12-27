/// Injectable JavaScript that extracts the main article content from the current page
/// and toggles a clean, typographically refined reader overlay via `window.__searchToggleReader(isDark)`.
pub const READER_EXTRACT_JS: &str = r#"(function() {
  if (typeof window.__searchToggleReader !== 'function') {
    window.__searchToggleReader = function(isDark) {
      const OVERLAY_ID = '__search_reader_overlay';
      const existing = document.getElementById(OVERLAY_ID);
      if (existing) {
        existing.remove();
        document.documentElement.style.overflow = window.__searchReaderPrevOverflow || '';
        if (window.__searchReaderEscHandler) {
          document.removeEventListener('keydown', window.__searchReaderEscHandler, true);
          delete window.__searchReaderEscHandler;
        }
        return false;
      }

      function pickMainContainer() {
        const direct = document.querySelector('article, main, [role="main"]');
        if (direct && direct.innerText && direct.innerText.trim().length > 200) {
          return direct;
        }

        let best = null;
        let bestScore = 0;
        const candidates = document.querySelectorAll('article, main, section, div');
        for (const el of candidates) {
          if (el.id === OVERLAY_ID) continue;
          const paragraphs = el.querySelectorAll('p');
          if (paragraphs.length === 0) continue;
          let textLen = 0;
          for (const p of paragraphs) {
            textLen += (p.innerText || '').trim().length;
          }
          if (textLen < 120) continue;

          const linkTextLen = Array.from(el.querySelectorAll('a'))
            .reduce((sum, a) => sum + ((a.innerText || '').trim().length), 0);
          const linkRatio = linkTextLen / Math.max(1, textLen);
          const score = textLen * (1 - Math.min(0.85, linkRatio));
          if (score > bestScore) {
            bestScore = score;
            best = el;
          }
        }
        return best || document.body;
      }

      const source = pickMainContainer();
      if (!source) return false;

      const clone = source.cloneNode(true);
      const stripSelectors = [
        'nav', 'aside', 'footer', 'script', 'style', 'noscript', 'iframe', 'form',
        'button', 'input', 'select', 'textarea',
        '[role="navigation"]', '[role="banner"]', '[role="complementary"]',
        '[class*="sidebar"]', '[class*="nav"]', '[class*="footer"]',
        '[class*="ad-"]', '[id*="ad-"]', '[class*="ads"]', '[class*="cookie"]'
      ];
      for (const sel of stripSelectors) {
        for (const node of clone.querySelectorAll(sel)) {
          node.remove();
        }
      }
      for (const el of clone.querySelectorAll('*')) {
        for (const attr of Array.from(el.attributes)) {
          const name = attr.name.toLowerCase();
          const val = (attr.value || '').trim().toLowerCase();
          if (name.startsWith('on') || ((name === 'href' || name === 'src') && val.startsWith('javascript:'))) {
            el.removeAttribute(attr.name);
          }
        }
      }

      const bg = isDark ? '#141619' : '#faf8f5';
      const fg = isDark ? '#e2e5e9' : '#1f2328';
      const muted = isDark ? '#9aa3af' : '#656d76';
      const border = isDark ? '#2a2f36' : '#e5e0d8';
      const linkColor = isDark ? '#7aa2f7' : '#2563eb';
      const codeBg = isDark ? '#1e2228' : '#f1ede6';

      window.__searchReaderPrevOverflow = document.documentElement.style.overflow;
      document.documentElement.style.overflow = 'hidden';

      const overlay = document.createElement('div');
      overlay.id = OVERLAY_ID;
      overlay.style.cssText = [
        'position:fixed',
        'inset:0',
        'z-index:2147483647',
        'overflow-y:auto',
        'background:' + bg,
        'color:' + fg,
        'padding:48px 24px 96px',
        'font-family:Georgia,"Iowan Old Style","Liberation Serif",serif',
        'font-size:18px',
        'line-height:1.72',
        '-webkit-font-smoothing:antialiased'
      ].join(';');

      const style = document.createElement('style');
      style.textContent = `
        #${OVERLAY_ID} * { max-width: 100%; box-sizing: border-box; }
        #${OVERLAY_ID} .__sr-wrap { max-width: 680px; margin: 0 auto; }
        #${OVERLAY_ID} .__sr-bar {
          display: flex; justify-content: space-between; align-items: center;
          margin-bottom: 28px; padding-bottom: 14px; border-bottom: 1px solid ${border};
          font-family: system-ui, -apple-system, sans-serif; font-size: 13px; color: ${muted};
        }
        #${OVERLAY_ID} .__sr-close {
          background: transparent; border: 1px solid ${border}; color: ${fg};
          border-radius: 6px; padding: 4px 10px; cursor: pointer; font-size: 13px;
        }
        #${OVERLAY_ID} h1.__sr-title {
          font-size: 32px; line-height: 1.24; margin: 0 0 24px; font-weight: 700;
          letter-spacing: -0.015em;
        }
        #${OVERLAY_ID} h2, #${OVERLAY_ID} h3 { margin: 1.6em 0 0.6em; line-height: 1.3; }
        #${OVERLAY_ID} p { margin: 0 0 1.2em; }
        #${OVERLAY_ID} a { color: ${linkColor}; text-decoration: underline; text-underline-offset: 2px; }
        #${OVERLAY_ID} img { height: auto; border-radius: 6px; margin: 16px 0; }
        #${OVERLAY_ID} pre, #${OVERLAY_ID} code {
          background: ${codeBg}; border-radius: 4px; font-family: ui-monospace, monospace; font-size: 0.9em;
        }
        #${OVERLAY_ID} pre { padding: 14px 16px; overflow-x: auto; }
        #${OVERLAY_ID} blockquote {
          margin: 1.4em 0; padding-left: 18px; border-left: 3px solid ${border}; color: ${muted};
        }
      `;
      overlay.appendChild(style);

      const wrap = document.createElement('div');
      wrap.className = '__sr-wrap';

      const bar = document.createElement('div');
      bar.className = '__sr-bar';
      const hostLabel = document.createElement('span');
      hostLabel.textContent = location.hostname || 'Reader View';
      const closeBtn = document.createElement('button');
      closeBtn.className = '__sr-close';
      closeBtn.textContent = 'Close Reader (Esc)';
      closeBtn.onclick = function() { window.__searchToggleReader(isDark); };
      bar.appendChild(hostLabel);
      bar.appendChild(closeBtn);
      wrap.appendChild(bar);

      if (document.title) {
        const h1 = document.createElement('h1');
        h1.className = '__sr-title';
        h1.textContent = document.title;
        wrap.appendChild(h1);
      }

      const body = document.createElement('div');
      while (clone.firstChild) {
        body.appendChild(clone.firstChild);
      }
      wrap.appendChild(body);
      overlay.appendChild(wrap);
      document.body.appendChild(overlay);

      window.__searchReaderEscHandler = function(e) {
        if (e.key === 'Escape') {
          e.preventDefault();
          window.__searchToggleReader(isDark);
        }
      };
      document.addEventListener('keydown', window.__searchReaderEscHandler, true);
      return true;
    };
  }
  return window.__searchToggleReader;
})();"#;