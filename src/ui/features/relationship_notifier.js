(function() {
  if (window.__rcRelNotifierInit) return;
  window.__rcRelNotifierInit = true;

  const SNAP_KEY_PREFIX = 'rc_rel_snap_v2_';
  const POPUP_ID = 'rc-rel-log-popup';
  const MAX_LOG = 50;

  let currentAccountId = '';
  let friendMap = new Map(); // userId -> displayName
  let guildMap = new Map();  // guildId -> guildName
  let logEntries = [];       // { time, icon, text }
  let unreadLogCount = 0;
  let subscribed = false;
  let initialSynced = false;

  function isEnabled() {
    return !(window.__rustcordFeatures && window.__rustcordFeatures.relationship_notifier === false);
  }

  function nowTime() {
    try {
      return new Date().toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });
    } catch (_) {
      return '';
    }
  }

  function formatUserName(u) {
    if (!u) return 'Пользователь';
    const g = u.globalName || u.global_name;
    const uname = u.username || '';
    if (g && uname && g !== uname) return `${g} (@${uname})`;
    return g || uname || ('ID ' + u.id);
  }

  function updateBellBadge() {
    const btn = document.getElementById('rc-tb-rellog');
    if (!btn) return;
    let badge = btn.querySelector('.rc-tb-dot');
    if (unreadLogCount > 0) {
      if (!badge) {
        badge = document.createElement('span');
        badge.className = 'rc-tb-dot';
        btn.appendChild(badge);
      }
      badge.textContent = unreadLogCount > 9 ? '9+' : String(unreadLogCount);
    } else if (badge) {
      badge.remove();
    }
  }

  function pushEvent(icon, text) {
    if (!isEnabled()) return;
    logEntries.unshift({ time: nowTime(), icon, text });
    if (logEntries.length > MAX_LOG) logEntries.length = MAX_LOG;
    unreadLogCount++;
    updateBellBadge();
    if (window.__rcCore) window.__rcCore.toast(`${icon} ${text}`);
    const pop = document.getElementById(POPUP_ID);
    if (pop) renderPopupContent(pop);
  }

  function snapKeyFor(accountId) {
    return accountId ? SNAP_KEY_PREFIX + String(accountId) : '';
  }

  function loadPrevSnapshot(accountId) {
    try {
      const key = snapKeyFor(accountId);
      if (!key) return null;
      const raw = localStorage.getItem(key);
      if (!raw) return null;
      return JSON.parse(raw);
    } catch (_) {
      return null;
    }
  }

  function saveSnapshot() {
    if (!isEnabled() || !currentAccountId) return;
    try {
      const key = snapKeyFor(currentAccountId);
      if (!key) return;
      const friends = {};
      friendMap.forEach((v, k) => { friends[k] = v; });
      const guilds = {};
      guildMap.forEach((v, k) => { guilds[k] = v; });
      localStorage.setItem(key, JSON.stringify({ friends, guilds }));
    } catch (_) {}
  }

  function syncFromStores(checkOfflineDiff) {
    if (!isEnabled()) return false;
    const core = window.__rcCore;
    if (!core) return false;
    const RelStore = core.RelationshipStore();
    const UserStore = core.UserStore();
    const GuildStore = core.GuildStore();
    if (!RelStore || !UserStore || !GuildStore) return false;

    const currentUser = UserStore.getCurrentUser();
    if (!currentUser || !currentUser.id) return false;
    const accountId = String(currentUser.id);
    const switchedAccount = currentAccountId !== '' && currentAccountId !== accountId;
    currentAccountId = accountId;
    if (switchedAccount) {
      logEntries = [];
      unreadLogCount = 0;
      updateBellBadge();
      const pop = document.getElementById(POPUP_ID);
      if (pop) renderPopupContent(pop);
    }

    const rels = RelStore.getRelationships() || {};
    const newFriends = new Map();
    const relKeys = Object.keys(rels);
    for (let i = 0; i < relKeys.length; i++) {
      const uid = relKeys[i];
      if (rels[uid] === 1) { // RelationshipTypes.FRIEND === 1
        const u = UserStore.getUser(uid);
        newFriends.set(uid, u ? formatUserName(u) : (friendMap.get(uid) || ('ID ' + uid)));
      }
    }

    const guildsObj = GuildStore.getGuilds() || {};
    const newGuilds = new Map();
    const gKeys = Object.keys(guildsObj);
    for (let i = 0; i < gKeys.length; i++) {
      const gid = gKeys[i];
      const g = guildsObj[gid];
      if (g && g.name) newGuilds.set(gid, g.name);
    }

    if (checkOfflineDiff && !switchedAccount && newFriends.size + newGuilds.size > 0) {
      const prev = loadPrevSnapshot(accountId);
      if (prev && prev.friends && prev.guilds) {
        let diffCount = 0;
        const prevFriends = prev.friends;
        for (const uid of Object.keys(prevFriends)) {
          if (!newFriends.has(uid)) {
            diffCount++;
            if (diffCount <= 5) {
              pushEvent('💔', `${prevFriends[uid]} больше не в друзьях (пока вы были оффлайн)`);
            }
          } else {
            const nowName = newFriends.get(uid);
            if (nowName && prevFriends[uid] && nowName !== prevFriends[uid] && !nowName.startsWith('ID ')) {
              diffCount++;
              if (diffCount <= 5) {
                pushEvent('✏️', `${prevFriends[uid]} сменил(а) ник на ${nowName}`);
              }
            }
          }
        }
        const prevGuilds = prev.guilds;
        for (const gid of Object.keys(prevGuilds)) {
          if (!newGuilds.has(gid)) {
            diffCount++;
            if (diffCount <= 5) {
              pushEvent('🚪', `Вы больше не на сервере «${prevGuilds[gid]}»`);
            }
          }
        }
        if (diffCount > 5) {
          pushEvent('ℹ️', `И ещё ${diffCount - 5} изменений в друзьях/серверах за время оффлайна`);
        }
      }
    }

    friendMap = newFriends;
    guildMap = newGuilds;
    saveSnapshot();
    initialSynced = true;
    return true;
  }

  function attachFluxListeners() {
    if (subscribed) return;
    const core = window.__rcCore;
    if (!core) return;
    const Dispatcher = core.FluxDispatcher();
    if (!Dispatcher) return;

    subscribed = true;

    Dispatcher.subscribe('RELATIONSHIP_ADD', (e) => {
      if (!isEnabled()) return;
      try {
        const rel = e && e.relationship;
        if (!rel || rel.type !== 1) return;
        const UserStore = core.UserStore();
        const u = rel.user || (UserStore && UserStore.getUser(rel.id));
        friendMap.set(String(rel.id), formatUserName(u || { id: rel.id }));
        saveSnapshot();
      } catch (_) {}
    });

    Dispatcher.subscribe('RELATIONSHIP_REMOVE', (e) => {
      if (!isEnabled()) return;
      try {
        const rel = e && e.relationship;
        if (!rel) return;
        const uid = String(rel.id);
        const wasFriend = rel.type === 1 || friendMap.has(uid);
        if (wasFriend) {
          const name = friendMap.get(uid) || ('ID ' + uid);
          friendMap.delete(uid);
          saveSnapshot();
          pushEvent('💔', `${name} удалил(а) вас из друзей (или удалён вами)`);
        }
      } catch (_) {}
    });

    Dispatcher.subscribe('USER_UPDATE', (e) => {
      if (!isEnabled()) return;
      try {
        const u = e && e.user;
        if (!u || !u.id) return;
        const uid = String(u.id);
        if (!friendMap.has(uid)) return;
        const oldName = friendMap.get(uid);
        const newName = formatUserName(u);
        if (oldName && newName && oldName !== newName && !oldName.startsWith('ID ')) {
          friendMap.set(uid, newName);
          saveSnapshot();
          pushEvent('✏️', `${oldName} сменил(а) ник на ${newName}`);
        }
      } catch (_) {}
    });

    Dispatcher.subscribe('GUILD_CREATE', (e) => {
      if (!isEnabled()) return;
      try {
        const g = e && e.guild;
        if (g && g.id && g.name) {
          guildMap.set(String(g.id), g.name);
          saveSnapshot();
        }
      } catch (_) {}
    });

    Dispatcher.subscribe('GUILD_DELETE', (e) => {
      if (!isEnabled()) return;
      try {
        const g = e && e.guild;
        if (!g || !g.id || g.unavailable) return;
        const gid = String(g.id);
        const name = guildMap.get(gid) || g.name || ('Сервер #' + gid.slice(-4));
        guildMap.delete(gid);
        saveSnapshot();
        pushEvent('🚪', `Вы были удалены с сервера «${name}» (кик / бан / удаление)`);
      } catch (_) {}
    });

    Dispatcher.subscribe('CONNECTION_OPEN', () => {
      if (!isEnabled()) return;
      setTimeout(() => syncFromStores(true), 2500);
    });
  }

  function renderPopupContent(pop) {
    pop.textContent = '';

    const head = document.createElement('div');
    head.className = 'rc-rel-head';
    const title = document.createElement('span');
    title.textContent = '🔔 Лог друзей и серверов';
    const clearBtn = document.createElement('button');
    clearBtn.type = 'button';
    clearBtn.className = 'rc-rel-clear';
    clearBtn.textContent = 'Очистить';
    clearBtn.addEventListener('click', (e) => {
      e.stopPropagation();
      logEntries = [];
      unreadLogCount = 0;
      updateBellBadge();
      renderPopupContent(pop);
    });
    head.appendChild(title);
    head.appendChild(clearBtn);
    pop.appendChild(head);

    const list = document.createElement('div');
    list.className = 'rc-rel-list';
    if (logEntries.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'rc-rel-empty';
      empty.textContent = 'Пока событий нет. Здесь появятся удаления из друзей, смены ников друзей и кики с серверов.';
      list.appendChild(empty);
    } else {
      for (let i = 0; i < logEntries.length; i++) {
        const it = logEntries[i];
        const row = document.createElement('div');
        row.className = 'rc-rel-row';
        const ic = document.createElement('span');
        ic.className = 'rc-rel-ic';
        ic.textContent = it.icon;
        const txt = document.createElement('span');
        txt.className = 'rc-rel-txt';
        txt.textContent = it.text;
        const tm = document.createElement('span');
        tm.className = 'rc-rel-tm';
        tm.textContent = it.time;
        row.appendChild(ic);
        row.appendChild(txt);
        row.appendChild(tm);
        list.appendChild(row);
      }
    }
    pop.appendChild(list);
  }

  window.__rustcordToggleRelLog = function() {
    const existing = document.getElementById(POPUP_ID);
    if (existing) {
      existing.remove();
      return;
    }
    unreadLogCount = 0;
    updateBellBadge();

    const pop = document.createElement('div');
    pop.id = POPUP_ID;
    pop.className = 'rc-rel-popup';
    pop.addEventListener('mousedown', (e) => e.stopPropagation());
    renderPopupContent(pop);
    (document.body || document.documentElement).appendChild(pop);
  };

  document.addEventListener('mousedown', (e) => {
    const pop = document.getElementById(POPUP_ID);
    if (!pop) return;
    if (e.target && e.target.closest && (e.target.closest('#' + POPUP_ID) || e.target.closest('#rc-tb-rellog'))) {
      return;
    }
    pop.remove();
  }, true);

  function tickInit() {
    if (!isEnabled()) return;
    if (!subscribed) attachFluxListeners();
    if (!initialSynced) syncFromStores(true);
    updateBellBadge();
  }

  window.__rcSyncRelNotifier = function() {
    if (!isEnabled()) {
      const pop = document.getElementById(POPUP_ID);
      if (pop) pop.remove();
      unreadLogCount = 0;
      updateBellBadge();
    } else {
      if (!subscribed) attachFluxListeners();
      // Always resync current maps when re-enabled so friendMap/guildMap aren't stale
      syncFromStores(!initialSynced);
      updateBellBadge();
    }
  };

  const initTimer = setInterval(() => {
    if (subscribed && initialSynced) {
      clearInterval(initTimer);
      return;
    }
    tickInit();
  }, 3500);
  setTimeout(tickInit, 2000);
})();
