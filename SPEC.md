# Twin-Deck Flipper — v0.4.0 Specification

| | |
|---|---|
| **Version** | 0.4.0 · "Playable" release |
| **Studio** | Newborg Game Labs |
| **Supersedes** | v0.3.0 (`b6adc0c`). Earlier spec text: `git show b6adc0c:SPEC.md` |
| **Stack** | Rust stable · `wgpu` (WebGPU + WebGL2 fallback) · `wasm-bindgen` · WGSL · HTML/CSS/JS overlay · Web Audio |
| **Status** | Implementation-ready. Source changes start after this spec is approved |

---

## 0. Why v0.4.0 exists

Playtest feedback on v0.3.0: *the ball goes straight through the left field on table 1, the flippers don't play like real flippers, every table looks and plays the same, and the graphics look amateur.* Four root causes are confirmed in code. v0.4.0 fixes **all** of them, and a test proves each fix (§7).

| # | Root cause (v0.3.0) | Where | Fix | Proven by |
|---|---|---|---|---|
| RC1 | `build_lower_shell` cuts a gap into the plate front wall at each RampMouth (Sauna & Frost: `nx 0.165..0.265`, `ny 0.475`). Nothing backs the gap, so it opens into the empty space under the upper plate. A ball that is slow, grazing or coming back the other way misses the RampMouth sensor and rolls straight into that space. | `tables/shell.rs:205-232` | Every ramp mouth becomes a sealed **chute**: two side walls, a backstop and a sensor (§1.4). Every mini-deck footprint gets a sealed under-wall on the Lower Deck (§1.5). | Under-deck invariant, stress test (§7.1) |
| RC2 | `Grid::query` checks only the one cell under `b.pos`, not the swept path. `resolve_ball_collider` makes a single pass and flips its side memory at corners. The outer clamp (`0.015..0.985`) sits **outside** the outer walls (`0.02..0.97`), so it never catches anything. | `physics/grid.rs`, `collide.rs`, `world.rs:396-452` | Swept broadphase, 16 substeps, 3 projection passes, side taken from `prev_pos`, analytic containment hull (§1.1–1.3). | CCD stress test, 2,000 balls (§7.1) |
| RC3 | On Sauna & Frost, every bumper and drop target sits on the right (`nx ≥ 0.48`). A plunge runs counter-clockwise around the arch and down the left orbit, then down the empty left field into the left outlane. | `tables/sauna_frost.rs:97-142` | Each table gets a deliberate plunge destination (§1.7). On Sauna & Frost the pops move to the **lower-left** cove, directly under the orbit exit. | Bot sim: plunge-to-drain < 3 s never happens; left-outlane share ≤ 40 (§7.2) |
| RC4 | All four tables share one rectangular cyan glass box from `build_upper_shell` (`nx 0.098..0.802`, `ny 0.076..0.475`). The lower art is crude circles and stripes drawn in Rust. | `tables/shell.rs:399+`, `render/texgen/lower.rs` | `build_upper_shell` is deleted. Each table gets its own bevelled acrylic mini-deck covering 12–20 of every 100 units of playfield area (the briefed bounding boxes; see the note in §3.2). The illustrated WebP art goes on the lower playfield (§3). | Footprint area check (§7.1); screenshot review (§7.3) |

### 0.1 Hard rules (carried over; changes marked **new**)

1. True 3D: every game object is a lit, shadowed wgpu mesh. Only the HUD/DMD, menus and touch buttons are DOM.
2. The whole cabinet is visible at every reference viewport, and the camera is static (nudge shake excepted).
3. WebGPU **and** WebGL2 both work, including headless Chromium/SwiftShader.
4. Zero `%` characters in any UI text. Plunger power is shown only as the 12-segment bar.
5. 1–4 human players, pass-and-play. No AI players.
6. Original IP only.
7. **new** A ball never leaves the playable volume and never passes through a solid, at any speed up to 2×`V_MAX`. This is enforced by an invariant, not by tuning (§1.3).
8. `src/physics`, `src/tables` and `src/game` have no dependency on `wgpu`, `web_sys`, `js_sys`, `wasm_bindgen` or `glam`. Only `src/render/gpu/` names `wgpu`. `scripts/verify.sh` enforces this.
9. Zero console errors and zero page errors in every e2e run.
10. **new** The game may ship exactly four image assets: `web/assets/playfields/*.webp`. Everything else (meshes, normals, inserts, sound) stays procedural. When no image arrives (headless tests, fetch failure), the game falls back to fully procedural art and must still look finished.

### 0.2 Frames (unchanged)

Positions are normalised `(nx, ny)`: `(0,0)` is the back-left corner and +y points toward the player. In world units, `world = (nx, 2·ny)`, with W = 1. Angles are in the world frame: 0 = +x, positive = clockwise as seen from above (toward +y). The playfield runs `nx 0.02..0.885` and the plunger lane `0.885..0.97`, centred on `nx 0.45` (mirror rule: `x_R = 0.90 − x_L`). `BALL_R = 0.026 W`. **Ball-passage rule:** any two solids are either sealed (gap 0) or at least `2.6·BALL_R = 0.068 W` apart. The table builder asserts this (§7.1).

Playtest tuning tolerance: ±0.01 in nx/ny. Any larger move requires a spec update.

---

## 1. Physics & CCD Overhaul (`src/physics/`)

### 1.1 Constants (`consts.rs`)

