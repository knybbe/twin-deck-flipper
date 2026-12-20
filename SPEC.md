# Twin-Deck Flipper — Product & Technical Specification

| | |
|---|---|
| **Version** | 0.1.0 · **Preview** |
| **Studio** | Newborg Game Labs |
| **Repository** | `knybbe/twin-deck-flipper` |
| **Licence** | Proprietary, all rights reserved. See `LICENSE` |
| **Stack** | Rust (stable, 2021 edition) · `wgpu` (WebGPU, with a WebGL2 fallback) · `wasm-bindgen` · WGSL shaders · HTML/CSS/JS overlay for the HUD, touch controls and Web Audio |
| **Target** | `wasm32-unknown-unknown`, running in mobile browsers first (iOS Safari 17+, Android Chrome 120+), then desktop Chrome, Edge, Firefox and Safari |
| **Status** | Implementation-ready |

---

## 0. Summary

Twin-Deck Flipper is a **3D physically based pinball game** that runs in the browser. Its visual quality target is that of current commercial digital pinball. Every table is a modelled 3D cabinet with two playfields:

* a **Lower Deck**;
* a translucent acrylic **Upper Deck**, raised on four turned metal pillars 0.16 W above the Lower Deck.

A fixed perspective camera looks up the tilted cabinet from behind the lockbar. It frames the **whole** cabinet at every viewport, so there is no scrolling, panning, zooming or ball-follow.

Rendering uses a custom `wgpu` pipeline written in WGSL:

* Cook-Torrance GGX PBR shading;
* a procedural HDR environment cubemap for chrome reflections;
* a shadow-mapped key light;
* up to 16 dynamic point lights;
* HDR bloom;
* ACES filmic tonemapping.

All textures, meshes, environment maps and sounds are generated procedurally at startup. **The game ships no image, model or audio files.** The HUD, menus and touch controls are crisp HTML/CSS laid over a full-viewport canvas.

Four original tables, 1–4 human players taking turns (pass-and-play), 3 balls per game.

### 0.1 Hard rules (non-negotiable)

1. **True 3D.** Every playfield element is a lit, shadowed 3D mesh drawn through the wgpu PBR pipeline. There is no 2D sprite or vector rendering path for game objects. Only the HTML overlay (HUD, menus, buttons) is 2D.
2. **The full table is always visible.** That means the whole cabinet, both decks, all flippers, all ramps and every ball, at all reference viewports (§8.1), in both light and dark mode. The camera is static during play; the only motion is the short nudge shake.
3. **Both backends work.** The game must run with no errors on WebGPU **and** WebGL2:
   * The instance is created with `wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL`.
   * On WebGL2, the device uses `wgpu::Limits::downlevel_webgl2_defaults()`.
   * This includes headless Chromium with SwiftShader under Playwright.
4. **No flat-colour playfields.** Every playfield surface has procedurally generated albedo, normal, roughness/metal/AO and emissive maps. The Lower Deck maps are 1024×2048.
5. **No percentage text anywhere.** The `%` character never appears in rendered or DOM text. Plunger power is shown only as a 12-segment bar.
6. **No AI players.** Only 1–4 human players, pass-and-play.
7. **100% original IP.** No third-party brands, names, characters, art, music, sounds or table layouts. Commercial products are referenced in this document only as a quality benchmark.
8. **Balls never tunnel** through flippers, walls, bumpers or targets, up to the speed clamp.
9. **Strict module boundaries.** `src/physics/`, `src/tables/` and `src/game/` have **zero** dependency on `wgpu`, `web_sys`, `js_sys`, `wasm_bindgen` or `glam`. Only `src/render/gpu/` may name `wgpu`. `scripts/verify.sh` enforces both rules.
10. **Zero console errors and zero page errors** in every e2e run, on both backends.

### 0.2 Visual quality bar

The visual bar is the **v0.1.0 Release Quality Gate**, checked by reviewing the Playwright screenshots (§12.2) against these points:

* Chrome balls show sharp reflections of the room lights and of the playfield art beneath them. The highlights shift as the balls roll.
* Metal (rails, posts, pillars, wireforms, flipper caps) reads clearly as chrome, brass or brushed steel. It never looks like flat grey.
* Soft shadows ground the balls, bumpers, ramps and the Upper Deck. The Upper Deck's shadow makes it clearly read as raised.
* Lit inserts, bumper caps, neon and jackpot effects glow with visible bloom, without washing out the art.
* Each table has a distinct, illustrated look: wood grain, brushed metal, felt, stone, and painted art with bevelled inserts.
* The HUD and buttons are pin-sharp at device pixel ratio (DPR) 3 and never cover the flippers, slingshots or plunger tip.

### 0.3 Out of scope for v0.1.0

* Online leaderboards, accounts and network play.
* AI opponents.
* Image, model or audio asset files (everything is procedural).
* A table editor.
* Gamepad input (the input layer is kept open so it can be added later).
* VR or AR.
* Free camera or alternate camera presets.
* A dot-matrix display (DMD) or backglass screen. The HUD replaces both.

---

## 1. User-Facing Feature Map

| # | Feature | What the player sees and does | Module(s) | Acceptance |
|---|---|---|---|---|
| F1 | Full-cabinet 3D framing | A perspective view of the whole cabinet from behind the lockbar. It never scrolls and fits every viewport | `render::camera` | U-R03, AT-02 |
| F2 | Elevated Upper Deck | A tinted bevelled acrylic deck on 4 metal pillars, 0.16 W above the Lower Deck. It casts a soft shadow, and you can see the Lower Deck through it | `render::scene`, `tables` | AT-02, AT-03 |
| F3 | PBR + reflections + bloom | Chrome balls and rails reflect the environment and the playfield. Inserts and neon glow | `render::gpu` | AT-02, AT-18 |
| F4 | Twin flipper buttons | Round buttons ≥ 68 px at the bottom-left and bottom-right. They glow when pressed and work with multi-touch | `web/js/controls.js` | AT-04 |
| F5 | Linked flippers | Left fires the lower-left **and** upper-left flippers. Right fires the lower-right **and** upper-right flippers | `game::input`, `physics::flipper` | U-01b, AT-05 |
| F6 | Side nudge | Touch zones at mid-height along the cabinet edges. A nudge shakes the cabinet, pushes the ball sideways and flashes a glowing edge | `web/js/controls.js`, `game::tilt` | U-07, AT-06 |
| F7 | Tilt | WARNING, then DANGER, then TILT. TILT locks the flippers until every ball has drained | `game::tilt` | U-08, U-09, AT-06 |
| F8 | Plunger | Drag down on the plunger lane. The 3D spring compresses and a 12-segment power bar fills, with no text | `web/js/controls.js`, `game::plunger` | U-12, AT-07 |
| F9 | Keyboard | Left/Z, Right//, Space/Down, A/D or LShift/RShift, M, Esc/P | `web/js/controls.js` | AT-08 |
| F10 | 1–4 players | Pass-and-play, 3 balls each, with a "Pass to Player N" card between turns | `game::players` | U-15, AT-09 |
| F11 | High scores | Top 5 per table in localStorage, with 3-letter initials | `game::hiscore`, `web/js/storage.js` | U-14, AT-10 |
| F12 | Ball save | A shield for about 8 s after launch. A drained ball is returned automatically | `game::ballsave` | U-10, AT-11 |
| F13 | Combos & multiplier | ×N combo ribbon. Table multiplier 1×–8× | `game::scoring` | U-11 |
| F14 | Bonus tally | Itemised count-up at the end of each ball. Holding both flippers skips it | `game::bonus` | AT-12 |
| F15 | Multiball | A lock-and-release multiball on each table (2–4 balls) with jackpots | `game::multiball` | U-05, U-06, AT-13 |
| F16 | Deck transits | 3D ramps, wireforms, lifts and drop-hole subways carry balls between decks | `physics::transit`, `tables` | U-03, U-04 |
| F17 | Synth audio | Mechanical flipper clack, bumper pop, bell chimes, spinner, whoosh, lock, fanfare, tilt buzz, plunger spring. Panned in stereo by table position | `web/js/audio.js` | AT-14 |
| F18 | Mute | `M` key or the speaker icon. The setting persists | `web/js/audio.js` | AT-14 |
| F19 | Pause / menu | Esc/P or the ☰ icon. Resume, Restart, Sound, Theme, Quality, High Scores, Tables, About | `web/js/menus.js` | AT-15 |
| F20 | Light & dark mode | Auto (follows `prefers-color-scheme`), Light or Dark. Switches the room lighting, exposure, bloom and HUD theme | `render::theme`, `web/css` | AT-02 |
| F21 | Table picker | 4 cards with procedural thumbnails and top scores. The focused table renders live in 3D behind them | `web/js/menus.js`, `render` | AT-16 |
| F22 | Preview badge | A `PREVIEW` pill and a "Newborg Game Labs · v0.1.0" credit | `web/index.html` | AT-16 |

