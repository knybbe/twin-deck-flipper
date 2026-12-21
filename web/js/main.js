import init, * as wasm from '../pkg/twin_deck_flipper.js';
import { PinballAudio } from './audio.js';
import { HudView } from './hud.js';
import { bindControls } from './controls.js';
import { initMenus } from './menus.js';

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

  // Probe WebGPU adapter BEFORE creating a canvas context so falling back to WebGL2
  // never locks the canvas to an unusable WebGPU context.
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
  const audio = new PinballAudio();
  const hud = new HudView();
  let controls = null;
  const menus = initMenus({
    wasm,
    audio,
    getCurrentSlug: () => currentSlug,
    setCurrentSlug: (s) => { currentSlug = s; },
    getBackend: () => backend,
    onRestart: (p) => wasm.tdf_start_game(p),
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
      wasm.tdf_set_table(slug);
      menus.renderCards();
    },
    startGame(players = 1) {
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