| Const | v0.3.0 | **v0.4.0** | Note |
|---|---|---|---|
| `SUBSTEPS` | 8 | **16** | `DT = 1/960 s` |
| `COLLISION_PASSES` | 1 | **3** | new |
| `FLIPPER_OMEGA_UP` | 30 | **34** rad/s | 0.96 rad stroke takes about 28 ms |
| `FLIPPER_OMEGA_DOWN` | 22 | **24** rad/s | |
| `LOWER_FLIPPER_LEN` | 0.115 | **0.128** | new const |
| `LOWER_FLIPPER_R_BASE / R_TIP` | 0.022 / 0.012 | **0.024 / 0.012** | |
| `LOWER_FLIPPER_REST` | — | **0.538 rad (+30.8°)** | mirrored for the right flipper: `π − 0.538` |
| `LOWER_FLIPPER_UP` | — | **−0.419 rad (−24°)** | right flipper: `π + 0.419` |
| `CRADLE_SPEED` | — | **0.10 W/s** | below this, contact with a held flipper counts as cradled |
| `CRADLE_DAMP` | — | **6.0 /s** | extra tangential damping while cradled |
| `RAMP_MIN_SPEED` | — | **1.5 W/s** | inward speed needed to lift onto a ramp |
| `BALL_SAVE_SECS` | — | **10.0** | from the first playfield contact after the plunge |
| `CONTAIN_INSET` | — | `BALL_R + 0.0025` | inset of the analytic containment hull |
| `V_MAX` | 6.2 | 6.2 | applied **before** integration (§1.2) |

`V_MAX·DT = 0.0065 W = 0.25·BALL_R`, which is the largest distance a ball can travel in one substep. `MIN_WALL_THICK = 0.004`.

### 1.2 Substep algorithm (per free ball, per substep)

```
v += g·dt; v *= (1 − ROLLING_DRAG·dt); v = clamp_len(v, V_MAX)   // clamp BEFORE integrating
prev = pos; pos += v·dt
grid.query_swept(prev, pos, BALL_R + 0.01, &mut cand)           // dedup via stamp vector, no 64-cap
for pass in 0..COLLISION_PASSES:
    any = false
    for c in cand (+ flippers on deck, + moving colliders):
        (cp, n, depth) = narrowphase(c, pos, side_hint = side_of(c, prev))
        if depth > CONTACT_EPS:
            pos += n·depth                         // position projection every pass
            if pass == 0 or !impulsed[c]: apply impulse/kick, emit Hit; impulsed[c] = true
            any = true
    if !any: break
contain(&mut ball)                                 // §1.3, must be a no-op in tests
watchdog(&mut ball)                                // skipped while cradled (§1.6)
```

* **`Grid::query_swept(a, b, pad, out)`** walks every cell overlapping `AABB(a, b) ± pad`. Rebuild uses `aabb(BALL_R + 0.01)`. `Grid::query` is deleted, and every caller (`world.rs`) switches to `query_swept`.
* **Corner-safe normals.** For segments and arcs, the closest point is computed as before. If the closest point is an endpoint, the normal is radial (`pos − endpoint`). For an interior point, the side comes from `prev`: `n = sign(dot(prev − cp, n_face)) · n_face`. If `prev` lies on the face (degenerate), `-v.normalized()` is used. Persistent side memory is removed from `Ball` and `collide.rs`.
* **Flippers** are swept by angle. Narrowphase runs at `angle` with surface velocity `(contact − pivot).perp_left() · ω`. At ω = 34 rad/s the tip moves 0.0045 W per substep, which is below `BALL_R/4`, so the discrete test is exact.
* **Pass-through monitor (always on, cheap):** for every candidate solid segment, if the open segment `prev→pos` properly crosses its centreline, `stats.tunnels += 1`.

### 1.3 Containment invariant (`world.rs::contain`)

Containment uses an analytic hull with no colliders. Let `i = CONTAIN_INSET` (in world units). The ball centre must satisfy:

* `0.02 + i ≤ x ≤ 0.97 − i`
* `y ≤ 2.0 − i` (the apron floor)
* if `y < 0.485`: `|pos − (0.495, 0.485)| ≤ 0.475 − i` (the top arch)

When the ball violates the hull: project it onto the hull, reflect the normal velocity with `WALL_RESTITUTION`, and increment `stats.contain_fixes`. Upper-deck balls are also clamped to their deck's footprint polygon, inset by `i`.

`PhysStats { tunnels, contain_fixes, under_deck, watchdog_kicks, cradles }` lives on `World`, is reset by `World::reset_stats()`, and is read by tests and the debug HUD.

### 1.4 Ramp mouths: sealed chutes (fixes RC1)

New helper: `tables::shell::ramp_mouth(ids, l: (nx,ny), r: (nx,ny), depth_ny, path, deck)`. It builds:

1. Two side walls, each running `depth_ny` back from `l` and `r` along the mouth's inward normal.
2. A **backstop** wall joining the two far ends (`ColliderKind::Rubber`, so a slow ball bounces back out).
3. A `RampMouth` sensor across the chute at 55 of every 100 units of depth.

The lift fires only when the ball crosses the sensor heading inward with `v·n_in ≥ RAMP_MIN_SPEED`. Otherwise the ball reaches the backstop and rolls back onto the playfield. The chute side walls must join the footprint under-wall (§1.5) with gap 0. **There are no unbacked wall gaps anywhere.**

### 1.5 Mini-deck footprints (Lower Deck sealing)

New helper: `mini_deck(ids, poly: &[(nx,ny)], mouths, under_lanes) -> (DeckDef lower_walls, DeckDef upper)`.

* **Lower Deck:** closed wall loop along `poly`. Chute openings (§1.4) and explicitly listed `under_lanes` are the only exceptions. An under-lane is a corridor with walls on both sides, for example an orbit lane running beneath acrylic.
* **Upper Deck:** perimeter walls along `poly`, inset 0.004, with bevelled corners of radius ≥ 0.02.
* **Invariant:** a `Deck::Lower` ball is never inside `poly` unless it is inside an under-lane. If it is, `stats.under_deck += 1`. The test asserts this stays 0.

### 1.6 Commercial flipper feel (`flipper.rs`, `collide.rs`, `shell.rs`)

