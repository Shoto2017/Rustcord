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

  // Document-start Webpack/Rspack chunk interception (captures wpRequire + all executed modules
  // even when Rspack/Webpack 5 tree-shakes wpRequire.c away!)
  let wpRequire = null;
  const capturedModules = Object.create(null);

  function wrapChunk(chunk) {
    if (!Array.isArray(chunk)) return;
    const mods = chunk[1];
    if (!mods || typeof mods !== 'object') return;
    if (Object.prototype.hasOwnProperty.call(mods, '__rcWrapped')) return;
    try {
      Object.defineProperty(mods, '__rcWrapped', { value: true, enumerable: false });
    } catch (_) {
      return;
    }
    const keys = Object.keys(mods);
    for (let i = 0; i < keys.length; i++) {
      const id = keys[i];
      const orig = mods[id];
      if (typeof orig !== 'function') continue;
      mods[id] = function(mod, exp, req) {
        if (!wpRequire && typeof req === 'function') wpRequire = req;
        if (mod && typeof mod === 'object') capturedModules[id] = mod;
        return orig.apply(this, arguments);
      };
    }
  }

  function makeWrappedPush(targetFn) {
    return function rcChunkPush(chunk) {
      try { wrapChunk(chunk); } catch (_) {}
      return targetFn.apply(this, arguments);
    };
  }

  function hookChunkArray(arr) {
    if (!arr || typeof arr !== 'object') return;
    if (Object.prototype.hasOwnProperty.call(arr, '__rcHooked')) return;
    try {
      Object.defineProperty(arr, '__rcHooked', { value: true, enumerable: false });
    } catch (_) {
      return;
    }

    if (Array.isArray(arr)) {
      for (let i = 0; i < arr.length; i++) {
        try { wrapChunk(arr[i]); } catch (_) {}
      }
    }

    try {
      const initialPush = typeof arr.push === 'function' ? arr.push : Array.prototype.push;
      let activePush = makeWrappedPush(initialPush);
      Object.defineProperty(arr, 'push', {
        configurable: true,
        enumerable: false,
        get() { return activePush; },
        set(fn) {
          if (typeof fn === 'function') {
            activePush = makeWrappedPush(fn);
          }
        },
      });
    } catch (_) {}
  }

  // Install property trap on window.webpackChunkdiscord_app at document_start
  try {
    let chunkArr = window.webpackChunkdiscord_app;
    if (chunkArr) hookChunkArray(chunkArr);
    Object.defineProperty(window, 'webpackChunkdiscord_app', {
      configurable: true,
      enumerable: true,
      get() { return chunkArr; },
      set(val) {
        chunkArr = val;
        if (val) hookChunkArray(val);
      },
    });
  } catch (_) {}

  function tryExtractWpRequire(arr, chunkId) {
    const beforeLen = Array.isArray(arr) ? arr.length : -1;
    const modId = '__rc_m_' + Math.floor(Math.random() * 1e9);
    try {
      arr.push([
        [chunkId],
        {
          [modId]: (m, e, r) => {
            if (!wpRequire && typeof r === 'function') wpRequire = r;
          },
        },
        (r) => {
          if (!wpRequire && typeof r === 'function') wpRequire = r;
        },
      ]);
      if (beforeLen >= 0 && arr.length > beforeLen) {
        arr.pop();
      }
    } catch (_) {
      if (beforeLen >= 0 && arr.length > beforeLen) {
        try { arr.pop(); } catch (__) {}
      }
    }
  }

  function findChunkGlobals() {
    const out = [];
    if (window.webpackChunkdiscord_app) out.push(window.webpackChunkdiscord_app);
    try {
      const keys = Object.keys(window);
      for (let i = 0; i < keys.length; i++) {
        const k = keys[i];
        if (k === 'webpackChunkdiscord_app') continue;
        if (/^(webpack|rspack)Chunk/i.test(k)) {
          const val = window[k];
          if (val && typeof val.push === 'function') out.push(val);
        }
      }
    } catch (_) {}
    return out;
  }

  function ensureWpRequire() {
    if (wpRequire) return wpRequire;
    const globals = findChunkGlobals();
    for (let i = 0; i < globals.length && !wpRequire; i++) {
      const arr = globals[i];
      if (!arr || typeof arr.push !== 'function') continue;
      if (Array.isArray(arr) && arr.push === Array.prototype.push) continue;
      tryExtractWpRequire(arr, Symbol('rc_wp'));
      if (!wpRequire) {
        tryExtractWpRequire(arr, 900000000 + Math.floor(Math.random() * 99999999));
      }
    }
    return wpRequire;
  }

  function getModuleCaches() {
    const req = ensureWpRequire();
    const caches = [];
    if (req) {
      if (req.c && typeof req.c === 'object') {
        caches.push(req.c);
      } else {
        // Check if Rspack/bundler renamed module cache property on wpRequire
        try {
          const rKeys = Object.keys(req);
          for (let i = 0; i < rKeys.length; i++) {
            const k = rKeys[i];
            if (k === 'm') continue;
            const v = req[k];
            if (v && typeof v === 'object' && !Array.isArray(v)) {
              const vKeys = Object.keys(v);
              if (vKeys.length > 50) {
                const sample = v[vKeys[0]];
                if (sample && typeof sample === 'object' && 'exports' in sample) {
                  caches.push(v);
                  break;
                }
              }
            }
          }
        } catch (_) {}
      }
    }
    if (Object.keys(capturedModules).length > 0) {
      caches.push(capturedModules);
    }
    return caches;
  }

  const WANTED_STORE_NAMES = new Set([
    'ReadStateStore',
    'GuildReadStateStore',
    'ChannelStore',
    'GuildStore',
    'GuildChannelStore',
    'ActiveJoinedThreadsStore',
    'JoinedThreadsStore',
    'MessageStore',
    'UserStore',
    'RelationshipStore',
    'UserProfileStore',
  ]);

  function isFluxStore(m) {
    return typeof m === 'object' && m !== null && typeof m.addChangeListener === 'function';
  }

  const MATCHERS = [
    ['FluxDispatcher', (m) => (
      typeof m.dispatch === 'function' &&
      typeof m.subscribe === 'function' &&
      typeof m.unsubscribe === 'function' &&
      (m._subscriptions || m._actionHandlers || m._interceptors || typeof m.register === 'function' || typeof m.isDispatching === 'function')
    )],
    ['RestAPI', (m) => (
      typeof m === 'object' &&
      m !== null &&
      !m.Request &&
      !m.Response &&
      !m.agent &&
      typeof m.get === 'function' &&
      typeof m.post === 'function' &&
      typeof m.patch === 'function' &&
      typeof m.del === 'function' &&
      typeof m.put === 'function'
    )],
    ['ReadStateStore', (m) => isFluxStore(m) && typeof m.hasUnread === 'function' && (typeof m.lastMessageId === 'function' || typeof m.getLastMessageId === 'function') && typeof m.getMentionCount === 'function'],
    ['ChannelStore', (m) => isFluxStore(m) && typeof m.getChannel === 'function' && typeof m.getDMFromUserId === 'function'],
    ['GuildStore', (m) => isFluxStore(m) && typeof m.getGuild === 'function' && (typeof m.getGuilds === 'function' || typeof m.getGuildIds === 'function')],
    ['GuildChannelStore', (m) => isFluxStore(m) && typeof m.getChannels === 'function' && typeof m.getDefaultChannel === 'function'],
    ['ActiveJoinedThreadsStore', (m) => isFluxStore(m) && typeof m.getActiveJoinedThreadsForGuild === 'function'],
    ['MessageStore', (m) => isFluxStore(m) && typeof m.getMessages === 'function' && typeof m.getLastMessage === 'function'],
    ['UserStore', (m) => isFluxStore(m) && typeof m.getUser === 'function' && typeof m.getCurrentUser === 'function'],
    ['RelationshipStore', (m) => isFluxStore(m) && typeof m.getRelationships === 'function' && typeof m.isFriend === 'function'],
    ['UserProfileStore', (m) => isFluxStore(m) && typeof m.getUserProfile === 'function'],
    ['History', (m) => (
      typeof m === 'object' &&
      m !== null &&
      typeof m.push === 'function' &&
      typeof m.replace === 'function' &&
      typeof m.goBack === 'function' &&
      typeof m.listen === 'function' &&
      m.location &&
      typeof m.location.pathname === 'string'
    )],
    ['ChannelSelector', (m) => typeof m === 'object' && m !== null && typeof m.selectPrivateChannel === 'function'],
    ['Router', (m) => typeof m.transitionTo === 'function' && typeof m.replaceWith === 'function'],
  ];

  const storeCache = Object.create(null);
  const storeByName = Object.create(null);
  let fluxStoresHarvested = false;
  let lastScanMs = 0;

  function safeGet(obj, key) {
    try {
      return obj[key];
    } catch (_) {
      return undefined;
    }
  }

  function registerFluxStore(s, remaining) {
    if (!isFluxStore(s)) return;
    let name = '';
    try {
      if (typeof s.getName === 'function') {
        name = s.getName();
      } else if (s.constructor && typeof s.constructor.displayName === 'string') {
        name = s.constructor.displayName;
      }
    } catch (_) {}

    if (typeof name === 'string' && name.length > 0) {
      storeByName[name] = s;
      if (WANTED_STORE_NAMES.has(name)) {
        storeCache[name] = s;
        if (remaining) {
          for (let k = remaining.length - 1; k >= 0; k--) {
            if (remaining[k][0] === name) {
              remaining.splice(k, 1);
              break;
            }
          }
        }
      }
    }

    if (!storeCache.FluxDispatcher) {
      const disp = safeGet(s, '_dispatcher');
      if (disp && typeof disp.dispatch === 'function' && typeof disp.subscribe === 'function') {
        storeCache.FluxDispatcher = disp;
        if (remaining) {
          for (let k = remaining.length - 1; k >= 0; k--) {
            if (remaining[k][0] === 'FluxDispatcher') {
              remaining.splice(k, 1);
              break;
            }
          }
        }
      }
    }

    if (!fluxStoresHarvested) {
      let ctor = safeGet(s, 'constructor');
      let depth = 0;
      while (ctor && ctor !== Function.prototype && ctor !== Object && depth < 6) {
        tryHarvestAllFluxStores(ctor, remaining);
        if (fluxStoresHarvested) break;
        try { ctor = Object.getPrototypeOf(ctor); } catch (_) { break; }
        depth++;
      }
    }
  }

  function tryHarvestAllFluxStores(val, remaining) {
    if (fluxStoresHarvested || !val || (typeof val !== 'function' && typeof val !== 'object')) return;
    const getAll = safeGet(val, 'getAll');
    if (typeof getAll !== 'function' || getAll.length !== 0) return;
    try {
      const all = getAll.call(val);
      if (Array.isArray(all) && all.length > 15 && all[0] && typeof all[0].getName === 'function') {
        fluxStoresHarvested = true;
        for (let i = 0; i < all.length; i++) {
          registerFluxStore(all[i], remaining);
        }
      }
    } catch (_) {}
  }

  function testCandidate(val, remaining) {
    if (!val || (typeof val !== 'object' && typeof val !== 'function')) return;
    if (val === window || val === document || val === globalThis) return;

    if (!fluxStoresHarvested && typeof val === 'function') {
      tryHarvestAllFluxStores(val, remaining);
    }
    if (typeof val === 'object' && typeof safeGet(val, 'getName') === 'function') {
      registerFluxStore(val, remaining);
    }

    for (let k = remaining.length - 1; k >= 0; k--) {
      const [name, pred] = remaining[k];
      if (storeCache[name]) {
        remaining.splice(k, 1);
        continue;
      }
      try {
        if (pred(val)) {
          storeCache[name] = val;
          remaining.splice(k, 1);
        }
      } catch (_) {}
    }
  }

  const FAST_EXPORT_KEYS = ['default', 'A', 'Ay', 'Z', 'ZP', 'Bo', 'tn', 'B', 'C', 'D', 'E', 'S'];

  function scanModuleMap(cache, remaining) {
    const ids = Object.keys(cache);
    for (let i = 0; i < ids.length && remaining.length > 0; i++) {
      let mod;
      try {
        mod = cache[ids[i]];
      } catch (_) {
        continue;
      }
      if (!mod) continue;
      const exp = safeGet(mod, 'exports');
      if (!exp || exp === window || exp === document || exp === globalThis) continue;

      testCandidate(exp, remaining);
      if (remaining.length === 0) break;

      for (let f = 0; f < FAST_EXPORT_KEYS.length && remaining.length > 0; f++) {
        const sub = safeGet(exp, FAST_EXPORT_KEYS[f]);
        if (sub) testCandidate(sub, remaining);
      }
      if (remaining.length === 0) break;

      if (typeof exp === 'object') {
        let subKeys;
        try {
          subKeys = Object.keys(exp);
          if (subKeys.length === 0) {
            subKeys = Object.getOwnPropertyNames(exp);
          }
        } catch (_) {
          continue;
        }
        if (subKeys.length <= 120) {
          for (let j = 0; j < subKeys.length && remaining.length > 0; j++) {
            const k = subKeys[j];
            if (FAST_EXPORT_KEYS.includes(k) || k === '__esModule' || k === 'prototype') continue;
            const sub = safeGet(exp, k);
            if (sub) testCandidate(sub, remaining);
          }
        }
      }
    }
  }

  // Crash-proof single-pass index of all required Discord stores & utilities
  function indexStores(force) {
    const remaining = [];
    for (let i = 0; i < MATCHERS.length; i++) {
      if (!storeCache[MATCHERS[i][0]]) remaining.push(MATCHERS[i]);
    }
    if (remaining.length === 0) return;

    if (!fluxStoresHarvested) {
      const cachedNames = Object.keys(storeCache);
      for (let i = 0; i < cachedNames.length && !fluxStoresHarvested; i++) {
        const st = storeCache[cachedNames[i]];
        if (isFluxStore(st)) registerFluxStore(st, remaining);
      }
      if (remaining.length === 0) return;
    }

    const now = Date.now();
    if (!force && now - lastScanMs < 2500) return;
    const caches = getModuleCaches();
    if (caches.length === 0) return;
    lastScanMs = now;

    for (let c = 0; c < caches.length && remaining.length > 0; c++) {
      scanModuleMap(caches[c], remaining);
    }
  }

  function getStore(name, force) {
    if (storeCache[name]) return storeCache[name];
    if (storeByName[name]) return storeByName[name];
    indexStores(!!force);
    return storeCache[name] || storeByName[name] || null;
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
    getStore,
    indexStores,
    FluxDispatcher: () => getStore('FluxDispatcher'),
    RestAPI: () => getStore('RestAPI'),
    ReadStateStore: () => getStore('ReadStateStore'),
    GuildReadStateStore: () => getStore('GuildReadStateStore'),
    ChannelStore: () => getStore('ChannelStore'),
    GuildStore: () => getStore('GuildStore'),
    GuildChannelStore: () => getStore('GuildChannelStore'),
    ActiveJoinedThreadsStore: () => getStore('ActiveJoinedThreadsStore') || getStore('JoinedThreadsStore'),
    MessageStore: () => getStore('MessageStore'),
    UserStore: () => getStore('UserStore'),
    RelationshipStore: () => getStore('RelationshipStore'),
    UserProfileStore: () => getStore('UserProfileStore'),
    History: () => getStore('History'),
    ChannelSelector: () => getStore('ChannelSelector'),
    Router: () => getStore('Router'),
    navigateTo(path) {
      if (!path || typeof path !== 'string') return false;
      // 1. If the target channel link is already mounted in Discord's sidebar, click it natively
      try {
        const safePath = path.replace(/["\\]/g, '');
        const link = document.querySelector(`a[href="${safePath}"]`);
        if (link && typeof link.click === 'function') {
          link.click();
          return true;
        }
      } catch (_) {}

      // 2. React Router history.push (object method — never minified by Webpack/Rspack)
      const hist = getStore('History', true);
      if (hist && typeof hist.push === 'function') {
        try { hist.push(path); return true; } catch (_) {}
      }

      // 3. SelectedChannelActionCreators.selectPrivateChannel for DM paths
      const dmMatch = path.match(/^\/channels\/@me\/(\d{15,22})$/);
      if (dmMatch) {
        const sel = getStore('ChannelSelector');
        if (sel && typeof sel.selectPrivateChannel === 'function') {
          try { sel.selectPrivateChannel(dmMatch[1]); return true; } catch (_) {}
        }
      }

      // 4. Router.transitionTo if unminified
      const router = getStore('Router');
      if (router && typeof router.transitionTo === 'function') {
        try { router.transitionTo(path); return true; } catch (_) {}
      }

      // 5. Last resort History API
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
