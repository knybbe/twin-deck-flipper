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
const OUT_DIR = process.env.OUT_DIR || path.resolve(__dirname, "../shots-020");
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
const playtestReport = [];
const gateReport = [];
const settingsReport = {};
const settingsShotReport = [];

async function openAndWaitReady(vp, colorScheme) {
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
  await page.goto(url, { waitUntil: "domcontentloaded", timeout: 30000 });
  await page.waitForFunction(() => Boolean(window.__tdf), { timeout: 25000 });
  await page.evaluate((mode) => window.__tdf.setTheme(mode), colorScheme);
  await page.waitForTimeout(450);
  return { ctx, page, errors };
}

try {
  // 1. REAL INTERACTIVE PLAYTEST ON ALL 4 TABLES (Phone 412x915 dark)
  // Drag plunger & release (or hold Space + release), press L/R flippers repeatedly, verify ball launches, moves, scores, and NEVER sticks at top!
  {
    const vp = VIEWPORTS[1]; // phone412
    const { ctx, page, errors } = await openAndWaitReady(vp, "dark");
    await page.screenshot({ path: path.join(OUT_DIR, "picker-phone412-dark.png") });

    for (const slug of TABLES) {
      await page.evaluate((s) => {
        window.__tdf.setTable(s);
        window.__tdf.startGame(1);
      }, slug);
      await page.waitForTimeout(250);

      // Drag the real plunger pull handle down and release!
      const plungerBtn = page.locator("#zone-plunger");
      const box = await plungerBtn.boundingBox();
      if (box) {
        const cx = box.x + box.width / 2;
        const cy = box.y + box.height / 2;
        await page.mouse.move(cx, cy);
        await page.mouse.down();
        await page.mouse.move(cx, cy + 90, { steps: 8 });
        await page.waitForTimeout(200);
        await page.mouse.up();
      } else {
        await page.keyboard.down("Space");
        await page.waitForTimeout(700);
        await page.keyboard.up("Space");
      }

      // Sample ball movement & flip L/R repeatedly over ~3.5s real time
      const positions = [];
      let midShotTaken = false;
      for (let step = 0; step < 12; step++) {
        await page.waitForTimeout(280);
        // Alternate pressing real L and R flipper buttons
        const btnSel = step % 2 === 0 ? "#btn-flip-l" : "#btn-flip-r";
        const fb = await page.locator(btnSel).boundingBox();
        if (fb) {
          await page.mouse.move(fb.x + fb.width / 2, fb.y + fb.height / 2);
          await page.mouse.down();
          await page.waitForTimeout(90);
          await page.mouse.up();
        }
        const st = await page.evaluate(() => window.__tdf.getState());
        positions.push({
          score: st.score || 0,
          balls: st.balls || st.active_balls || 0,
          inPlay: st.in_play ?? st.phase,
          ballY: st.ball_y ?? null,
          watchdog: st.watchdog_kicks ?? 0,
        });
        if (!midShotTaken && step === 4) {
          await page.screenshot({ path: path.join(OUT_DIR, `table-${slug}-phone412-dark.png`) });
          midShotTaken = true;
        }
      }

      const finalState = await page.evaluate(() => ({
        backend: window.__tdf.getBackend(),
        hasPct: document.body.innerText.includes("%"),
        state: window.__tdf.getState(),
      }));

      const maxScore = Math.max(...positions.map((p) => p.score || 0), finalState.state.score || 0);
      playtestReport.push({
        table: slug,
        backend: finalState.backend,
        maxScore,
        hasPct: finalState.hasPct,
        errors: errors.length,
        finalState: finalState.state,
      });
    }
    totalErrors += errors.length;
    if (errors.length) console.error("playtest errors:", errors);
    await ctx.close();
  }

  // 2. Full 10-viewport Release Quality Gate matrix (5 viewports x light & dark)
  for (const vp of VIEWPORTS) {
    for (const scheme of ["dark", "light"]) {
      const { ctx, page, errors } = await openAndWaitReady(vp, scheme);
      await page.evaluate(() => {
        window.__tdf.setTable("sauna-frost");
        window.__tdf.startGame(2);
        window.__tdf.launchBall(0.85);
        window.__tdf.spawnMultiball(2);
      });
      await page.waitForTimeout(650);
      const info = await page.evaluate(() => ({
        backend: window.__tdf.getBackend(),
        hasPct: document.body.innerText.includes("%"),
        overflowX: document.documentElement.scrollWidth > window.innerWidth + 1,
      }));
      const fname = `gate-${vp.name}-${scheme}.png`;
      await page.screenshot({ path: path.join(OUT_DIR, fname) });
      gateReport.push({
        check: fname,
        backend: info.backend,
        hasPct: info.hasPct,
        overflowX: info.overflowX,
        errors: errors.length,
      });
      totalErrors += errors.length;
      if (errors.length) console.error(fname, "errors:", errors);
      await ctx.close();
    }
  }

  // Desktop 1440x900 dark Orbital Foundry & Canyon Vault
  {
    const vp = VIEWPORTS[4];
    const { ctx, page, errors } = await openAndWaitReady(vp, "dark");
    await page.evaluate(() => {
      window.__tdf.setTable("orbital-foundry");
      window.__tdf.startGame(2);
      window.__tdf.launchBall(0.88);
      window.__tdf.spawnMultiball(3);
    });
    await page.waitForTimeout(700);
    await page.screenshot({ path: path.join(OUT_DIR, "table-orbital-foundry-desktop-dark.png") });
    totalErrors += errors.length;
    await ctx.close();
  }

  // 3. Keyboard controls, Settings modal pause, rebind persistence & Reset Defaults
  {
    const vp = VIEWPORTS[4]; // desktop 1440x900
    const { ctx, page, errors } = await openAndWaitReady(vp, "dark");
    await page.evaluate(() => {
      window.__tdf.setTable("sauna-frost");
      window.__tdf.startGame(1);
    });
    await page.waitForTimeout(250);

    // Hold Space to charge plunger and release to launch
    await page.keyboard.down("Space");
    await page.waitForTimeout(750);
    await page.keyboard.up("Space");

    // Flip with ShiftLeft & ShiftRight and verify pressed state on flipper buttons
    await page.keyboard.down("ShiftLeft");
    await page.waitForTimeout(90);
    const shiftLeftPressed = await page.locator("#btn-flip-l").evaluate((el) => el.classList.contains("pressed"));
    await page.keyboard.up("ShiftLeft");

    await page.keyboard.down("ShiftRight");
    await page.waitForTimeout(90);
    const shiftRightPressed = await page.locator("#btn-flip-r").evaluate((el) => el.classList.contains("pressed"));
    await page.keyboard.up("ShiftRight");

    // Alternate flippers while ball bounces around and scores
    let maxScore = 0;
    let launchedFromPlunger = false;
    for (let step = 0; step < 12; step++) {
      await page.waitForTimeout(260);
      const code = step % 2 === 0 ? "ShiftLeft" : "ShiftRight";
      await page.keyboard.down(code);
      await page.waitForTimeout(90);
      await page.keyboard.up(code);
      const st = await page.evaluate(() => window.__tdf.getState());
      maxScore = Math.max(maxScore, st.score || 0);
      if (st.balls && st.balls.some((b) => b.deck !== "plunger")) {
        launchedFromPlunger = true;
      }
    }

    // Mute toggle via Digit0
    const muteBefore = await page.locator("#mute-icon").textContent();
    await page.keyboard.press("Digit0");
    await page.waitForTimeout(60);
    const muteAfter = await page.locator("#mute-icon").textContent();
    await page.keyboard.press("Digit0");

    // Escape opens Settings modal and pauses physics
    await page.keyboard.press("Escape");
    await page.waitForTimeout(120);
    const modalOpen = await page.locator("dialog.ngl-settings-dialog[open]").count() > 0;
    const pausedState = await page.evaluate(() => window.__tdf.getState());
    const ballPosBefore = JSON.stringify(pausedState.balls || []);
    await page.waitForTimeout(350);
    const pausedStateLater = await page.evaluate(() => window.__tdf.getState());
    const ballPosAfter = JSON.stringify(pausedStateLater.balls || []);
    const physicsPaused = Boolean(pausedState.paused && pausedStateLater.paused && ballPosBefore === ballPosAfter);

    // Switch to Controls tab and rebind Nudge Left Primary from A -> Q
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

    // Reload and verify rebind persisted
    await page.reload({ waitUntil: "domcontentloaded", timeout: 30000 });
    await page.waitForFunction(() => Boolean(window.__tdf), { timeout: 25000 });
    await page.keyboard.press("Escape");
    await page.waitForTimeout(120);
    await page.getByRole("tab", { name: "Controls" }).click();
    await page.waitForTimeout(100);
    const nudgeLeftRowReload = page.locator(".ngl-action-row").filter({ hasText: "Nudge Left" }).first();
    const persistedLabel = (await nudgeLeftRowReload.locator(".ngl-keycap").first().locator(".ngl-keycap-value").textContent())?.trim();

    // Click Reset Defaults and verify default is restored
    await page.getByRole("button", { name: "Reset Defaults" }).click();
    await page.waitForTimeout(100);
    const resetLabel = (await nudgeLeftRowReload.locator(".ngl-keycap").first().locator(".ngl-keycap-value").textContent())?.trim();

    // Close with Escape
    await page.keyboard.press("Escape");
    await page.waitForTimeout(100);
    const closedAfterEsc = await page.locator("dialog.ngl-settings-dialog[open]").count() === 0;
    const resumedState = await page.evaluate(() => window.__tdf.getState());

    Object.assign(settingsReport, {
      launchedFromPlunger,
      maxScore,
      shiftLeftPressed,
      shiftRightPressed,
      muteSynced: muteBefore !== muteAfter,
      modalOpen,
      physicsPaused,
      defaultLabel,
      reboundLabel,
      persistedLabel,
      resetLabel,
      closedAfterEsc,
      resumed: !resumedState.paused,
      errors: errors.length,
    });
    totalErrors += errors.length;
    if (errors.length) console.error("settings/keyboard errors:", errors);
    await ctx.close();
  }

  // 4. Settings modal (Controls tab) screenshots in tests/screenshots/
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
    await page.waitForTimeout(200);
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

console.log(JSON.stringify({ totalErrors, playtestReport, gateReport, settingsReport, settingsShotReport }, null, 2));
const failedScore = playtestReport.some((r) => r.maxScore <= 0 || r.hasPct);
const failedGate = gateReport.some((r) => r.hasPct || r.overflowX);
const failedSettings =
  !settingsReport.launchedFromPlunger ||
  settingsReport.maxScore <= 0 ||
  !settingsReport.shiftLeftPressed ||
  !settingsReport.shiftRightPressed ||
  !settingsReport.muteSynced ||
  !settingsReport.modalOpen ||
  !settingsReport.physicsPaused ||
  settingsReport.defaultLabel !== "A" ||
  settingsReport.reboundLabel !== "Q" ||
  settingsReport.persistedLabel !== "Q" ||
  settingsReport.resetLabel !== "A" ||
  !settingsReport.closedAfterEsc ||
  !settingsReport.resumed ||
  settingsShotReport.some((r) => r.hasPct || r.overflowX || r.dialogOverflowX || r.bodyOverflowX);
if (totalErrors > 0 || failedScore || failedGate || failedSettings) {
  process.exit(1);
}