**Geometry.** Lower pivots are at `(0.300, 0.905)` and `(0.600, 0.905)`. At rest the tip centres are at `nx 0.4099` and `0.5901`, so the gap between the tip surfaces is **0.0562 W = 2.16·BALL_R**. The inlane feed guide ends flush and tangent with the top of the blade at the base: `(0.118, 0.840) → (0.284, 0.893)`, mirrored for the right side. A ball coming down the inlane rolls onto the blade with no step and no bounce of more than 0.005 W.

**Cradle.** While a flipper is held up and stationary, a ball touching it gets extra tangential damping of `CRADLE_DAMP`. Once the ball is below `CRADLE_SPEED` it settles in the crook between the blade base and the inlane guide within 1.0 s, and `stats.cradles += 1`. A cradled ball never triggers the watchdog. Releasing and re-flipping from the cradle must be able to reach every shot (§7.2 fan test).

**Live catch.** At rest, `FLIPPER_RESTITUTION` is 0.60. A ball landing on a held-up flipper uses an effective restitution of 0.25, so a held flipper catches the ball.

**Shot fan.** Flip timing must sweep the launch direction continuously:

| Flip timing | Ball position on blade | Target |
|---|---|---|
| Early | 0.20–0.40 of `len` | cross-field shot (opposite orbit/side bank) |
| Mid | 0.40–0.65 | centre ramps and targets |
| Late | 0.65–0.90 | same-side orbit |

The bot must measure a launch-azimuth spread of **≥ 70°** per lower flipper. Upper flippers use `len 0.085–0.100`, `r_base 0.018`, `r_tip 0.010`, the same omegas, rest ±28° and up ∓22°, unless a table says otherwise.

### 1.7 Fair plunge and left-orbit exits

The plunge exits the gate at `x = 0.885` and travels counter-clockwise around the arch. Every table defines what the ball does next (§2), and the ball **must reach a scoring toy before it can reach an outlane**:

* **Shared left orbit:** inner guide `x = 0.105`, `ny 0.12→0.40`. The outer **deflector** is an arc of 6 segments from `(0.020, 0.36)` through `(0.045, 0.43)` to `(0.130, 0.48)`. The orbit mouth runs from the guide tip `(0.105, 0.40)` to `(0.130, 0.48)`, is 0.162 W wide, and exits heading down-right at about 35° from vertical. Below the deflector, the area `x < 0.13, ny 0.40..0.48` is a sealed solid block.
* **Shared right orbit:** guide `x = 0.795`, `ny 0.10→0.46`. The lane runs `0.795..0.885`, and may be an under-lane.

---

## 2. The Four Tables (`src/tables/*`)

`build_lower_shell` becomes `build_cabinet(ids, sling_kick)`. It keeps the outer walls, arch, plunger lane and gate, outlanes and inlanes at divider `0.118` / `0.782`, slingshots, lower flippers (§1.6) and the drain. The plate walls and RampMouth gap code are deleted from it. **Everything else is per table.** Each table is an original design with its own shot map. The only common parts are the cabinet and the two orbit helpers.

Notation: Bumper = pop, radius 0.045. Drop = `DropTarget`, a 0.05 W face, sinks 0.03 W when hit. Standup = 0.045 W face. Saucer/Scoop = `Hole`, radius 0.030. Every mini-deck sits at z = 0.16 on sculpted posts.

### 2.1 Sauna & Frost — *Nordic Neon Arcade*

**Ice Shelf mini-deck.** Footprint polygon: `(0.46,0.20) (0.52,0.14) (0.82,0.14) (0.87,0.19) (0.87,0.40) (0.80,0.44) (0.46,0.44)`. This is 13.7 of every 100 units of playfield area. The right orbit is an under-lane beneath the shelf.

| Element | Kind | Coordinates (nx, ny) |
|---|---|---|
| Shelf flipper | Upper flipper, len 0.100 | pivot `(0.500, 0.400)`, rest +28°, up −22° |
| Shelf left guide | Wall | `(0.46,0.30)→(0.482,0.388)` |
| Shelf front-right guide | Wall | `(0.80,0.40)→(0.660,0.425)`; drain gap 0.060 W |
| Shelf drain | UpperDrain → `ice_return` | `(0.59,0.44)→(0.66,0.44)` |
| Frozen Lock scoop | Hole (upper) | `(0.800, 0.200)` |
| Icicle standups ×3 | Standup (upper) | `(0.58,0.165) (0.64,0.165) (0.70,0.165)`, facing down |
| Steam Ramp mouth | Chute (§1.4), depth 0.05 | `l (0.36,0.43)`, `r (0.46,0.43)` |
| Steam Ramp path | AcrylicRamp → Upper | `(0.41,0.43) (0.40,0.30) (0.45,0.20) (0.51,0.18)`, exit velocity `(0.8,0.2)` |
| `ice_return` | Wireform → Lower | `(0.625,0.44) (0.84,0.50) (0.80,0.62) (0.745,0.74)` → right inlane |
| Lava-stone pops ×3 | Bumper | `A (0.145,0.555)`, `B (0.290,0.510)`, `C (0.220,0.625)` (lower-left cove) |
| Left orbit + spinner | Orbit helper, Spinner | spinner at `(0.062, 0.30)` |
| Right orbit | Under-lane | `0.795..0.885`, `ny 0.10..0.46` |
| L-O-Y top lanes | Rollover ×3 | `nx 0.24 / 0.31 / 0.38`, `ny 0.06..0.12`; guide posts at `0.205, 0.275, 0.345, 0.415` |
| Kiuas bash toy | Bobbing, r 0.040, amp 0.006 | `(0.240, 0.310)` |
| Ice Bath saucer | Hole (lower) | `(0.620, 0.500)` |
| Birch drops ×3 | Drop, facing down-left | centres `(0.760,0.520) (0.745,0.560) (0.730,0.600)` on a sealed island `(0.77,0.50)-(0.885,0.50)-(0.885,0.62)-(0.75,0.62)` |

