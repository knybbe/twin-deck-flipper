import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
function loadPlaywright() {
  const candidates = [
    process.env.PW_PACKAGE,
    "/workspace/saaristo/tests/e2e/package.json",
    "/Users/kny/pettu-lighthouse-011/tests/e2e/package.json",
    path.resolve(__dirname, "../package.json"),
  ].filter(Boolean);
  for (const cand of candidates) {
    if (fs.existsSync(cand)) {
      try {
        return createRequire(cand)("playwright");
      } catch (_) {}
    }
  }
  return createRequire(import.meta.url)("playwright");
}
const { chromium } = loadPlaywright();

const SITE_DIR = process.env.SITE_DIR || path.resolve(__dirname, "../site");
const OUT_DIR = process.env.OUT_DIR || path.resolve(__dirname, "../shots-042");
const SETTINGS_SHOTS_DIR = path.resolve(__dirname, "screenshots");
const LIVE_URL = process.env.LIVE_URL || "";

fs.mkdirSync(OUT_DIR, { recursive: true });
fs.mkdirSync(SETTINGS_SHOTS_DIR, { recursive: true });

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".css": "text/css; charset=utf-8",
  ".png": "image/png",
  ".webp": "image/webp",
  ".svg": "image/svg+xml",
};

function startServer() {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const urlPath = (req.url || "/").split("?")[0];
      const rel = urlPath === "/" ? "index.html" : urlPath.replace(/^\/+/, "");
      const fp = path.join(SITE_DIR, rel);
      if (fs.existsSync(fp) && fs.statSync(fp).isFile()) {
        const ext = path.extname(fp);
        res.writeHead(200, { "Content-Type": MIME[ext] || "application/octet-stream" });
        fs.createReadStream(fp).pipe(res);
      } else {
        res.writeHead(404);
        res.end("Not found");
      }
    });
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, url: "http://127.0.0.1:" + addr.port + "/" });
    });
  });
}

const TABLES = [
  "sauna-frost",
  "orbital-foundry",
  "archipelago-express",
  "canyon-vault",
];

const VIEWPORTS = [
  { name: "phone360", width: 360, height: 780, isMobile: true, hasTouch: true },
  { name: "phone412", width: 412, height: 915, isMobile: true, hasTouch: true },
  { name: "phone_land", width: 844, height: 390, isMobile: true, hasTouch: true },
  { name: "tablet", width: 820, height: 1180, isMobile: false, hasTouch: true },
  { name: "desktop", width: 1440, height: 900, isMobile: false, hasTouch: false },
];

function rectsOverlap(a, b) {
  return a.x0 < b.x1 && a.x1 > b.x0 && a.y0 < b.y1 && a.y1 > b.y0;
}

const { server, url } = LIVE_URL ? { server: null, url: LIVE_URL } : await startServer();

const browser = await chromium.launch({
  headless: true,
  args: [
    "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader",
    "--ignore-gpu-blocklist",
  ],
});

let totalErrors = 0;
const touchPlaytest = [];
const kbPlaytest = [];
const gateReport = [];
const settingsReport = {};
const settingsShotReport = [];

async function openAndWaitReady(vp, colorScheme, extraQuery = "") {
  const ctx = await browser.newContext({
    viewport: { width: vp.width, height: vp.height },
    deviceScaleFactor: vp.isMobile ? 2 : 1,
    isMobile: vp.isMobile,
    hasTouch: vp.hasTouch,
    colorScheme,
  });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push("pageerror: " + e.message));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push("console.error: " + m.text());
  });
  await page.goto(url + extraQuery, { waitUntil: "domcontentloaded", timeout: 30000 });
  await page.waitForFunction(() => Boolean(window.__tdf), { timeout: 25000 });
  await page.evaluate((mode) => window.__tdf.setTheme(mode), colorScheme);
  await page.waitForTimeout(350);
  return { ctx, page, errors };
}

