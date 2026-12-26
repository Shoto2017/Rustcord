(function() {
  if (window.__rcProfileActionsInit) return;
  window.__rcProfileActionsInit = true;

  const BAR_CLASS = 'rc-profile-actions';
  const LIGHTBOX_ID = 'rc-hd-lightbox';

  function isEnabled() {
    return !(window.__rustcordFeatures && window.__rustcordFeatures.profile_actions === false);
  }

  function upgradeCdnToHd(url) {
    if (!url || typeof url !== 'string') return '';
    let clean = url.replace(/^url\(["']?/, '').replace(/["']?\)$/, '').split('?')[0];
    if (!clean.startsWith('http')) return '';
    if (clean.includes('/a_')) {
      clean = clean.replace(/\.(webp|png|jpe?g)$/i, '.gif');
    } else {
      clean = clean.replace(/\.webp$/i, '.png');
    }
    return clean + '?size=4096';
  }

  function buildAvatarUrl(userId, hash) {
    if (!userId || !hash) return '';
    const ext = hash.startsWith('a_') ? 'gif' : 'png';
    return `https://cdn.discordapp.com/avatars/${userId}/${hash}.${ext}?size=4096`;
  }

  function buildBannerUrl(userId, hash) {
    if (!userId || !hash) return '';
    const ext = hash.startsWith('a_') ? 'gif' : 'png';
    return `https://cdn.discordapp.com/banners/${userId}/${hash}.${ext}?size=4096`;
  }

  function findLargeAvatarImg(root) {
    const imgs = root.querySelectorAll('img[src]');
    let best = null;
    let bestW = 0;
    for (let i = 0; i < imgs.length; i++) {
      const img = imgs[i];
      const src = img.getAttribute('src') || '';
      if (
        !src.includes('cdn.discordapp.com/avatars/') &&
        !src.includes('cdn.discordapp.com/embed/avatars/') &&
        !(src.includes('cdn.discordapp.com/guilds/') && src.includes('/avatars/'))
      ) {
        continue;
      }
      const rect = img.getBoundingClientRect();
      const w = Math.max(rect.width, img.clientWidth || 0);
      if (w >= 48 && w > bestW) {
        best = img;
        bestW = w;
      }
    }
    return best;
  }

  function walkFiberForUser(startEl, maxDepth) {
    const core = window.__rcCore;
    let fiber = core && core.getReactFiber(startEl);
    let userId = '';
    let avatarUrl = '';
    let bannerUrl = '';
    let steps = 0;

    while (fiber && steps < maxDepth) {
      const props = fiber.memoizedProps || fiber.pendingProps;
      if (props) {
        const u = props.user || (props.displayProfile && props.displayProfile.user);
        if (u && u.id) {
          if (!userId) userId = String(u.id);
          if (!avatarUrl && u.avatar) avatarUrl = buildAvatarUrl(u.id, u.avatar);
          if (!bannerUrl && u.banner) bannerUrl = buildBannerUrl(u.id, u.banner);
        }
        const dp = props.displayProfile;
        if (dp) {
          const uid = dp.userId || userId;
          if (!userId && uid) userId = String(uid);
          if (!bannerUrl && dp.banner && uid) bannerUrl = buildBannerUrl(uid, dp.banner);
        }
        if (!userId && typeof props.userId === 'string' && /^\d{15,22}$/.test(props.userId)) {
          userId = props.userId;
        }
      }
      if (userId && avatarUrl && bannerUrl) break;
      fiber = fiber.return;
      steps++;
    }
    return { userId, avatarUrl, bannerUrl };
  }

  function extractProfileData(card, avatarImg) {
    let userId = '';
    let avatarUrl = '';
    let bannerUrl = '';

    // 1. Walk React Fiber starting from the avatar <img> (most accurate across Visual Refresh)
    if (avatarImg) {
      const f1 = walkFiberForUser(avatarImg, 28);
      userId = f1.userId;
      avatarUrl = f1.avatarUrl;
      bannerUrl = f1.bannerUrl;
    }

    // 2. Also walk React Fiber from the card itself if anything is still missing
    if (!userId || !bannerUrl) {
      const f2 = walkFiberForUser(card, 16);
      if (!userId && f2.userId) userId = f2.userId;
      if (!avatarUrl && f2.avatarUrl) avatarUrl = f2.avatarUrl;
      if (!bannerUrl && f2.bannerUrl) bannerUrl = f2.bannerUrl;
    }

    // 3. Extract from avatar <img> src directly
    if (avatarImg) {
      const src = avatarImg.getAttribute('src') || '';
      if (!avatarUrl && src) avatarUrl = upgradeCdnToHd(src);
      if (!userId) {
        const m = src.match(/\/(?:avatars|users)\/(\d{15,22})\//);
        if (m) userId = m[1];
      }
    }

    // 4. Check banner elements (both inline style and computed background-image)
    if (!bannerUrl) {
      const bannerCandidates = card.querySelectorAll('[class*="banner"], [style*="banners/"], img[src*="/banners/"]');
      for (let i = 0; i < bannerCandidates.length; i++) {
        const el = bannerCandidates[i];
        if (el.tagName === 'IMG') {
          const src = el.getAttribute('src') || '';
          if (src.includes('/banners/')) {
            bannerUrl = upgradeCdnToHd(src);
            if (!userId) {
              const m = src.match(/\/banners\/(\d{15,22})\//);
              if (m) userId = m[1];
            }
            break;
          }
        } else {
          const bg = el.style.backgroundImage || window.getComputedStyle(el).backgroundImage || '';
          const m = bg.match(/https:\/\/cdn\.discordapp\.com\/banners\/(\d{15,22})\/[^"')\s]+/);
          if (m) {
            bannerUrl = upgradeCdnToHd(m[0]);
            if (!userId) userId = m[1];
            break;
          }
        }
      }
    }

    // 5. Fallback to Discord Flux stores using resolved userId
    const core = window.__rcCore;
    if (userId && core) {
      try {
        const UserStore = core.UserStore();
        const u = UserStore && UserStore.getUser(userId);
        if (u) {
          if (!avatarUrl && u.avatar) avatarUrl = buildAvatarUrl(userId, u.avatar);
          if (!bannerUrl && u.banner) bannerUrl = buildBannerUrl(userId, u.banner);
        }
        if (!bannerUrl) {
          const ProfileStore = core.UserProfileStore();
          const prof = ProfileStore && ProfileStore.getUserProfile(userId);
          if (prof && prof.banner) bannerUrl = buildBannerUrl(userId, prof.banner);
        }
      } catch (_) {}
    }

    return { userId, avatarUrl, bannerUrl };
  }

  function copyText(text, toastMsg) {
    const done = () => {
      if (window.__rcCore) window.__rcCore.toast(toastMsg);
    };
    if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
      navigator.clipboard.writeText(text).then(done).catch(() => {
        fallbackCopy(text);
        done();
      });
    } else {
      fallbackCopy(text);
      done();
    }
  }

  function fallbackCopy(text) {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.style.cssText = 'position:fixed;left:-9999px;top:-9999px;';
    document.body.appendChild(ta);
    ta.select();
    try { document.execCommand('copy'); } catch (_) {}
    ta.remove();
  }

  function openHdLightbox(title, url) {
    const prev = document.getElementById(LIGHTBOX_ID);
    if (prev) prev.remove();

    const backdrop = document.createElement('div');
    backdrop.id = LIGHTBOX_ID;
    backdrop.className = 'rc-hd-backdrop';

    const close = () => {
      const img = backdrop.querySelector('img');
      if (img) img.src = '';
      backdrop.remove();
    };

    backdrop.addEventListener('mousedown', (e) => {
      if (e.target === backdrop) {
        e.preventDefault();
        e.stopPropagation();
        close();
      }
    });

    const box = document.createElement('div');
    box.className = 'rc-hd-box';

    const head = document.createElement('div');
    head.className = 'rc-hd-head';
    const ttl = document.createElement('span');
    ttl.textContent = title;
    const closeBtn = document.createElement('button');
    closeBtn.type = 'button';
    closeBtn.className = 'rc-hd-close';
    closeBtn.textContent = '✕';
    closeBtn.addEventListener('click', close);
    head.appendChild(ttl);
    head.appendChild(closeBtn);

    const img = document.createElement('img');
    img.className = 'rc-hd-img';
    img.src = url;
    img.alt = title;

    const actions = document.createElement('div');
    actions.className = 'rc-hd-actions';

    const openExt = document.createElement('button');
    openExt.type = 'button';
    openExt.className = 'rc-hd-btn primary';
    openExt.textContent = '🌐 Открыть в браузере';
    openExt.addEventListener('click', () => {
      if (window.__rcCore) window.__rcCore.postIpc('open_url:' + url);
    });

    const copyUrl = document.createElement('button');
    copyUrl.type = 'button';
    copyUrl.className = 'rc-hd-btn';
    copyUrl.textContent = '📋 Копировать ссылку';
    copyUrl.addEventListener('click', () => copyText(url, '📋 HD-ссылка скопирована'));

    actions.appendChild(openExt);
    actions.appendChild(copyUrl);

    box.appendChild(head);
    box.appendChild(img);
    box.appendChild(actions);
    backdrop.appendChild(box);
    (document.body || document.documentElement).appendChild(backdrop);
  }

  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      const lb = document.getElementById(LIGHTBOX_ID);
      if (lb) {
        e.preventDefault();
        e.stopPropagation();
        const img = lb.querySelector('img');
        if (img) img.src = '';
        lb.remove();
      }
    }
  }, true);

  function decorateProfileCard(card) {
    if (!card || card.id === 'rustcord-settings-host' || card.id === LIGHTBOX_ID) return;
    const avatarImg = findLargeAvatarImg(card);
    if (!avatarImg) return;

    const data = extractProfileData(card, avatarImg);
    if (!data.userId && !data.avatarUrl && !data.bannerUrl) return;

    const sig = `${data.userId}|${data.avatarUrl}|${data.bannerUrl}`;
    const existing = card.querySelector(':scope > .' + BAR_CLASS) || card.querySelector('.' + BAR_CLASS);
    if (existing) {
      if (existing.dataset.rcSig === sig) return;
      existing.remove();
    }

    const bar = document.createElement('div');
    bar.className = BAR_CLASS;
    bar.dataset.rcSig = sig;
    bar.addEventListener('mousedown', (e) => e.stopPropagation());

    if (data.avatarUrl) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'rc-pa-btn';
      b.title = 'Открыть аватарку в HD (4096px)';
      b.textContent = '🖼 Аватар HD';
      b.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        openHdLightbox('Аватарка HD', data.avatarUrl);
      });
      bar.appendChild(b);
    }

    if (data.bannerUrl) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'rc-pa-btn';
      b.title = 'Открыть баннер профиля в HD';
      b.textContent = '🎨 Баннер HD';
      b.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        openHdLightbox('Баннер профиля HD', data.bannerUrl);
      });
      bar.appendChild(b);
    }

    if (data.userId) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'rc-pa-btn';
      b.title = 'Скопировать Discord ID: ' + data.userId;
      b.textContent = '📋 ID';
      b.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        copyText(data.userId, '📋 ID скопирован: ' + data.userId);
      });
      bar.appendChild(b);
    }

    // Mount as a non-intrusive overlay at the top-left of the profile card (over banner area)
    const host =
      card.querySelector('[class*="outer_"]') ||
      card.querySelector('[class*="inner_"]') ||
      card;
    const cs = window.getComputedStyle(host);
    if (cs.position === 'static') {
      host.style.position = 'relative';
    }
    host.appendChild(bar);
  }

  function scanProfiles() {
    if (document.hidden) return;
    if (!isEnabled()) {
      document.querySelectorAll('.' + BAR_CLASS).forEach((el) => el.remove());
      return;
    }

    const candidates = new Set();

    // 1. Known profile classes (both Visual Refresh & classic Discord)
    document
      .querySelectorAll(
        '.user-profile-popout, .user-profile-modal, .user-profile-modal-v2, .user-profile-sidebar, [class*="userPopout"], [class*="userProfile"], aside[class*="profilePanel"]'
      )
      .forEach((el) => candidates.add(el));

    // 2. Universal fallback: any open [role="dialog"] or <aside> containing a large user avatar (>= 48px)
    document.querySelectorAll('[role="dialog"], aside').forEach((el) => {
      if (el.id === 'rustcord-settings-host' || el.id === LIGHTBOX_ID) return;
      if (el.querySelector('[class*="emojiPicker"]')) return;
      // Avoid duplicating if a child/parent is already selected
      for (const existing of candidates) {
        if (existing.contains(el) || el.contains(existing)) return;
      }
      if (findLargeAvatarImg(el)) {
        candidates.add(el);
      }
    });

    candidates.forEach((card) => decorateProfileCard(card));
  }

  let scanDebounceTimer = null;
  function scheduleScan() {
    if (scanDebounceTimer || document.hidden || !isEnabled()) return;
    scanDebounceTimer = setTimeout(() => {
      scanDebounceTimer = null;
      if (!document.hidden && isEnabled()) {
        requestAnimationFrame(scanProfiles);
      }
    }, 60);
  }

  function isLikelyProfileMutation(node) {
    if (!node || node.nodeType !== 1) return false;
    const cls = typeof node.className === 'string' ? node.className : '';
    if (cls.includes('tooltip') || cls.includes('menu_') || cls.includes('rc-')) return false;
    if (
      node.getAttribute('role') === 'dialog' ||
      node.tagName === 'ASIDE' ||
      cls.includes('userPopout') ||
      cls.includes('userProfile') ||
      cls.includes('popout') ||
      cls.includes('modal') ||
      cls.includes('layer_')
    ) {
      return true;
    }
    return !!(node.querySelector && node.querySelector('[role="dialog"], [class*="userPopout"], [class*="userProfile"], img[src*="/avatars/"]'));
  }

  // Event-driven MutationObserver on Discord's popout/modal layer containers (ignores tooltips & menus)
  const observedContainers = new WeakSet();
  function attachLayerObservers() {
    if (document.hidden || !isEnabled()) return;
    const layers = document.querySelectorAll('[class*="layerContainer_"]');
    for (let i = 0; i < layers.length; i++) {
      const el = layers[i];
      if (observedContainers.has(el)) continue;
      observedContainers.add(el);
      const mo = new MutationObserver((mutations) => {
        if (!isEnabled()) return;
        for (let j = 0; j < mutations.length; j++) {
          const added = mutations[j].addedNodes;
          if (!added || added.length === 0) continue;
          for (let k = 0; k < added.length; k++) {
            if (isLikelyProfileMutation(added[k])) {
              scheduleScan();
              return;
            }
          }
        }
      });
      mo.observe(el, { childList: true, subtree: true });
    }
  }

  window.__rcSyncProfileActions = function() {
    if (!isEnabled()) {
      document.querySelectorAll('.' + BAR_CLASS).forEach((el) => el.remove());
      return;
    }
    attachLayerObservers();
    scanProfiles();
  };

  setInterval(() => {
    if (document.hidden) return;
    if (!isEnabled()) {
      if (document.querySelector('.' + BAR_CLASS)) {
        document.querySelectorAll('.' + BAR_CLASS).forEach((el) => el.remove());
      }
      return;
    }
    attachLayerObservers();
    // Lightweight refresh only when a DM right-hand profile sidebar is mounted
    if (document.querySelector('aside[class*="profilePanel"], .user-profile-sidebar')) {
      scanProfiles();
    }
  }, 2000);
  setTimeout(() => { attachLayerObservers(); scanProfiles(); }, 1500);
})();
