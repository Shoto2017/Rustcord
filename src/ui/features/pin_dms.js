(function() {
  if (window.__rcPinDmsInit) return;
  window.__rcPinDmsInit = true;

  const SECTION_ID = 'rustcord-pinned-dms';
  const HOVER_PIN_ID = 'rc-dm-hover-pin';
  const SNOWFLAKE_RE = /^\d{15,22}$/;
  let pinned = (Array.isArray(window.__rustcordPinnedDms) ? window.__rustcordPinnedDms : [])
    .filter((p) => p && typeof p.id === 'string' && SNOWFLAKE_RE.test(p.id))
    .map((p) => ({ id: p.id, name: String(p.name || ''), avatar: String(p.avatar || '') }));
  let metaSaveTimer = null;

  function savePinned() {
    window.__rustcordPinnedDms = pinned.slice();
    if (window.__rcCore) {
      window.__rcCore.postIpc({ cmd: 'save_pinned_dms', pinned_dms: pinned });
    }
  }

  function scheduleMetaSave() {
    if (metaSaveTimer) return;
    metaSaveTimer = setTimeout(() => {
      metaSaveTimer = null;
      savePinned();
    }, 1500);
  }

  window.__rustcordSetPinnedDms = function(list) {
    if (Array.isArray(list)) {
      pinned = list
        .filter((p) => p && typeof p.id === 'string' && SNOWFLAKE_RE.test(p.id))
        .map((p) => ({ id: p.id, name: String(p.name || ''), avatar: String(p.avatar || '') }));
      window.__rustcordPinnedDms = pinned.slice();
      renderPinnedSection(true);
    }
  };

  function isPinned(id) {
    return pinned.some((p) => p.id === id);
  }

  function extractDmInfoFromLink(a) {
    if (!a) return null;
    const href = a.getAttribute('href') || '';
    const m = href.match(/^\/channels\/@me\/(\d{15,22})/);
    if (!m) return null;
    const id = m[1];

    const nameEl = a.querySelector('[class*="name_"]') || a.querySelector('[class*="overflow_"]');
    let name = nameEl ? (nameEl.textContent || '').trim() : '';
    if (!name) name = (a.getAttribute('aria-label') || '').split(',')[0].trim();
    if (!name) name = 'Чат #' + id.slice(-4);

    const imgEl = a.querySelector('img[src]');
    const avatar = imgEl ? (imgEl.getAttribute('src') || '') : '';
    return { id, name, avatar };
  }

  function togglePin(info) {
    if (!info || !info.id) return;
    const idx = pinned.findIndex((p) => p.id === info.id);
    if (idx >= 0) {
      pinned.splice(idx, 1);
      savePinned();
      renderPinnedSection(true);
      if (window.__rcCore) window.__rcCore.toast('📌 Откреплено: ' + info.name);
    } else {
      pinned.unshift({ id: info.id, name: info.name, avatar: info.avatar || '' });
      if (pinned.length > 25) pinned.length = 25;
      savePinned();
      renderPinnedSection(true);
      if (window.__rcCore) window.__rcCore.toast('📌 Закреплено вверху ЛС: ' + info.name);
    }
  }

  function getUnreadBadgeCount(channelId) {
    try {
      const store = window.__rcCore && window.__rcCore.ReadStateStore();
      if (!store) return 0;
      const mentions = typeof store.getMentionCount === 'function' ? store.getMentionCount(channelId) : 0;
      if (mentions > 0) return mentions;
      if (typeof store.hasUnread === 'function' && store.hasUnread(channelId)) return -1;
    } catch (_) {}
    return 0;
  }

  let lastRenderSig = '';

  function renderPinnedSection(force) {
    if (document.hidden && !force) return;
    if (!(window.location.pathname || '').startsWith('/channels/@me')) return;
    const nav = (cachedPrivateNav && cachedPrivateNav.isConnected)
      ? cachedPrivateNav
      : document.querySelector('nav[class*="privateChannels_"]');
    if (!nav) return;
    cachedPrivateNav = nav;

    if (window.__rustcordFeatures && window.__rustcordFeatures.pin_dms === false) {
      const old = document.getElementById(SECTION_ID);
      if (old) old.remove();
      lastRenderSig = '';
      return;
    }

    if (pinned.length === 0) {
      const old = document.getElementById(SECTION_ID);
      if (old) old.remove();
      lastRenderSig = '';
      return;
    }

    // Refresh avatars/names opportunistically from visible DOM links & persist changes
    let metaChanged = false;
    for (let i = 0; i < pinned.length; i++) {
      if (!SNOWFLAKE_RE.test(pinned[i].id)) continue;
      const link = nav.querySelector(`a[href="/channels/@me/${pinned[i].id}"]`);
      if (link) {
        const fresh = extractDmInfoFromLink(link);
        if (fresh && (fresh.name !== pinned[i].name || (fresh.avatar && fresh.avatar !== pinned[i].avatar))) {
          pinned[i].name = fresh.name;
          if (fresh.avatar) pinned[i].avatar = fresh.avatar;
          metaChanged = true;
        }
      }
    }
    if (metaChanged) scheduleMetaSave();

    const activePath = window.location.pathname || '';
    const badges = pinned.map((p) => getUnreadBadgeCount(p.id));
    const sig = activePath + '|' + pinned.map((p, idx) => `${p.id}:${p.name}:${p.avatar}:${badges[idx]}`).join(',');
    const existing = document.getElementById(SECTION_ID);
    if (!force && existing && existing.isConnected && sig === lastRenderSig) return;
    lastRenderSig = sig;

    const scroller = nav.querySelector('[class*="scroller_"]') || nav;
    let section = existing;
    if (!section) {
      section = document.createElement('div');
      section.id = SECTION_ID;
      section.className = 'rc-pinned-dms';
      if (scroller.firstChild) {
        scroller.insertBefore(section, scroller.firstChild);
      } else {
        scroller.appendChild(section);
      }
    }

    section.textContent = '';

    const header = document.createElement('div');
    header.className = 'rc-pinned-header';
    header.textContent = `📌 ЗАКРЕПЛЁННЫЕ ЛС — ${pinned.length}`;
    section.appendChild(header);

    const frag = document.createDocumentFragment();
    for (let i = 0; i < pinned.length; i++) {
      const item = pinned[i];
      const badge = badges[i];
      const targetPath = '/channels/@me/' + item.id;
      const isActive = activePath === targetPath;

      const row = document.createElement('div');
      row.className = 'rc-pinned-item' + (isActive ? ' active' : '');
      row.title = item.name;
      row.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        if (window.__rcCore) window.__rcCore.navigateTo(targetPath);
        setTimeout(() => renderPinnedSection(true), 120);
      });

      const makePlaceholder = () => {
        const ph = document.createElement('span');
        ph.className = 'rc-pinned-ava rc-pinned-ava-ph';
        ph.textContent = (item.name || '?').slice(0, 1).toUpperCase();
        return ph;
      };

      if (item.avatar) {
        const img = document.createElement('img');
        img.className = 'rc-pinned-ava';
        img.src = item.avatar;
        img.alt = '';
        img.decoding = 'async';
        img.addEventListener('error', () => {
          if (img.parentNode) img.replaceWith(makePlaceholder());
        }, { once: true });
        row.appendChild(img);
      } else {
        row.appendChild(makePlaceholder());
      }

      const nameEl = document.createElement('span');
      nameEl.className = 'rc-pinned-name';
      nameEl.textContent = item.name;
      row.appendChild(nameEl);

      if (badge > 0) {
        const b = document.createElement('span');
        b.className = 'rc-pinned-badge';
        b.textContent = badge > 99 ? '99+' : String(badge);
        row.appendChild(b);
      } else if (badge === -1) {
        const dot = document.createElement('span');
        dot.className = 'rc-pinned-dot';
        row.appendChild(dot);
      }

      const unpin = document.createElement('button');
      unpin.type = 'button';
      unpin.className = 'rc-pinned-unpin';
      unpin.title = 'Открепить ЛС';
      unpin.textContent = '✕';
      unpin.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        togglePin(item);
      });
      row.appendChild(unpin);

      frag.appendChild(row);
    }
    section.appendChild(frag);
  }

  // Single reusable fixed-position hover pin button on document.body (ZERO Discord DOM/style mutations!)
  let hoverPinBtn = null;
  let hoveredDmInfo = null;
  let hidePinTimer = null;
  let cachedPrivateNav = null;

  function hideHoverPin() {
    if (hoverPinBtn) hoverPinBtn.style.display = 'none';
    hoveredDmInfo = null;
  }

  function ensureHoverPinBtn() {
    if (hoverPinBtn && hoverPinBtn.isConnected) return hoverPinBtn;
    hoverPinBtn = document.createElement('button');
    hoverPinBtn.type = 'button';
    hoverPinBtn.id = HOVER_PIN_ID;
    hoverPinBtn.className = 'rc-dm-pin-btn';
    hoverPinBtn.style.display = 'none';
    hoverPinBtn.addEventListener('mouseenter', () => {
      if (hidePinTimer) { clearTimeout(hidePinTimer); hidePinTimer = null; }
    });
    hoverPinBtn.addEventListener('mouseleave', () => {
      hidePinTimer = setTimeout(hideHoverPin, 160);
    });
    hoverPinBtn.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (hoveredDmInfo) {
        togglePin(hoveredDmInfo);
        hoverPinBtn.classList.toggle('pinned', isPinned(hoveredDmInfo.id));
      }
    });
    (document.body || document.documentElement).appendChild(hoverPinBtn);
    return hoverPinBtn;
  }

  document.addEventListener('mouseover', (e) => {
    if (window.__rustcordFeatures && window.__rustcordFeatures.pin_dms === false) {
      hideHoverPin();
      return;
    }
    if (window.__rustcordSettingsOpen) {
      hideHoverPin();
      return;
    }
    if (!(window.location.pathname || '').startsWith('/channels/@me')) {
      if (hoverPinBtn && hoverPinBtn.style.display !== 'none') hideHoverPin();
      return;
    }
    const target = e.target;
    if (!target || target.id === HOVER_PIN_ID) return;

    // Fast O(1) containment check against cached privateChannels nav before running closest()
    let nav = cachedPrivateNav && cachedPrivateNav.isConnected ? cachedPrivateNav : null;
    if (nav && !nav.contains(target)) {
      if (hoverPinBtn && hoverPinBtn.style.display !== 'none' && !hidePinTimer) {
        hidePinTimer = setTimeout(hideHoverPin, 160);
      }
      return;
    }
    if (!nav) {
      nav = target.closest ? target.closest('nav[class*="privateChannels_"]') : null;
      if (nav) cachedPrivateNav = nav;
    }
    if (!nav) {
      if (hoverPinBtn && hoverPinBtn.style.display !== 'none' && !hidePinTimer) {
        hidePinTimer = setTimeout(hideHoverPin, 160);
      }
      return;
    }
    const link = target.closest ? target.closest('a[href^="/channels/@me/"]') : null;
    if (!link) return;
    const info = extractDmInfoFromLink(link);
    if (!info) return;

    if (hidePinTimer) { clearTimeout(hidePinTimer); hidePinTimer = null; }
    hoveredDmInfo = info;
    const btn = ensureHoverPinBtn();
    const pinnedNow = isPinned(info.id);
    btn.textContent = '📌';
    btn.classList.toggle('pinned', pinnedNow);
    btn.title = pinnedNow ? 'Открепить ЛС' : 'Закрепить ЛС наверху';

    const rect = link.getBoundingClientRect();
    btn.style.top = Math.round(rect.top + rect.height / 2 - 11) + 'px';
    btn.style.left = Math.round(rect.right - 46) + 'px';
    btn.style.display = 'inline-flex';
  }, { passive: true });

  document.addEventListener('scroll', hideHoverPin, true);

  window.__rcSyncPinDms = function() {
    if (window.__rustcordFeatures && window.__rustcordFeatures.pin_dms === false) {
      hideHoverPin();
    }
    renderPinnedSection(true);
  };

  setInterval(() => renderPinnedSection(false), 2000);
})();