---

## 2. Coordinate Systems & Shared Geometry

### 2.1 Frames

**1. Physics frame (2D, per deck).** Normalised playfield coordinates `(nx, ny)`:

* `(0,0)` is the top-left (back) corner of the playfield and `(1,1)` is the bottom-right (front, at the player). +y points **down the table, towards the player**.
* The cabinet aspect is **W : L = 1 : 2**.
* **Physics world units:** 1 unit = table width `W`, and `world = (nx, 2·ny)`.
* Lengths, radii and speeds are in **W** (or W/s) unless they are marked `ny`.
* Angles: 0 rad = +x, and positive = clockwise when viewed from above.
* **Mirror rule:** decks are centred on `nx = 0.45`, so `x_R = 0.90 − x_L` unless an element is listed separately.

**2. Table frame (3D, right-handed, Z-up).** This frame is used for meshes, heights and rendering:

* `X = nx` (W), `Y = 2·(1 − ny)` (W), with Y = 0 at the front and 2 at the back. `Z` is the height above the Lower Deck surface (W).
* Helper: `tables::to_table3(nx, ny, z) -> [f32; 3]`. It is pure and lives in `tables`.

**3. World frame (3D, Z-up).**

* `world = T_shake · R_x(+6.5°) · table`. The playfield **pitch is 6.5°**, so the back of the table sits higher than the front.
* `T_shake` is the nudge shake translation (§7.12).
* 1 world unit = 1 W, and W corresponds to 0.51 m in reality. Physical light falloff uses this scale.

**4. Camera.** See §7.4. Clip space follows wgpu conventions: z in 0..1. wgpu/naga handles the conversion to GL clip space automatically.

**Tolerance.** Each table's coordinates may be tuned by up to **±0.01** in `nx`/`ny` and **±0.02 W** in height during playtesting. Larger changes need a spec update.

### 2.2 Vertical stack (table frame Z, in W)

| Layer | Z | Notes |
|---|---|---|
| Lower Deck surface | 0.000 | Physics plane `Deck::Lower` |
| Ball centre (on deck) | +0.026 | `BALL_R` |
| Lower guide walls / wood rails | 0.000–0.050 | Rendered height |
| Lower posts, rubbers | Rubber ring centre at +0.020, post top at +0.060 | |
| Pop bumper cap top | +0.085 | |
| Upper Deck plate underside | +0.148 | 0.012 W thick acrylic |
| **Upper Deck surface** | **+0.160** | Physics plane `Deck::Upper`. Harbor Deck adds +3° extra pitch, so its back edge is higher (§6.3) |
| Upper ball centre | +0.186 | |
| Ramp floors over Upper play area | ≥ +0.225 | Clearance rule (§2.5) |
| Highest ramp wall top | ≤ +0.390 | |
| Cabinet side walls, back wall, glass | Front +0.10, rising linearly to +0.44 by `Y = 0.90`, then constant | The "sightline cut" that keeps the lower flippers visible |
| Lockbar top | +0.10 at `Y = −0.10` | |

### 2.3 Shared cabinet shell (all tables unless overridden)

#### Lower Deck (`Deck::Lower`)

| Element | Geometry |
|---|---|
| Outer wall | Polyline `(0.02,0.10)→(0.02,0.62)→(0.04,0.70)→(0.04,0.88)→(0.27,0.975)`, mirrored on the right up to the plunger wall. Top corners are arcs with r = 0.10 W centred at `(0.12,0.05)` and `(0.78,0.05)` |
| Top orbit lane | Between the outer top wall `ny 0.004` and the plate perimeter wall `ny 0.045` (a 0.082 W channel) |
| Left orbit lane | `nx 0.02–0.095`, `ny 0.05–0.50`. The mouth at `ny 0.50` opens up-left |
| Right orbit lane | `nx 0.805–0.88`, `ny 0.05–0.50`. The mouth at `ny 0.50` opens up-right |
| Plate perimeter wall | Lower-deck brushed-metal guide wall, 0.05 W tall, along the plate outline. Its front run at `ny 0.475` spans `nx 0.095–0.805` and opens only at ramp mouths. **Lower-deck balls can never travel under the plate.** |
| Plunger lane | Channel `nx 0.89–0.97`. Inner wall at `nx 0.88–0.89`, from `ny 0.10` to `0.965`. Ball rest point `(0.93,0.925)`. The plunger tip rests at `ny 0.945` and pulls back at most `0.035 ny` |
| Plunger top | Deflector arc centred at `(0.83,0.10)`, r = 0.11 W. A one-way gate at `ny 0.11`, `nx 0.89–0.97`, lets the ball pass upward only |
| Lower flippers | Pivots L `(0.305,0.905)` and R `(0.595,0.905)`. Length 0.115 W, base r 0.022 W, tip r 0.012 W, height 0.034 W. Rest +30° (down-inward), up −25°. The rest-tip gap is 0.067 W |
| Slingshots | Left triangle `(0.20,0.74),(0.20,0.83),(0.27,0.868)`. The active kicker face runs `(0.205,0.74)→(0.27,0.865)`. Mirrored on the right |
| Inlanes / outlanes | Divider posts at `nx 0.11` and `0.79`, `ny 0.72–0.86`. Outlanes `0.04–0.11` and `0.79–0.86`. Inlanes `0.11–0.20` and `0.70–0.79`. The inlane guide ends at `(0.27,0.885)` |
| Drain | Sensor segment at `ny 0.985`, `nx 0.04–0.86`, hidden under the 3D apron |
| Return-rail exits | L-inlane exit `(0.155,0.725)`, v = (0, 0.9) W/s. R-inlane exit `(0.745,0.725)`, v = (0, 0.9) W/s |

#### Upper Deck plate (`Deck::Upper`)

| Element | Geometry |
|---|---|
| Plate bounds | Rectangle `nx 0.095–0.805`, `ny 0.045–0.47`. Top corners r = 0.06 W. 0.012 W thick, with a 0.006 W chamfered rim. **42.5% of the cabinet length** |
| Pillars ×4 | Turned-metal lathe pillars at `(0.125,0.075)`, `(0.775,0.075)`, `(0.125,0.445)`, `(0.775,0.445)`. Height 0.148 W, shaft r 0.010, base flange r 0.020, top collar r 0.016. Visual only: they stand under the plate, where Lower-Deck balls cannot go |
| Upper flippers | Pivots L `(0.335,0.425)` and R `(0.565,0.425)`. Length 0.085 W, base r 0.018 W, tip r 0.010 W. Rest +28°, up −25°. Rest-tip gap 0.06 W |
| Upper inlane guides | `(0.13,0.34)→(0.30,0.415)`, mirrored. There are no upper outlanes |
| Upper drain | Sensor at `ny 0.462`, `nx 0.39–0.51`. It sends the ball down the table's **Centre Return Rail** to a Lower inlane exit. **This is not a ball loss.** |
| Ramp landings (default) | U-L `(0.14,0.33)`, v = (0.7, 0.6) W/s. U-R `(0.76,0.33)`, v = (−0.7, 0.6) W/s |
| Upper dead space | The plate region outside the inlane guides and below them (towards the player). It is unreachable by balls. Ramp notches may only be cut here (§2.5) |

### 2.4 Physics vs. 3D

