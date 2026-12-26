(function() {
  if (window.__rcReadAllInit) return;
  window.__rcReadAllInit = true;

  const BTN_ID = 'rustcord-read-all-btn';
  let busy = false;

  async function markAllNotificationsRead() {
    if (busy) return;
    busy = true;
    const core = window.__rcCore;
    const btn = document.getElementById(BTN_ID);
    if (btn) btn.classList.add('rc-loading');

    try {
      const ReadStateStore = core && core.ReadStateStore();
      const ChannelStore = core && core.ChannelStore();
      const GuildStore = core && core.GuildStore();
      const RestAPI = core && core.RestAPI();

      if (ReadStateStore && ChannelStore && RestAPI) {
        const readStates = [];
        const seen = new Set();

        const collectChannel = (chId) => {
          if (!chId || seen.has(chId)) return;
          seen.add(chId);
          try {
            const hasUnread = ReadStateStore.hasUnread(chId) || ReadStateStore.getMentionCount(chId) > 0;
            if (!hasUnread) return;
            const lastMsgId = ReadStateStore.lastMessageId(chId);
            if (lastMsgId) {
              readStates.push({
                channel_id: String(chId),
                message_id: String(lastMsgId),
                read_state_type: 0,
              });
            }
          } catch (_) {}
        };

        // 1. All cached channels (guild channels + threads + DMs)
        if (typeof ChannelStore.getMutablePrivateChannels === 'function') {
          const dms = ChannelStore.getMutablePrivateChannels();
          if (dms) Object.keys(dms).forEach(collectChannel);
        } else if (typeof ChannelStore.getSortedPrivateChannels === 'function') {
          const dms = ChannelStore.getSortedPrivateChannels();
          if (Array.isArray(dms)) dms.forEach((c) => collectChannel(c && c.id));
        }

        if (typeof ChannelStore.getMutableBasicGuildChannelsForGuild === 'function' && GuildStore) {
          const guilds = GuildStore.getGuilds() || {};
          Object.keys(guilds).forEach((gid) => {
            const chs = ChannelStore.getMutableBasicGuildChannelsForGuild(gid);
            if (chs) Object.keys(chs).forEach(collectChannel);
          });
        }

        if (typeof ReadStateStore.getAllReadStates === 'function') {
          const states = ReadStateStore.getAllReadStates(true) || [];
          for (let i = 0; i < states.length; i++) {
            const st = states[i];
            if (st && st.channelId) collectChannel(st.channelId);
          }
        }

        // Also check guild-level unread events (e.g. scheduled events)
        if (GuildStore && typeof ReadStateStore.getGuildHasUnread === 'function') {
          const guilds = GuildStore.getGuilds() || {};
          Object.keys(guilds).forEach((gid) => {
            try {
              const allCh = typeof ChannelStore.getMutableGuildChannelsForGuild === 'function'
                ? ChannelStore.getMutableGuildChannelsForGuild(gid)
                : null;
              if (allCh) Object.keys(allCh).forEach(collectChannel);
            } catch (_) {}
          });
        }

        if (readStates.length === 0) {
          core.toast('✓ Все уведомления уже прочитаны');
          return;
        }

        // Discord ack-bulk accepts up to 100 read_states per request; pace chunks to avoid 429 rate limits
        const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
        for (let i = 0; i < readStates.length; i += 100) {
          const chunk = readStates.slice(i, i + 100);
          try {
            await RestAPI.post({
              url: '/read-states/ack-bulk',
              body: { read_states: chunk },
            });
          } catch (e) {
            const status = e && (e.status || e.httpStatus);
            const retryAfter = e && e.body && Number(e.body.retry_after);
            if (status === 429 && Number.isFinite(retryAfter) && retryAfter > 0 && retryAfter < 15) {
              await sleep(Math.ceil(retryAfter * 1000) + 100);
              await RestAPI.post({
                url: '/read-states/ack-bulk',
                body: { read_states: chunk },
              });
            } else {
              throw e;
            }
          }
          if (i + 100 < readStates.length) {
            await sleep(350);
          }
        }

        core.toast(`✓ Прочитано каналов: ${readStates.length}`);
        return;
      }

      // Fallback: trigger Discord's native Shift+Esc (Mark Server As Read)
      document.dispatchEvent(new KeyboardEvent('keydown', {
        key: 'Escape',
        code: 'Escape',
        shiftKey: true,
        bubbles: true,
        cancelable: true,
      }));
      if (core) core.toast('✓ Отправлена команда «Прочитать сервер» (Shift+Esc)');
    } catch (err) {
      if (core) core.toast('⚠ Не удалось сбросить часть уведомлений');
    } finally {
      busy = false;
      const b = document.getElementById(BTN_ID);
      if (b) b.classList.remove('rc-loading');
    }
  }

  window.__rustcordReadAll = markAllNotificationsRead;

  function ensureGuildReadAllButton() {
    if (document.hidden) return;
    if (window.__rustcordFeatures && window.__rustcordFeatures.read_all === false) {
      const old = document.getElementById(BTN_ID);
      if (old) old.remove();
      return;
    }
    if (document.getElementById(BTN_ID)) return;

    const guildsNav = document.querySelector('nav[class*="guilds_"]');
    if (!guildsNav) return;

    // Insert cleanly at the top of the guilds scroller (as our own container, never moving React nodes)
    const scroller = guildsNav.querySelector('[class*="scroller_"]') || guildsNav;
    const wrap = document.createElement('div');
    wrap.id = BTN_ID;
    wrap.className = 'rc-readall-wrap';
    wrap.title = 'Прочитать все уведомления на всех серверах и в ЛС';

    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'rc-readall-btn';
    btn.textContent = '✓ Все';
    btn.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      markAllNotificationsRead();
    });
    wrap.appendChild(btn);

    if (scroller.firstChild) {
      scroller.insertBefore(wrap, scroller.firstChild);
    } else {
      scroller.appendChild(wrap);
    }
  }

  window.__rcSyncReadAll = ensureGuildReadAllButton;

  setInterval(ensureGuildReadAllButton, 3000);
  if (document.readyState !== 'loading') ensureGuildReadAllButton();
  else document.addEventListener('DOMContentLoaded', ensureGuildReadAllButton, { once: true });
})();
