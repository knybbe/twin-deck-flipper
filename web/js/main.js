import init, * as wasm from '../pkg/twin_deck_flipper.js';
import { PinballAudio } from './audio.js';
import { HudView } from './hud.js';
import { bindControls } from './controls.js';
import { initMenus } from './menus.js';

const ART_SLUGS = ['sauna-frost', 'orbital-foundry', 'archipelago-express', 'canyon-vault'];
const artSent = new Set();
const artInFlight = new Map();

function loadPlayfieldArt(slug) {
  const idx = ART_SLUGS.indexOf(slug);
  if (idx < 0 || artSent.has(idx)) return Promise.resolve();
  if (artInFlight.has(idx)) return artInFlight.get(idx);
  const p = (async () => {
    try {
      const img = new Image();
      img.src = `assets/playfields/${ART_SLUGS[idx]}.webp`;
      await img.decode();
      const c = document.createElement('canvas');
      c.width = img.naturalWidth;
      c.height = img.naturalHeight;
      const ctx = c.getContext('2d', { willReadFrequently: true });
      ctx.drawImage(img, 0, 0);
      const { data } = ctx.getImageData(0, 0, c.width, c.height);
      wasm.tdf_set_playfield_art(idx, c.width, c.height, new Uint8Array(data.buffer));
      artSent.add(idx);
    } catch (_) {
      // Procedural fallback remains active; never log console.error
    } finally {
      artInFlight.delete(idx);
    }
  })();
  artInFlight.set(idx, p);
  return p;
}

function showFatal(msg) {
  const el = document.getElementById('fatal-overlay');
  const txt = document.getElementById('fatal-msg');
  if (el && txt) {
    txt.textContent = String(msg);
    el.classList.remove('hidden');
  }
}

async function boot() {
  const params = new URLSearchParams(location.search);
  let currentSlug = params.get('table') || 'sauna-frost';
  const themeParam = params.get('theme');
  const freeze = params.get('freeze') === '1';
  const speedMul = Math.max(1, Math.min(8, Number(params.get('speed') || 1)));
  const seed = Number(params.get('seed') || (Math.floor(performance.now() * 1000) >>> 0)) >>> 0;
  const autostart = params.get('autostart') === '1';

  const mqDark = window.matchMedia('(prefers-color-scheme: dark)');
  let systemDark = mqDark.matches;

  const canvas = document.getElementById('gpu-canvas');
  const dpr = Math.min(window.devicePixelRatio || 1, 2.5);
  const w = Math.max(1, Math.floor(window.innerWidth * dpr));
  const h = Math.max(1, Math.floor(window.innerHeight * dpr));
  canvas.width = w;
  canvas.height = h;

  await init();

  let preferWebGpu = false;
  if (params.get('backend') !== 'webgl2' && navigator.gpu) {
    try {
      const a = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' });
      preferWebGpu = Boolean(a);
    } catch (_) {
      preferWebGpu = false;
    }
  }

  let backend;
  try {
    backend = await wasm.tdf_init(canvas, w, h, currentSlug, seed, systemDark, freeze, speedMul, preferWebGpu);
  } catch (err) {
    if (preferWebGpu) {
      const fresh = canvas.cloneNode(false);
      canvas.replaceWith(fresh);
      backend = await wasm.tdf_init(fresh, w, h, currentSlug, seed, systemDark, freeze, speedMul, false);
    } else {
      throw err;
    }
  }

  // Lazy-load playfield art immediately after WASM init
  loadPlayfieldArt(currentSlug);

  const audio = new PinballAudio();
  audio.setTable(currentSlug);
  const hud = new HudView();
  let controls = null;
  const menus = initMenus({
    wasm,
    audio,
    getCurrentSlug: () => currentSlug,
    setCurrentSlug: (s) => {
      currentSlug = s;
      audio.setTable(s);
      loadPlayfieldArt(s);
    },
    getBackend: () => backend,
    onRestart: (p) => {
      loadPlayfieldArt(currentSlug);
      wasm.tdf_start_game(p);
    },
    onBeforePause: () => {
      if (controls) controls.releaseAllHeld();
    },
  });
  hud.onInitialsOpen = menus.openInitials;

  if (themeParam === 'light' || themeParam === 'dark') {
    menus.applyTheme(themeParam);
  }
  mqDark.addEventListener('change', (e) => {
    systemDark = e.matches;
    wasm.tdf_set_system_dark(systemDark);
  });

  controls = bindControls({
    wasm,
    audio,
    settings: menus.settings,
    onPauseToggle: menus.toggleMenu,
    onMuteToggle: menus.toggleMute,
  });

  const handleResize = () => {
    const curDpr = Math.min(window.devicePixelRatio || 1, 2.5);
    const nw = Math.max(1, Math.floor(window.innerWidth * curDpr));
    const nh = Math.max(1, Math.floor(window.innerHeight * curDpr));
    canvas.width = nw;
    canvas.height = nh;
    wasm.tdf_resize(nw, nh);
  };
  window.addEventListener('resize', handleResize);

  // Public verification & debug hook
  window.__tdf = {
    setTable(slug) {
      currentSlug = slug;
      audio.setTable(slug);
      wasm.tdf_set_table(slug);
      loadPlayfieldArt(slug);
      menus.renderCards();
    },
    waitArt(slug) {
      return loadPlayfieldArt(slug || currentSlug);
    },
    startGame(players = 1) {
      loadPlayfieldArt(currentSlug);
      wasm.tdf_start_game(players);
    },
    launchBall(power = 0.85) {
      wasm.tdf_launch_ball(power);
    },
    spawnMultiball(count = 3) {
      wasm.tdf_spawn_multiball(count);
    },
    setTheme(mode) {
      menus.applyTheme(mode);
    },
    getBackend() {
      return wasm.tdf_get_backend();
    },
    getState() {
      try {
        return JSON.parse(wasm.tdf_get_state());
      } catch (_) {
        return {};
      }
    },
    fatal(msg) {
      showFatal(msg);
    },
  };

  if (autostart) {
    wasm.tdf_start_game(1);
  }

  let last = performance.now();
  const loop = (now) => {
    const dt = Math.min(0.05, Math.max(0, (now - last) / 1000));
    last = now;
    try {
      const raw = wasm.tdf_tick_and_render(dt);
      if (raw) {
        const msg = JSON.parse(raw);
        if (msg.hud) hud.update(msg.hud);
        if (msg.sfx && msg.sfx.length) audio.playBatch(msg.sfx);
      }
    } catch (err) {
      showFatal(err);
      return;
    }
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
}

boot().catch((err) => showFatal(err));