Physics runs as **two 2D layers** (§4). The third dimension is used only for:

* rendering;
* transit-path height profiles (`TransitPath.heights`), which are used to place balls in 3D while they are in transit;
* the Harbor Deck's visual extra pitch.

Gravity on each deck acts along +y (down-table) with its own magnitude (§4.1).

### 2.5 3D path and ramp rules (validated by test U-17b)

Each `TransitPath` has 2D waypoints `pts` plus a per-waypoint floor height `heights`. Positions between waypoints come from a centripetal Catmull-Rom curve through the waypoints, sampled at 0.01 W. The rules:

1. Wherever the swept ramp footprint (half-width `BALL_R + 0.012`) overlaps the Upper play area polygon, the floor height must be ≥ **0.225 W**. The exception is the final 0.12 W of path length before an Upper landing (the "landing apron").
2. Where a ramp passes through the plate outline below plate level (h < 0.172), the plate has a **ramp notch**:
   * The notch is a cut-out polygon equal to the ramp footprint plus 0.004 W.
   * It must lie entirely within the Upper dead space.
   * The ramp's side walls, which rise through the notch, are added as Upper-deck wall colliders.
3. The slope must be ≤ 40° along the whole path.
4. Where two paths cross, their floors must be at least 0.095 W apart vertically.
5. Wireform return rails over the Lower play area must have a floor ≥ 0.080 W, except in the final 0.10 W before a Lower exit.
6. Drop-hole subway segments that run under the plate (h ≤ 0.13, inside the plate footprint) are drawn as dim tinted tubes, visible through the acrylic.

---

## 3. Architecture

### 3.1 Repository layout

```
Cargo.toml                 # name = "twin-deck-flipper", version = "0.1.0", publish = false,
                           # license = "LicenseRef-Proprietary", crate-type = ["cdylib", "rlib"]
LICENSE
SPEC.md
src/
  lib.rs                   # wasm-bindgen entry (#[wasm_bindgen(start)]), exported JS API, debug/test hooks
  physics/                 # PURE: no wgpu/web_sys/js_sys/wasm_bindgen/glam, no time, no RNG, no IO
    mod.rs consts.rs vec2.rs shapes.rs collide.rs flipper.rs ball.rs
    world.rs transit.rs sensors.rs events.rs grid.rs
  tables/                  # PURE data + builders (depends on physics only)
    mod.rs shell.rs geom3.rs sauna_frost.rs orbital_foundry.rs
    archipelago_express.rs canyon_vault.rs art.rs   # art.rs = per-table art & prop descriptors (data only)
  game/                    # PURE rules (depends on physics + tables)
    mod.rs state.rs players.rs scoring.rs bonus.rs multiball.rs tilt.rs ballsave.rs
    plunger.rs input.rs hiscore.rs rng.rs scenarios.rs fx.rs sfx.rs
    rules/{sauna,foundry,archipelago,canyon}.rs
  app/                     # PURE orchestration: fixed-step loop, InputFrame assembly, HUD model, layout math
    mod.rs clock.rs hud.rs layout.rs debug_state.rs
  render/                  # Rendering. Everything except gpu/ is pure CPU code and unit-tested on the host
    mod.rs theme.rs scene.rs        # scene.rs: builds the per-frame draw list from game state
    camera.rs                       # perspective camera + full-cabinet fit solver
    mesh.rs                         # procedural indexed mesh builders (§7.11)
    texgen/{mod.rs,noise.rs,raster.rs,sauna.rs,foundry.rs,archipelago.rs,canyon.rs,props.rs,mips.rs}
    envmap.rs                       # procedural HDR cubemap + GGX prefilter + SH9 irradiance
    lights.rs particles.rs interp.rs
    shaders/{common.wgsl,pbr.wgsl,shadow.wgsl,backdrop.wgsl,particles.wgsl,
             bloom_bright.wgsl,bloom_blur.wgsl,composite.wgsl}
    gpu/                            # #[cfg(target_arch = "wasm32")] — the ONLY place that names wgpu
      mod.rs device.rs targets.rs pipelines.rs buffers.rs textures.rs frame.rs bloom.rs shadow.rs
  platform/                # #[cfg(target_arch = "wasm32")] web_sys glue: canvas, rAF loop, resize, query params
    mod.rs canvas.rs raf.rs query.rs bridge.rs
web/
  index.html
  css/app.css              # theme tokens, HUD, buttons, menus, light/dark, reduced motion
  js/main.js               # boots wasm (wasm-bindgen --target web), wires modules, exposes window.__tdf
  js/controls.js           # pointer/touch/keyboard -> wasm input API; button and zone visuals
  js/hud.js                # renders the HudModel diffs pushed from Rust
  js/menus.js              # picker, player select, pause, initials, high scores, about
  js/audio.js              # Web Audio synthesiser (§9)
  js/storage.js            # localStorage wrapper (versioned keys, corruption-safe)
scripts/
  verify.sh  build_web.sh  serve.mjs
tests/                     # host integration tests
  physics_*.rs game_*.rs determinism.rs render_*.rs shaders_compat.rs tables_*.rs
e2e/
  package.json playwright.config.ts fixtures.ts tests/*.spec.ts snapshots/ artifacts/
```

### 3.2 Dependency rules

```
lib.rs, platform → app, render, game, tables, physics, wasm-bindgen, web-sys, js-sys
app    → game, tables, physics, render (pure parts only: camera, scene, theme)
render → game, tables, physics (read-only views); glam, bytemuck
render::gpu → wgpu (wasm32 only)
game   → tables, physics
tables → physics
physics → core/std only
```

**Crates.** Every version is pinned in `Cargo.lock`, which is committed.

| Crate | Where | Notes |
|---|---|---|
| `wgpu` | wasm32 only | Current stable major. `default-features = false`, `features = ["webgpu", "webgl", "wgsl"]` |
| `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`, `web-sys` | wasm32 only | `web-sys` with only the features actually used: `HtmlCanvasElement`, `Window`, `Document`, `Element`, `Performance`, `Navigator`, `Gpu` |
| `console_error_panic_hook` | wasm32 only | Debug builds only. In release, panics go to `window.__tdf.fatal()` (§10) |
| `glam` | All targets | Render math only |
| `bytemuck` (with `derive`) | All targets | |
| `naga` (with `wgsl-in`, `glsl-out`, `validate`) | Host dev-dependency | Same version as `wgpu`'s `naga`. Used by `tests/shaders_compat.rs` |

* Physics has its own `Vec2` (f32). It does not use `glam`.
* `RUSTFLAGS="--cfg=web_sys_unstable_apis"` is **not** needed and must not be set.
* Boundary checks in `verify.sh`:
  * `grep -rnE '\b(wgpu|web_sys|js_sys|wasm_bindgen|glam)\b' src/physics src/tables src/game` must find nothing.
  * `grep -rlE '\bwgpu\b' src | grep -v '^src/render/gpu/' | grep -v '^src/lib.rs$'` must find nothing. `lib.rs` may only *re-export* error types.

### 3.3 Main loop (`app::clock`, driven by `platform::raf`)

* `requestAnimationFrame` drives a fixed **60 Hz** simulation tick with an accumulator.
  * At most 4 ticks run per frame. Any backlog beyond that is dropped, and a counter in the debug state records it.
  * Each tick runs **8 physics substeps** (dt = 1/480 s).
* Order per tick:
  1. Read the latest `InputState`. JS writes it through the exported API (§10) and Rust latches edges, so a press and release inside one frame is still seen.
  2. `game.pre_tick(InputFrame) -> Vec<PhysCmd>`.
  3. `physics.step(cmds)` runs 8 substeps and appends `PhysEvent`s.
  4. `game.handle(events)` updates scores and modes and emits `Sfx` and `Fx`.
  5. Forward the `Sfx` batch to JS (`TDF.audio.play`, one call per frame). Mark the `HudModel` dirty if it changed.
* Per frame:
  1. `render::interp` blends ball, flipper and moving-collider poses between the last two ticks (`alpha = acc / DT_TICK`).
  2. `render::scene` builds the draw list.
  3. `render::gpu::frame` encodes and submits it.
  4. If the HUD is dirty, push the HUD diff to JS (≤ 1 call per frame, and only on change).