try {
  // 1. Live TOUCH playtest on ALL 4 tables (phone412 dark, captures {slug}-phone412.png)
  {
    const vp = VIEWPORTS[1];
    const { ctx, page, errors } = await openAndWaitReady(vp, "dark", "?speed=2");
    await page.screenshot({ path: path.join(OUT_DIR, "picker-phone412-dark.png") });

    for (const slug of TABLES) {
      await page.evaluate(async (s) => {
        window.__tdf.setTable(s);
        await window.__tdf.waitArt(s);
        window.__tdf.startGame(1);
      }, slug);
      await page.waitForTimeout(300);

      // Drag real plunger handle down and release
      const plungerBtn = page.locator("#zone-plunger");
      const box = await plungerBtn.boundingBox();
      if (box) {
        const cx = box.x + box.width / 2;
        const cy = box.y + box.height / 2;
        await page.mouse.move(cx, cy);
        await page.mouse.down();
        await page.mouse.move(cx, cy + 95, { steps: 8 });
        await page.waitForTimeout(160);
        await page.mouse.up();
      }

      let maxScore = 0;
      let aliveSteps = 0;
      let midShot = false;
      for (let step = 0; step < 18; step++) {
        await page.waitForTimeout(300);
        const btnSel = step % 2 === 0 ? "#btn-flip-l" : "#btn-flip-r";
        const fb = await page.locator(btnSel).boundingBox();
        if (fb) {
          await page.mouse.move(fb.x + fb.width / 2, fb.y + fb.height / 2);
          await page.mouse.down();
          await page.waitForTimeout(80);
          await page.mouse.up();
        }
        const st = await page.evaluate(() => window.__tdf.getState());
        maxScore = Math.max(maxScore, st.score || 0);
        if (st.balls && st.balls.length > 0 && st.balls.some((b) => b.deck !== "plunger")) {
          aliveSteps++;
        }
        if (!midShot && step === 5) {
          await page.screenshot({ path: path.join(OUT_DIR, `${slug}-phone412.png`) });
          midShot = true;
        }
      }

      const finalInfo = await page.evaluate(() => ({
        backend: window.__tdf.getBackend(),
        hasPct: document.body.innerText.includes("%"),
        dmdText: (document.getElementById("dmd-line")?.textContent || "").trim(),
        state: window.__tdf.getState(),
      }));

      touchPlaytest.push({
        table: slug,
        backend: finalInfo.backend,
        artLoaded: Boolean(finalInfo.state.artLoaded),
        dmdObjective: finalInfo.state.objective || finalInfo.dmdText,
        maxScore,
        aliveSteps,
        hasPct: finalInfo.hasPct,
        errors: errors.length,
      });
    }
    totalErrors += errors.length;
    if (errors.length) console.error("touch playtest errors:", errors);
    await ctx.close();
  }

  // 2. Live KEYBOARD playtest on ALL 4 tables (desktop 1440x900 dark, captures {slug}-desktop.png)
  {
    const vp = VIEWPORTS[4];
    const { ctx, page, errors } = await openAndWaitReady(vp, "dark", "?speed=2");
    for (const slug of TABLES) {
      await page.evaluate(async (s) => {
        window.__tdf.setTable(s);
        await window.__tdf.waitArt(s);
        window.__tdf.startGame(1);
      }, slug);
      await page.waitForTimeout(250);

      await page.keyboard.down("Space");
      await page.waitForTimeout(650);
      await page.keyboard.up("Space");

      let maxScore = 0;
      let aliveSteps = 0;
      let midShot = false;
      for (let step = 0; step < 18; step++) {
        await page.waitForTimeout(300);
        const key = step % 2 === 0 ? "KeyZ" : "Slash";
        const fallback = step % 2 === 0 ? "ShiftLeft" : "ShiftRight";
        await page.keyboard.down(fallback);
        await page.waitForTimeout(80);
        await page.keyboard.up(fallback);
        void key;
        const st = await page.evaluate(() => window.__tdf.getState());
        maxScore = Math.max(maxScore, st.score || 0);
        if (st.balls && st.balls.length > 0 && st.balls.some((b) => b.deck !== "plunger")) {
          aliveSteps++;
        }
        if (!midShot && step === 5) {
          await page.screenshot({ path: path.join(OUT_DIR, `${slug}-desktop.png`) });
          midShot = true;
        }
      }

      const finalInfo = await page.evaluate(() => ({
        backend: window.__tdf.getBackend(),
        hasPct: document.body.innerText.includes("%"),
        dmdText: (document.getElementById("dmd-line")?.textContent || "").trim(),
        state: window.__tdf.getState(),
      }));

      kbPlaytest.push({
        table: slug,
        backend: finalInfo.backend,
        artLoaded: Boolean(finalInfo.state.artLoaded),
        dmdObjective: finalInfo.state.objective || finalInfo.dmdText,
        maxScore,
        aliveSteps,
        hasPct: finalInfo.hasPct,
        errors: errors.length,
      });
    }
    totalErrors += errors.length;
    if (errors.length) console.error("keyboard playtest errors:", errors);
    await ctx.close();
  }

  // 3. Full 10-viewport light/dark quality gate + DMD/button non-overlap against projected rects
  for (const vp of VIEWPORTS) {
    for (const scheme of ["dark", "light"]) {
      const { ctx, page, errors } = await openAndWaitReady(vp, scheme);
      await page.evaluate(async () => {
        window.__tdf.setTable("sauna-frost");
        await window.__tdf.waitArt("sauna-frost");
        window.__tdf.startGame(2);
        window.__tdf.launchBall(0.85);
        window.__tdf.spawnMultiball(2);
      });
      await page.waitForTimeout(550);

      const info = await page.evaluate(() => {
        const vw = window.innerWidth;
        const vh = window.innerHeight;
        const toNorm = (el) => {
          if (!el || el.classList.contains("hidden")) return null;
          const r = el.getBoundingClientRect();
          if (r.width <= 0 || r.height <= 0) return null;
          return { x0: r.left / vw, x1: r.right / vw, y0: r.top / vh, y1: r.bottom / vh };
        };
        const dmdRect = toNorm(document.querySelector(".dmd-screen"));
        const btnLRect = toNorm(document.getElementById("btn-flip-l"));
        const btnRRect = toNorm(document.getElementById("btn-flip-r"));
        const st = window.__tdf.getState();
        return {
          backend: window.__tdf.getBackend(),
          artLoaded: Boolean(st.artLoaded),
          hasPct: document.body.innerText.includes("%"),
          overflowX: document.documentElement.scrollWidth > window.innerWidth + 1,
          dmdRect,
          btnLRect,
          btnRRect,
          projected: st.rects || null,
        };
      });

      let overlap = false;
      if (info.projected) {
        for (const uiRect of [info.dmdRect, info.btnLRect, info.btnRRect]) {
          if (!uiRect) continue;
          for (const key of ["flippers", "slings", "plungerTip"]) {
            if (info.projected[key] && rectsOverlap(uiRect, info.projected[key])) {
              overlap = true;
            }
          }
        }
      }

      const fname = `gate-${vp.name}-${scheme}.png`;
      await page.screenshot({ path: path.join(OUT_DIR, fname) });
      gateReport.push({
        check: fname,
        backend: info.backend,
        artLoaded: info.artLoaded,
        hasPct: info.hasPct,
        overflowX: info.overflowX,
        overlap,
        errors: errors.length,
      });
      totalErrors += errors.length;
      if (errors.length) console.error(fname, "errors:", errors);
      await ctx.close();
    }
  }

  // 4. Settings modal pause, rebind persistence & Reset Defaults
  {
    const vp = VIEWPORTS[4];
    const { ctx, page, errors } = await openAndWaitReady(vp, "dark");
    await page.evaluate(() => {
      window.__tdf.setTable("sauna-frost");
      window.__tdf.startGame(1);
    });
    await page.waitForTimeout(250);

    await page.keyboard.down("Space");
    await page.waitForTimeout(600);
    await page.keyboard.up("Space");

    await page.keyboard.down("ShiftLeft");
    await page.waitForTimeout(80);
    const shiftLeftPressed = await page.locator("#btn-flip-l").evaluate((el) => el.classList.contains("pressed"));
    await page.keyboard.up("ShiftLeft");

    await page.keyboard.down("ShiftRight");
    await page.waitForTimeout(80);
    const shiftRightPressed = await page.locator("#btn-flip-r").evaluate((el) => el.classList.contains("pressed"));
    await page.keyboard.up("ShiftRight");

    const muteBefore = await page.locator("#mute-icon").textContent();
    await page.keyboard.press("Digit0");
    await page.waitForTimeout(60);
    const muteAfter = await page.locator("#mute-icon").textContent();
    await page.keyboard.press("Digit0");

    await page.keyboard.press("Escape");
    await page.waitForTimeout(120);
    const modalOpen = (await page.locator("dialog.ngl-settings-dialog[open]").count()) > 0;
    const pausedState = await page.evaluate(() => window.__tdf.getState());
    const ballPosBefore = JSON.stringify(pausedState.balls || []);
    await page.waitForTimeout(300);
    const pausedStateLater = await page.evaluate(() => window.__tdf.getState());
    const ballPosAfter = JSON.stringify(pausedStateLater.balls || []);
    const physicsPaused = Boolean(pausedState.paused && pausedStateLater.paused && ballPosBefore === ballPosAfter);

    // Ball Speed setting check in Game tab (Standard default -> Fast -> persisted -> Standard)
    await page.getByRole("tab", { name: "Game" }).click();
    await page.waitForTimeout(100);
    const defaultSpeed = (await page.evaluate(() => window.__tdf.getState().ballSpeed)) || "";
    await page.screenshot({ path: path.join(OUT_DIR, "settings-game-desktop.png") });
    await page.locator('[data-speed="fast"]').click();
    await page.waitForTimeout(100);
    const fastSpeed = (await page.evaluate(() => window.__tdf.getState().ballSpeed)) || "";

    await page.getByRole("tab", { name: "Controls" }).click();
    await page.waitForTimeout(100);
    const nudgeLeftRow = page.locator(".ngl-action-row").filter({ hasText: "Nudge Left" }).first();
    const primaryKeycap = nudgeLeftRow.locator(".ngl-keycap").first();
    const defaultLabel = (await primaryKeycap.locator(".ngl-keycap-value").textContent())?.trim();
    await primaryKeycap.click();
    await page.waitForTimeout(80);
    await page.keyboard.press("KeyQ");
    await page.waitForTimeout(100);
    const reboundLabel = (await primaryKeycap.locator(".ngl-keycap-value").textContent())?.trim();

    await page.reload({ waitUntil: "domcontentloaded", timeout: 30000 });
    await page.waitForFunction(() => Boolean(window.__tdf), { timeout: 25000 });
    await page.keyboard.press("Escape");
    await page.waitForTimeout(120);
    const persistedSpeed = (await page.evaluate(() => window.__tdf.getState().ballSpeed)) || "";
    await page.getByRole("tab", { name: "Game" }).click();
    await page.waitForTimeout(80);
    await page.locator('[data-speed="relaxed"]').click();
    await page.waitForTimeout(80);
    const relaxedSpeed = (await page.evaluate(() => window.__tdf.getState().ballSpeed)) || "";
    await page.locator('[data-speed="standard"]').click();
    await page.waitForTimeout(80);
    const resetSpeed = (await page.evaluate(() => window.__tdf.getState().ballSpeed)) || "";
    await page.getByRole("tab", { name: "Controls" }).click();
    await page.waitForTimeout(100);
    const nudgeLeftRowReload = page.locator(".ngl-action-row").filter({ hasText: "Nudge Left" }).first();
    const persistedLabel = (await nudgeLeftRowReload.locator(".ngl-keycap").first().locator(".ngl-keycap-value").textContent())?.trim();

    await page.getByRole("button", { name: "Reset Defaults" }).click();
    await page.waitForTimeout(100);
    const resetLabel = (await nudgeLeftRowReload.locator(".ngl-keycap").first().locator(".ngl-keycap-value").textContent())?.trim();

    await page.keyboard.press("Escape");
    await page.waitForTimeout(100);
    const closedAfterEsc = (await page.locator("dialog.ngl-settings-dialog[open]").count()) === 0;
    const resumedState = await page.evaluate(() => window.__tdf.getState());

    Object.assign(settingsReport, {
      shiftLeftPressed,
      shiftRightPressed,
      muteSynced: muteBefore !== muteAfter,
      modalOpen,
      physicsPaused,
      defaultLabel,
      reboundLabel,
      persistedLabel,
      resetLabel,
      defaultSpeed,
      fastSpeed,
      relaxedSpeed,
      persistedSpeed,
      resetSpeed,
      closedAfterEsc,
      resumed: !resumedState.paused,
      errors: errors.length,
    });
    totalErrors += errors.length;
    if (errors.length) console.error("settings/keyboard errors:", errors);
    await ctx.close();
  }

  // 5. Settings modal (Controls tab) screenshots
  const settingsShots = [
    { file: "settings-phone-light.png", vp: VIEWPORTS[1], scheme: "light" },
    { file: "settings-phone-dark.png", vp: VIEWPORTS[1], scheme: "dark" },
    { file: "settings-desktop-light.png", vp: VIEWPORTS[4], scheme: "light" },
    { file: "settings-desktop-dark.png", vp: VIEWPORTS[4], scheme: "dark" },
  ];
  for (const s of settingsShots) {
    const { ctx, page, errors } = await openAndWaitReady(s.vp, s.scheme);
    await page.keyboard.press("Escape");
    await page.waitForTimeout(150);
    await page.getByRole("tab", { name: "Controls" }).click();
    await page.waitForTimeout(180);
    const info = await page.evaluate(() => {
      const dlg = document.querySelector("dialog.ngl-settings-dialog");
      const body = dlg?.querySelector(".ngl-settings-body");
      return {
        hasPct: document.body.innerText.includes("%"),
        overflowX: document.documentElement.scrollWidth > window.innerWidth + 1,
        dialogOverflowX: dlg ? dlg.scrollWidth > dlg.clientWidth + 1 : true,
        bodyOverflowX: body ? body.scrollWidth > body.clientWidth + 1 : true,
      };
    });
    await page.screenshot({ path: path.join(SETTINGS_SHOTS_DIR, s.file) });
    settingsShotReport.push({ file: s.file, ...info, errors: errors.length });
    totalErrors += errors.length;
    if (errors.length) console.error(s.file, "errors:", errors);
    await ctx.close();
  }
} finally {
  await browser.close();
  if (server) server.close();
}

