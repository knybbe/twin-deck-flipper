import { storage } from './storage.js';
import { fmtScore } from './hud.js';
import { createGameSettings, formatKeyCode } from './newborg-settings.js';

export const TABLES = [
  { slug: 'sauna-frost', name: 'Sauna & Frost', sub: 'Cedar & Ice Neon', colors: ['#8B5A2B', '#6FE7FF', '#FF7A3D'] },
  { slug: 'orbital-foundry', name: 'Orbital Foundry', sub: 'Steel & Plasma', colors: ['#4A525C', '#00E5FF', '#FFB000'] },
  { slug: 'archipelago-express', name: 'Archipelago Express', sub: 'Maple & Brass', colors: ['#C08A4E', '#2E6F8E', '#C8342B'] },
  { slug: 'canyon-vault', name: 'Canyon Vault', sub: 'Felt & Gold Brass', colors: ['#C1663C', '#1F6B4F', '#FFD34D'] },
];

export function initMenus({ wasm, audio, getCurrentSlug, setCurrentSlug, getBackend, onRestart, onBeforePause }) {
  const cardsEl = document.getElementById('table-cards');
  const dlgInitials = document.getElementById('dlg-initials');
  const muteIcon = document.getElementById('mute-icon');
  const initialsForm = document.getElementById('form-initials');
  const initialsInput = document.getElementById('initials-input');
  const initialsScore = document.getElementById('initials-score');
  let playerCount = 1;
  let ballSpeed = ['relaxed','standard','fast'].includes(storage.get('ball-speed', 'standard')) ? storage.get('ball-speed', 'standard') : 'standard';
  let pendingScore = 0;

  // Refs populated lazily when the Settings modal mounts gameSlot
  let slotTableBtns = [];
  let slotPlayerBtns = [];
  let slotSpeedBtns = [];
  let slotHsList = null;
  let slotControlsSummary = null;
  let slotBackendPill = null;

  function selectTable(slug) {
    audio.unlock();
    setCurrentSlug(slug);
    wasm.tdf_set_table(slug);
    renderCards();
    syncGameSlot();
    renderScores();
  }

  function selectPlayerCount(n) {
    playerCount = Math.max(1, Math.min(4, Number(n) || 1));
    document.querySelectorAll('.pcount-btn').forEach((b) => {
      b.classList.toggle('active', Number(b.dataset.players) === playerCount);
    });
    syncGameSlot();
  }

  function selectBallSpeed(mode) {
    ballSpeed = ['relaxed', 'standard', 'fast'].includes(mode) ? mode : 'standard';
    storage.set('ball-speed', ballSpeed);
    if (typeof wasm.tdf_set_ball_speed === 'function') {
      wasm.tdf_set_ball_speed(ballSpeed);
    }
    syncGameSlot();
  }

  function renderCards() {
    cardsEl.innerHTML = '';
    const active = getCurrentSlug();
    for (const t of TABLES) {
      const top = storage.getScores(t.slug)[0]?.score || 0;
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'tcard' + (t.slug === active ? ' active' : '');
      btn.setAttribute('role', 'option');
      btn.setAttribute('aria-selected', String(t.slug === active));
      const sw = document.createElement('span');
      sw.className = 'tcard-swatch';
      sw.style.background = `linear-gradient(90deg, ${t.colors[0]}, ${t.colors[1]}, ${t.colors[2]})`;
      const name = document.createElement('span');
      name.className = 'tcard-name';
      name.textContent = t.name;
      const sub = document.createElement('span');
      sub.className = 'tcard-sub';
      sub.textContent = t.sub;
      const topEl = document.createElement('span');
      topEl.className = 'tcard-top';
      topEl.textContent = `BEST ${fmtScore(top)}`;
      btn.append(sw, name, sub, topEl);
      btn.addEventListener('click', () => selectTable(t.slug));
      cardsEl.append(btn);
    }
  }

  function syncGameSlot() {
    const active = getCurrentSlug();
    for (const { slug, btn } of slotTableBtns) {
      const selected = slug === active;
      btn.classList.toggle('is-active', selected);
      btn.setAttribute('aria-pressed', String(selected));
    }
    for (const { count, btn } of slotPlayerBtns) {
      const selected = count === playerCount;
      btn.classList.toggle('is-active', selected);
      btn.setAttribute('aria-pressed', String(selected));
    }
    for (const { mode, btn } of slotSpeedBtns) {
      const selected = mode === ballSpeed;
      btn.classList.toggle('is-active', selected);
      btn.setAttribute('aria-pressed', String(selected));
    }
    if (slotBackendPill && typeof getBackend === 'function') {
      slotBackendPill.textContent = (getBackend() || 'GPU').toUpperCase();
    }
  }

  function renderScores() {
    if (!slotHsList) return;
    const slug = getCurrentSlug();
    slotHsList.textContent = '';
    for (const e of storage.getScores(slug)) {
      const li = document.createElement('li');
      const a = document.createElement('span');
      a.textContent = e.initials;
      const b = document.createElement('span');
      b.textContent = fmtScore(e.score);
      li.append(a, b);
      slotHsList.append(li);
    }
  }

  function formatActionHint(actionId) {
    const codes = settings.getActionCodes(actionId);
    return codes.length ? codes.map(formatKeyCode).join(' / ') : 'Unbound';
  }

  function renderControlsSummary() {
    if (!slotControlsSummary) return;
    slotControlsSummary.textContent = '';
    const items = [
      ['Flippers', `${formatActionHint('flipLeft')} · ${formatActionHint('flipRight')}`],
      ['Plunger', `Hold & release ${formatActionHint('plunger')}`],
      ['Nudge', `${formatActionHint('nudgeLeft')} / ${formatActionHint('nudgeUp')} / ${formatActionHint('nudgeRight')} (3 bumps = TILT)`],
      ['Twin decks', 'Upper ramps feed multiball locks & multipliers'],
    ];
    for (const [k, v] of items) {
      const row = document.createElement('div');
      row.className = 'tdf-slot-rule';
      const label = document.createElement('span');
      label.className = 'tdf-slot-rule-k';
      label.textContent = k;
      const val = document.createElement('span');
      val.className = 'tdf-slot-rule-v';
      val.textContent = v;
      row.append(label, val);
      slotControlsSummary.append(row);
    }
  }

  function mountGameSlot(container, api) {
    // Primary actions row: Resume / New Game / Tables
    const actionsCard = document.createElement('div');
    actionsCard.className = 'ngl-group';
    const actRow = document.createElement('div');
    actRow.className = 'tdf-slot-actions';

    const resumeBtn = document.createElement('button');
    resumeBtn.type = 'button';
    resumeBtn.className = 'ngl-btn ngl-btn-primary';
    resumeBtn.id = 'menu-resume';
    resumeBtn.textContent = 'Resume';
    resumeBtn.addEventListener('click', () => api.close());

    const newGameBtn = document.createElement('button');
    newGameBtn.type = 'button';
    newGameBtn.className = 'ngl-btn ngl-btn-secondary';
    newGameBtn.id = 'menu-restart';
    newGameBtn.textContent = 'New Game';
    newGameBtn.addEventListener('click', () => {
      audio.unlock();
      api.close();
      onRestart(playerCount);
    });

    const tablesBtn = document.createElement('button');
    tablesBtn.type = 'button';
    tablesBtn.className = 'ngl-btn ngl-btn-secondary';
    tablesBtn.id = 'menu-tables';
    tablesBtn.textContent = 'Tables';
    tablesBtn.addEventListener('click', () => {
      api.close();
      renderCards();
      wasm.tdf_return_to_picker();
    });

    actRow.append(resumeBtn, newGameBtn, tablesBtn);
    actionsCard.append(actRow);
    container.append(actionsCard);

    // Table selector (all 4 tables)
    const tableGroup = document.createElement('div');
    tableGroup.className = 'ngl-group';
    const tableHead = document.createElement('div');
    tableHead.className = 'ngl-setting-name';
    tableHead.textContent = 'Table';
    const tableGrid = document.createElement('div');
    tableGrid.className = 'tdf-slot-tables';
    tableGrid.setAttribute('role', 'group');
    tableGrid.setAttribute('aria-label', 'Select table');
    slotTableBtns = [];
    for (const t of TABLES) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'tdf-slot-tbtn';
      btn.setAttribute('aria-pressed', 'false');
      const sw = document.createElement('span');
      sw.className = 'tdf-slot-swatch';
      sw.style.background = `linear-gradient(90deg, ${t.colors[0]}, ${t.colors[1]}, ${t.colors[2]})`;
      const name = document.createElement('span');
      name.className = 'tdf-slot-tname';
      name.textContent = t.name;
      const sub = document.createElement('span');
      sub.className = 'tdf-slot-tsub';
      sub.textContent = t.sub;
      btn.append(sw, name, sub);
      btn.addEventListener('click', () => selectTable(t.slug));
      slotTableBtns.push({ slug: t.slug, btn });
      tableGrid.append(btn);
    }
    tableGroup.append(tableHead, tableGrid);
    container.append(tableGroup);

    // 1-4 players selector
    const playerGroup = document.createElement('div');
    playerGroup.className = 'ngl-group';
    const playerRow = document.createElement('div');
    playerRow.className = 'ngl-setting-row';
    const playerLabel = document.createElement('div');
    playerLabel.className = 'ngl-setting-name';
    playerLabel.textContent = 'Players';
    const playerSeg = document.createElement('div');
    playerSeg.className = 'tdf-slot-players';
    playerSeg.setAttribute('role', 'group');
    playerSeg.setAttribute('aria-label', 'Human players');
    slotPlayerBtns = [];
    for (let i = 1; i <= 4; i++) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'tdf-slot-pbtn';
      btn.textContent = `${i}P`;
      btn.setAttribute('aria-pressed', 'false');
      btn.addEventListener('click', () => selectPlayerCount(i));
      slotPlayerBtns.push({ count: i, btn });
      playerSeg.append(btn);
    }
    playerRow.append(playerLabel, playerSeg);
    playerGroup.append(playerRow);
    container.append(playerGroup);

    // Ball Speed selector (Relaxed / Standard / Fast)
    const speedGroup = document.createElement('div');
    speedGroup.className = 'ngl-group';
    const speedRow = document.createElement('div');
    speedRow.className = 'ngl-setting-row';
    const speedLabel = document.createElement('div');
    speedLabel.className = 'ngl-setting-name';
    speedLabel.textContent = 'Ball Speed';
    const speedSeg = document.createElement('div');
    speedSeg.className = 'tdf-slot-players tdf-slot-speed';
    speedSeg.setAttribute('role', 'group');
    speedSeg.setAttribute('aria-label', 'Ball speed');
    slotSpeedBtns = [];
    for (const [mode, label] of [['relaxed', 'Relaxed'], ['standard', 'Standard'], ['fast', 'Fast']]) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'tdf-slot-pbtn';
      btn.dataset.speed = mode;
      btn.textContent = label;
      btn.setAttribute('aria-pressed', 'false');
      btn.addEventListener('click', () => selectBallSpeed(mode));
      slotSpeedBtns.push({ mode, btn });
      speedSeg.append(btn);
    }
    speedRow.append(speedLabel, speedSeg);
    speedGroup.append(speedRow);
    container.append(speedGroup);

    // Controls / rules summary
    const rulesGroup = document.createElement('div');
    rulesGroup.className = 'ngl-group';
    const rulesHead = document.createElement('div');
    rulesHead.className = 'ngl-setting-name';
    rulesHead.textContent = 'Controls & Rules';
    slotControlsSummary = document.createElement('div');
    slotControlsSummary.className = 'tdf-slot-rules';
    rulesGroup.append(rulesHead, slotControlsSummary);
    container.append(rulesGroup);

    // Top Scores
    const hsGroup = document.createElement('div');
    hsGroup.className = 'ngl-group';
    const hsHead = document.createElement('div');
    hsHead.className = 'ngl-setting-name';
    hsHead.textContent = 'Top Scores';
    slotHsList = document.createElement('ol');
    slotHsList.className = 'tdf-slot-hs';
    slotHsList.id = 'menu-hs-list';
    hsGroup.append(hsHead, slotHsList);
    container.append(hsGroup);

    // About / backend footer
    const about = document.createElement('p');
    about.className = 'tdf-slot-about';
    about.append('Newborg Game Labs · v0.4.2 · ');
    slotBackendPill = document.createElement('span');
    slotBackendPill.id = 'backend-pill';
    slotBackendPill.textContent = ((typeof getBackend === 'function' && getBackend()) || 'GPU').toUpperCase();
    about.append(slotBackendPill);
    container.append(about);

    syncGameSlot();
    renderScores();
    renderControlsSummary();
  }

  function syncMuteUi() {
    muteIcon.textContent = audio.muted ? 'MUTE' : 'SFX';
  }

  const settings = createGameSettings({
    gameId: 'twin-deck-flipper',
    title: 'Twin-Deck Flipper',
    subtitle: 'v0.4.2',
    actions: [
      { id: 'flipLeft', label: 'Left Flippers', defaultCodes: ['ShiftLeft', 'KeyZ', 'ArrowLeft'] },
      { id: 'flipRight', label: 'Right Flippers', defaultCodes: ['ShiftRight', 'KeyM', 'ArrowRight'] },
      { id: 'plunger', label: 'Plunger (hold & release)', defaultCodes: ['Space', 'ArrowDown'] },
      { id: 'nudgeLeft', label: 'Nudge Left', defaultCodes: ['KeyA'] },
      { id: 'nudgeRight', label: 'Nudge Right', defaultCodes: ['KeyD'] },
      { id: 'nudgeUp', label: 'Nudge Up', defaultCodes: ['KeyW', 'ArrowUp'] },
      { id: 'settings', label: 'Settings / Pause', defaultCodes: ['Escape'] },
      { id: 'mute', label: 'Mute Audio', defaultCodes: ['Digit0'] },
    ],
    audio: {
      enabled: true,
      defaultMuted: audio.muted,
      defaultVolume: audio.volume,
    },
    display: {
      themes: true,
      options: [
        {
          id: 'quality',
          type: 'select',
          label: 'Graphics quality',
          description: 'Rendering detail level for the 3D cabinet.',
          defaultValue: storage.get('quality', 'auto'),
          choices: [
            { value: 'auto', label: 'Auto' },
            { value: 'high', label: 'High' },
            { value: 'low', label: 'Low' },
          ],
        },
      ],
    },
    gameSlot: mountGameSlot,
    onOpenChange: (isOpen) => {
      if (isOpen) {
        if (typeof onBeforePause === 'function') onBeforePause();
        syncGameSlot();
        renderScores();
        renderControlsSummary();
      }
      wasm.tdf_set_paused(isOpen);
    },
    onChange: (snap, change) => {
      if (change.section === 'audio' || change.section === 'all') {
        audio.setMuted(snap.audio.muted);
        audio.setVolume(snap.audio.volume);
        syncMuteUi();
      }
      if (change.section === 'display' || change.section === 'all') {
        if (!change.key || change.key === 'theme' || change.section === 'all') {
          wasm.tdf_set_theme(snap.display.theme);
        }
        if (!change.key || change.id === 'quality' || change.section === 'all') {
          const q = snap.display.options.quality || 'auto';
          wasm.tdf_set_quality(q);
          storage.set('quality', q);
        }
      }
      if (change.section === 'bindings' || change.section === 'all') {
        renderControlsSummary();
      }
    },
  });

  function applyTheme(mode) {
    const normalized = mode === 'auto' ? 'system' : mode;
    settings.setTheme(normalized);
  }

  function toggleMute() {
    audio.unlock();
    const next = !settings.getAudio().muted;
    settings.setMuted(next);
  }

  // Player count buttons on the main picker overlay (1-4 humans, NO AI)
  document.querySelectorAll('.pcount-btn').forEach((btn) => {
    btn.addEventListener('click', () => selectPlayerCount(btn.dataset.players));
  });

  document.getElementById('btn-play').addEventListener('click', () => {
    audio.unlock();
    wasm.tdf_start_game(playerCount);
  });
  document.getElementById('btn-pass-go').addEventListener('click', () => {
    audio.unlock();
    wasm.tdf_set_flipper(0, true);
    setTimeout(() => wasm.tdf_set_flipper(0, false), 80);
  });
  document.getElementById('btn-replay').addEventListener('click', () => {
    audio.unlock();
    onRestart(playerCount);
  });
  document.getElementById('btn-to-tables').addEventListener('click', () => {
    renderCards();
    wasm.tdf_return_to_picker();
  });

  const openMenu = (tab) => settings.open(tab);
  document.getElementById('btn-menu').addEventListener('click', () => openMenu());
  document.getElementById('btn-picker-menu').addEventListener('click', () => openMenu());
  document.getElementById('btn-mute').addEventListener('click', toggleMute);

  initialsForm.addEventListener('submit', () => {
    const val = (initialsInput.value || 'ACE').toUpperCase().slice(0, 3);
    storage.saveScore(getCurrentSlug(), val, pendingScore);
    wasm.tdf_submit_initials(val);
    renderCards();
    renderScores();
  });

  // Sync initial persisted settings into audio & wasm
  const initSnap = settings.getState();
  audio.setMuted(initSnap.audio.muted);
  audio.setVolume(initSnap.audio.volume);
  wasm.tdf_set_theme(initSnap.display.theme);
  wasm.tdf_set_quality(initSnap.display.options.quality || 'auto');
  if (typeof wasm.tdf_set_ball_speed === 'function') {
    wasm.tdf_set_ball_speed(ballSpeed);
  }
  syncMuteUi();
  renderCards();

  return {
    settings,
    getPlayerCount: () => playerCount,
    openMenu,
    toggleMenu: () => settings.toggle(),
    toggleMute,
    applyTheme,
    openInitials: (score) => {
      pendingScore = score;
      initialsScore.textContent = fmtScore(score);
      if (!dlgInitials.open) dlgInitials.showModal();
    },
    renderCards,
  };
}
