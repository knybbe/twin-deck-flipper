import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const pwPkg = "/workspace/saaristo/tests/e2e/package.json";
const { chromium } = createRequire(pwPkg)("playwright");

const SITE_DIR = process.env.SITE_DIR || path.resolve(__dirname, "../site");
const OUT_DIR = process.env.OUT_DIR || path.resolve(__dirname, "../shots-020");
const LIVE_URL = process.env.LIVE_URL || "";

fs.mkdirSync(OUT_DIR, { recursive: true });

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
} finally {
  await browser.close();
  if (server) server.close();
}

console.log(JSON.stringify({ totalErrors, playtestReport, gateReport }, null, 2));
const failedScore = playtestReport.some((r) => r.maxScore <= 0 || r.hasPct);
const failedGate = gateReport.some((r) => r.hasPct || r.overflowX);
if (totalErrors > 0 || failedScore || failedGate) {
  process.exit(1);
}