**Plunge flow:** gate → arch → left orbit → deflector → pops A/B. **Skill shot:** a plunge using segments 6–8 lets the ball drop off the arch into the lit L-O-Y lane (the lit lane rotates on each flipper press) for 500K.

**Shots (14):** L orbit, R orbit, Steam Ramp, pops, kiuas, L-O-Y, Ice Bath, Birch drops, shelf flipper → Frozen Lock, Icicles, slings, inlanes, spinner, skill shot.

**Rules**

| Goal | How |
|---|---|
| Lock | Complete Birch drops → light Lock → shoot Steam Ramp → shelf flipper into Frozen Lock |
| Löyly Multiball (3 balls) | Lock 2 balls, then the 3rd lock starts it. Jackpot = Steam Ramp (1M, +250K each). Super Jackpot = Frozen Lock after 3 jackpots |
| Ice Bath Hurry-Up | Completing L-O-Y lights the Ice Bath saucer: 250K counting down to 50K over 20 s |
| Kiuas Heat | Each pop adds 1 heat. 3 Kiuas hits with heat ≥ 30 lights 2× |
| Icicles | All 3 → +1 bonus multiplier |

### 2.2 Orbital Foundry — *Sci-Fi Industrial*

**Reactor Mezzanine.** Footprint polygon: `(0.06,0.40) (0.06,0.15) (0.12,0.10) (0.50,0.10) (0.56,0.18) (0.56,0.34) (0.50,0.40)`. This is 16.7 of every 100 units of playfield area. The left orbit is an under-lane.

| Element | Kind | Coordinates |
|---|---|---|
| Mezz flippers ×2, opposing | Upper flippers, len 0.085 | L pivot `(0.170,0.365)` rest +28°; R pivot `(0.410,0.365)` rest 152°, up 202°; tip gap 0.070 W |
| Mezz guides | Wall | `(0.06,0.30)→(0.155,0.352)`, `(0.53,0.32)→(0.425,0.352)` |
| Mezz drain | UpperDrain → `mezz_return` | `(0.25,0.40)→(0.33,0.40)` |
| Reactor Core + Moving Shield | Standup tag 1 + MovingShield | core `(0.300,0.170)`; shield path `(0.22,0.235)↔(0.38,0.235)`, period 3.2 s, half_len 0.05 |
| Core Lock | Hole (upper) | `(0.120, 0.165)` |
| Coolant standups ×2 | Standup (upper), facing left | `(0.535,0.22) (0.535,0.28)` |
| Plasma Ramp L mouth | Chute | `l (0.24,0.45)`, `r (0.34,0.45)` |
| Plasma Ramp L path | AcrylicRamp, z 0.12 at the crossing | `(0.29,0.45) (0.40,0.26) (0.62,0.16) (0.84,0.30) (0.80,0.60) (0.745,0.74)` → right inlane |
| Plasma Ramp R mouth | Chute | `l (0.68,0.44)`, `r (0.78,0.44)` |
| Plasma Ramp R path | AcrylicRamp, z 0.22 at the crossing (passes over L) | `(0.73,0.44) (0.66,0.28) (0.52,0.16) (0.46,0.14)` → mezz, exit velocity `(−0.6,0.3)` |
| `mezz_return` | Wireform → Lower | `(0.29,0.40) (0.16,0.48) (0.155,0.725)` → left inlane |
| Centre Plasma Spinner lane | Walls + Spinner | lane `x 0.58..0.66`, `ny 0.30..0.48`; spinner `(0.62,0.44)` |
| Overdrive scoop | Hole (lower), kicks out toward the left flipper | `(0.620, 0.310)` |
| Capacitor 4-bank | Standup ×4 on segment `(0.10,0.56)→(0.25,0.655)`, facing up-right | equal spacing, 0.045 faces |
| Left kickback | Kickback in left outlane | `(0.070, 0.900)` |
| Left orbit | Orbit helper, under-lane `0.02..0.105` | |
| Right orbit + Turbine spinner | Orbit helper | spinner `(0.840, 0.300)` |

**Plunge flow:** arch → left orbit (beneath the mezz, visible through the acrylic) → deflector → Capacitor bank. **Skill shot:** soft plunge → Core-lit rollover at the orbit top `(0.30,0.04)`.

**Shots (13):** L/R orbits, both ramps, centre spinner → Overdrive, mezz flippers → Core (shield timing), Core Lock, Coolant, Capacitors, kickback, slings, inlanes.

**Rules**

| Goal | How |
|---|---|
| Overdrive | Capacitors ×4 → light Overdrive at the centre scoop → **3× all scoring for 30 s** |
| Kickback | Ramp L ×2 relights the kickback |
| Lock | Core hit ×3 (only while the shield is open) lights Core Lock |
| Core Meltdown Multiball (3 balls) | Lock 2 balls, then the 3rd hit on Core Lock. Jackpots: both ramps alternate. Super Jackpot = the criss-cross combo (Ramp R → Ramp L within 4 s) |

### 2.3 Archipelago Express — *1970s Retro Electro-Mechanical*

**Harbor Deck.** Shallow curved footprint: `(0.10,0.36) (0.10,0.20) (0.16,0.12) (0.45,0.11) (0.74,0.12) (0.80,0.20) (0.80,0.30) (0.62,0.335) (0.42,0.375)`. This is 18.5 of every 100 units of playfield area. Both orbits are outside it.

