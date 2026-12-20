import { storage } from './storage.js';
import { fmtScore } from './hud.js';

export const TABLES = [
  { slug: 'sauna-frost', name: 'Sauna & Frost', sub: 'Cedar & Ice Neon', colors: ['#8B5A2B', '#6FE7FF', '#FF7A3D'] },
  { slug: 'orbital-foundry', name: 'Orbital Foundry', sub: 'Steel & Plasma', colors: ['#4A525C', '#00E5FF', '#FFB000'] },
  { slug: 'archipelago-express', name: 'Archipelago Express', sub: 'Maple & Brass', colors: ['#C08A4E', '#2E6F8E', '#C8342B'] },
  { slug: 'canyon-vault', name: 'Canyon Vault', sub: 'Felt & Gold Brass', colors: ['#C1663C', '#1F6B4F', '#FFD34D'] },
];

export function initMenus({ wasm, audio, getCurrentSlug, setCurrentSlug, onRestart }) {
  const cardsEl = document.getElementById('table-cards');
  const dlgMenu = document.getElementById('dlg-menu');
  const dlgInitials = document.getElementById('dlg-initials');
  const hsList = document.getElementById('menu-hs-list');
  const soundBtn = document.getElementById('menu-sound');
  const muteIcon = document.getElementById('mute-icon');
  const initialsForm = document.getElementById('form-initials');
  const initialsInput = document.getElementById('initials-input');
  const initialsScore = document.getElementById('initials-score');
  let playerCount = 1;
  let pendingScore = 0;

  // Fallback light-dismiss for browsers without dialog closedby support
  if (!('closedBy' in HTMLDialogElement.prototype)) {
    const outside = (e, dlg) => {
      const r = dlg.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    let pressedOut = false;
    dlgMenu.addEventListener('pointerdown', (e) => { pressedOut = outside(e, dlgMenu); });
    dlgMenu.addEventListener('pointerup', (e) => { if (pressedOut && outside(e, dlgMenu)) dlgMenu.close(); });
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
      btn.addEventListener('click', () => {
        audio.unlock();
        setCurrentSlug(t.slug);
        wasm.tdf_set_table(t.slug);
        renderCards();
      });
      cardsEl.append(btn);
    }
  }

  function renderScores() {
    const slug = getCurrentSlug();
    hsList.innerHTML = '';
    for (const e of storage.getScores(slug)) {
      const li = document.createElement('li');
      const a = document.createElement('span');
      a.textContent = e.initials;
      const b = document.createElement('span');
      b.textContent = fmtScore(e.score);
      li.append(a, b);
      hsList.append(li);
    }
  }

  function applyTheme(mode) {
    const meta = document.querySelector('meta[name="color-scheme"]');
    if (mode === 'light' || mode === 'dark') {
      meta.content = mode;
      try { localStorage.setItem('tdf-theme', mode); } catch (_) {}
    } else {
      meta.content = 'light dark';
      try { localStorage.removeItem('tdf-theme'); } catch (_) {}
    }
    wasm.tdf_set_theme(mode);
    document.querySelectorAll('[data-theme]').forEach((b) => {
      b.classList.toggle('active', b.dataset.theme === mode);
    });
  }

  function syncMuteUi() {
    soundBtn.textContent = audio.muted ? 'Off' : 'On';
    muteIcon.textContent = audio.muted ? 'MUTE' : 'SFX';
  }

  // Player count buttons (1-4 humans, NO AI)
  document.querySelectorAll('.pcount-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      playerCount = Number(btn.dataset.players) || 1;
      document.querySelectorAll('.pcount-btn').forEach((b) => b.classList.toggle('active', b === btn));
    });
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

  const openMenu = () => {
    renderScores();
    wasm.tdf_set_paused(true);
    if (!dlgMenu.open) dlgMenu.showModal();
  };
  document.getElementById('btn-menu').addEventListener('click', openMenu);
  document.getElementById('btn-picker-menu').addEventListener('click', openMenu);
  dlgMenu.addEventListener('close', () => {
    dlgMenu.returnValue = '';
    wasm.tdf_set_paused(false);
  });
  document.getElementById('menu-resume').addEventListener('click', () => dlgMenu.close());
  document.getElementById('menu-restart').addEventListener('click', () => {
    dlgMenu.close();
    onRestart(playerCount);
  });
  document.getElementById('menu-tables').addEventListener('click', () => {
    dlgMenu.close();
    renderCards();
    wasm.tdf_return_to_picker();
  });
  document.getElementById('menu-sound').addEventListener('click', () => {
    audio.unlock();
    audio.setMuted(!audio.muted);
    syncMuteUi();
  });
  document.getElementById('btn-mute').addEventListener('click', () => {
    audio.unlock();
    audio.setMuted(!audio.muted);
    syncMuteUi();
  });
  document.querySelectorAll('[data-theme]').forEach((b) => {
    b.addEventListener('click', () => applyTheme(b.dataset.theme));
  });
  document.querySelectorAll('[data-quality]').forEach((b) => {
    b.addEventListener('click', () => {
      const q = b.dataset.quality;
      wasm.tdf_set_quality(q);
      storage.set('quality', q);
      document.querySelectorAll('[data-quality]').forEach((x) => x.classList.toggle('active', x === b));
    });
  });

  initialsForm.addEventListener('submit', () => {
    const val = (initialsInput.value || 'ACE').toUpperCase().slice(0, 3);
    storage.saveScore(getCurrentSlug(), val, pendingScore);
    wasm.tdf_submit_initials(val);
    renderCards();
  });

  // Restore saved theme & quality
  let savedTheme = 'auto';
  try {
    const t = localStorage.getItem('tdf-theme');
    if (t === 'light' || t === 'dark') savedTheme = t;
  } catch (_) {}
  applyTheme(savedTheme);
  const savedQ = storage.get('quality', 'auto');
  document.querySelectorAll('[data-quality]').forEach((x) => x.classList.toggle('active', x.dataset.quality === savedQ));
  syncMuteUi();
  renderCards();

  return {
    getPlayerCount: () => playerCount,
    openMenu,
    toggleMenu: () => (dlgMenu.open ? dlgMenu.close() : openMenu()),
    toggleMute: () => { audio.setMuted(!audio.muted); syncMuteUi(); },
    applyTheme,
    openInitials: (score) => {
      pendingScore = score;
      initialsScore.textContent = fmtScore(score);
      if (!dlgInitials.open) dlgInitials.showModal();
    },
    renderCards,
  };
}
