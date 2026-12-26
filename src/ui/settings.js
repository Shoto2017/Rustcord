(function(SETTINGS_CSS, SETTINGS_HTML, INITIAL_PAYLOAD) {
  const HOST_ID = 'rustcord-settings-host';

  function send(obj) {
    const payload = JSON.stringify(obj);
    try {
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

  function closeOverlay(notifyRust) {
    if (window.__rustcordSettingsCleanup) {
      window.__rustcordSettingsCleanup(notifyRust);
    }
  }

  // If already open, simply refresh payload & focus
  const existing = document.getElementById(HOST_ID);
  if (existing && window.__onRustSettingsMessage) {
    if (INITIAL_PAYLOAD) window.__onRustSettingsMessage(INITIAL_PAYLOAD);
    return;
  }
  if (existing) existing.remove();

  const body = document.body || document.documentElement;
  if (!body) return;

  const host = document.createElement('div');
  host.id = HOST_ID;
  const root = host.attachShadow({ mode: 'open' });

  const styleEl = document.createElement('style');
  styleEl.textContent = SETTINGS_CSS;
  root.appendChild(styleEl);

  // Safely inject static panel markup (Trusted Types compatible if ever enabled)
  const container = document.createElement('div');
  container.style.cssText = 'width:100%;height:100%;display:flex;align-items:center;justify-content:center;';
  try {
    let htmlValue = SETTINGS_HTML;
    if (window.trustedTypes && typeof window.trustedTypes.createPolicy === 'function') {
      if (!window.__rustcordTtPolicy) {
        try {
          window.__rustcordTtPolicy = window.trustedTypes.createPolicy('rustcord-settings-ui', {
            createHTML: (s) => s,
          });
        } catch (_) {}
      }
      if (window.__rustcordTtPolicy) {
        htmlValue = window.__rustcordTtPolicy.createHTML(SETTINGS_HTML);
      }
    }
    container.innerHTML = htmlValue;
  } catch (_) {
    container.innerHTML = SETTINGS_HTML;
  }
  root.appendChild(container);
  body.appendChild(host);

  const $ = (id) => root.getElementById(id);
  const $$ = (sel) => root.querySelectorAll(sel);

  // Stop events at host boundary so Discord never steals typing, shortcuts, or scroll
  const stopBubbleEvents = ['keydown', 'keyup', 'keypress', 'mousedown', 'mouseup', 'click', 'dblclick', 'wheel', 'contextmenu', 'paste', 'copy', 'cut'];
  for (let i = 0; i < stopBubbleEvents.length; i++) {
    host.addEventListener(stopBubbleEvents[i], (e) => {
      e.stopPropagation();
    });
  }

  // Click on dimmed backdrop outside modal closes settings
  container.addEventListener('mousedown', (e) => {
    if (e.target === container) {
      e.preventDefault();
      e.stopPropagation();
      closeOverlay(true);
    }
  });

  const modalEl = $('rc-modal');
  if (modalEl) {
    modalEl.focus();
  }

  let state = {
    startupConfig: null,
    config: null,
    themes: [],
    resetConfirm: false,
    resetConfirmTimer: null,
    ramHistory: [],
    ramPollTimer: null,
  };

  function formatMb(bytes) {
    return (bytes / (1024 * 1024)).toFixed(1) + ' МБ';
  }

  function setStatus(text, kind) {
    const el = $('status-pill');
    if (!el) return;
    el.textContent = text;
    el.className = 'status-pill' + (kind ? ' ' + kind : '');
  }

  $$('.nav-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      $$('.nav-btn').forEach((b) => b.classList.remove('active'));
      $$('.tab').forEach((t) => t.classList.remove('active'));
      btn.classList.add('active');
      const targetTab = $('tab-' + btn.dataset.tab);
      if (targetTab) targetTab.classList.add('active');
    });
  });

  function safeInt(val, fallback) {
    const n = parseInt(String(val == null ? '' : val).trim(), 10);
    return Number.isFinite(n) ? n : fallback;
  }

  function renderSparkline() {
    const hist = state.ramHistory;
    if (hist.length === 0) return;
    const minVal = Math.min(...hist);
    const maxVal = Math.max(...hist);
    const lo = Math.max(0, minVal * 0.85);
    const hi = Math.max(lo + 10, maxVal * 1.1);
    const w = 500, h = 54;
    let pts;
    if (hist.length === 1) {
      const y = h - 4 - ((hist[0] - lo) / (hi - lo)) * (h - 8);
      pts = [`0.0,${y.toFixed(1)}`, `${w.toFixed(1)},${y.toFixed(1)}`];
    } else {
      pts = hist.map((v, i) => {
        const x = (i / (hist.length - 1)) * w;
        const y = h - 4 - ((v - lo) / (hi - lo)) * (h - 8);
        return `${x.toFixed(1)},${y.toFixed(1)}`;
      });
    }
    const lineEl = $('spark-line');
    const areaEl = $('spark-area');
    const mmEl = $('spark-minmax');
    if (lineEl) lineEl.setAttribute('points', pts.join(' '));
    if (areaEl) areaEl.setAttribute('d', `M 0,${h} L ${pts.join(' L ')} L ${w},${h} Z`);
    if (mmEl) mmEl.textContent = `мин ${minVal.toFixed(1)} МБ • макс ${maxVal.toFixed(1)} МБ`;
  }

  function renderProcesses(ram) {
    const list = $('proc-list');
    if (!list) return;
    list.textContent = '';
    const procs = (ram && ram.processes) ? ram.processes : [];
    const maxWs = Math.max(1, ...procs.map((p) => p.working_set_bytes));
    const frag = document.createDocumentFragment();
    procs.forEach((p) => {
      const pct = Math.max(3, (p.working_set_bytes / maxWs) * 100);
      const row = document.createElement('div');
      row.className = 'proc-row';
      const label = p.is_host ? `${p.name} [host]` : `${p.name} #${p.pid}`;

      const nameEl = document.createElement('span');
      nameEl.className = 'proc-name';
      nameEl.title = label;
      nameEl.textContent = label;

      const barBg = document.createElement('div');
      barBg.className = 'proc-bar-bg';
      const barFill = document.createElement('div');
      barFill.className = 'proc-bar-fill' + (p.is_host ? ' host' : '');
      barFill.style.width = pct.toFixed(1) + '%';
      barBg.appendChild(barFill);

      const mbEl = document.createElement('span');
      mbEl.className = 'proc-mb';
      mbEl.textContent = formatMb(p.working_set_bytes);

      row.appendChild(nameEl);
      row.appendChild(barBg);
      row.appendChild(mbEl);
      frag.appendChild(row);
    });
    list.appendChild(frag);
  }

  function renderThemes() {
    const wrap = $('theme-list');
    if (!wrap) return;
    wrap.textContent = '';
    const styleMode = (state.config && state.config.theme_style) || 'gradient_soft';
    const frag = document.createDocumentFragment();
    state.themes.forEach((t) => {
      const div = document.createElement('div');
      div.className = 'choice-card' + (state.config.theme_id === t.id ? ' selected' : '');
      let swatch = t.preview_solid || t.accent;
      if (t.supports_style) {
        if (styleMode === 'gradient_soft') swatch = t.preview_soft || swatch;
        else if (styleMode === 'gradient_vivid') swatch = t.preview_vivid || swatch;
      }

      const swEl = document.createElement('div');
      swEl.className = 'theme-swatch';
      swEl.style.background = swatch;

      const headEl = document.createElement('div');
      headEl.className = 'choice-head';
      const dotEl = document.createElement('span');
      dotEl.className = 'dot';
      dotEl.style.background = t.accent;
      headEl.appendChild(dotEl);
      headEl.appendChild(document.createTextNode(t.name));

      const descEl = document.createElement('div');
      descEl.className = 'choice-desc';
      descEl.textContent = t.description;

      div.appendChild(swEl);
      div.appendChild(headEl);
      div.appendChild(descEl);

      div.addEventListener('click', () => {
        state.config.theme_id = t.id;
        renderThemes();
        triggerLiveCss();
        setStatus('Тема применена: ' + t.name, 'ok');
      });
      frag.appendChild(div);
    });
    wrap.appendChild(frag);
  }

  function syncSelections() {
    $$('#ram-presets .choice-card').forEach((el) => {
      el.classList.toggle('selected', el.dataset.ram === state.config.ram_preset);
    });
    $$('#tray-modes .choice-card').forEach((el) => {
      el.classList.toggle('selected', el.dataset.tray === state.config.tray_memory_mode);
    });
    $$('#branch-choices .choice-card').forEach((el) => {
      el.classList.toggle('selected', el.dataset.branch === state.config.branch);
    });
    const curStyle = state.config.theme_style || 'gradient_soft';
    $$('#theme-styles .choice-card').forEach((el) => {
      el.classList.toggle('selected', el.dataset.tstyle === curStyle);
    });
    const isCustom = state.config.proxy.proxy_type === 'custom';
    $('proxy-host-wrap').style.display = isCustom ? 'none' : 'block';
    $('proxy-port-wrap').style.display = isCustom ? 'none' : 'block';
    $('proxy-custom-wrap').style.display = isCustom ? 'block' : 'none';
  }

  function readFormToConfig() {
    if (!state.config) return;
    const c = state.config;
    c.auto_trim_interval_sec = Math.min(3600, Math.max(0, safeInt($('auto-trim-sec').value, 0)));
    c.aggressive_dom_cleaner = $('aggressive-dom').checked;
    c.trim_on_blur = $('trim-on-blur').checked;
    c.eco_qos_in_background = $('eco-qos').checked;
    c.disable_gpu = $('disable-gpu').checked;

    c.show_ram_in_title = $('show-ram-title').checked;
    c.show_overlay_badge = $('show-overlay-badge').checked;
    c.show_red_button = $('show-red-button').checked;
    c.auto_game_mode_on_close = $('auto-game-mode').checked;
    c.minimize_to_tray = $('minimize-to-tray').checked;
    c.start_minimized = $('start-minimized').checked;
    c.autostart = $('autostart').checked;

    c.proxy.enabled = $('proxy-enabled').checked;
    c.proxy.proxy_type = $('proxy-type').value;
    c.proxy.host = $('proxy-host').value.trim();
    c.proxy.port = Math.min(65535, Math.max(1, safeInt($('proxy-port').value, 1080)));
    c.proxy.custom_rule = $('proxy-custom').value.trim();
    c.proxy.bypass_list = $('proxy-bypass').value.trim();
    c.proxy.resolve_dns_via_proxy = $('proxy-dns').checked;

    c.hide_nitro_upsells = $('hide-nitro').checked;
    c.reduce_motion = $('reduce-motion').checked;
    c.custom_css = $('custom-css').value;
    c.custom_flags = $('custom-flags').value.trim();

    if (!c.features) c.features = {};
    c.features.read_all = $('feat-read-all').checked;
    c.features.pin_dms = $('feat-pin-dms').checked;
    c.features.relationship_notifier = $('feat-rel-notifier').checked;
    c.features.profile_actions = $('feat-profile-actions').checked;
  }

  function requiresRestart() {
    const a = state.startupConfig;
    const b = state.config;
    if (!a || !b) return false;
    const proxyRelevant = !!(a.proxy && a.proxy.enabled) || !!(b.proxy && b.proxy.enabled);
    const proxyChanged = proxyRelevant && JSON.stringify(a.proxy) !== JSON.stringify(b.proxy);
    return a.ram_preset !== b.ram_preset
      || a.disable_gpu !== b.disable_gpu
      || (a.custom_flags || '').trim() !== (b.custom_flags || '').trim()
      || proxyChanged;
  }

  function updateRestartHint() {
    if (!state.config) return;
    readFormToConfig();
    const needRestart = requiresRestart();
    $('btn-save-restart').style.display = needRestart ? 'inline-block' : 'none';
    if (needRestart) {
      setStatus('Изменения пресета RAM / GPU / Прокси / Флагов применятся после перезапуска', 'warn');
    } else {
      setStatus('Можно сохранить без перезапуска', '');
    }
  }

  function triggerLiveCss() {
    if (!state.config) return;
    readFormToConfig();
    send({
      cmd: 'preview_css',
      theme_id: state.config.theme_id,
      theme_style: state.config.theme_style || 'gradient_soft',
      hide_nitro_upsells: state.config.hide_nitro_upsells,
      reduce_motion: state.config.reduce_motion,
      aggressive_dom_cleaner: state.config.aggressive_dom_cleaner,
      show_overlay_badge: state.config.show_overlay_badge,
      show_red_button: state.config.show_red_button,
      custom_css: state.config.custom_css,
      features: state.config.features,
    });
  }

  function renderParticlesInfo(dir, files) {
    if (dir) $('particles-dir-path').textContent = dir;
    const listEl = $('particles-file-list');
    if (Array.isArray(files) && files.length > 0) {
      listEl.textContent = `Файлы текстурок (${files.length}): ` + files.join(', ');
    } else {
      listEl.textContent = 'В папке пока нет картинок — работают встроенные огненные искры. Закиньте любые .png/.svg/.webp/.gif и нажмите «Обновить текстурки».';
    }
  }

  function updateStats(ram, cache) {
    if (ram) {
      const mb = ram.total_working_set_bytes / (1024 * 1024);
      $('stat-total-mb').textContent = formatMb(ram.total_working_set_bytes);
      $('stat-priv-mb').textContent = formatMb(ram.total_private_bytes);
      $('stat-host-mb').textContent = formatMb(ram.host_working_set_bytes);
      $('stat-procs').textContent = String(ram.webview_process_count + 1);
      state.ramHistory.push(mb);
      if (state.ramHistory.length > 35) state.ramHistory.shift();
      renderSparkline();
      renderProcesses(ram);
    }
    if (cache) {
      $('stat-cache-mb').textContent = formatMb(cache.cache_bytes);
      $('stat-profile-mb').textContent = formatMb(cache.total_bytes);
    }
  }

  function populateUI(payload) {
    state.config = JSON.parse(JSON.stringify(payload.config));
    state.startupConfig = JSON.parse(JSON.stringify(payload.startup_config || payload.config));
    state.themes = payload.themes || [];

    $('auto-trim-sec').value = state.config.auto_trim_interval_sec;
    $('aggressive-dom').checked = state.config.aggressive_dom_cleaner;
    $('trim-on-blur').checked = state.config.trim_on_blur;
    $('eco-qos').checked = state.config.eco_qos_in_background;
    $('disable-gpu').checked = state.config.disable_gpu;

    $('show-ram-title').checked = state.config.show_ram_in_title;
    $('show-overlay-badge').checked = state.config.show_overlay_badge;
    $('show-red-button').checked = !!state.config.show_red_button;
    $('auto-game-mode').checked = state.config.auto_game_mode_on_close !== false;
    $('minimize-to-tray').checked = state.config.minimize_to_tray;
    $('start-minimized').checked = state.config.start_minimized;
    $('autostart').checked = payload.autostart_actual;
    state.config.autostart = payload.autostart_actual;

    $('proxy-enabled').checked = state.config.proxy.enabled;
    $('proxy-type').value = state.config.proxy.proxy_type;
    $('proxy-host').value = state.config.proxy.host;
    $('proxy-port').value = state.config.proxy.port;
    $('proxy-custom').value = state.config.proxy.custom_rule;
    $('proxy-bypass').value = state.config.proxy.bypass_list;
    $('proxy-dns').checked = state.config.proxy.resolve_dns_via_proxy !== false;

    $('hide-nitro').checked = state.config.hide_nitro_upsells;
    $('reduce-motion').checked = state.config.reduce_motion;
    $('custom-css').value = state.config.custom_css || '';
    $('custom-flags').value = state.config.custom_flags || '';

    const f = state.config.features || {};
    $('feat-read-all').checked = f.read_all !== false;
    $('feat-pin-dms').checked = f.pin_dms !== false;
    $('feat-rel-notifier').checked = f.relationship_notifier !== false;
    $('feat-profile-actions').checked = f.profile_actions !== false;
    $('effective-args').textContent = payload.effective_args || '(нет аргументов)';
    $('themes-dir-hint').textContent = 'Папка внешних тем (*.css): ' + payload.themes_dir;
    renderParticlesInfo(payload.particles_dir, payload.particle_files);

    renderThemes();
    syncSelections();
    updateStats(payload.ram, payload.cache);
    $('btn-save-restart').style.display = requiresRestart() ? 'inline-block' : 'none';
  }

  $$('#ram-presets .choice-card').forEach((el) => {
    el.addEventListener('click', () => {
      if (!state.config) return;
      state.config.ram_preset = el.dataset.ram;
      syncSelections();
      updateRestartHint();
    });
  });

  $$('#tray-modes .choice-card').forEach((el) => {
    el.addEventListener('click', () => {
      if (!state.config) return;
      state.config.tray_memory_mode = el.dataset.tray;
      syncSelections();
      updateRestartHint();
    });
  });

  $$('#theme-styles .choice-card').forEach((el) => {
    el.addEventListener('click', () => {
      if (!state.config) return;
      state.config.theme_style = el.dataset.tstyle;
      syncSelections();
      renderThemes();
      triggerLiveCss();
      const labels = { solid: 'Без градиента', gradient_soft: 'Мягкий градиент', gradient_vivid: 'Яркий градиент' };
      setStatus('Режим темы: ' + (labels[el.dataset.tstyle] || el.dataset.tstyle), 'ok');
    });
  });

  $$('#branch-choices .choice-card').forEach((el) => {
    el.addEventListener('click', () => {
      if (!state.config) return;
      state.config.branch = el.dataset.branch;
      syncSelections();
      send({ cmd: 'switch_branch', branch: el.dataset.branch });
      setStatus('Ветка переключена на ' + el.dataset.branch.toUpperCase(), 'ok');
    });
  });

  ['trim-on-blur', 'eco-qos', 'disable-gpu', 'auto-game-mode', 'minimize-to-tray', 'start-minimized',
   'autostart', 'proxy-enabled', 'proxy-type', 'proxy-dns'].forEach((id) => {
    $(id).addEventListener('change', () => {
      if (!state.config) return;
      readFormToConfig();
      syncSelections();
      updateRestartHint();
    });
  });

  ['proxy-host', 'proxy-port', 'proxy-custom', 'proxy-bypass', 'custom-flags'].forEach((id) => {
    const el = $(id);
    const onEdit = () => {
      if (!state.config) return;
      readFormToConfig();
      updateRestartHint();
    };
    el.addEventListener('change', onEdit);
    el.addEventListener('input', onEdit);
  });

  const autoTrimEl = $('auto-trim-sec');
  const onAutoTrimChange = () => {
    if (!state.config) return;
    readFormToConfig();
    autoTrimEl.value = String(state.config.auto_trim_interval_sec);
    send({ cmd: 'set_auto_trim', seconds: state.config.auto_trim_interval_sec });
    setStatus(
      state.config.auto_trim_interval_sec > 0
        ? `Авто-очистка ОЗУ: каждые ${state.config.auto_trim_interval_sec} сек`
        : 'Авто-очистка ОЗУ отключена',
      'ok'
    );
  };
  autoTrimEl.addEventListener('change', onAutoTrimChange);

  $('show-ram-title').addEventListener('change', (e) => {
    if (!state.config) return;
    readFormToConfig();
    send({ cmd: 'set_show_ram_title', enabled: e.target.checked });
    updateRestartHint();
  });

  ['hide-nitro', 'reduce-motion', 'aggressive-dom', 'show-overlay-badge', 'show-red-button',
   'feat-read-all', 'feat-pin-dms', 'feat-rel-notifier', 'feat-profile-actions'].forEach((id) => {
    $(id).addEventListener('change', () => {
      if (!state.config) return;
      triggerLiveCss();
      updateRestartHint();
    });
  });

  $('btn-open-particles').addEventListener('click', () => send({ cmd: 'open_particles_dir' }));
  $('btn-reload-particles').addEventListener('click', () => send({ cmd: 'reload_particles' }));
  $('btn-test-red').addEventListener('click', () => send({ cmd: 'test_red_button' }));
  let proxyTestResetTimer = null;
  $('btn-test-proxy').addEventListener('click', () => {
    if (!state.config) return;
    const btn = $('btn-test-proxy');
    if (btn.disabled) return;
    readFormToConfig();
    btn.disabled = true;
    const resEl = $('proxy-test-result');
    resEl.textContent = 'Проверяю подключение к прокси...';
    resEl.style.color = '#fbbf24';
    if (proxyTestResetTimer) clearTimeout(proxyTestResetTimer);
    proxyTestResetTimer = setTimeout(() => {
      const b = $('btn-test-proxy');
      if (b) b.disabled = false;
      proxyTestResetTimer = null;
    }, 6000);
    send({ cmd: 'test_proxy', proxy: state.config.proxy });
  });

  $('win-close').addEventListener('click', () => closeOverlay(true));
  $('btn-trim-ram').addEventListener('click', () => send({ cmd: 'trim_ram' }));
  $('btn-game-mode').addEventListener('click', () => send({ cmd: 'enter_game_mode' }));
  $('btn-preview-css').addEventListener('click', () => {
    triggerLiveCss();
    setStatus('CSS применён на лету!', 'ok');
  });
  $('btn-open-themes').addEventListener('click', () => send({ cmd: 'open_themes_dir' }));
  $('btn-open-data').addEventListener('click', () => send({ cmd: 'open_data_dir' }));
  $('btn-clear-cache').addEventListener('click', () => {
    const btn = $('btn-clear-cache');
    if (btn.disabled) return;
    btn.disabled = true;
    setStatus('Очистка кэша и перезапуск...', 'warn');
    send({ cmd: 'clear_cache', full_reset: false });
  });
  $('btn-reset-profile').addEventListener('click', () => {
    const btn = $('btn-reset-profile');
    if (btn.disabled) return;
    if (!state.resetConfirm) {
      state.resetConfirm = true;
      btn.textContent = 'Точно сбросить? (Выход из аккаунта)';
      state.resetConfirmTimer = setTimeout(() => {
        state.resetConfirm = false;
        const b = $('btn-reset-profile');
        if (b) b.textContent = 'Полный сброс профиля';
      }, 5000);
      return;
    }
    btn.disabled = true;
    send({ cmd: 'clear_cache', full_reset: true });
  });

  $('btn-save').addEventListener('click', () => {
    readFormToConfig();
    send({ cmd: 'save', config: state.config, restart: false });
  });
  $('btn-save-restart').addEventListener('click', () => {
    const btn = $('btn-save-restart');
    if (btn.disabled) return;
    btn.disabled = true;
    readFormToConfig();
    send({ cmd: 'save', config: state.config, restart: true });
  });

  window.__onRustSettingsMessage = function(msg) {
    if (!msg) return;
    if (msg.type === 'init') {
      populateUI(msg);
    } else if (msg.type === 'stats') {
      updateStats(msg.ram, msg.cache);
    } else if (msg.type === 'trimmed') {
      updateStats(msg.after, null);
      const diff = Math.max(0, msg.before.total_working_set_bytes - msg.after.total_working_set_bytes);
      $('trim-result').textContent =
        `Турбо-очистка: освобождено ${formatMb(diff)} (${formatMb(msg.before.total_working_set_bytes)} → ${formatMb(msg.after.total_working_set_bytes)}).`;
      setStatus('ОЗУ оптимизирована', 'ok');
    } else if (msg.type === 'auto_trimmed') {
      updateStats(msg.after, null);
      const diff = Math.max(0, msg.before.total_working_set_bytes - msg.after.total_working_set_bytes);
      const now = new Date().toLocaleTimeString('ru-RU');
      $('trim-result').textContent =
        `Авто-очистка (${now}): освобождено ${formatMb(diff)} (${formatMb(msg.before.total_working_set_bytes)} → ${formatMb(msg.after.total_working_set_bytes)}).`;
    } else if (msg.type === 'particles_reloaded') {
      renderParticlesInfo(msg.particles_dir, msg.particle_files);
      setStatus(`Текстурки обновлены (${(msg.particle_files || []).length} шт.)`, 'ok');
    } else if (msg.type === 'proxy_test') {
      if (proxyTestResetTimer) {
        clearTimeout(proxyTestResetTimer);
        proxyTestResetTimer = null;
      }
      const btn = $('btn-test-proxy');
      if (btn) btn.disabled = false;
      const resEl = $('proxy-test-result');
      resEl.textContent = msg.message || '';
      resEl.style.color = msg.ok ? '#22c55e' : '#fca5a5';
    } else if (msg.type === 'saved') {
      const srBtn = $('btn-save-restart');
      if (srBtn) srBtn.disabled = false;
      if (msg.error) {
        setStatus('Ошибка: ' + msg.error, 'warn');
      } else {
        $('effective-args').textContent = msg.effective_args || '(нет аргументов)';
        const needRestart = requiresRestart() || !!msg.restart_recommended;
        $('btn-save-restart').style.display = needRestart ? 'inline-block' : 'none';
        setStatus(
          needRestart
            ? 'Сохранено (нажмите «Сохранить и перезапустить» для применения флагов/прокси)'
            : 'Настройки сохранены и применены!',
          'ok'
        );
      }
    }
  };

  window.__rustcordSettingsOpen = true;
  window.__rustcordSettingsCleanup = function(notifyRust) {
    if (state.ramPollTimer) {
      clearInterval(state.ramPollTimer);
      state.ramPollTimer = null;
    }
    if (state.resetConfirmTimer) {
      clearTimeout(state.resetConfirmTimer);
      state.resetConfirmTimer = null;
    }
    if (proxyTestResetTimer) {
      clearTimeout(proxyTestResetTimer);
      proxyTestResetTimer = null;
    }
    state.ramHistory.length = 0;
    state.themes = [];
    state.config = null;
    state.startupConfig = null;
    window.__rustcordSettingsOpen = false;
    window.__onRustSettingsMessage = null;
    window.__rustcordSettingsCleanup = null;
    const h = document.getElementById(HOST_ID);
    if (h) h.remove();
    if (notifyRust) {
      send({ cmd: 'win_close' });
    }
  };
  window.__rustcordCloseSettings = function() {
    closeOverlay(true);
  };

  // Populate immediately with initial payload passed from Rust (no extra IPC round-trip!)
  if (INITIAL_PAYLOAD) {
    populateUI(INITIAL_PAYLOAD);
  } else {
    send({ cmd: 'init' });
  }

  // Live RAM telemetry refresh every 2s ONLY while settings modal is open and visible
  state.ramPollTimer = setInterval(() => {
    if (state.config && !document.hidden) {
      send({ cmd: 'refresh_ram_only' });
    }
  }, 2000);
})