| Element | Kind | Coordinates |
|---|---|---|
| Deck flippers, staggered | Upper flippers, len 0.090 | UL pivot `(0.300,0.335)` rest +28°; UR pivot `(0.530,0.305)` rest 152°; tip gap 0.073 W |
| Deck guides | Wall | `(0.10,0.28)→(0.282,0.326)`, `(0.80,0.22)→(0.548,0.296)` |
| Deck drain | UpperDrain → `harbor_return` | from the UL tip to the UR tip |
| A-B-C-D lanes | Rollover ×4 (upper) | `nx 0.33 / 0.40 / 0.47 / 0.54`, `ny 0.13..0.18` |
| Chime pops ×2 | Bumper (upper) | `(0.330,0.245) (0.520,0.245)` |
| Bell Tower saucer | Hole (upper) | `(0.700, 0.200)` |
| Lighthouse Beacon | Standup (upper), facing right | `(0.115, 0.220)` |
| Harbor Ramp mouth | Chute | `l (0.66,0.42)`, `r (0.76,0.42)` |
| Harbor Ramp path | Wireform → Upper | `(0.71,0.42) (0.76,0.24) (0.70,0.12) (0.62,0.125)`, exit velocity `(−0.7,0.1)` |
| `harbor_return` | Wireform → Lower | `(0.42,0.36) (0.20,0.46) (0.155,0.725)` → left inlane |
| 5-bank Lighthouse drops | Drop ×5, facing down | centres `nx 0.40 / 0.45 / 0.50 / 0.55 / 0.60`, `ny 0.500` |
| Beacon rollover (behind the drops) | Rollover | `(0.50, 0.440)` |
| Captive Ball lane | Walls + `CaptiveBall` (§2.5) | lane `x 0.22..0.29`, `ny 0.44..0.58`; ball rests at `(0.255,0.550)`; target at `(0.255,0.455)` |
| Tide standups ×2 | Standup, facing left, backed by a sealed island | `(0.855,0.55) (0.855,0.60)` |
| Right side-drain post | Rubber post, r 0.010 | `(0.826, 0.690)` |
| Left orbit → wire return | Orbit helper + Diverter at `(0.06,0.38)` | down-moving balls → wire `(0.06,0.38) (0.05,0.55) (0.16,0.74)` → left inlane |
| Right orbit + Express spinner | Orbit helper | spinner `(0.840, 0.400)` |

**Plunge flow:** arch → left orbit → wire return → left inlane → a controlled feed to the left flipper. This is the EM-style flow, and it is intentionally different from tables 1 and 2. **Skill shot:** soft plunge → lit A-B-C-D lane via the top-right ramp exit.

**Shots (13):** L/R orbits, Harbor Ramp, 5-bank, Beacon, captive ball, Tide, deck UL → Bell Tower, deck UR → Lighthouse Beacon, A-B-C-D, chime pops, slings, inlanes.

**Rules**

| Goal | How |
|---|---|
| Island Hopping | 6 islands are lit in order. Each needs its listed shot: Captive ×2 → Bell Tower → 5-bank → Tide ×2 → Right orbit ×3 → Harbor Ramp. Award 100K × the island number |
| Express Extra Ball | Island 6 + all 5 drops down + Beacon rollover lights EXTRA BALL at the Bell Tower |
| A-B-C-D | All 4 → bonus multiplier +1 (max 5×). Lane change on flipper press |
| Chime pops | Score 10K with real chime notes (§4) |

### 2.4 Canyon Vault — *Gold-Rush Mechanical*

**Vault Chamber + Mine-Shaft.** Footprint polygon: `(0.42,0.10) (0.86,0.10) (0.86,0.40) (0.36,0.40) (0.36,0.20)`. This is 17.0 of every 100 units of playfield area. The right orbit is an under-lane. **There is no left orbit guide:** the plunge falls into the pops.

| Element | Kind | Coordinates |
|---|---|---|
| Gold Nugget pops ×3 | Bumper | `A (0.140,0.240)`, `B (0.270,0.160)`, `C (0.250,0.320)` |
| Upper-left flipper (Lower Deck) | Flipper, len 0.100 | pivot `(0.050,0.405)`, rest +30°, up −20° |
| Vault Door | `RotatingDoor`, r 0.05, set into the footprint's left wall | centre `(0.360, 0.300)`, facing −x |
| Vault VUK pocket | Under-lane pocket `(0.36..0.42, 0.26..0.34)` + Hole | hole `(0.390,0.300)` → VUK to the chamber `(0.44,0.26)` |
| Chamber funnel | Upper walls | `(0.36,0.36)→(0.56,0.39)`, `(0.86,0.34)→(0.64,0.39)` |
| Chamber exit | UpperDrain → `vault_return` | `(0.56,0.40)→(0.64,0.40)` |
| Gold Rush lock | Hole (upper) | `(0.780, 0.160)` |
| Assay standups ×2 | Standup (upper), facing down | `(0.50,0.13) (0.58,0.13)` |
| Mine-Shaft Loop mouth | Chute | `l (0.62,0.44)`, `r (0.72,0.44)` |
| Mine-Shaft Loop path | Wireform, 3 wires → Upper | `(0.67,0.44) (0.74,0.30) (0.86,0.18) (0.80,0.10) (0.72,0.14)`, exit velocity `(0.3,0.5)` |
| `vault_return` | Wireform → Lower | `(0.60,0.40) (0.80,0.55) (0.745,0.74)` → right inlane |
| Left Spiral Wireform Orbit mouth | Chute | `l (0.27,0.45)`, `r (0.35,0.45)`; backstop at `ny 0.39` |
| Spiral path | Wireform, 2 wires, one 360° helix around `(0.12,0.14)` | `(0.31,0.45) (0.22,0.10) (0.06,0.14) (0.10,0.22) (0.03,0.50) (0.155,0.725)` → left inlane |
| Vari-Target lane | Walls + `VariTarget` (§2.5) | lane `x 0.44..0.52`, `ny 0.41..0.50`; face at `ny 0.415`, travel 0.04 W, backed by the footprint front wall |
| Minecart Kickout | Hole (lower), kicks toward the upper-left flipper | `(0.700, 0.550)` |
| Dynamite drops ×3 | Drop, facing right, backed by the left wall | `x 0.050`, `ny 0.57 / 0.60 / 0.63` |
| Right orbit | Under-lane | |