console.log(JSON.stringify({ totalErrors, touchPlaytest, kbPlaytest, gateReport, settingsReport, settingsShotReport }, null, 2));

const failedTouch = touchPlaytest.some((r) => r.maxScore <= 0 || !r.artLoaded || !r.dmdObjective || r.hasPct || r.aliveSteps < 3);
const failedKb = kbPlaytest.some((r) => r.maxScore <= 0 || !r.artLoaded || !r.dmdObjective || r.hasPct || r.aliveSteps < 3);
const failedGate = gateReport.some((r) => r.hasPct || r.overflowX || r.overlap || !r.artLoaded);
const failedSettings =
  !settingsReport.shiftLeftPressed ||
  !settingsReport.shiftRightPressed ||
  !settingsReport.muteSynced ||
  !settingsReport.modalOpen ||
  !settingsReport.physicsPaused ||
  settingsReport.defaultLabel !== "A" ||
  settingsReport.reboundLabel !== "Q" ||
  settingsReport.persistedLabel !== "Q" ||
  settingsReport.resetLabel !== "A" ||
  settingsReport.defaultSpeed !== "standard" ||
  settingsReport.fastSpeed !== "fast" ||
  settingsReport.persistedSpeed !== "fast" ||
  settingsReport.relaxedSpeed !== "relaxed" ||
  settingsReport.resetSpeed !== "standard" ||
  !settingsReport.closedAfterEsc ||
  !settingsReport.resumed ||
  settingsShotReport.some((r) => r.hasPct || r.overflowX || r.dialogOverflowX || r.bodyOverflowX);

if (totalErrors > 0 || failedTouch || failedKb || failedGate || failedSettings) {
  process.exit(1);
}