* Test mode (`?test=1&speed=N`, N = 1–8) runs N ticks per frame. `?freeze=1` pins render-time animation (insert pulses, particles, shield phase, steam) to t = 1.25 s, so screenshots are deterministic.

### 3.4 Determinism

* `physics` and `game` use only f32 maths with a fixed dt, no wall clock, and no `HashMap` iteration (they use `Vec` and sorted IDs).
* All randomness comes from `game::Rng` (xorshift32), seeded per game. The seed defaults to `performance.now()` bits at boot and can be overridden with `?seed=`.
* Texture, mesh and envmap generation is seeded per table, using constant seeds in `tables::art`. The same build therefore always produces bit-identical textures.
* Replaying the same seed and `InputFrame` script must produce a bit-identical `World::state_hash()` (test U-13).

---

## 4. Physics (`src/physics/`)

### 4.1 Constants (`physics::consts`)

| Constant | Value |
|---|---|
| `DT_TICK` / `SUBSTEPS` / `DT` | 1/60 s / 8 / 1/480 s |
| `BALL_R` | 0.026 W (27 mm ball diameter on a 0.51 m wide playfield) |
| `GRAVITY_LOWER` | 3.2 W/s² (+y). Gameplay-tuned at about 1.45× the physical 6.5° component, for phone-scale pace |
| `GRAVITY_UPPER` | 3.6 W/s². Harbor Deck overrides this to 4.2 ("steep") |
| `V_MAX` | 6.0 W/s. Speed is clamped after every substep |
| Max travel per substep | 6.0/480 = 0.0125 W = **0.48·BALL_R** (the anti-tunnelling invariant) |
| Wall restitution / friction | e = 0.45, μ = 0.10 |
| Rubber posts and slings (passive) | e = 0.75 |
| Flipper rubber | e = 0.55, μ = 0.20 |
| Ball–ball | e = 0.90, equal mass, same deck only |
| Rolling drag | v *= (1 − 0.12·DT) |
| Pop bumper kick | Outgoing normal speed = max(e·v_n, 2.4 W/s) when impact v_n > 0.15 |
| Slingshot kick | +1.8 W/s along the face normal when impact v_n > 0.25 |
| Flipper ω_up / ω_down | 28 rad/s / 20 rad/s, kinematic |
| Plunger launch speed | `v = 1.2 + 4.6·p` W/s, `p ∈ [0,1]`. Reaching the top lane needs ≥ 3.35 W/s, so `p ≳ 0.47` |
| Nudge impulse | Δv = (±0.55, −0.15) W/s, applied to every free ball on both decks |
| Hole capture | Ball centre within `r_hole − 0.3·BALL_R` **and** \|v\| < `v_cap` (default 2.5 W/s) |
| Ball spin (render only) | Rolling angular velocity `ω = v / BALL_R` about `ẑ × v̂`, integrated in `render::interp` |

### 4.2 Core types

```rust
pub enum Deck { Lower, Upper }
pub enum BallMode {
    Free { deck: Deck },
    Transit { path: PathId, s: f32, speed: f32, to: Deck },
    Captured { hole: HoleId, t: f32 },
    InPlunger,
}
pub struct Ball { id: BallId, pos: Vec2, vel: Vec2, prev_pos: Vec2, mode: BallMode }
pub enum Shape {
    Segment { a: Vec2, b: Vec2, thick: f32 },       // capsule
    Arc { c: Vec2, r: f32, a0: f32, a1: f32, thick: f32 },
    Circle { c: Vec2, r: f32 },
}
pub struct Collider { id: ColliderId, deck: Deck, shape: Shape, kind: ColliderKind, enabled: bool, one_way: Option<Vec2> }
pub enum ColliderKind { Wall, Rubber, Bumper, Sling, DropTarget, Standup, Gate,
    MovingShield { path: [Vec2; 2], period: f32, phase: f32 },
    Bobbing { amp: f32, period: f32 },
    RotatingDoor { centre: Vec2, r: f32 } }   // Canyon Vault Wheel: a solid disc when closed, removed when open
pub struct Flipper { id, deck, side: Side, pivot, len, r_base, r_tip, rest, up, angle, omega, locked: bool }
pub struct Sensor { id, deck, shape, kind: SensorKind }  // Rollover, Drain, UpperDrain, RampMouth{path, v_min, gate}, Spinner{..}, Kickback
pub struct Hole { id, deck, c: Vec2, r: f32, v_cap: f32 }
pub struct TransitPath { id, pts: Vec<Vec2>, heights: Vec<f32>, exit_deck: Deck, exit_vel: Vec2, style: PathStyle }
pub enum PathStyle { AcrylicRamp, Wireform { wires: u8 }, Subway, Lift, Helix { turns: f32, radius: f32 } }
```

`PathStyle` and `heights` are data for the renderer. The physics only uses `pts` (for arc length and exit position) and `exit_vel`.

### 4.3 Commands and events

```rust
pub enum PhysCmd { FlipperTarget{side, up: bool}, LockFlippers(bool), Nudge(Side), PlungerRelease(f32),
    SetGate{id, open}, SetTarget{id, up}, SetDoor{id, open}, Kick{sensor}, Eject{hole, vel},
    Route{hole, path}, SpawnBall{at: SpawnPoint}, ReleaseCaptured{hole} }
pub enum PhysEvent { Hit{collider, ball, speed}, FlipperHit{flipper, ball, speed}, SensorEnter{sensor, ball},
    Spin{spinner, ticks}, Captured{hole, ball}, DeckChange{ball, from: Deck, to: Deck, via: PathId},
    TransitStart{ball, path}, RampReject{sensor, ball}, Drained{ball}, UpperDrained{ball} }
```

Every `PhysEvent` that carries a position also carries `pos: Vec2` and `deck: Deck`. The renderer uses these to place flashes, particles and point lights.

### 4.4 Substep algorithm (per ball, per substep)

1. **Free balls:** `vel += g(deck)·DT`, then drag, then `prev_pos = pos`, then `pos += vel·DT`, then clamp \|vel\| ≤ V_MAX.
2. **Walls, bumpers, slings and targets** (same-deck only; broad-phase on a uniform 0.1 W grid per deck):
   * Find the closest point `q` on the shape and `d = |pos − q|`. There is contact if `d < BALL_R + thick`.
   * **Side memory:** orient the normal towards the side `prev_pos` was on.
   * Push out to `BALL_R + thick + ε`. Reflect the normal component (`v_n' = −e·v_n`, plus any kick) and apply friction to the tangential component.
   * One-way colliders ignore contact when `dot(vel, one_way) > 0`.
3. **Flippers (swept rotating capsule):**
   * Advance the angle by `clamp(target − angle, ±ω·DT)`.
   * Test in the flipper's local frame at the previous and new angles.
   * If `|Δθ|·len + |vel|·DT > 0.5·BALL_R`, split the substep into k ≤ 4 micro-steps.
   * If the sign of the local y flips while the local x is within `[−r_base, len + r_tip]`, resolve the contact on the pre-step side.
   * Impulse: `v_n' = −e·v_rel_n + v_surf_n`, where `v_surf = ω × (contact − pivot)`. A held flipper (ω = 0) supports cradling.
4. **Moving and bobbing colliders:** their surface velocity enters the relative velocity in the same way.
5. **Ball–ball** (same deck, free balls only): positional correction, then an impulse.
6. **Sensors:** emit an event on entry.
   * `RampMouth`: if `speed ≥ v_min` and the gate is open, the ball enters `Transit`. Otherwise the lip reflects it with e = 0.3 and the sensor emits `RampReject`.
   * `Spinner`: the spinner's angular velocity becomes `k·|v|`. Each half-revolution emits `Spin`. Ball speed is multiplied by 0.96.
7. **Holes:** if the capture condition holds, the ball becomes `Captured`.
8. **Transit:**
   * `speed' = clamp(speed − 0.6·DT, 1.6, 3.5)` and `s += speed'·DT`.
   * At `s ≥ len` the ball becomes `Free{to}` at the path end with `exit_vel`, and `DeckChange` is emitted.
   * Transit balls never collide with anything.