**Plunge flow:** arch → descends the left wall → pops A/C → the upper-left flipper catches the ball (a live feed). **Skill shot:** a full plunge that the upper-left flipper sends straight into the Vault Door within 4 s gives 1M.

**Shots (13):** Spiral orbit, R orbit, Mine-Shaft, pops, upper-left flipper → Vault Door, Vault VUK, Vari-Target, Minecart, Dynamite, Gold lock, Assay, slings, inlanes.

**Rules**

| Goal | How |
|---|---|
| Open the Vault | Dynamite ×3 → arm the door. 3 door hits rotate it open (animated) → the VUK feeds the chamber |
| Gold Rush Multiball (**4 balls**) | Lock 3 balls in the Gold lock (via Mine-Shaft or VUK), then the Vault shot starts it. Jackpot = Mine-Shaft. Super = Vault VUK |
| Vari-Target | Positions 1–4 award 25K / 50K / 100K / **light Minecart hurry-up** |
| Spiral | Each spiral orbit adds +1 nugget value to the pops |

### 2.5 New physics kinds (minimal)

* **`ColliderKind::CaptiveBall { rest: Vec2, axis: Vec2, travel: f32 }`**: a 1D kinematic disc with radius `BALL_R`. A hit transfers momentum as a 1D elastic collision with e = 0.9, and lane friction returns the disc to rest. Reaching `travel` emits `Hit` on the target. *(Archipelago only.)*
* **`ColliderKind::VariTarget { axis: Vec2, travel: f32 }`**: the face is pushed back by `0.012 W` per 1 W/s of normal speed above 0.8, quantised to 4 detents. It resets on ball drain. *(Canyon only.)*
* `DropTarget` gains `sink: f32` for render animation (0→1 over 80 ms). `Spinner`, `MovingShield`, `RotatingDoor`, `Bobbing`, `Kickback`, `Diverter` and `Hole` are reused as they are.

### 2.6 Every table must have

* **≥ 12 distinct interactive shots/toys** (all four tables are listed with 13–14).
* **Arrow inserts.** Lit arrow inserts sit in front of every major shot: both orbits, every ramp and scoop, and the hero toy. The arrow for the current objective blinks at 4 Hz; other lit arrows stay solid.
* **Plunge skill shot** as defined per table. **10 s ball saver** with a blinking shoot-again insert.
* **End-of-ball bonus tally:** each line (per-shot counts), then `× multiplier`, then total. Existing `game::bonus`.
* **DMD callouts** (§4.2) and a **distinct Web Audio soundscape** (§4.3).

---

## 3. Graphics (`src/render/`, `web/js/main.js`)

### 3.1 Playfield art pipeline

**JS (`web/js/main.js`).** Art is lazy-loaded once per table and cached:

```js
const ART_SLUGS = ['sauna-frost','orbital-foundry','archipelago-express','canyon-vault']; // == TableId::ALL order
const artSent = new Set();
async function loadPlayfieldArt(idx) {
  if (artSent.has(idx)) return;
  try {
    const img = new Image();
    img.src = `assets/playfields/${ART_SLUGS[idx]}.webp`;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = img.naturalWidth; c.height = img.naturalHeight;          // 768 x 1536
    const ctx = c.getContext('2d', { willReadFrequently: true });
    ctx.drawImage(img, 0, 0);
    const { data } = ctx.getImageData(0, 0, c.width, c.height);
    wasm.tdf_set_playfield_art(idx, c.width, c.height, new Uint8Array(data.buffer));
    artSent.add(idx);
  } catch { /* procedural fallback stays; no console.error (rule 0.1.9) */ }
}
```

It is called on table select and before `tdf_start_game`. If it is not ready, play starts anyway, and the art swaps in on the next frame. The user's "`app.set_playfield_art`" maps to this WASM export, following the existing `tdf_*` convention.

**WASM (`src/lib.rs`).**

```rust
#[wasm_bindgen]
pub fn tdf_set_playfield_art(table_idx: u32, width: u32, height: u32, rgba: &[u8]) -> Result<(), JsValue>
```

* **Validation (trust boundary):** `table_idx < 4`; `16 ≤ w ≤ 2048`; `16 ≤ h ≤ 4096`; `rgba.len() == w·h·4`. Otherwise it returns `Err`, and JS swallows the error.
* The bytes are copied into `App.art[table_idx]: Option<ArtImage { w, h, rgba: Vec<u8> }>`. If the table is active, `render::texgen::lower::composite_art` runs and only the albedo/emissive textures are re-uploaded through the existing `upload_material` path.
* The art maps 1:1 onto the full cabinet rectangle (`u = nx`, `v = ny`).
* `tdf_get_state()` gains `"artLoaded": bool` for the active table.

**Composite (CPU, once per art arrival, 1024×2048, bilinear):**

```
albedo   = srgb_to_lin(art) · 0.82            // dim slightly so lit inserts and bloom read
albedo   = mix(albedo, insert_bezel_albedo, insert_mask)        // existing stamp_insert_bezels
emissive = insert_halo(lit_state) only        // art never self-emits
normal   = procedural clearcoat orange-peel + insert bevels + flipper-arc wear rings
rough    = 0.08 clearcoat base + 0.10·wear(ball-path heatmap: inlanes, flipper arcs, orbit entries)
```

With no art (headless or fallback), the current procedural albedo is used, and `insert_mask`, normal and roughness are identical. The 24 crude Rust-drawn circles and stripes in `texgen/lower.rs` are removed from both paths.

