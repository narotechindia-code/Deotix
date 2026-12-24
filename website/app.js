(() => {
  const esc = (v) => String(v ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  function showToast(msg, kind = 'ok') {
    const el = document.getElementById('toastBanner');
    if (!el) return;
    el.textContent = msg;
    el.className = `toast show ${kind}`;
    clearTimeout(el._t);
    el._t = setTimeout(() => el.classList.remove('show'), 3600);
  }

  function applyTheme(t) {
    const light = t === 'light';
    document.body.classList.toggle('light', light);
    const btn = document.getElementById('themeBtn');
    if (btn) btn.textContent = light ? 'LIGHT' : 'DARK';
    localStorage.setItem('deotix_theme', light ? 'light' : 'dark');
  }

  function initTheme() {
    applyTheme(localStorage.getItem('deotix_theme') || 'dark');
    const btn = document.getElementById('themeBtn');
    if (btn) btn.addEventListener('click', () => applyTheme(document.body.classList.contains('light') ? 'dark' : 'light'));
  }

  function finishLoader() {
    setTimeout(() => document.getElementById('bootLoader')?.classList.add('done'), 220);
  }

  async function api(url, opts = {}) {
    const bar = document.getElementById('topBar');
    if (bar) bar.classList.add('active');
    try {
      const r = await fetch(url, opts);
      return r;
    } finally {
      if (bar) bar.classList.remove('active');
    }
  }

  async function checkUpdates(silent = false) {
    try {
      const r = await api('/api/updater/check');
      const d = await r.json();
      if (!r.ok || !d.ok) {
        if (!silent) showToast(d.error || 'Unable to reach update server.', 'err');
        return;
      }
      if (d.update_available) {
        showToast(`Update ${d.latest_version} available. Installing...`, 'ok');
        const ir = await api('/api/updater/install', { method: 'POST' });
        const id = await ir.json();
        if (!ir.ok || !id.ok) showToast(id.error || 'Update launch failed.', 'err');
      } else if (!silent) {
        showToast(`Deotix is up to date (${d.current_version}).`, 'ok');
      }
    } catch {
      if (!silent) showToast('Update check failed.', 'err');
    }
  }

  async function initHome() {
    const upBtn = document.getElementById('checkUpdateHomeBtn');
    if (upBtn) upBtn.addEventListener('click', () => checkUpdates(false));
    try {
      const r = await fetch('/api/status');
      if (r.ok) {
        const d = await r.json();
        const upEl = document.getElementById('homeUpstream');
        if (upEl) upEl.textContent = d.upstream_url ? d.upstream_url : 'BYO-COLAB MCP';
        const mcpEl = document.getElementById('homeMcpStatus');
        if (mcpEl) mcpEl.innerHTML = `<span class="live-dot"></span>MCP ONLINE (${d.mcp_tools || 6} TOOLS)`;
        const verEl = document.getElementById('pkgVersion');
        if (verEl && d.version) verEl.textContent = `v${d.version}`;
      }
    } catch {
      // Static fallback when opened without local server
    } finally {
      finishLoader();
      checkUpdates(true);
    }
  }

  // Labs Console State
  let modalDeviceId = null;
  let modalTab = 'details';
  let lastDevices = [];

  function setMainTab(t) {
    document.getElementById('tabGw')?.classList.toggle('active', t === 'gw');
    document.getElementById('tabDev')?.classList.toggle('active', t === 'dev');
    document.getElementById('panelGw')?.classList.toggle('hidden', t !== 'gw');
    document.getElementById('panelDev')?.classList.toggle('hidden', t !== 'dev');
    if (t === 'dev') refreshDevices();
  }

  function setModalTab(t) {
    modalTab = t;
    document.getElementById('mTabDetails')?.classList.toggle('active', t === 'details');
    document.getElementById('mTabLogs')?.classList.toggle('active', t === 'logs');
    document.getElementById('mPaneDetails')?.classList.toggle('hidden', t !== 'details');
    document.getElementById('mPaneLogs')?.classList.toggle('hidden', t !== 'logs');
  }

  function renderChart(points) {
    const container = document.getElementById('chartContainer');
    if (!container) return;
    const w = 1000, h = 210, pad = 34;
    const vals = points.map((p) => Math.max(p.tokens || 0, (p.requests || 0) * 10));
    const maxV = Math.max(10, ...vals);
    const stepX = (w - pad * 2) / Math.max(1, points.length - 1);
    const coords = points.map((p, i) => `${(pad + i * stepX).toFixed(1)},${(h - pad - ((vals[i] / maxV) * (h - pad * 2))).toFixed(1)}`).join(' ');
    const grid = [0, 0.25, 0.5, 0.75, 1].map((f) => {
      const y = h - pad - f * (h - pad * 2);
      return `<line x1="${pad}" y1="${y}" x2="${w - pad}" y2="${y}" stroke="var(--border)" stroke-width="1"/>
              <text x="${pad - 8}" y="${y + 4}" text-anchor="end" fill="var(--muted)" font-size="11">${Math.round(f * maxV)}</text>`;
    }).join('');
    const dots = points.map((p, i) => {
      const x = pad + i * stepX;
      const y = h - pad - ((vals[i] / maxV) * (h - pad * 2));
      const lbl = (i === 0 || i === points.length - 1 || i % 3 === 0)
        ? `<text x="${x}" y="${h - 8}" text-anchor="middle" fill="var(--muted)" font-size="10">${esc(p.t)}</text>` : '';
      return `<circle cx="${x}" cy="${y}" r="3" fill="var(--text)" />${lbl}`;
    }).join('');
    container.innerHTML = `<svg class="line-chart" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none">${grid}<polyline fill="none" stroke="var(--border-strong)" stroke-width="2" points="${coords}"/>${dots}</svg>`;
  }

  async function refreshLabs() {
    try {
      const r = await api('/api/status');
      if (!r.ok) return;
      const d = await r.json();
      const ns = document.getElementById('nodeStatus');
      if (ns) ns.innerHTML = d.upstream_online
        ? '<span class="live-dot"></span>LOCAL + UPSTREAM CONNECTED'
        : '<span class="live-dot"></span>LOCAL READY // AWAITING UPSTREAM';

      document.getElementById('cUpstream').textContent = d.upstream_url || 'Not Configured (Connect via MCP or below)';
      document.getElementById('cActive').textContent = d.active || '-';
      const mcpEl = document.getElementById('cMcp');
      if (mcpEl) mcpEl.innerHTML = `<span class="live-dot"></span>CONNECTED (${d.mcp_tools || 6} TOOLS)`;
      document.getElementById('upstreamStatus').textContent = d.upstream_online ? 'CONNECTED' : (d.upstream_url ? 'UNREACHABLE' : 'DISCONNECTED');
      document.getElementById('ollamaStatus').textContent = d.upstream_online ? 'UPSTREAM ONLINE' : 'WAITING FOR UPSTREAM';

      const kb = document.getElementById('keepBtn');
      if (kb) {
        kb.textContent = d.keep_alive ? 'Keep Active: ON' : 'Keep Active: OFF';
        kb.classList.toggle('primary', !!d.keep_alive);
      }

      document.getElementById('kUsers').textContent = d.kpis?.users ?? 0;
      document.getElementById('kDevices').textContent = d.kpis?.devices ?? 0;
      document.getElementById('kTokens').textContent = d.kpis?.tokens ?? 0;
      document.getElementById('kModels').textContent = d.kpis?.models ?? 0;
      document.getElementById('kUptime').textContent = d.kpis?.uptime ?? '00:00:00';
      document.getElementById('tabDev').textContent = `CONNECTED DEVICES ( ${d.kpis?.devices ?? 0} )`;

      const sl = document.getElementById('ctxSlider');
      const inp = document.getElementById('ctxInput');
      const mt = document.getElementById('maxTokInput');
      if (d.config && document.activeElement !== sl && document.activeElement !== inp) {
        sl.value = d.config.num_ctx;
        inp.value = d.config.num_ctx;
        document.getElementById('ctxValLbl').textContent = d.config.num_ctx;
      }
      if (d.config && document.activeElement !== mt) mt.value = d.config.max_tokens;

      renderChart(d.chart || []);

      const ml = document.getElementById('modelList');
      const models = d.models || [];
      ml.innerHTML = models.length ? models.map((m) => {
        const isAct = m.id === d.active;
        const st = m.loaded ? 'LOADED' : 'ON DISK';
        return `<div class="list-row">
          <div style="min-width:0;flex:1;">
            <strong>${esc(m.name)}</strong> <span class="badge ${m.loaded ? 'on' : ''}">${st}</span>
            <div class="muted">${esc(m.id)}</div>
          </div>
          <button class="btn ${isAct ? 'primary' : ''}" type="button" data-switch="${esc(m.id)}">${isAct ? 'Active' : 'Activate'}</button>
        </div>`;
      }).join('') : '<div class="list-row"><span class="muted">Connect your Colab upstream URL above or via MCP to list models.</span></div>';

      ml.querySelectorAll('[data-switch]').forEach((b) => {
        b.addEventListener('click', async () => {
          await api('/api/switch', {
            method: 'POST', headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ model: b.getAttribute('data-switch') })
          });
          showToast('Active model updated.');
          refreshLabs();
        });
      });
    } catch {
      // ignore transient poll failures
    } finally {
      finishLoader();
    }
  }

  async function refreshDevices() {
    const r = await api('/api/devices');
    if (!r.ok) return;
    const d = await r.json();
    lastDevices = d.devices || [];
    const el = document.getElementById('deviceList');
    el.innerHTML = lastDevices.length ? lastDevices.map((dev) => {
      const dname = dev.custom_name || dev.device_name;
      const lim = Number(dev.token_limit || 0);
      const overLim = lim > 0 && Number(dev.total_tokens || 0) >= lim;
      const statusTxt = dev.blocked ? 'BLOCKED' : (overLim ? 'LIMIT REACHED' : 'ACTIVE');
      const statusCls = dev.blocked ? 'blk' : (overLim ? 'lim' : 'on');
      return `<div class="dev-row">
        <div class="dev-head">
          <div>
            <strong>${esc(dname)}</strong> <span class="badge ${statusCls}">${statusTxt}</span>
            <div class="muted">${esc(dev.ip_address)} // Tokens: ${dev.total_tokens}${lim ? ' / ' + lim : ' / Unlimited'}</div>
          </div>
          <div class="row-btns">
            <button class="btn primary" type="button" data-modal-logs="${esc(dev.device_id)}">Chat Logs</button>
            <button class="btn" type="button" data-modal-details="${esc(dev.device_id)}">Edit / Details</button>
            <button class="btn" type="button" data-block-dev="${esc(dev.device_id)}">${dev.blocked ? 'Unblock' : 'Block'}</button>
          </div>
        </div>
      </div>`;
    }).join('') : '<div class="list-row"><span class="muted">No client requests recorded yet.</span></div>';

    el.querySelectorAll('[data-modal-logs]').forEach((b) => b.addEventListener('click', () => openModal(b.getAttribute('data-modal-logs'), 'logs')));
    el.querySelectorAll('[data-modal-details]').forEach((b) => b.addEventListener('click', () => openModal(b.getAttribute('data-modal-details'), 'details')));
    el.querySelectorAll('[data-block-dev]').forEach((b) => {
      b.addEventListener('click', async () => {
        const id = b.getAttribute('data-block-dev');
        const dev = lastDevices.find((x) => x.device_id === id);
        if (!dev) return;
        await updateDevice(id, { blocked: !dev.blocked });
      });
    });
    if (modalDeviceId) renderModal();
  }

  async function updateDevice(id, patch) {
    const r = await api('/api/devices/update', {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(Object.assign({ device_id: id }, patch))
    });
    if (r.ok) showToast('Device updated.');
    else showToast('Failed to update device.', 'err');
    await refreshDevices();
  }

  function openModal(id, tab = 'details') {
    modalDeviceId = id;
    modalTab = tab;
    document.getElementById('deviceModal')?.classList.remove('hidden');
    setModalTab(tab);
    renderModal();
  }

  function closeModal() {
    modalDeviceId = null;
    document.getElementById('deviceModal')?.classList.add('hidden');
  }

  function renderModal() {
    const dev = lastDevices.find((x) => x.device_id === modalDeviceId);
    if (!dev) return;
    const dname = dev.custom_name || dev.device_name;
    const lim = Number(dev.token_limit || 0);
    document.getElementById('mTitle').textContent = dname;
    document.getElementById('mSub').textContent = `${dev.ip_address} // ${dev.blocked ? 'BLOCKED' : 'ACTIVE'} // Tokens: ${dev.total_tokens}${lim ? ' / ' + lim : ' / Unlimited'}`;

    const pane = document.getElementById('mPaneDetails');
    if (!['mEditName', 'mTokLim'].includes(document.activeElement?.id)) {
      const fields = [
        ['Device Name', dname], ['IP Address', dev.ip_address], ['Status', dev.blocked ? 'BLOCKED' : 'ACTIVE'],
        ['First Connected', dev.first_connected], ['Last Active', dev.last_active], ['Total Requests', dev.total_requests],
        ['Last Model', dev.last_model_used], ['Input Tokens', dev.total_input_tokens], ['Output Tokens', dev.total_output_tokens],
        ['Total Tokens', dev.total_tokens], ['Token Limit', lim || 'Unlimited'], ['User-Agent', dev.user_agent]
      ].map(([k, v]) => `<div><span class="muted">${esc(k)}:</span> <strong>${esc(v)}</strong></div>`).join('');

      pane.innerHTML = `
        <div class="row-btns" style="padding-bottom:16px;border-bottom:1px solid var(--border);margin-bottom:16px;">
          <input class="input" id="mEditName" value="${esc(dname)}" placeholder="Device Name" style="max-width:220px;" />
          <button class="btn" type="button" id="mSaveNameBtn">Save Name</button>
          <input class="input" type="number" id="mTokLim" value="${lim}" placeholder="Token limit (0=unlim)" style="max-width:160px;" />
          <button class="btn" type="button" id="mSaveLimBtn">Set Limit</button>
          <button class="btn ${dev.blocked ? 'primary' : ''}" type="button" id="mBlockBtn">${dev.blocked ? 'Unblock Device' : 'Block Device'}</button>
        </div>
        <div class="dev-grid">${fields}</div>`;

      document.getElementById('mSaveNameBtn')?.addEventListener('click', () => updateDevice(dev.device_id, { custom_name: document.getElementById('mEditName').value }));
      document.getElementById('mSaveLimBtn')?.addEventListener('click', () => updateDevice(dev.device_id, { token_limit: parseInt(document.getElementById('mTokLim').value || '0', 10) }));
      document.getElementById('mBlockBtn')?.addEventListener('click', () => updateDevice(dev.device_id, { blocked: !dev.blocked }));
    }

    const chats = (dev.chat_logs || []).map((c) => `
      <div class="list-row">
        <div>
          <strong>[${esc(c.timestamp)}] ${esc(c.model)}</strong> (${c.input_tokens} in / ${c.output_tokens} out / ${c.latency_ms}ms)
          <div class="muted">PROMPT: ${esc(c.prompt)}</div>
          <div>OUTPUT: ${esc(c.output)}</div>
        </div>
      </div>`).join('');
    document.getElementById('mPaneLogs').innerHTML = chats || '<div class="muted">No prompts logged for this device yet.</div>';
  }

  function initLabs() {
    document.getElementById('tabGw')?.addEventListener('click', () => setMainTab('gw'));
    document.getElementById('tabDev')?.addEventListener('click', () => setMainTab('dev'));
    document.getElementById('mTabDetails')?.addEventListener('click', () => setModalTab('details'));
    document.getElementById('mTabLogs')?.addEventListener('click', () => setModalTab('logs'));
    document.getElementById('closeModalBtn')?.addEventListener('click', closeModal);
    document.getElementById('deviceModal')?.addEventListener('click', (e) => { if (e.target.id === 'deviceModal') closeModal(); });
    document.getElementById('refreshBtn')?.addEventListener('click', refreshLabs);
    document.getElementById('refreshDevBtn')?.addEventListener('click', refreshDevices);
    document.getElementById('checkUpdateBtn')?.addEventListener('click', () => checkUpdates(false));

    document.getElementById('copyBaseBtn')?.addEventListener('click', () => {
      navigator.clipboard?.writeText(document.getElementById('cBase').textContent.trim());
      showToast('Base URL copied.');
    });
    document.getElementById('copyActiveBtn')?.addEventListener('click', () => {
      navigator.clipboard?.writeText(document.getElementById('cActive').textContent.trim());
      showToast('Active model copied.');
    });
    document.getElementById('copyMcpBtn')?.addEventListener('click', () => {
      navigator.clipboard?.writeText('http://127.0.0.1:8787/mcp');
      showToast('MCP URL copied: http://127.0.0.1:8787/mcp');
    });

    document.getElementById('keepBtn')?.addEventListener('click', async () => {
      const btn = document.getElementById('keepBtn');
      const next = !btn.classList.contains('primary');
      const r = await api('/api/keepalive', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled: next })
      });
      if (r.ok) {
        showToast(next ? 'Keep Active enabled.' : 'Keep Active disabled.');
        refreshLabs();
      }
    });

    document.getElementById('upstreamForm')?.addEventListener('submit', async (e) => {
      e.preventDefault();
      const url = document.getElementById('upUrlInput').value.trim();
      const api_key = document.getElementById('upKeyInput').value.trim();
      const r = await api('/api/upstream', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url, api_key })
      });
      const d = await r.json();
      if (r.ok && d.ok) {
        showToast('Upstream Colab connected.');
        refreshLabs();
      } else {
        showToast(d.error || 'Failed to connect upstream.', 'err');
      }
    });

    document.getElementById('clearUpBtn')?.addEventListener('click', async () => {
      await api('/api/upstream', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url: '', api_key: '' })
      });
      document.getElementById('upUrlInput').value = '';
      document.getElementById('upKeyInput').value = '';
      showToast('Upstream disconnected.');
      refreshLabs();
    });

    const sl = document.getElementById('ctxSlider');
    const ci = document.getElementById('ctxInput');
    sl?.addEventListener('input', () => { ci.value = sl.value; document.getElementById('ctxValLbl').textContent = sl.value; });
    ci?.addEventListener('input', () => { sl.value = ci.value; document.getElementById('ctxValLbl').textContent = ci.value; });

    document.getElementById('applyCfgBtn')?.addEventListener('click', async () => {
      const num_ctx = parseInt(ci.value || '4096', 10);
      const max_tokens = parseInt(document.getElementById('maxTokInput').value || '0', 10);
      const r = await api('/api/config', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ num_ctx, max_tokens })
      });
      if (r.ok) {
        showToast(`Context window set to ${num_ctx}.`);
        refreshLabs();
      } else {
        showToast('Invalid configuration values.', 'err');
      }
    });

    document.getElementById('testForm')?.addEventListener('submit', async (e) => {
      e.preventDefault();
      const prompt = document.getElementById('testPrompt').value.trim();
      if (!prompt) return;
      document.getElementById('testMeta').textContent = 'RUNNING...';
      const t0 = performance.now();
      const r = await api('/v1/chat/completions', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ model: document.getElementById('cActive').textContent, messages: [{ role: 'user', content: prompt }] })
      });
      const d = await r.json();
      const ms = Math.round(performance.now() - t0);
      document.getElementById('testMeta').textContent = `${ms} MS`;
      document.getElementById('testOut').textContent = d.choices?.[0]?.message?.content || d.error?.message || JSON.stringify(d);
      refreshLabs();
    });

    refreshLabs();
    setInterval(() => {
      refreshLabs();
      if (!document.getElementById('panelDev')?.classList.contains('hidden')) refreshDevices();
    }, 3000);
  }

  initTheme();
  if (document.getElementById('dashView')) initLabs();
  else initHome();
})();