9. **Drain** → `Drained`. **Upper drain** → `Transit` along the Centre Return Rail.

> **Anti-tunnelling guarantee.** These four properties together guarantee that no ball passes through a collider at `V_MAX`, even against a flipper moving at full ω:
> * travel per substep is ≤ 0.48·BALL_R;
> * every wall is a capsule with `thick` ≥ 0.004 W;
> * side memory is applied on every contact;
> * the flipper sweep is subdivided.
>
> Tests U-02a–U-02d prove it.

---

## 5. Game Rules (`src/game/`)

### 5.1 Game flow

```
Boot → Loading(texgen) → TablePicker → PlayerSelect(1–4) → [ per turn: PassCard(Pn) → BallReady(InPlunger) → Live
  → (Drained & no balls left) → BonusTally → next player/ball ] → GameOver → InitialsEntry* → HighScores → TablePicker
```

* 3 balls per player. Turn order: P1 B1, P2 B1, …, P1 B2, and so on.
* **Extra Ball** ("SHOOT AGAIN"): the same player plays again straight after the tally, with no pass card. At most 1 extra ball can be collected per ball.
* Saved **per player across their own balls:** lock count, bank and lane states, vault cracks, mode progress.
* Reset **every ball:** table multiplier, combo chain, Overdrive timer, tilt meter, ball save.
* The pass card reads "PASS TO PLAYER N" and shows that player's colour chip and score. Any flipper continues. The card is skipped when there is 1 player.

### 5.2 Scoring core

* `award(base) = base × eff_mult`, where `eff_mult = min(8, table_mult × overdrive)` and `overdrive ∈ {1,3}`. Overdrive exists only on Orbital Foundry.
* **Table multiplier ladder:** 1× → 2× → 3× → 4× → 6× → 8×. Each table advances it its own way (§6). It resets each ball.
* **Combo:** two `major_shots` within **4.0 s** make the chain n = 2, 3, and so on. Each link awards `25,000 × n × eff_mult`. The HUD shows a "COMBO ×n" ribbon.
* **Skill shot:** a glowing band, 2 segments wide, is placed on the 12-segment power bar. Its position comes from `Rng`. Releasing while the band is lit and then reaching the top lane awards 100,000 × the ball number.
* **Bonus tally.** Each line counts up over about 0.35 s:

  | Line | Value |
  |---|---|
  | Targets | × 1,000 |
  | Ramps & Orbits | × 5,000 |
  | Upper Deck Visits | × 10,000 |
  | Combos | × 7,500 |
  | Table-specific line | §6 |

  Subtotal × table multiplier = **BONUS**. Holding both flippers skips the animation (the score is still added). **If the ball was tilted, the bonus is 0** and the tally shows "TILTED".
* Scores are shown with thin-space thousands grouping (`1 250 000`).

### 5.3 Ball save (`game::ballsave`)

* An **8.0 s** timer starts when the ball crosses the plunger-top one-way gate. Starting multiball arms a separate 10 s save.
* A drain during the save shows a "BALL SAVED" flash and auto-plunges the ball after 0.8 s with p = 0.75. This can happen any number of times within the window.
* The shield icon is solid while active and blinks during the last 2 s. It shows no number.
* TILT cancels the save.

### 5.4 Nudge & tilt (`game::tilt`)

* **Nudge:** sends `PhysCmd::Nudge(side)`, triggers the cabinet shake FX (§7.12), a thump SFX, and the glowing edge indicator.
* **Cooldown:** 0.35 s. Inputs during the cooldown are ignored and **not counted**.
* **Window:** the bump counter `c` resets after **3.0 s** with no counted bump.

  | Counted bump in window | Result |
  |---|---|
  | 1st | **WARNING**: amber pip and banner (0.8 s) |
  | 2nd | **DANGER**: red pulsing banner and a short tilt buzz |
  | 3rd | **TILT**: flippers locked and released, nudge disabled, scoring stops (except the drain), ball save cancelled, bonus forfeited, captured balls ejected. The playfield GI dims to 25 and the inserts go dark. The "TILT" overlay stays until **all** balls have drained, then the next turn proceeds normally |

* The meter is 3 pips next to the ball counter, going grey → amber → red.
* Nudging is ignored, and not counted, while the ball is `InPlunger`.

### 5.5 Multiball (`game::multiball`)

* At most **4** free balls. Locks are **virtual**: the ball is captured and held for 0.6 s, the lock chime plays and the lock insert flashes, then the ball is ejected along the hole's eject vector.
* The final lock holds its ball. The fanfare plays, the held ball is released, and the missing balls are auto-plunged 0.5 s apart.
* Jackpots are lit for the duration. Multiball ends when 1 ball remains. Jackpot lights then clear, and that player's lock progress resets.
* Every ball is a full physics ball on whichever deck it is on. Four balls across both decks must stay clearly readable (§7.14).

---

## 6. The Four Tables

Each table is defined as:

```rust
TableDef { id, name, palette, art: ArtSpec, lower: DeckDef, upper: DeckDef,
           paths: Vec<TransitPath>, holes, props: Vec<PropDef>, major_shots, rules: RulesId }
```

It is built from `tables::shell` plus the table's own elements.

* `ArtSpec` is pure data that drives `render::texgen`: palette, seeds, motif list and insert placements.
* `PropDef { kind: PropKind, deck, pos, rot, scale, insert_id, light: Option<LightSpec> }` places a 3D mesh. Physics colliders come from the deck definitions. Props are visual only.

Coordinates are `(nx, ny)` and heights are `h` in W. Every table also gets the shared shell meshes: cabinet, rails, apron, plunger, pillars, slingshots, posts, flippers and guide walls.

**Insert convention.** Each table lays out ≤ 64 playfield **inserts** (`insert_id` 1–64). An insert is a recessed translucent light insert in the art: an arrow, circle, diamond, star, multiplier shield or lane chevron.

* The game layer sets each insert to a state: `Off`, `On`, `Blink(slow|fast)` or `Pulse`.
* The renderer animates these states into a brightness of 0..1 (§7.10.4).
* Every table includes:
  * a "SHOOT AGAIN" insert above the flippers at `(0.45,0.86)`;
  * multiplier shields 2×/3×/4×/6×/8× in an arc at `ny 0.79–0.82`, `nx 0.33–0.57`;
  * lock inserts and jackpot arrows in front of each major shot.

### 6.1 Table 1: "Sauna & Frost" (`sauna-frost`)

**Theme:** Nordic neon. Warm cedar planks, a glowing stone stove, ice-blue neon tubes and frost runes.

**Palette:**

| Role | Colour |
|---|---|
| Cedar | `#8B5A2B` / `#C68B59` |
| Ice neon | `#6FE7FF` |
| Frost | `#EAF8FF` |
| Ember | `#FF7A3D` |
| Stone | `#3A3634` |

**Playfield art (`texgen::sauna`):**

* **Lower Deck:**
  * Horizontal cedar planks, each 0.09 W tall, with per-plank hue jitter of ±4%, FBM grain streaks, knots, and dark plank-gap grooves (normal map −0.6 depth).
  * The varnish has roughness 0.32, rising to 0.45 in the grain pores.
  * At the centre, a painted **kiuas hearth**: stacked round stones with orange emissive cracks between them, at `(0.57,0.59)` under the bumpers.
  * A frost-rune border along the outer walls, painted white-blue with a faint emissive (0.15).
  * Neon-tube decals along the slingshot backs, emissive in ice blue.
* **Upper Ice Deck acrylic print:**
  * Frosted pale-cyan coverage of 0.55.
  * Hexagonal ice-crystal pattern in the normal map.
  * Clear windows where the hearth glows through.
  * Three birch-leaf lane decals.

**Lower Deck:**