### 3.2 Meshes & materials (each table must look different)

| Item | Spec |
|---|---|
| Mini-deck | Extruded footprint polygon. 0.012 W clear acrylic (`MaterialKind::Glass`, IOR 1.49, tinted by palette accent at about 8 of every 100 units of strength), 45° bevel 0.004, **edge-lit LED rail** (emissive strip on the perimeter, animated chase when its feature is lit). Sculpted posts: hex chrome (Foundry) or brass (Canyon, Archipelago), or frosted acrylic (Sauna), placed at every polygon vertex |
| Plastics | Translucent bevelled plastics over the slings, orbit guides and chute walls. Colour from the palette. Two visible chrome mounting screws each |
| Pop bumpers | Domed cap (emissive when hit, 120 ms flash), skirt ring with glow, chrome body. Per table: lava stone / turbine / chime bell / gold nugget |
| Ramps | Acrylic: swept profile with side lips. Wireforms: 2–3 tubular chrome wires with cross-ties every 0.05 W |
| Flippers | Moulded body plus a **rubber ring** (dark, rough 0.7) plus a chrome pivot cap. Upper flippers in the table accent colour |
| Drop targets | Physically sink by `sink · 0.03` W, with a slot cover |
| Spinners | Blade rotates by `ang_vel`, with a motion-blur alpha above 30 rad/s |
| Hero toys | Sauna: **kiuas** stone stack with flickering ember emissive plus steam particles on a hit. Foundry: **rotating plasma core** (emissive, rotates 1 rev/s) with an animated shield. Archipelago: **brass bell tower** that swings on a saucer kick. Canyon: **rotating brass vault wheel** that spins when hit and opens in a 600 ms rotate-out |
| Backdrop | Moody arcade room: dark vignette, faint neighbouring-cabinet glow bokeh in the palette, floor reflection. Light and dark themes both keep the room dark; only the HUD theme changes |

`build_upper_shell` and the shared cyan glass box mesh are deleted. **Footprint-area gate:** each footprint is 12–20 of every 100 units of playfield area (§7.1). The brief asked for "25–35 of every 100", but its own bounding boxes give 14–18. This spec follows the boxes. In the camera view the decks sit in the upper half, so they read as roughly a third of the visible upper field.

---

## 4. HUD/DMD, Callouts, Audio (`src/game/`, `src/app/hud.rs`, `web/`)

### 4.1 DMD strip

The DMD is a fixed top strip, kept as DOM (it already exists as `#banner`; it becomes `#dmd`). It is styled as a dot-matrix panel: an amber dot pattern via CSS `radial-gradient` mask, with an accent glow per table.

* **Row 1:** `P1  BALL 2/3  2X`, with the score right-aligned and grouped by thin spaces.
* **Row 2:** the callout when one is active, otherwise the current objective.

Height is 44 px on phones and 56 px on tablets/desktop. It never overlaps the flippers, slings or plunger tip (gate in §7.3). Preserved without change: the newborg-game-ui Settings modal, configurable keyboard controls, touch L/R buttons, mid-height nudge, the drag plunger with its 12-segment bar, and zero `%`.

### 4.2 Callout API (Rust)

```rust
// src/game/state.rs
pub fn callout(&mut self, text: &'static str /* or String */, pri: u8, secs: f32);
pub fn set_objective(&mut self, text: String);
```

The callout queue holds at most 4 entries. A higher `pri` pre-empts; equal priority queues. HUD JSON replaces `"banner"` with:

```json
"dmd": { "callout": "LOCK 1 LIT!", "calloutPri": 2, "calloutTtl": 1.4, "objective": "SHOOT STEAM RAMP" }
```

`hud.js` updates `#dmd` from it. Tilt and Game Over use pri 9.

| Priority | Examples |
|---|---|
| 9 | `TILT`, `GAME OVER` |
| 7 | `LÖYLY MULTIBALL`, `CORE MELTDOWN`, `GOLD RUSH`, `EXTRA BALL` |
| 5 | `JACKPOT 1.25M`, `SUPER JACKPOT`, `SKILL SHOT 500K`, `OVERDRIVE 3X` |
| 3 | `LOCK 1 LIT!`, `BALL LOCKED`, `HURRY UP 250K`, `VAULT OPEN`, `ISLAND 3 · BELL TOWER` |
| 1 | `BALL SAVED`, `KICKBACK LIT`, `2X BONUS` |

Every table always has a current objective, for example `SHOOT STEAM RAMP` or `HIT THE CORE`.

### 4.3 Soundscapes (`web/js/audio.js`, procedural Web Audio)

| Table | Ambient bed | Signature sounds |
|---|---|---|
| Sauna & Frost | Low wind plus a crackling stove (filtered noise) | Steam hiss on the ramp; glassy icicle tings; stone thud on pops |
| Orbital Foundry | 55 Hz reactor hum plus a slow pulse | Sawtooth zaps; rising whine on the spinner; metallic clank on the shield |
| Archipelago Express | Soft harbour waves plus a gull-like FM chirp every 20–40 s | **Real chime triad** (C5/E5/G5 bells) on pops; EM relay clack on drops; bell toll on the saucer |
| Canyon Vault | Desert wind plus a distant mine-cart rumble | Pickaxe ping on pops; heavy brass clunk on the door; mine-cart rattle on the kickout |

---

## 5. File change list

