(function() {
  if (window.__rcCore) return;

  function postIpc(msg) {
    try {
      const payload = typeof msg === 'string' ? msg : JSON.stringify(msg);
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(payload);
        return true;
      }
      if (window.chrome && window.chrome.webview && typeof window.chrome.webview.postMessage === 'function') {
        window.chrome.webview.postMessage(payload);
        return true;
      }
    } catch (_) {}
    return false;
  }

  function toast(msg) {
    if (window.__rustcordToast) window.__rustcordToast(msg);
  }

  let wpRequire = null;
  function getWpCache() {
    try {
      if (!wpRequire && Array.isArray(window.webpackChunkdiscord_app)) {
        const arr = window.webpackChunkdiscord_app;
        const beforeLen = arr.length;
        const sym = Symbol('rc_wp');
        arr.push([
          [sym],
          {},
          (r) => { wpRequire = r; },
        ]);
        if (arr.length > beforeLen) {
          arr.pop();
        }
      }
      return wpRequire && wpRequire.c ? wpRequire.c : null;
    } catch (_) {
      return null;
    }
  }

  const MATCHERS = [
    ['FluxDispatcher', (m) => typeof m.dispatch === 'function' && typeof m.subscribe === 'function' && (m._subscriptions || m._actionHandlers || m._interceptors)],
    ['RestAPI', (m) => typeof m.get === 'function' && typeof m.post === 'function' && typeof m.patch === 'function' && typeof m.del === 'function' && typeof m.put === 'function'],
    ['ReadStateStore', (m) => typeof m.hasUnread === 'function' && typeof m.lastMessageId === 'function' && typeof m.getMentionCount === 'function'],
    ['ChannelStore', (m) => typeof m.getChannel === 'function' && typeof m.getDMFromUserId === 'function'],
    ['GuildStore', (m) => typeof m.getGuild === 'function' && typeof m.getGuilds === 'function'],
    ['UserStore', (m) => typeof m.getUser === 'function' && typeof m.getCurrentUser === 'function'],
    ['RelationshipStore', (m) => typeof m.getRelationships === 'function' && typeof m.isFriend === 'function'],
    ['UserProfileStore', (m) => typeof m.getUserProfile === 'function'],
    ['Router', (m) => typeof m.transitionTo === 'function' && typeof m.replaceWith === 'function'],
  ];

  const storeCache = Object.create(null);
  let foundCount = 0;
  let lastScanMs = 0;

  function testCandidate(val, remaining) {
    if (!val || (typeof val !== 'object' && typeof val !== 'function')) return;
    for (let k = remaining.length - 1; k >= 0; k--) {
      const [name, pred] = remaining[k];
      try {
        if (pred(val)) {
          storeCache[name] = val;
          foundCount++;
          remaining.splice(k, 1);
        }
      } catch (_) {}
    }
  }

  // Single-pass index of all required Discord stores (avoids 10x repeated scans over ~20k modules!)
  function indexStores(force) {
    if (foundCount >= MATCHERS.length) return;
    const now = Date.now();
    if (!force && now - lastScanMs < 4000) return;
    const cache = getWpCache();
    if (!cache) return;
    lastScanMs = now;

    const remaining = [];
    for (let i = 0; i < MATCHERS.length; i++) {
      if (!storeCache[MATCHERS[i][0]]) remaining.push(MATCHERS[i]);
    }
    if (remaining.length === 0) return;

    const ids = Object.keys(cache);
    for (let i = 0; i < ids.length && remaining.length > 0; i++) {
      const mod = cache[ids[i]];
      if (!mod || !mod.exports) continue;
      const exp = mod.exports;
      testCandidate(exp, remaining);
      if (remaining.length === 0) break;
      if (exp.default) testCandidate(exp.default, remaining);
      if (remaining.length === 0) break;
      if (exp.Z) testCandidate(exp.Z, remaining);
      if (remaining.length === 0) break;
      if (exp.ZP) testCandidate(exp.ZP, remaining);
      if (remaining.length === 0) break;
      if (typeof exp === 'object') {
        const subKeys = Object.keys(exp);
        if (subKeys.length <= 16) {
          for (let j = 0; j < subKeys.length && remaining.length > 0; j++) {
            testCandidate(exp[subKeys[j]], remaining);
          }
        }
      }
    }
  }

  function getStore(name) {
    if (storeCache[name]) return storeCache[name];
    indexStores(false);
    return storeCache[name] || null;
  }

  function getReactFiber(el) {
    if (!el) return null;
    const keys = Object.keys(el);
    for (let i = 0; i < keys.length; i++) {
      if (keys[i].startsWith('__reactFiber$') || keys[i].startsWith('__reactInternalInstance$')) {
        return el[keys[i]];
      }
    }
    return null;
  }

  // Warm up single-pass store index lazily during idle time after Discord boots
  function warmIndex() {
    if (typeof window.requestIdleCallback === 'function') {
      window.requestIdleCallback(() => indexStores(true), { timeout: 2500 });
    } else {
      setTimeout(() => indexStores(true), 1200);
    }
  }
  if (document.readyState === 'complete') {
    setTimeout(warmIndex, 1000);
  } else {
    window.addEventListener('load', () => setTimeout(warmIndex, 1000), { once: true });
  }

  window.__rcCore = {
    postIpc,
    toast,
    getReactFiber,
    FluxDispatcher: () => getStore('FluxDispatcher'),
    RestAPI: () => getStore('RestAPI'),
    ReadStateStore: () => getStore('ReadStateStore'),
    ChannelStore: () => getStore('ChannelStore'),
    GuildStore: () => getStore('GuildStore'),
    UserStore: () => getStore('UserStore'),
    RelationshipStore: () => getStore('RelationshipStore'),
    UserProfileStore: () => getStore('UserProfileStore'),
    Router: () => getStore('Router'),
    navigateTo(path) {
      const router = getStore('Router');
      if (router && typeof router.transitionTo === 'function') {
        try { router.transitionTo(path); return true; } catch (_) {}
      }
      try {
        window.history.pushState(null, '', path);
        window.dispatchEvent(new PopStateEvent('popstate'));
        return true;
      } catch (_) {
        return false;
      }
    },
  };
})();