| Element | Coordinates |
|---|---|
| Stove pop bumpers ×3 (r 0.045) | `(0.50,0.555)`, `(0.64,0.555)`, `(0.57,0.630)` |
| Birch drop targets ×3 (0.05 W, facing down-left) | `(0.745,0.66)`, `(0.715,0.69)`, `(0.685,0.72)` |
| Steam Ramp mouth | Line `(0.17,0.48)→(0.26,0.48)`, entry direction up. `v_min` 2.2 W/s |
| Steam Ramp path, **lit** (Lower→Upper) | `(0.215,0.48)h0 → (0.20,0.42)h0.08 → (0.16,0.37)h0.15 → U-L landing (0.14,0.33)h0.16`. Style `AcrylicRamp`. Its notch is in the left dead pocket |
| Steam Ramp path, **unlit** "Short Steam" (Lower→Lower) | `(0.215,0.48)h0 → (0.18,0.43)h0.10 → (0.07,0.50)h0.10 → (0.10,0.62)h0.08 → L-inlane exit h0`. Style `Wireform{2}` |
| Left / right orbits | Shell orbits. A full loop awards 15,000 |

**Upper Deck: the Ice Deck**

| Element | Coordinates |
|---|---|
| Birch-leaf rollover lanes ×3 | Sensors `(0.33,0.10)`, `(0.45,0.10)`, `(0.57,0.10)`. Lane posts at nx 0.27/0.39/0.51/0.63, ny 0.075–0.135 |
| Ice Hole lock (r 0.032, v_cap 2.5) | `(0.70,0.13)`. Eject vector (−1.2, 1.4) |
| Snow Chute drop-hole (r 0.030), Upper→Lower | `(0.18,0.16)`. Path `→(0.10,0.20)h0.10 → (0.08,0.46)h0.10 → (0.40,0.50)h0.09 → (0.57,0.515)h0`. Exit v (0, 1.0). Style `Subway` under the plate, then `Wireform{3}` |
| Frost mini-slings | Face `(0.16,0.30)→(0.22,0.36)`, mirrored |
| Centre Return Rail | Upper drain `(0.45,0.462)h0.16 → (0.30,0.50)h0.10 → L-inlane exit h0`. Style `Wireform{2}` |

**Hero 3D props:**

| Prop | Mesh & material |
|---|---|
| Kiuas stove bumpers ×3 | **Skirt:** a black-steel ring, r 0.05 at h 0.012, metallic 1, roughness 0.4. **Body:** a lathe of a stacked-stone shape — 9 displaced icosphere "stones" (subdivision level 2) welded into a ring. Each stone has roughness 0.85, with stone albedo from the props atlas. **Cap:** an ember-glass dome (emissive `#FF7A3D` × 2.5 when lit and × 0.6 at idle, translucent). Each bumper owns a point light (§7.7) that flashes to intensity 6 on hit. **Particles:** steam wisps, 6 per second per bumper, plus 20 on each hit. They rise 0.25 W, grow and fade over 1.6 s |
| Birch drop targets ×3 | Bevelled boxes 0.05×0.012×0.045 with a birch-bark atlas tile (white bark with black lenticels). When dropped, they sink to h −0.045 over 60 ms, rendered with a clip plane at the deck surface |
| Steam Ramp | Swept acrylic U-profile, tinted icy blue `#6FE7FF` (α 0.35). Fresnel rim. Two chrome entry-lip flaps. Steam particles puff from its exit when it is lit |
| Ice Deck | The shell plate in frosted cyan acrylic. The rim has an ice-blue neon edge strip (emissive) |
| Ice Hole | Bevelled chrome rim (torus) around a dark recessed cup. A lock insert ring around it pulses when the lock is lit |
| Leaf lanes | Wire rollover buttons (half-torus) with leaf-shaped inserts below them |
| Neon tubes | Two curved emissive tubes along the upper-left and upper-right cabinet walls (swept circles, r 0.006, ice blue × 3.0) |

**Rules:**

| Shot | Effect |
|---|---|
| Birch target | 5,000 each. Completing the bank: 25,000, lights the Steam Ramp (gate open for 1 entry), and the bank resets after 1.5 s |
| Stove bumper | 1,000 and +1 Heat. At 40 Heat, **Hot Stones** runs for 20 s: bumpers are worth 5,000 and the bumper lights are doubled |
| Steam Ramp, unlit | 10,000 |
| Steam Ramp, lit | 50,000, transit to the Ice Deck, and **lights Lock** (up to 3) |
| Leaf lanes | 2,000 each. Flipper buttons rotate the lit lanes while a ball is on the Ice Deck. Completing all 3: +1 multiplier step and 20,000 |
| Ice Hole, lock lit | Lock n (1/3, 2/3). The 3rd lock starts **Löyly Multiball** (3 balls) |
| Ice Hole, not lit | 15,000 and eject |
| Löyly jackpot | Steam Ramp = 250,000. After 3 jackpots, Ice Hole = **Super Jackpot 1,000,000** |
| Extra Ball | Lit at the Ice Hole by completing the leaf lanes while at 8× |
| `major_shots` | Steam Ramp, left orbit, right orbit, Snow Chute |
| Bonus line | Heat × 500 |

### 6.2 Table 2: "Orbital Foundry" (`orbital-foundry`)

**Theme:** sci-fi industrial. Brushed anisotropic steel, bolted panel seams, amber-and-black hazard chevrons and glowing cyan plasma conduits.

**Palette:**

| Role | Colour |
|---|---|
| Steel | `#9AA3AD` / `#4A525C` |
| Amber | `#FFB000` |
| Plasma | `#00E5FF` |
| Hazard black | `#121315` |

**Playfield art (`texgen::foundry`):**

* **Lower Deck:**
  * Large brushed-steel panels, each 0.30×0.24 W, with directional streak noise. Each panel's brush direction alternates by ±35°.
  * Roughness 0.28–0.40 along the streaks, metallic 0.85.
  * Bevelled panel seams (normal map) with hex bolt heads every 0.06 W.
  * Amber-and-black hazard chevron bands around the slingshots and the outlanes.
  * Branching **plasma conduit** channels (emissive cyan, animated through insert IDs) running from the spinner lane towards the ramp mouths.
  * A stencilled serial-number style panel code made from geometric glyphs. It is not real text.
* **Upper Reactor Deck acrylic print:**
  * Smoked-grey tint, with a circuit-trace pattern (emissive cyan at 0.4).
  * A reactor-ring decal around the Core.

**Lower Deck:**

| Element | Coordinates |
|---|---|
| Plasma Turbine spinner (width 0.11 W) | Centred at `(0.45,0.545)` across a centre lane formed by posts `(0.39,0.51–0.58)` and `(0.51,0.51–0.58)` |
| Coil kicker | Bumper r 0.03 at `(0.45,0.495)`, at the back of the centre lane |
| Left cross-ramp mouth | `(0.16,0.48)→(0.25,0.48)`, `v_min` 2.3 |
| Left cross-ramp path (**over** ramp, Lower→Upper) | `(0.205,0.48)h0 → (0.13,0.43)h0.10 → (0.115,0.34)h0.225 → (0.28,0.28)h0.31 → (0.45,0.23)h0.345 → (0.58,0.18)h0.30 → (0.66,0.13)h0.23 → UR★ (0.70,0.09)h0.16`. Exit v (−0.5, 0.9) |
| Right cross-ramp mouth | `(0.65,0.48)→(0.74,0.48)`, `v_min` 2.3 |
| Right cross-ramp path (**under** ramp, Lower→Upper) | `(0.695,0.48)h0 → (0.77,0.43)h0.10 → (0.785,0.34)h0.225 → (0.62,0.28)h0.235 → (0.45,0.23)h0.235 → (0.32,0.18)h0.235 → (0.24,0.13)h0.21 → UL★ (0.20,0.09)h0.16`. Exit v (0.5, 0.9) |
| The X | The ramps physically cross at `(0.45,0.23)` with 0.11 W of vertical separation. The left ramp arcs over the right one. Both are style `AcrylicRamp` with chrome side rails |
| Hazard standups ×2 | `(0.14,0.60)` facing right, `(0.76,0.60)` facing left |

**Upper Deck: the Reactor Deck**