| File | Change |
|---|---|
| `src/physics/consts.rs` | §1.1 constants |
| `src/physics/grid.rs` | `query_swept`; delete `query` |
| `src/physics/collide.rs` | prev-side normals, no side memory, cradle damping, live-catch restitution, `CaptiveBall`, `VariTarget` |
| `src/physics/world.rs` | 3-pass loop, clamp before integrate, `contain`, `PhysStats`, under-deck check, watchdog cradle exemption |
| `src/physics/shapes.rs`, `ball.rs` | new kinds; remove side memory |
| `src/tables/shell.rs` | `build_cabinet`, `ramp_mouth`, `mini_deck`, `left_orbit`, `right_orbit`; delete `build_upper_shell` and the gap code |
| `src/tables/{sauna_frost,orbital_foundry,archipelago_express,canyon_vault}.rs` | rebuilt per §2 |
| `src/tables/mod.rs` | `TableDef` gains `footprint: Vec<(f32, f32)>`, `under_lanes`, `shots: Vec<ShotDef>` (for the reachability test) |
| `src/game/rules/*` | per-table rules (§2), callouts and objectives |
| `src/game/state.rs`, `src/app/hud.rs` | callout queue, `dmd` JSON |
| `src/render/texgen/lower.rs` | `composite_art`; remove crude shapes |
| `src/render/scene.rs`, `mesh.rs` | per-table mini-deck meshes, hardware and toys (§3.2) |
| `src/lib.rs` | `tdf_set_playfield_art`, `artLoaded` |
| `web/js/main.js`, `hud.js`, `audio.js`, `web/index.html`, `web/css/*` | art loader, DMD, soundscapes |
| `tests/gameplay_analysis.rs` | **new** (§7) |
| `tests/e2e-gate.mjs`, `scripts/verify.sh` | §7.3 |
| `Cargo.toml`, `web/index.html` | version `0.4.0` |

---

## 6. Carried over unchanged

Camera, lights, envmap, PBR/bloom/tonemap pipeline, particles, theme/quality modes, players/pass-and-play, tilt, high scores and initials, plunger input, Settings modal and key remapping, touch controls, and the 10-viewport matrix. These stay as implemented in v0.3.0.

---

## 7. Mandatory verification

All simulations are headless, deterministic (seeded `game::Rng`) and run in `--release`.

### 7.1 CCD & containment stress (`gameplay_analysis::ccd_stress`)

* **Static build checks** (per table, at `TableDef` build time and again in the test):
  * every ramp mouth has 2 side walls, a backstop and a sensor;
  * the footprint under-wall is closed except chutes and under-lanes;
  * the ball-passage rule (§0.2) holds for every collider pair: gap is 0 or ≥ 0.068 W, outside listed posts/lanes;
  * footprint area is 12–20 of every 100 units of `0.865 × 1.0` playfield area;
  * shot count ≥ 12.
* **Dynamic:** 500 balls per table (2,000 total).
  * Spawn on a jittered grid covering all 4 quadrants of the free Lower Deck, plus 50 balls per Upper Deck.
  * Speed is uniform in `[0.5, 2.0]·V_MAX` in a random direction, which is the pre-clamp injection.
  * Flippers toggle randomly at 2–8 Hz. Each ball is simulated for 3 s.
* **Asserts:** `tunnels == 0`, `contain_fixes == 0`, `under_deck == 0`, and no ball centre outside the hull at the end of any substep.

### 7.2 Smart-flipper bot sim (`gameplay_analysis::bot_play`)

**Bot.** For each lower and upper flipper, the bot flips when a ball is within `BALL_R + 0.03` of the blade and `v·n_toward_blade > 0`. With probability 0.4 it first cradles (holds) for `U(0.3, 0.9)` s, then releases and re-flips. The flip offset is `U(−25, +25)` ms, so the whole shot fan gets exercised. Plunge power is uniform over segments 4–12, with 20 of every 100 plunges in the skill-shot band. Ball cap: 180 s.

**Run.** 50 balls per table (200 total). Ball save is disabled for duration stats.

**Asserts per table:**

| Metric | Requirement |
|---|---|
| Mean ball duration | ≥ **15 s** |
| Drains within 3 s of the plunge | **0** |
| Left-outlane share of drains | ≤ 40 per 100 drains |
| `tunnels`, `contain_fixes`, `under_deck` | **0** |
| `watchdog_kicks` | ≤ 0.05 per ball |
| Every `ShotDef` in `TableDef.shots` (left orbit, right orbit, bumpers, drop/standup targets, slings, every ramp, mini-deck entry, upper-flipper hit, every hole/toy) | hit ≥ 3 times |
| Lower-flipper launch-azimuth spread | ≥ 70° |
| Cradles | ≥ 1 per 2 balls (holding works) |

**Report.** Writes `target/gameplay-analysis.md`: a per-table table of mean/median duration, drain split (left out / centre / right out), and hits per shot. The release notes quote it.

### 7.3 Playwright (`tests/e2e-gate.mjs`, `OUT_DIR` default `shots-040/`)

* **Live playtest per table.** Run once with the keyboard (plunge key hold/release, Z / / flips) and once with touch (drag plunger, L/R buttons). Asserts:
  * the score increases;
  * a ball is in play for ≥ 10 s;
  * `artLoaded === true` (in-browser);
  * DMD objective text is non-empty;
  * zero console and page errors.
* **Screenshots:** `shots-040/{slug}-phone412.png` and `{slug}-desktop.png` for all 4 tables.
* **10-viewport light/dark gate:** `shots-040/gate-*.png`. The DMD and buttons do not overlap the flipper, sling or plunger-tip rects (via `tdf_get_state` projected rects). Settings modal screenshots as in v0.3.0.

### 7.4 `scripts/verify.sh` (in order)

1. Boundary checks (existing).
2. Zero `%` (existing).
3. `test -s web/assets/playfields/<each slug>.webp`.
4. `cargo test`.
5. `cargo test --release --test gameplay_analysis -- --nocapture`.
6. clippy, host and wasm32, `-D warnings`.
7. `./scripts/build_web.sh`.
8. `OUT_DIR=shots-040 node tests/e2e-gate.mjs`.

v0.4.0 ships only when every step passes **and** the four phone412 + desktop screenshots have been reviewed by eye against §3.2.