| Element | Coordinates |
|---|---|
| Reactor Core target (circle standup r 0.04) | `(0.45,0.135)` |
| Armor shield (moving) | Segment 0.10 W long at `ny 0.205`. Its centre oscillates sinusoidally between `nx 0.33` and `0.57`. Period 2.4 s, shortened by 0.3 s per Overdrive earned (minimum 1.5 s). Height 0.05 W, so it passes under the under-ramp floor at 0.235 |
| Plasma conduit rollovers | `(0.17,0.26)`, `(0.73,0.26)` |
| Vent drop-hole (r 0.030), Upper→Lower | `(0.74,0.17)`. Path `→(0.84,0.20)h0.10 →` down the right orbit as a wireform `→ (0.80,0.62)h0.08 →` R-inlane exit |
| Centre Return Rail | Upper drain → R-inlane exit, style `Wireform{2}` |

**Hero 3D props:**

| Prop | Mesh & material |
|---|---|
| Plasma Turbine | A hub (lathe) with 6 swept, twisted blades, 0.11 W across. The blade edges are emissive cyan (× 2.0, × 4.0 while spinning fast). The turbine rotates about the lane axis at the physics spinner angular velocity. It owns a point light whose cyan intensity scales with RPM. The coil kicker behind it is a copper-coil torus stack with an emissive core |
| Cross ramps | Brushed-metal floors (metallic 0.9, roughness 0.35) with smoked-acrylic side walls (α 0.4) and chrome top rails (swept circles, r 0.004). Under-floor support struts are chrome cylinders |
| Reactor Core | An icosphere (subdivision level 4) with emissive plasma (`#00E5FF` × 3.0, pulsing at 1.2 Hz and × 6 in Overdrive) inside 2 counter-rotating chrome gimbal rings (tori), on a hex steel pedestal. It owns a point light |
| Armor shield | A curved steel plate (extruded arc) with amber hazard stripes from the atlas and two glowing guide-rail slots |
| Hazard standups | Amber-and-black striped target faces on spring posts. They wobble ±6° for 250 ms on hit |

**Rules:**

| Shot | Effect |
|---|---|
| Spinner | 500 per tick × Plasma level (1–5). Each hazard standup hit raises the level by 1 |
| Cross-ramp | 30,000 and +1 Charge. Every 3 ramps: +1 multiplier step |
| Core hits 1–2 | 50,000 each |
| Core hit 3 | **OVERDRIVE**: `overdrive = 3` for 30 s. HUD amber pulse plus a countdown ring (no number). The playfield GI shifts to amber |
| Core hit during Overdrive | **Reactor Multiball** (3 balls). Overdrive is extended to the end of multiball |
| Reactor jackpots | Each cross-ramp = 200,000. Core = **Super Jackpot 750,000**, lit after both ramps have scored a jackpot |
| Conduits | 5,000 each. Both lit → light Extra Ball at the Vent (once per game) |
| `major_shots` | Left cross-ramp, right cross-ramp, orbits, Core |
| Bonus line | Spinner ticks × 100 |

### 6.3 Table 3: "Archipelago Express" (`archipelago-express`)

**Theme:** 1970s electro-mechanical. Varnished maple, cream-and-crimson painted nautical stripes, polished brass rails and an illustrated archipelago map. Scoring sounds are bell chimes.

**Palette:**

| Role | Colour |
|---|---|
| Maple | `#C08A4E` |
| Cream | `#F4E9D0` |
| Crimson | `#C8342B` |
| Brass | `#C9A227` |
| Sea | `#2E6F8E` |

**Playfield art (`texgen::archipelago`):**

* **Lower Deck:**
  * Varnished maple veneer in long vertical boards with soft grain. A high-gloss clearcoat: roughness 0.18, with a clearcoat factor in ORM.a.
  * Cream painted panels with crimson double pinstripes.
  * At the centre, an **archipelago map** of procedurally generated islands: thresholded FBM rendered as sea-blue water with cream coastlines and dotted ferry routes.
  * A large **compass rose** (16-point star) under the Lighthouse bank.
  * Rope-pattern borders.
  * Inserts are classic EM circles and arrows: cream when unlit, warm incandescent when lit.
  * The paint shows slight wear: AO speckle near the flippers and lanes.
* **Upper Harbor Deck acrylic print:**
  * Warm amber tint, with a sea-chart grid.
  * Five island silhouettes under the gates.

**Lower Deck:**

| Element | Coordinates |
|---|---|
| Lighthouse drop targets ×4 (0.055 W, facing down) | Centres `(0.36,0.615)`, `(0.42,0.615)`, `(0.48,0.615)`, `(0.54,0.615)` |
| Buoy pop bumpers ×2 (r 0.040) | `(0.62,0.535)`, `(0.72,0.575)` |
| Classic slingshots | Shell geometry, with brass-ringed posts and an extra kick of 2.0 W/s |
| Right Kickback | Sensor in the right outlane at `(0.825,0.86)`. Kick vector (0, −5.5) W/s. A brass plunger post with a red rubber tip |
| Harbor Ramp mouth (steep) | `(0.19,0.48)→(0.28,0.48)`, `v_min` **2.6** |
| Harbor Ramp path (Lower→Upper) | `(0.235,0.48)h0 → (0.22,0.40)h0.10 → (0.17,0.35)h0.16 → U-L landing (0.14,0.33)h0.175`. Style `Wireform{4}` in brass |
| Ferry Lift (orbit diverter, Lower→Upper) | A diverter gate in the top lane at `(0.20,0.025)`. When open, a ball travelling **right to left** enters path `Lift`. In 3D it rises vertically 0.20 W inside a brass cage at `(0.20,0.03)` over 0.35 s, then rolls out onto the Harbor Deck at `(0.30,0.07)`, v (0.3, 0.8). The gate opens for 10 s after each Lighthouse bank completion |

**Upper Deck: the Harbor Deck** (gravity 4.2 W/s², "steep")

The plate is rendered with an extra **+3° pitch**: its front edge at `ny 0.47` sits at h 0.16, and its back edge at `ny 0.045` sits at h 0.205. The pillars are lengthened to match.

| Element | Coordinates |
|---|---|
| Island rollover gates ×5 | `(0.21,0.23)`, `(0.32,0.175)`, `(0.45,0.155)`, `(0.58,0.175)`, `(0.69,0.23)` |
| Bell Tower scoop (r 0.034, v_cap 2.8) | `(0.45,0.085)`. Eject vector (0.0, 1.8) |
| Harbor Channel drop-hole (r 0.030), Upper→Lower | `(0.15,0.12)`. Path down the left orbit to the L-inlane exit, style `Wireform{2}` |
| Centre Return Rail | Upper drain → L-inlane exit |

**Hero 3D props:**

| Prop | Mesh & material |
|---|---|
| Lighthouse targets ×4 | Bevelled cream plastic slabs with a painted red-and-white lighthouse print (atlas tile) and a brass edge frame. When the bank completes, a tiny emissive lamp on each one flashes |
| Buoy bumpers ×2 | A crimson-and-cream banded dome cap (UV-banded lathe), a brass ring, and a cream skirt. When lit, the dome glows warm (× 1.8). Each owns a warm point light |
| Bell Tower scoop | A lathe-turned brass bell (metallic 1, roughness 0.22) hanging in a 4-post brass tower frame above the scoop. The bell swings ±12° on scoop entry and eject. The scoop rim is a brass torus |
| Island gates | Spring-wire gates (thin bent tubes) that rotate ±70° about their top bar when the ball passes |
| Brass rails | All wireforms and lane guides are brass (F0 `(0.95,0.78,0.42)`, roughness 0.25). The siderails and lockbar are brass on this table only |
| Ferry Lift | A brass cage (4 vertical tubes plus 3 rings) and a small cream ferry silhouette plate on top |

**Rules:**

| Shot | Effect |
|---|---|
| Score chimes | Points of 10–990 play the low chime, 1,000–9,990 the mid chime, ≥ 10,000 the high chime |
| Lighthouse target | 3,000 each. Bank complete: 30,000, +1 multiplier step, relights the Kickback and opens the Ferry Lift (10 s). The 2nd completion lights **Extra Ball** at the Bell Tower |
| Kickback | Lit at the start of each ball. Kick: 10,000, and the light goes out |
| Island gates | 4,000 each. Flippers rotate the lit gates. All 5: **Archipelago Jackpot lit** at the Bell Tower, then the gates reset |
| Harbor Ramp | 25,000. Every 2 ramps: **Ferry Lock lit** |
| Bell Tower priority | Extra Ball (if lit) → Archipelago Jackpot of 500,000 × island completions this game (if lit) → Ferry Lock / Ferry start → 20,000 |
| Ferry Multiball (2 balls) | The 1st lock holds the ferry. The next lit lock starts **Ferry Multiball**. Jackpot = Harbor Ramp, 150,000. Bell Tower = Double Jackpot |
| `major_shots` | Harbor Ramp, orbits, Ferry Lift, Bell Tower |
| Bonus line | Islands lit × 2,000 |

### 6.4 Table 4: "Canyon Vault" (`canyon-vault`)

**Theme:** gold-rush mechanical. Emerald billiard-felt inlays, terracotta canyon strata, riveted brass plates, mine-cart track art and sparkling gold.

**Palette:**

| Role | Colour |
|---|---|
| Terracotta | `#C1663C` |
| Brass | `#B8892B` |
| Felt | `#1F6B4F` |
| Gold | `#FFD34D` |
| Dust | `#E8C9A0` |

**Playfield art (`texgen::canyon`):**

* **Lower Deck:**
  * Terracotta **canyon strata**: horizontal bands with warped FBM boundaries in 6 alternating rust, ochre and dust tones. Cracked-stone normals. Roughness 0.7.
  * Inset **emerald felt** panels (fibre-noise normal, roughness 0.95) inside bevelled brass frames, in the centre field and the inlane areas.
  * Riveted brass plates (metallic 1, roughness 0.3) at the slingshots and the apron edge.
  * **Mine-cart track** art: two rails with ties, curving from the Cart Lane down the left side.
  * Dynamite-stick decals behind the T-N-T-! standups. The glyphs are drawn as geometric shapes.
  * Gold-sparkle flecks in the emissive map, at a density of 1 per 0.02 W².
* **Upper Mine-Shaft Deck acrylic print:**
  * Dark amber tint, with timber-beam silhouettes and a Vault Door decal ring.

**Lower Deck:**

| Element | Coordinates |
|---|---|
| Dynamite standups ×4 ("T", "N", "T", "!") | `(0.13,0.56)` and `(0.13,0.62)` facing right; `(0.77,0.56)` and `(0.77,0.62)` facing left |
| Spiral left orbit mouth | Shell left-orbit mouth, `v_min` 2.5 |
| Spiral path, **gate open** (Lower→Upper) | A **1.25-turn helical brass wireform** (style `Helix{turns:1.25, radius:0.035}`) whose axis runs along the left orbit at `nx 0.06`, from `ny 0.48` to `ny 0.20`. It rises from h 0.07 to h 0.24, then runs `(0.12,0.12)h0.22` to a landing on the Mine-Shaft Deck at `(0.20,0.20)h0.16`, v (0.6, 0.7). It sits outside the plate's left edge. A diverter lip lifts the ball at the mouth, and the helix bottom (h 0.07) clears orbit balls |
| Spiral path, **gate closed** (Lower→Lower) | The standard orbit around the top and down the right lane, on the deck under the helix |
| Spiral Gate | Opened by completing the Dynamite set, or permanently during Gold Rush |
| Mine-Shaft ramp mouth (narrow) | `(0.63,0.48)→(0.69,0.48)`. Only 0.06 W wide. `v_min` 2.4 |
| Mine-Shaft ramp path (Lower→Upper) | `(0.66,0.48)h0 → (0.70,0.40)h0.11 → (0.74,0.36)h0.16 → U-R landing (0.76,0.33)h0.16`. Style `AcrylicRamp`, enclosed in a timber-frame "shaft" of 4 beam arches |

**Upper Deck: the Mine-Shaft Deck** (asymmetric; overrides the shell's upper flippers)

| Element | Coordinates |
|---|---|
| Upper-left flipper | Pivot `(0.28,0.395)`, length 0.080 W, rest +28°, up −25° |
| Upper-right flipper | Pivot `(0.585,0.435)`, length 0.095 W, rest +30°, up −24° |
| Upper drain | Asymmetric gap `nx 0.38–0.49` at `ny 0.462`. Inlane guides `(0.12,0.31)→(0.255,0.385)` and `(0.78,0.36)→(0.62,0.425)` |
| Gold-nugget bumpers ×3 (r 0.032, bobbing ±0.006 W, periods 1.1/1.3/1.7 s) | `(0.42,0.22)`, `(0.53,0.17)`, `(0.60,0.27)` |
| Cart Lane (left, upper) | Sensor line `(0.14,0.15)→(0.20,0.15)`. Loops the ball back to the upper-left inlane |
| Vault scoop (r 0.034, v_cap 2.6) | `(0.27,0.085)`, behind the **Vault Wheel Door** (`RotatingDoor`, a disc of r 0.045 centred at `(0.27,0.12)`, solid while closed). Eject vector (0.6, 1.4) |
| Dynamite Shaft drop-hole (r 0.030), Upper→Lower | `(0.74,0.10)`. Path down the right orbit to the R-inlane exit |
| Centre Return Rail | Upper drain → L-inlane exit |

**Hero 3D props:**

| Prop | Mesh & material |
|---|---|
| Gold-nugget bumpers ×3 | **Faceted** displaced icospheres (subdivision level 2, flat-shaded with per-face normals), gold (F0 `(1.0,0.78,0.34)`, roughness 0.18). They bob in 3D with their physics phase and slowly spin about Z. Each sits on a dark-steel skirt. A hit sends a burst of 24 gold sparkles and flashes the nugget's point light |
| Vault Wheel Door | A lathe-turned brass disc (r 0.045, 0.02 thick) with 6 spokes, a central hub and a riveted rim, standing upright in front of the scoop. On "VAULT CRACKED" it spins 540° over 1.2 s and swings open 100° about its left hinge. Each crack adds a dark fissure decal to its face |
| Spiral Left Orbit | A helical brass wireform of 3 parallel wires (r 0.0035) with cross ties every 30°, supported by 3 brass posts |
| Dynamite standups | Red cylinder bundles (3 lathe sticks, tied with a band) on spring posts. Each face shows its glyph insert |
| Mine-Shaft ramp | A smoked-amber acrylic floor, enclosed by timber arches (bevelled boxes with wood-grain atlas tiles) and 2 hanging emissive lanterns, each with a warm point light |
| Cart Lane | A miniature 3D cart track (rails plus ties) on the Upper Deck, with a small brass cart that rolls along it when the lane is made |

**Rules:**

| Shot | Effect |
|---|---|
| Dynamite standup | 5,000 each. Set complete: 40,000, +1 multiplier step, and the Spiral Gate opens for 1 entry |
| Nugget bumper | 2,500 plus the gold-sparkle FX |
| Cross-shot definition | Major shots are tagged `Left` (Spiral orbit, Cart Lane) or `Right` (Mine-Shaft ramp, right orbit). A **cross-shot** is a major shot whose tag differs from the previous major shot's, made within **7.0 s** |
| Vault cracks | Each consecutive cross-shot adds 1 crack and 40,000 × cracks. A timeout or a same-side repeat **resets the chain to 0** |
| Vault cracked | At 4 cracks the Vault Wheel Door opens ("VAULT CRACKED") |
| Vault shot (door open) | **Gold Rush Multiball** (4 balls) |
| Gold Rush jackpots | Spiral and Mine-Shaft are worth 300,000 each. Vault = **Mother Lode**, 2,000,000, lit after 4 jackpots |
| Extra Ball | Lit at the Dynamite Shaft after the 2nd Vault crack of the game |
| `major_shots` | Spiral orbit, Mine-Shaft ramp, right orbit, Cart Lane, Vault |
| Bonus line | Cracks this ball × 10,000 |
