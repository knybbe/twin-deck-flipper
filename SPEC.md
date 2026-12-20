# Twin-Deck Flipper — Product & Technical Specification

| | |
|---|---|
| **Version** | 0.1.0 · **Preview** |
| **Studio** | Newborg Game Labs |
| **Repository** | `knybbe/twin-deck-flipper` |
| **Licence** | Proprietary. See `LICENSE`. All rights reserved, Kim Nyberg |
| **Stack** | Rust (stable, 2021 edition) + `macroquad = "=0.4.16"`, target `wasm32-unknown-unknown` |
| **Platforms** | Mobile browsers first (iOS Safari 16+, Android Chrome 110+), then desktop Chrome, Edge, Firefox and Safari |
| **Status** | Implementation-ready |

---

## 0. Summary

Twin-Deck Flipper is a pinball game for phones that runs in the browser. Every table has two playfields: a **Lower Deck** and a translucent, raised **Upper Deck** that sits in the top part of the cabinet. The whole table is always on screen at once, with no scrolling, zooming or camera follow. Two large round thumb buttons each fire **both** flippers on their side. Touching the side edges nudges the table. Dragging down on the plunger lane launches the ball. Up to four people can play pass-and-play on four original tables. All visuals are drawn in code, all audio is synthesised, and the gzipped WASM stays at or under 280 KiB.

### 0.1 Hard rules (non-negotiable)

1. The **full table is always visible**: both decks, all flippers, ramps and every ball, at all five reference viewports, in both light and dark mode.
2. **No percentage text anywhere.** The `%` character is never rendered. Plunger power is shown only as a visual bar.
3. **No AI players.** Only 1–4 human players, pass-and-play.
4. **100% original IP.** No third-party brands, names, art, music or layouts.
5. **Balls never tunnel** through flippers, walls, bumpers or targets, up to the speed clamp.
6. `src/physics/`, `src/tables/` and `src/game/` have **zero** `macroquad` imports. `scripts/verify.sh` enforces this.
7. **Zero console errors** in every e2e run.

### 0.2 Out of scope for v0.1.0

Online leaderboards, accounts, network play, AI opponents, image or audio asset files (everything is procedural), a table editor and gamepad support. The input layer is kept open so gamepad support can be added later.

---

## 1. User-Facing Feature Map

| # | Feature | What the player sees and does | Module(s) | Acceptance |
|---|---|---|---|---|
| F1 | Full-table framing | The whole cabinet fits the screen in every orientation. No scrolling or zoom | `ui::layout`, `render::cabinet` | AT-01, AT-02 |
| F2 | Elevated Upper Deck | A translucent raised plate in the top 42–48% of the cabinet. It casts a drop shadow onto the Lower Deck | `render::deck`, `tables` | AT-02, AT-03 |
| F3 | Twin flipper buttons | Round buttons at the bottom-left and bottom-right (≥ 64 px). They press in and glow. Both can be held at once | `ui::touch`, `render::hud` | AT-04, AT-05 |
| F4 | Linked flippers | Left fires the lower-left **and** upper-left flippers. Right fires the lower-right **and** upper-right flippers | `game::input`, `physics::flipper` | AT-05, U-01 |
| F5 | Side nudge | Touching the left or right edge at mid-height shakes the cabinet and pushes the ball sideways. A faint zone indicator shows where to touch | `ui::touch`, `game::tilt`, `physics::world` | AT-06, U-07 |
| F6 | Tilt | WARNING on the 1st bump in the decay window, DANGER on the 2nd and TILT on the 3rd. TILT locks the flippers until the ball drains | `game::tilt` | AT-06, U-08, U-09 |
| F7 | Plunger | Drag down on the plunger lane and release. A segmented power bar fills as you pull, with no numbers | `ui::touch`, `game::plunger`, `render::hud` | AT-07, U-12 |
| F8 | Keyboard | Left/Z, Right//, Space/Down, A/D or LShift/RShift, M, Esc/P | `ui::input` | AT-08 |
| F9 | 1–4 players | Pass-and-play, 3 balls each. The HUD shows each player's chip and highlights whose turn it is. A "Pass to Player N" card appears between turns | `game::players`, `ui::hud` | AT-09 |
| F10 | High scores | Top 5 per table, saved in localStorage, with 3-letter initials entry | `ui::hiscore`, `platform::storage` | AT-10, U-14 |
| F11 | Ball save | Shield icon for about 8 s after launch. A drained ball is returned automatically | `game::ballsave` | AT-11, U-10 |
| F12 | Combos | Chain major shots within 4 s. The HUD shows a ×N combo ribbon | `game::scoring` | U-11 |
| F13 | Table multiplier | 1×–8× badge. Applies to all scoring and to the bonus | `game::scoring` | U-11 |
| F14 | Bonus tally | Itemised count-up at the end of each ball. Holding both flippers skips it | `game::bonus`, `ui::hud` | AT-12 |
| F15 | Multiball | Each table has its own lock-and-release multiball (2–4 balls) with jackpots | `game::multiball` | AT-13, U-05, U-06 |
| F16 | Deck transitions | Ramps and orbits carry the ball up to the Upper Deck. Drop-holes and return rails bring it back down | `physics::transit`, `tables` | U-03, U-04 |
| F17 | Synth audio | Flipper clack, bumper pop, chimes, spinner, whoosh, lock, fanfare, tilt buzz, plunger spring | `audio`, `web/tdf_bridge.js` | AT-14 |
| F18 | Mute | `M` key or speaker icon. The setting persists | `audio`, `ui::menu` | AT-14 |
| F19 | Pause / menu | Esc/P or the ☰ icon. Resume, Restart, Sound, Theme, Tables | `ui::menu` | AT-15 |
| F20 | Light & dark mode | Follows `prefers-color-scheme` by default (Auto/Light/Dark). The surround, HUD and menus re-theme, and the tables switch to day/night variants | `render::theme`, `ui` | AT-02 |
| F21 | Table picker | 4 cards, each with a live mini-render, the table name and its top score | `ui::picker` | AT-16 |
| F22 | Preview badge | A "PREVIEW" pill on the picker title and in About, plus a Newborg Game Labs credit | `ui::picker` | AT-16 |

---

## 2. Coordinate System & Geometry Conventions

* **Normalised playfield coordinates** `(nx, ny)`, both in `0..1`. `(0,0)` is the top-left of the playfield glass and `(1,1)` is the bottom-right. +y points **down** the table, towards the player.
* The cabinet aspect ratio is fixed at **W : H = 1 : 2**.
* **Physics world units:** 1 unit = table width `W`, so `world = (nx, 2·ny)`. Lengths, radii and speeds are given in **W** (or W/s) unless they are marked `ny`.
* Angles are in world space, with 0 rad = +x and positive = clockwise on screen because y points down. Right-side flippers mirror the left.
* **Mirror rule:** the lower and upper decks are both centred on `nx = 0.45`, so a right-side element is at `x_R = 0.90 − x_L` unless it is listed separately.
* **Tolerance:** each table's coordinates may be tuned by up to **±0.01** during playtesting. Larger changes need a spec update.

### 2.1 Shared cabinet shell (all tables unless overridden)

#### Lower Deck (`Deck::Lower`)

| Element | Geometry |
|---|---|
| Outer wall | Polyline `(0.02,0.10)→(0.02,0.62)→(0.04,0.70)→(0.04,0.88)→(0.27,0.975)`, mirrored on the right up to the plunger wall. Top corners are arcs with r = 0.10 W, centred at `(0.12,0.05)` and `(0.78,0.05)` |
| Top orbit lane | Between the outer top wall `ny 0.004` and the plate top wall `ny 0.045`, with a 0.082 W channel |
| Left orbit lane | `nx 0.02–0.095`, `ny 0.05–0.50`. Its mouth at `ny 0.50` opens up-left |
| Right orbit lane | `nx 0.805–0.88`, `ny 0.05–0.50`. Its mouth at `ny 0.50` opens up-right |
| Plate apron wall | Lower-deck wall along `ny 0.475` from `nx 0.095` to `0.805`. It has openings only where a table defines ramp mouths. **Lower-deck balls can never travel under the plate.** |
| Plunger lane | Channel `nx 0.89–0.97`. The inner wall at `nx 0.88–0.89` runs from `ny 0.10` to `0.965`. Ball rest point `(0.93,0.925)`. Plunger tip rests at `ny 0.945` and pulls back at most `0.035 ny` |
| Plunger top | Deflector arc centred at `(0.83,0.10)`, r = 0.11 W, turning the ball left into the top lane. A one-way gate at `ny 0.11`, `nx 0.89–0.97`, lets the ball pass upward only, so it can never fall back into the lane once it is out |
| Lower flippers | Left pivot `(0.305,0.905)`, right pivot `(0.595,0.905)`. Length 0.115 W, base r 0.022 W, tip r 0.012 W. Rest angle +30° (down-inward), up angle −25°. Rest tips at `nx 0.405 / 0.495`, so the centre gap is 0.067 W, wider than the ball |
| Slingshots | Left triangle `(0.20,0.74),(0.20,0.83),(0.27,0.868)`. The active kicker face runs `(0.205,0.74)→(0.27,0.865)`. Mirrored on the right |
| Inlanes / outlanes | Divider posts at `nx 0.11` and `0.79`, from `ny 0.72` to `0.86`. Outlanes `nx 0.04–0.11` and `0.79–0.86`. Inlanes `0.11–0.20` and `0.70–0.79`. The inlane guide ends at `(0.27,0.885)`, feeding the flipper base |
| Drain | Sensor segment at `ny 0.985`, `nx 0.04–0.86` |
| Return-rail exits | **L-inlane exit** `(0.155,0.725)` with v = (0, 0.9) W/s. **R-inlane exit** `(0.745,0.725)` with v = (0, 0.9) W/s |

#### Upper Deck plate (`Deck::Upper`)

| Element | Geometry |
|---|---|
| Plate bounds | Rectangle `nx 0.095–0.805`, `ny 0.045–0.47`. Top corners r = 0.06 W. This is **42.5% of the cabinet height**, inside the top 47% |
| Upper flippers | Left pivot `(0.335,0.425)`, right pivot `(0.565,0.425)`. Length 0.085 W, base r 0.018 W, tip r 0.010 W. Rest +28°, up −25°. Rest-tip gap 0.06 W |
| Upper inlane guides | `(0.13,0.34)→(0.30,0.415)`, mirrored. The deck has no upper outlanes: a ball is either flipped or goes down the centre gap |
| Upper drain | Sensor at `ny 0.462`, `nx 0.39–0.51`. It sends the ball down a table-defined **Centre Return Rail** to a Lower-Deck inlane exit. **This is not a ball loss.** |
| Ramp landing points | **U-L landing** `(0.14,0.33)` with v = (0.7, 0.6) W/s. **U-R landing** `(0.76,0.33)` with v = (−0.7, 0.6) W/s. Both feed the upper flippers |

---

## 3. Architecture

### 3.1 Repository layout

```
Cargo.toml                 # name = "twin-deck-flipper", version = "0.1.0", publish = false, license = "LicenseRef-Proprietary"
LICENSE
SPEC.md
src/
  main.rs                  # macroquad entry, fixed-step loop, wires modules
  lib.rs                   # re-exports for tests
  physics/                 # PURE: no macroquad, no std::time, no RNG, no IO
    mod.rs  vec2.rs  shapes.rs  collide.rs  flipper.rs  ball.rs
    world.rs  transit.rs  sensors.rs  events.rs
  tables/                  # PURE data + builders (depends on physics only)
    mod.rs  shell.rs  sauna_frost.rs  orbital_foundry.rs
    archipelago_express.rs  canyon_vault.rs
  game/                    # PURE rules (depends on physics + tables)
    mod.rs  state.rs  players.rs  scoring.rs  bonus.rs  multiball.rs
    tilt.rs  ballsave.rs  plunger.rs  input.rs  rules/{sauna,foundry,archipelago,canyon}.rs
  render/                  # macroquad 2D renderer (read-only view of game state)
    mod.rs  theme.rs  cabinet.rs  deck.rs  objects.rs  ball.rs  ramps.rs  fx.rs  text.rs
  audio/                   # SFX event enum + bridge calls (no-op on native)
    mod.rs  bridge.rs
  ui/                      # layout, touch/keyboard, HUD, menus, picker, hiscores
    mod.rs  layout.rs  input.rs  touch.rs  hud.rs  picker.rs  menu.rs  hiscore.rs
  platform/                # JS bridge FFI: storage, theme, safe-area, haptics, test hooks
    mod.rs  web.rs  native.rs
web/
  index.html  tdf_bridge.js  mq_js_bundle.js (vendored from macroquad 0.4.16)
scripts/
  verify.sh  build_web.sh
tests/
  physics_*.rs  game_*.rs  determinism.rs
e2e/
  package.json  playwright.config.ts  tests/*.spec.ts  snapshots/
```

### 3.2 Dependency rules

```
main → ui, render, audio, game, platform
ui → game, tables, platform, (macroquad)
render → game, tables, physics (read-only), (macroquad)
audio → platform
game → tables, physics
tables → physics
physics → core/std only
```

* `macroquad = "=0.4.16"` is the **only** external crate. The physics module has its own `Vec2` (f32).
* `verify.sh` fails if `grep -rE 'macroquad|miniquad' src/physics src/tables src/game` finds anything.
* Native builds (`cargo test`) use `platform::native` stubs: in-memory storage and silent audio.

### 3.3 Main loop

* Fixed simulation tick **60 Hz** with a time accumulator. At most 4 ticks run per frame. Any backlog beyond that is dropped and logged once.
* Each tick runs **8 physics substeps** (dt = 1/480 s).
* Order per tick:
  1. `ui::input` samples the keyboard and touches into an `InputFrame`.
  2. `game.pre_tick(InputFrame)` produces `Vec<PhysCmd>`: flipper targets, nudge, plunger, gates, kicks and spawns.
  3. `physics.step(cmds)` runs 8 substeps and appends `PhysEvent`s.
  4. `game.handle(events)` updates score and modes and emits `Vec<Sfx>` and `Vec<Fx>`.
  5. `audio.play(sfx)`.
  6. Render the latest state (no interpolation in v0.1).
* Test mode only: `?speed=N` (1–8) runs N ticks per frame, so e2e games finish faster.

### 3.4 Determinism

* The physics and game layers use only f32 arithmetic with a fixed dt. There is no wall-clock time and no hash-map iteration order dependence (use `Vec` and sorted IDs). Any randomness (skill-shot band position, award cycling) comes from `game::Rng` (xorshift32) seeded per game. The seed defaults to the boot time and can be overridden with `?seed=`.
* Replaying the same seed and `InputFrame` sequence must produce a bit-identical `World::state_hash()` (test U-13).

---

## 4. Physics (`src/physics/`)

### 4.1 Constants (`physics::consts`)

| Constant | Value |
|---|---|
| `DT_TICK` / `SUBSTEPS` / `DT` | 1/60 s / 8 / 1/480 s |
| `BALL_R` | 0.026 W |
| `GRAVITY_LOWER` | 3.2 W/s² (+y) |
| `GRAVITY_UPPER` | 3.6 W/s². Harbor Deck overrides this to 4.2 ("steep") |
| `V_MAX` | 6.0 W/s. The ball speed is clamped after every substep |
| Max travel per substep | 6.0/480 = 0.0125 W = **0.48·BALL_R** (the anti-tunnelling invariant) |
| Wall restitution / friction | e = 0.45, μ = 0.10 |
| Rubber posts and slings (passive) | e = 0.75 |
| Flipper rubber | e = 0.55, μ = 0.20 |
| Ball–ball | e = 0.90, equal mass, same deck only |
| Rolling drag | v *= (1 − 0.12·DT) |
| Pop bumper kick | Outgoing normal speed = max(e·v_n, 2.4 W/s) when impact v_n > 0.15 |
| Slingshot kick | +1.8 W/s along the face normal when impact v_n > 0.25 |
| Flipper ω_up / ω_down | 28 rad/s / 20 rad/s, kinematic (moves towards its target angle at constant ω) |
| Plunger launch speed | `v = 1.2 + 4.6·p` W/s, with `p ∈ [0,1]`. At least 3.35 W/s is needed to reach the top lane, so `p ≳ 0.47` |
| Nudge impulse | Δv = (±0.55, −0.15) W/s, applied to every free ball on both decks |
| Hole capture | Ball centre within `r_hole − 0.3·BALL_R` **and** \|v\| < `v_cap` (default 2.5 W/s) |

### 4.2 Core types

```rust
pub enum Deck { Lower, Upper }
pub enum BallMode {
    Free { deck: Deck },
    Transit { path: PathId, s: f32, speed: f32, to: Deck },  // ramps, orbits-to-upper, return rails
    Captured { hole: HoleId, t: f32 },                        // locks, scoops, drop-holes
    InPlunger,
}
pub struct Ball { id: BallId, pos: Vec2, vel: Vec2, prev_pos: Vec2, mode: BallMode }
pub enum Shape {
    Segment { a: Vec2, b: Vec2, thick: f32 },                 // capsule
    Arc { c: Vec2, r: f32, a0: f32, a1: f32, thick: f32 },
    Circle { c: Vec2, r: f32 },
}
pub struct Collider { id: ColliderId, deck: Deck, shape: Shape, kind: ColliderKind, enabled: bool, one_way: Option<Vec2> }
pub enum ColliderKind { Wall, Rubber, Bumper, Sling, DropTarget, Standup, Gate, MovingShield{path, period, phase}, Bobbing{amp, period} }
pub struct Flipper { id, deck, side: Side, pivot, len, r_base, r_tip, rest, up, angle, omega, locked: bool }
pub struct Sensor { id, deck, shape, kind: SensorKind }    // Rollover, Drain, UpperDrain, RampMouth{path, v_min, gate}, Spinner{..}, Kickback
pub struct Hole { id, deck, c: Vec2, r: f32, v_cap: f32 }  // lock / scoop / drop-hole
pub struct TransitPath { id, pts: Vec<Vec2>, h_from: f32, h_to: f32, exit_deck: Deck, exit_vel: Vec2 }
```

### 4.3 Commands and events

```rust
pub enum PhysCmd { FlipperTarget{side, up: bool}, LockFlippers(bool), Nudge(Side), PlungerRelease(f32),
    SetGate{id, open}, SetTarget{id, up}, Kick{sensor}, Eject{hole, vel}, Route{hole, path},
    SpawnBall{at: SpawnPoint}, ReleaseCaptured{hole} }
pub enum PhysEvent { Hit{collider, ball, speed}, FlipperHit{flipper, ball, speed}, SensorEnter{sensor, ball},
    Spin{spinner, ticks}, Captured{hole, ball}, DeckChange{ball, from: Deck, to: Deck, via: PathId},
    TransitStart{ball, path}, RampReject{sensor, ball}, Drained{ball}, UpperDrained{ball} }
```

### 4.4 Substep algorithm (per ball, per substep)

1. Free balls: `vel += g(deck)·DT`, then apply drag, then `prev_pos = pos`, `pos += vel·DT`, then clamp \|vel\| ≤ V_MAX.
2. **Walls, bumpers, slings and targets** (same-deck colliders only, broad-phase via a uniform grid with 0.1 W cells per deck):
   * Compute the closest point `q` on the shape (segment, arc or circle) and `d = |pos − q|`.
   * Contact if `d < BALL_R + thick`.
   * **Side memory:** orient the normal `n` towards the side that `prev_pos` was on. Since travel per substep is ≤ 0.48 r, any crossing ends with \|d\| < r and is always detected.
   * Push out to `BALL_R + thick + ε` and reflect the normal component (`v_n' = −e·v_n`, plus the kick if active). Apply friction to the tangential component.
   * One-way colliders ignore contact when `dot(vel, one_way) > 0`.
3. **Flippers (swept rotating capsule):**
   * Advance the flipper angle by `clamp(target − angle, ±ω·DT)`.
   * Transform `prev_pos` and `pos` into the flipper's local frame at the **previous** and **new** angles.
   * If `|Δθ|·len + |vel|·DT > 0.5·BALL_R`, split the substep into k ≤ 4 micro-steps.
   * In each micro-step, run the capsule test with side memory in the local frame. If the sign of the local y flips while the local x is within `[−r_base, len + r_tip]`, the flipper swept through the ball: resolve it on the pre-step side.
   * The surface velocity at the contact point is `ω × (contact − pivot)`. The impulse uses the **relative** normal velocity: `v_n' = −e·v_rel_n + v_surf_n`. A held flipper (ω = 0) supports cradling.
4. **Moving and bobbing colliders:** their surface velocity is included in the relative velocity in the same way.
5. **Ball–ball** (same deck, free balls): positional correction followed by an impulse.
6. **Sensors:** emit an event on enter, based on the previous and current overlap state.
   * `RampMouth`: the ball crosses the mouth line in the entry direction. If `speed ≥ v_min` **and** the gate is open, it enters `Transit`. Otherwise the mouth's lip collider reflects it with e = 0.3 and the sensor emits `RampReject`.
   * `Spinner`: the crossing sets the spinner's angular velocity to `k·|v|`. Each half-revolution emits `Spin{ticks}`. Ball speed is multiplied by 0.96.
7. **Holes:** if the capture condition holds, the ball becomes `Captured` and the hole emits `Captured`.
8. **Transit:** `speed' = clamp(speed − 0.6·DT, 1.6, 3.5)` and `s += speed'·DT`. At `s ≥ len`, the ball becomes `Free{to}` at the path end with the path's `exit_vel` and emits `DeckChange`.
9. **Drain sensor** → `Drained` (the ball is removed). **Upper drain** → `Transit` along the table's Centre Return Rail.

> **Anti-tunnelling guarantee:** travel per substep is ≤ 0.48·BALL_R; walls are capsules whose `thick` is ≥ 0.004 W; side memory is applied on every contact; and the flipper sweep is subdivided whenever the combined motion exceeds 0.5·BALL_R. Together these mean no ball can pass through any collider at `V_MAX`, even while the flipper is moving at full ω. Tests U-02a–U-02d prove this.

---

## 5. Game Rules (`src/game/`)

### 5.1 Game flow

```
Boot → TablePicker → PlayerSelect(1–4) → [ for each turn: PassCard(Pn) → BallReady(InPlunger) → Live
  → (Drained & no balls left) → BonusTally → next player/ball ] → GameOver → InitialsEntry* → HighScores → TablePicker
```

* Each game has 3 balls per player. Turn order is P1 B1, P2 B1, …, P1 B2, and so on.
* **Extra Ball** ("SHOOT AGAIN" light): the same player plays again straight after the tally, without a pass card. A player can collect at most 1 extra ball per ball.
* Progress saved **per player across their own balls:** lock count, bank and lane states, vault cracks, mode progress.
* Progress reset **every ball:** table multiplier, combo chain, Overdrive timer, tilt meter, ball save.
* The pass card reads "PASS TO PLAYER N" in big type, shows that player's colour chip and score, and asks them to tap or press any flipper. It is skipped when there is 1 player.

### 5.2 Scoring core

* `award(base) = base × eff_mult`.
* `eff_mult = min(8, table_mult × overdrive)`, where `overdrive ∈ {1,3}`. Only Orbital Foundry uses Overdrive.
* **Table multiplier ladder:** 1× → 2× → 3× → 4× → 6× → 8×. Each table advances it in its own way (§6). It resets each ball.
* **Combo:** a *major shot* is one listed in a table's `major_shots`. Two major shots within **4.0 s** make the chain n = 2, 3, and so on. Each link awards `25,000 × n`, multiplied by `eff_mult`. The timer resets on each shot. The HUD shows a "COMBO ×n" ribbon.
* **Skill shot:** each ball, a glowing band is placed somewhere on the plunger power bar (its centre is randomised with `Rng`; it is 0.12 wide). Releasing inside the band and then reaching the top lane awards 100,000 × the ball number.
* **Bonus tally** at the end of a ball. Each line counts up over about 0.35 s:

  | Line | Value |
  |---|---|
  | Targets | × 1,000 |
  | Ramps & Orbits | × 5,000 |
  | Upper Deck Visits | × 10,000 |
  | Combos | × 7,500 |
  | Table-specific line | Defined per table |

  Subtotal × table multiplier = **BONUS**. Holding both flippers skips the animation (the score is still added). **If the ball was tilted, the bonus is 0** and the tally shows "TILTED".

### 5.3 Ball save (`game::ballsave`)

* A timer of **8.0 s** starts when the ball crosses the plunger-top one-way gate. Multiball start also arms a separate 10 s save.
* A drain while the save is active returns the ball: a "BALL SAVED" flash plays and the ball is auto-plunged with p = 0.75 after 0.8 s. This can happen any number of times during the window.
* The shield icon is solid while active and blinks during the last 2 s. It shows no numeric countdown.
* A TILT cancels the save immediately.

### 5.4 Nudge & tilt (`game::tilt`)

* **Nudge input:** touching a side zone or pressing a nudge key sends `PhysCmd::Nudge(side)`, plus cabinet shake FX (8 px CSS, decays over 180 ms, and 3 px with reduced motion) and a thump SFX.
* **Cooldown:** 0.35 s. Inputs during the cooldown are ignored and **not counted**, so an accidental double-tap is harmless.
* **Window:** a bump counter `c` resets to 0 after **3.0 s** with no counted bump.

  | Counted bump in window | Result |
  |---|---|
  | 1st | **WARNING**: amber pip and a small banner (0.8 s) |
  | 2nd | **DANGER**: red pulsing banner and a tilt buzz (short) |
  | 3rd | **TILT**: flippers are locked and released, nudge is disabled, scoring stops (except the drain), ball save is cancelled and the bonus is forfeited. Captured or locked balls are ejected. The "TILT" overlay stays until **all** balls have drained, then the next turn proceeds normally |

* The meter is shown as 3 pips next to the ball counter. Pips go grey → amber → red.
* Nudging does nothing while a ball is in the plunger lane, and does not count towards tilt.

### 5.5 Multiball (`game::multiball`)

* At most **4** free balls on the table. Locks are **virtual**: the ball is captured, held for 0.6 s with a lock chime, then ejected along the hole's eject vector.
* The final lock holds its ball. The fanfare plays, the held ball is released, and the missing balls are auto-plunged 0.5 s apart (as `SpawnBall{PlungerAuto}`).
* Jackpot shots are lit for the duration. Multiball ends when only 1 ball remains. Jackpot lights then clear, and lock progress resets for that player.
* Every ball in multiball is a full physics ball on whichever deck it occupies. Multiple balls on both decks at once must render clearly (§7).

---

## 6. The Four Tables

Each table is a `TableDef { id, name, palette, lower: DeckDef, upper: DeckDef, paths: Vec<TransitPath>, holes, major_shots, rules: RulesId }`. It is built from `tables::shell` plus the table's own elements. Coordinates are normalised (§2). Radii are in W.

### 6.1 Table 1: "Sauna & Frost" (`sauna-frost`)

**Theme:** Nordic neon. Warm cedar plank playfield with ice-blue neon tubes, a glowing ember stove and frost particles.

**Palette:**

| Role | Colour |
|---|---|
| Cedar | `#8B5A2B` / `#C68B59` |
| Ice neon | `#6FE7FF` |
| Frost | `#EAF8FF` |
| Ember | `#FF7A3D` |
| Background, dark / light | `#0E1620` / `#F1ECE4` |

**Lower Deck**

| Element | Coordinates |
|---|---|
| Stove pop bumpers ×3 (r 0.045) | `(0.50,0.555)`, `(0.64,0.555)`, `(0.57,0.630)` |
| Birch drop-target bank ×3 (0.05 W each, facing down-left) | `(0.745,0.66)`, `(0.715,0.69)`, `(0.685,0.72)` |
| Steam Ramp mouth (left) | Line `(0.17,0.48)→(0.26,0.48)`, entry direction up. `v_min` 2.2 W/s |
| Steam Ramp path, gate **lit** (Lower→Upper) | `(0.215,0.48)→(0.20,0.42)→(0.16,0.37)→U-L landing (0.14,0.33)` |
| Steam Ramp path, gate **unlit** (Lower→Lower "Short Steam") | `(0.215,0.48)→(0.18,0.43)→(0.07,0.50)→L-inlane exit` |
| Left / right orbits | Shell orbits. A full loop awards 15,000 |
| Orbit diverter | None on this table |

**Upper Deck: Ice Deck**

| Element | Coordinates |
|---|---|
| Upper flippers | Shell |
| Birch-leaf rollover lanes ×3 | Sensors at `(0.33,0.10)`, `(0.45,0.10)`, `(0.57,0.10)`. Lane posts at nx 0.27/0.39/0.51/0.63, ny 0.075–0.135 |
| Ice Hole lock (r 0.032, v_cap 2.5) | `(0.70,0.13)`. Eject vector (−1.2, 1.4) W/s |
| Snow Chute drop-hole (r 0.030), Upper→Lower | `(0.18,0.16)`. Path `→(0.10,0.20)→(0.08,0.46)→(0.57,0.515)`, exit v (0, 1.0), landing above the stove bumpers |
| Frost mini-slings | Face `(0.16,0.30)→(0.22,0.36)`, mirrored |
| Centre Return Rail | Upper drain `(0.45,0.462)` → curve `(0.30,0.50)` → L-inlane exit |

**Rules**

| Shot | Effect |
|---|---|
| Birch target | 5,000 each. Completing the bank: 25,000, lights the Steam Ramp (gate open for 1 entry), and the bank resets after 1.5 s |
| Stove bumper | 1,000 and +1 Heat. At 40 Heat, **Hot Stones** runs for 20 s with bumpers worth 5,000 |
| Steam Ramp, unlit | 10,000 |
| Steam Ramp, lit | 50,000, transit to the Ice Deck, and **lights Lock** (up to 3) |
| Leaf lanes | 2,000 each. Flipper buttons rotate the lit lanes left or right (lane change) while a ball is on the Ice Deck. Completing all 3: +1 multiplier step and 20,000 |
| Ice Hole, lock lit | Lock n (1/3, 2/3). On the 3rd lock: **Löyly Multiball** (3 balls) |
| Ice Hole, not lit | 15,000 and eject |
| Löyly jackpot | Steam Ramp = **250,000 jackpot**. After 3 jackpots, Ice Hole = **Super Jackpot 1,000,000** |
| Extra Ball | Lit at the Ice Hole by completing the leaf lanes while at 8× |
| `major_shots` | Steam Ramp, left orbit, right orbit, Snow Chute |
| Bonus line | Heat × 500 |

### 6.2 Table 2: "Orbital Foundry" (`orbital-foundry`)

**Theme:** sci-fi industrial. Brushed steel with diagonal anisotropic streaks, amber-and-black hazard stripes, and cyan plasma glow.

**Palette:**

| Role | Colour |
|---|---|
| Steel | `#9AA3AD` / `#4A525C` |
| Amber | `#FFB000` |
| Plasma | `#00E5FF` |
| Background, dark / light | `#0B0D12` / `#E9ECEF` |

**Lower Deck**

| Element | Coordinates |
|---|---|
| Plasma spinner (width 0.11 W, high RPM) | Centred at `(0.45,0.545)` across a centre lane formed by posts at `(0.39,0.51–0.58)` and `(0.51,0.51–0.58)` |
| Coil kicker (back of the centre lane) | Bumper r 0.03 at `(0.45,0.495)`. It returns the ball down the lane |
| Left cross-ramp mouth | `(0.16,0.48)→(0.25,0.48)`, `v_min` 2.3 |
| Left cross-ramp path (Lower→Upper) | `(0.205,0.48)→(0.35,0.40)→(0.62,0.34)→U-R landing (0.76,0.33)` |
| Right cross-ramp mouth | `(0.65,0.48)→(0.74,0.48)`, `v_min` 2.3 |
| Right cross-ramp path (Lower→Upper) | `(0.695,0.48)→(0.55,0.40)→(0.28,0.34)→U-L landing (0.14,0.33)` |
| Ramp graphics | The two ramps visibly cross as an X over the plate front edge. The left ramp is drawn above the right |
| Hazard standups ×2 | `(0.14,0.60)` facing right, `(0.76,0.60)` facing left |

**Upper Deck: Reactor Deck**

| Element | Coordinates |
|---|---|
| Core Target (circle standup r 0.04) | `(0.45,0.135)` |
| Moving shield | Segment 0.10 W long at `ny 0.205`. Its centre oscillates sinusoidally between `nx 0.33` and `0.57`. Period 2.4 s, shortened by 0.3 s per Overdrive earned this game (minimum 1.5 s) |
| Plasma conduit rollovers | `(0.17,0.26)`, `(0.73,0.26)` |
| Vent drop-hole (r 0.030), Upper→Lower | `(0.74,0.10)`. Path `→(0.84,0.20)` down the right orbit to the R-inlane exit |
| Centre Return Rail | Upper drain → R-inlane exit |

**Rules**

| Shot | Effect |
|---|---|
| Spinner | 500 per tick × Plasma level (1–5). Each hazard standup hit raises the Plasma level by 1, up to 5 |
| Cross-ramp | 30,000 and +1 Charge. Every 3 ramps: +1 multiplier step |
| Core hits 1–2 | 50,000 each |
| Core hit 3 | **OVERDRIVE**: `overdrive = 3` for 30 s. HUD amber pulse plus a countdown ring (no number) |
| Core hit during Overdrive | **Reactor Multiball** (3 balls). Overdrive is extended to the end of multiball |
| Reactor jackpots | Each cross-ramp = 200,000. Core = **Super Jackpot 750,000**, lit after both ramps have scored a jackpot |
| Conduits | 5,000 each. Both lit → light Extra Ball at the Vent (once per game) |
| `major_shots` | Left cross-ramp, right cross-ramp, orbits, Core |
| Bonus line | Spinner ticks × 100 |

### 6.3 Table 3: "Archipelago Express" (`archipelago-express`)

**Theme:** 1970s retro electro-mechanical. Varnished wood, cream panels with red pinstripes, brass rails and posts, and a seascape with sailing-ferry line art. Score sounds are bell chimes.

**Palette:**

| Role | Colour |
|---|---|
| Wood | `#A0522D` |
| Cream | `#F4E9D0` |
| Red | `#C8342B` |
| Brass | `#C9A227` |
| Sea | `#2E6F8E` |
| Background, dark / light | `#1A1410` / `#FBF5E6` |

**Lower Deck**

| Element | Coordinates |
|---|---|
| Lighthouse drop-target bank ×4 (0.055 W each, facing down) | Centres at `(0.36,0.615)`, `(0.42,0.615)`, `(0.48,0.615)`, `(0.54,0.615)` |
| Buoy pop bumpers ×2 (r 0.040) | `(0.62,0.535)`, `(0.72,0.575)` |
| Classic slingshots | Shell, with brass-ringed posts (visual) and extra kick 2.0 W/s |
| Right Kickback | Sensor in the right outlane at `(0.825,0.86)`. Kick vector (0, −5.5) W/s |
| Harbor Ramp mouth (steep) | `(0.19,0.48)→(0.28,0.48)`, `v_min` **2.6** |
| Harbor Ramp path (Lower→Upper) | `(0.235,0.48)→(0.22,0.40)→(0.17,0.35)→U-L landing` |
| Left orbit diverter gate (Lower→Upper) | In the top lane at `(0.20,0.025)`. When open, a ball travelling **right-to-left** across the top is diverted along path `(0.20,0.03)→(0.30,0.06)` onto the Harbor Deck at `(0.30,0.07)` with v (0.3, 0.8). Opens for 10 s after a Lighthouse bank completion |

**Upper Deck: Harbor Deck** (gravity 4.2 W/s², "steep")

| Element | Coordinates |
|---|---|
| Island rollover gates ×5 (arc) | `(0.21,0.23)`, `(0.32,0.175)`, `(0.45,0.155)`, `(0.58,0.175)`, `(0.69,0.23)` |
| Bell Tower scoop (r 0.034, v_cap 2.8) | `(0.45,0.085)`. Eject vector (0.0, 1.8) W/s |
| Harbor Channel drop-hole (r 0.030), Upper→Lower | `(0.15,0.12)`. Path down the left orbit to the L-inlane exit |
| Centre Return Rail | Upper drain → L-inlane exit |

**Rules**

| Shot | Effect |
|---|---|
| Score chimes | Points of 10–990 play the low chime, 1,000–9,990 the mid chime, ≥ 10,000 the high chime |
| Lighthouse target | 3,000 each. Bank complete: 30,000, +1 multiplier step, relights the Kickback and opens the orbit diverter (10 s). The 2nd completion lights **Extra Ball** at the Bell Tower |
| Kickback | Lit at the start of each ball. Kick: 10,000, and the light goes out |
| Island gates | 4,000 each. Flippers rotate the lit gates. All 5: **Archipelago Jackpot lit** at the Bell Tower, then the gates reset |
| Harbor Ramp | 25,000. Every 2 ramps: **Ferry Lock lit** |
| Bell Tower priority | Extra Ball (if lit) → Archipelago Jackpot 500,000 × island completions this game (if lit) → Ferry Lock / Ferry start → 20,000 |
| Ferry Multiball (2 balls) | 1st lock holds the ferry (virtual lock). The next lit lock starts **Ferry Multiball**. Jackpot = Harbor Ramp 150,000. Bell Tower = Double Jackpot |
| `major_shots` | Harbor Ramp, orbits, diverted orbit, Bell Tower |
| Bonus line | Islands lit × 2,000 |

### 6.4 Table 4: "Canyon Vault" (`canyon-vault`)

**Theme:** gold-rush mechanical. Terracotta canyon strata, brass rails with rivets, emerald felt inlays and sparkling gold nuggets.

**Palette:**

| Role | Colour |
|---|---|
| Terracotta | `#C1663C` |
| Brass | `#B8892B` |
| Felt | `#1F6B4F` |
| Gold | `#FFD34D` |
| Dust | `#E8C9A0` |
| Background, dark / light | `#160F0B` / `#F6EBDD` |

**Lower Deck**

| Element | Coordinates |
|---|---|
| Dynamite standups ×4 ("T-N-T-!") | `(0.13,0.56)` and `(0.13,0.62)` facing right; `(0.77,0.56)` and `(0.77,0.62)` facing left |
| Spiral left orbit mouth | Shell left-orbit mouth, `v_min` 2.5 |
| Spiral path, **gate open** (Lower→Upper) | A 1.25-turn wire-form spiral from `(0.06,0.48)` up to `(0.06,0.20)`, then `(0.12,0.12)`, landing on the Mine-Shaft Deck at `(0.20,0.20)` with v (0.6, 0.7). Drawn as a brass helix outside the plate's left edge |
| Spiral path, **gate closed** (Lower→Lower) | Standard orbit around the top and down the right lane |
| Spiral Gate | Opened by completing the Dynamite set, or permanently during Gold Rush |
| Mine-Shaft ramp mouth (narrow) | `(0.63,0.48)→(0.69,0.48)`. Only 0.06 W wide, so it needs precision. `v_min` 2.4 |
| Mine-Shaft ramp path (Lower→Upper) | `(0.66,0.48)→(0.70,0.40)→(0.74,0.36)→U-R landing (0.76,0.33)` |

**Upper Deck: Mine-Shaft Deck** (asymmetric; overrides the shell's upper flippers)

| Element | Coordinates |
|---|---|
| Upper-left flipper | Pivot `(0.28,0.395)`, length 0.080 W, rest +28°, up −25° |
| Upper-right flipper | Pivot `(0.585,0.435)`, length 0.095 W, rest +30°, up −24° |
| Upper drain | Asymmetric gap `nx 0.38–0.49` at `ny 0.462`. Inlane guides `(0.12,0.31)→(0.255,0.385)` and `(0.78,0.36)→(0.62,0.425)` |
| Gold-nugget bumpers ×3 (r 0.032, bobbing ±0.006 W, period 1.1/1.3/1.7 s) | `(0.42,0.22)`, `(0.53,0.17)`, `(0.60,0.27)` |
| Cart Lane (left, upper) | Sensor line `(0.14,0.15)→(0.20,0.15)`. Loops the ball back to the upper-left inlane. This is a cross-shot from the upper-right flipper |
| Vault scoop (r 0.034, v_cap 2.6) | `(0.27,0.085)` behind a **Vault Door** collider `(0.23,0.12)→(0.31,0.12)`. The door is closed until the Vault is cracked. Eject vector (0.6, 1.4) |
| Dynamite Shaft drop-hole (r 0.030), Upper→Lower | `(0.74,0.10)`. Path down the right orbit to the R-inlane exit |
| Centre Return Rail | Upper drain → L-inlane exit |

**Rules**

| Shot | Effect |
|---|---|
| Dynamite standup | 5,000 each. Set complete: 40,000, +1 multiplier step, Spiral Gate opens for 1 entry |
| Nugget bumper | 2,500 and a gold-sparkle FX |
| Cross-shot definition | Major shots tagged `Left`: Spiral orbit, Cart Lane. Tagged `Right`: Mine-Shaft ramp, right orbit. A **cross-shot** is a major shot whose tag differs from the previous major shot's, made within **7.0 s** |
| Vault cracks | Each consecutive cross-shot adds 1 crack (shown as 4 cracks in the Vault icon) and 40,000 × cracks. A timeout or same-side repeat **resets the chain to 0** |
| Vault cracked | 4 cracks: the Vault Door opens ("VAULT CRACKED") |
| Vault shot (door open) | **Gold Rush Multiball** (4 balls) |
| Gold Rush jackpots | Spiral & Mine-Shaft = 300,000 each. Vault = **Mother Lode** (2,000,000), lit after 4 jackpots |
| Extra Ball | Lit at the Dynamite Shaft after the 2nd Vault crack of the game |
| `major_shots` | Spiral orbit, Mine-Shaft ramp, right orbit, Cart Lane, Vault |
| Bonus line | Cracks this ball × 10,000 |

---

## 7. Rendering (`src/render/`)

### 7.1 Draw layers (back to front)

1. Page surround and cabinet body (themed per light/dark mode, with safe-area padding).
2. Lower Deck playfield art (procedural: planks, steel streaks, wood and felt, strata).
3. Lower-Deck objects: inserts and lamps, targets, bumpers, slings, posts, flippers.
4. Lower-Deck balls and their contact shadows.
5. **Plate shadow.** The plate silhouette is drawn on the Lower Deck at offset (+0.012 W, +0.018 W), alpha 0.35. This is what reads as "elevated".
6. **Upper Deck plate.** Translucent fill, alpha 0.82 in dark mode and 0.88 in light mode. A 2 px bevelled rim in the accent colour, with an inner highlight on the top edge.
7. Upper-Deck objects and flippers.
8. Upper-Deck balls, drawn at 1.06× scale with a stronger shadow.
9. **Ramp and rail ribbons.** Semi-transparent "plastic" or "wire" ribbons along each `TransitPath`.
10. **Transit balls.** Their scale and shadow interpolate with the path height `h(s)`, from 1.00 on the Lower Deck to 1.06 on the Upper Deck (peaking at 1.10 mid-ramp).
11. FX: particles, flashes, light pulses, cabinet shake (shake offsets layers 2–10 together).
12. HUD, touch controls, overlays and menus.

### 7.2 Visibility guarantees

* Lower-Deck balls can never be under the plate (§2.1 apron wall). Orbit lanes surround the plate and stay fully visible.
* Every ball has a 1.5 px contrasting outline: `#000` at α 0.6 on light art and `#FFF` at α 0.6 on dark art.
* Flippers are always drawn in the table accent colour with a darker outline. Both upper and lower flippers must keep **≥ 3:1** contrast against their deck.
* In multiball, each ball gets a short 6-frame motion trail. Locked or captured balls show a pulsing ring at their hole.

### 7.3 Text & fonts (`render::text`)

* One embedded subset TTF (Latin, digits and punctuation, **without the `%` glyph**), ≤ 40 KiB. Scores use thin-space thousands grouping, as in `1 250 000`.
* `text::draw()` has a `debug_assert!(!s.contains('%'))`. In test mode it records every string drawn in the frame, for e2e checks.

### 7.4 Themes

* `Theme { Auto, Light, Dark }`. Auto reads `tdf_prefers_dark()` at boot and on `matchMedia` change events through the bridge.
* Each table has `palette.day` and `palette.night` variants: night has stronger glows and darker art, day has brighter art and softer glows.
* With `prefers-reduced-motion`, shake amplitude drops to 3 px and particle counts are halved.

---

## 8. UI, Layout & Controls (`src/ui/`)

### 8.1 Layout algorithm (`ui::layout`)

1. Compute the usable rect by subtracting the safe-area insets (from the bridge) from the screen size.
2. Size the buttons: `btn_d = clamp(0.19 · min(screen_w, screen_h), 64, 112)` CSS px.
3. **Portrait** (`h ≥ w`):
   * HUD bar at the top, `hud_h = clamp(0.065·h, 48, 72)`.
   * Cabinet rect = the largest rect with aspect 1:2 that fits inside `usable − HUD`, centred horizontally and aligned to the top.
   * Flipper buttons are anchored at the bottom-left and bottom-right corners with a 12 px margin. They may overlap the cabinet only in the corner regions (`ny > 0.89` and either `nx < 0.24` or `nx > 0.66`), never the flippers or the slingshots. To keep the full table visible:
     * Idle buttons are translucent rings: fill α 0.18, ring α 0.7. Pressed buttons have fill α 0.40.
     * Any ball or plunger graphic under a button is drawn again on top of it as a 2 px accent outline (an "x-ray" view).
4. **Landscape** (`w > h`):
   * Cabinet height = `usable_h − 16`, centred.
   * The HUD becomes a vertical side panel to the left of the cabinet: scores, ball, multiplier, pips.
   * The buttons sit in the bottom corners of the **screen**, outside the cabinet.
5. **Touch zones:**

   | Zone | Area |
   |---|---|
   | Left nudge | Left screen edge strip, `max(44 px, 0.1·w)` wide, vertical band `ny 0.38–0.62` of the cabinet's height (screen-mapped) |
   | Right nudge | The mirrored strip on the right edge |
   | Plunger | Right screen strip from the cabinet's `nx 0.86` to the screen edge, vertical band `ny 0.62` to just above the Right button |
   | Flipper buttons | Hit areas are circles at 1.15× the visual radius |

   Zones never overlap. Where they would, flipper buttons take priority, then plunger, then nudge.
6. Layout is recalculated on every `screen_width/height` change. Expose the rects through test state.

**Reference outcomes (CSS px; must match ±2 px):**

| Viewport | Cabinet rect | btn_d | Notes |
|---|---|---|---|
| 360×780 phone | 360×720 at (0,51) | 68 | HUD 51 |
| 412×915 phone | 412×824 at (0,59) | 78 | HUD 59 |
| 844×390 landscape | 187×374 at (328,8) | 74 | Side HUD |
| 820×1180 tablet | 554×1108 at (133,72) | 112 | HUD 72 (clamped) |
| 1440×900 desktop | 442×884 at (499,8) | 112 | Side HUD. Buttons hidden until the first touch event |

### 8.2 Touch input (`ui::touch`)

* Uses macroquad `touches()`, tracking each touch by ID. **Multi-touch is required:** both flipper buttons and a nudge can be active at the same moment.
* **Flipper button:** held while any touch whose start point was inside it is still down, including if it slides off by up to 1.5× the radius.
* **Press feedback:** the button scales to 0.92×, an inner shadow is added and the fill brightens. It also triggers `tdf_haptic(8)` (calls `navigator.vibrate` where supported).
* **Plunger:**
  * Only active while a ball is `InPlunger`.
  * Touch down in the plunger zone, then drag down. Power is `p = clamp(drag_dy / (0.18·cabinet_h), 0, 1)`.
  * Releasing sends `PlungerRelease(p)`. A drag shorter than 4 px is treated as a tap and does nothing.
  * The **power bar** is drawn vertically beside the plunger lane. It has 12 segments shaded from the cool accent to the hot accent, a highlighted skill-shot band and a pulsing spring graphic. **It shows no number or text.**
* **Nudge zone:** a tap triggers a nudge. The zone indicator is a soft 3 px vertical glow on the screen edge. It is always faintly visible (α 0.15) during play and flashes (α 0.6) on use.
* The first touch also unlocks the AudioContext through the bridge.

### 8.3 Keyboard (`ui::input`)

| Action | Keys |
|---|---|
| Left flippers (lower + upper) | `Left`, `Z` |
| Right flippers (lower + upper) | `Right`, `/` |
| Plunger | `Space`, `Down`: hold to charge (p rises 0→1 over 1.2 s), release to launch |
| Nudge left / right | `A` / `D`, `LeftShift` / `RightShift` |
| Mute | `M` |
| Pause / menu | `Esc`, `P` |
| Menus | Arrow keys, Enter and Space. Flipper keys navigate too |

### 8.4 HUD (`ui::hud`)

* Player chips P1–P4, each with its colour and score. The current player's chip is enlarged and glows. On narrow screens, inactive chips collapse to their initials and score.
* Also shown: "BALL n/3", the multiplier badge (`4×`), the combo ribbon, the ball-save shield, 3 tilt pips, the lock/mode icons for the current table and the mute and ☰ icons.
* Event banners (JACKPOT, MULTIBALL, TILT, …) appear centred over the Lower Deck at `ny 0.70` so they never hide the flippers. They last 1.2 s, and up to 2 can be queued.

### 8.5 Menus & screens

* **Table Picker:**
  * Title "TWIN-DECK FLIPPER" with a `PREVIEW` pill.
  * 4 cards in a 2×2 grid (portrait) or 4×1 row (landscape/desktop). Each card has a mini cabinet render at 1/4 scale, the table name, a theme tagline and the top score.
  * A "Newborg Game Labs · v0.1.0" footer.
* **Player Select:** 1–4 big buttons, then Start.
* **Pause menu:** Resume · Restart · Sound On/Off · Theme Auto/Light/Dark · High Scores · Tables · About.
* **Initials entry:** 3 slots. Left/Right flipper changes the letter (A–Z, 0–9, space), the plunger key or tap confirms the slot, and typing letters works on desktop. Each qualifying player enters initials in player order.

---

## 9. Audio (`src/audio/` + `web/tdf_bridge.js`)

* Rust emits `Sfx { id: SfxId, a: f32, b: f32 }` (a = intensity 0–1, b = pitch or variant) and sends it via `tdf_sfx(id, a, b)`.
* The JS side holds one `AudioContext` → `DynamicsCompressor` (limiter) → master gain (0.6, or 0 when muted).
* At most 24 voices play at once; the oldest is stolen.
* The context is resumed on the first pointer or key event.
* Native builds use a no-op.

| SfxId | Synthesis recipe |
|---|---|
| `FlipperUp` / `FlipperDown` | 25 ms noise burst, band-pass 1.8 kHz, plus a 120 Hz sine thump decaying over 40 ms. Down is quieter and 0.8× pitch |
| `Bumper` | Square wave 220→110 Hz over 80 ms, plus a 15 ms noise tick. Pitch varies by bumper index |
| `Chime(low/mid/high)` | Bell: sines at f, 2.76f and 5.4f, decaying over 1.2 s. f = C5 / E5 / G5. On Archipelago it is louder with a longer 1.8 s decay |
| `Spinner` | 4 ms click per tick, pitch 600 + 40·rpm-bucket Hz |
| `RampWhoosh` | White noise through a band-pass sweeping 400→2400 Hz over 500 ms, plus a rising sine |
| `DeckUp` / `DeckDown` | Rising / falling triangle glissando, 180 ms |
| `LockChime` | 3-note arpeggio (root, fifth, octave) on a sine plus a soft square wave, 90 ms per note |
| `MultiballFanfare` | Saw stack through a lowpass at 2.2 kHz, notes I–III–V–VIII over 1.2 s, ending on a held chord |
| `Jackpot` | Fanfare variant plus a high bell |
| `TiltWarn` / `Tilt` | 90 Hz square with 12 Hz tremolo: 250 ms for the warning, 700 ms for TILT |
| `PlungerPull` | Filtered-noise creak whose cutoff follows p (looping while pulling) |
| `PlungerRelease` | 70 Hz sine thunk plus a 300 Hz "boing" with 8 Hz vibrato, 250 ms |
| `Nudge` | 60 Hz thump, 90 ms |
| `Drop` / `Standup` / `Kickback` / `Drain` / `BallSave` / `ExtraBall` | Short noise and tone variants, each ≤ 300 ms (`ExtraBall` uses a 4-note bell motif) |

**Mute:** the `M` key or the speaker icon calls `tdf_set_muted(bool)`. The setting is saved in `tdf.v1.settings`.

---

## 10. Platform Bridge (`web/tdf_bridge.js`, `src/platform/`)

* The bridge registers through `miniquad_add_plugin({ register_plugin(importObject) { … }, version: "0.1.0", name: "tdf_bridge" })`.
* Strings cross the bridge as `(ptr, len)` into `wasm_memory`.

| Function | Signature |
|---|---|
| `tdf_sfx` | `(id: u32, a: f32, b: f32)` |
| `tdf_set_muted` | `(m: u32)` |
| `tdf_storage_set` | `(kp, kl, vp, vl)` |
| `tdf_storage_get` | `(kp, kl, outp, outcap) -> i32` (returns the length, or −1) |
| `tdf_prefers_dark` | `() -> u32` |
| `tdf_reduced_motion` | `() -> u32` |
| `tdf_safe_area` | `(edge: u32) -> f32` (CSS px: top, right, bottom, left) |
| `tdf_haptic` | `(ms: u32)` |
| `tdf_query_param` | `(kp, kl, outp, outcap) -> i32` (reads `seed`, `table`, `players`, `autostart`, `test`, `speed`) |
| `tdf_publish_state` | `(p, l)`. Test mode only. Writes the JSON to `window.__tdf.state` |

**Storage keys:**

| Key | Contents |
|---|---|
| `tdf.v1.hs.<table-id>` | `[{"n":"ABC","s":1234560,"d":"2026-12-20"} …]`, top 5 sorted by score descending. Ties keep the earlier entry first |
| `tdf.v1.settings` | `{"muted":false,"theme":"auto"}` |

Corrupt JSON is discarded silently (and the console must stay error-free).

**`web/index.html` requirements:**

* `<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover,user-scalable=no">`
* `theme-color` set for both light and dark.
* The canvas is fullscreen, with `touch-action:none`, `overscroll-behavior:none` and the context menu disabled.
* A `<noscript>` message for browsers without JavaScript.
* No external network requests.

**Test-state JSON** (published each frame when `?test=1`):

```json
{ "screen":"Live", "table":"sauna-frost", "players":2, "current":1, "ball":1,
  "scores":[0,0], "mult":1, "tilt":{"count":0,"tilted":false},
  "flippers":[{"deck":"Lower","side":"L","up":false,"angle":0.52}, …],
  "balls":[{"deck":"Lower","mode":"InPlunger","x":0.93,"y":0.925}],
  "layout":{"cabinet":[x,y,w,h],"plate":[x,y,w,h],"btnL":[cx,cy,r],"btnR":[cx,cy,r],"nudgeL":[…],"nudgeR":[…],"plunger":[…]},
  "plungerPower":0.0, "muted":false, "theme":"dark", "shake":0.0, "texts":["BALL 1/3", …] }
```

---

## 11. Build, Size & Verification

### 11.1 Cargo profile

```toml
[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

If `wasm-opt` is installed, `build_web.sh` also runs `wasm-opt -Oz`. It is optional and not needed to meet the budget.

### 11.2 `scripts/build_web.sh`

1. `cargo build --release --target wasm32-unknown-unknown`.
2. Copy `twin_deck_flipper.wasm`, `web/index.html`, `web/mq_js_bundle.js` and `web/tdf_bridge.js` to `dist/`.

### 11.3 `scripts/verify.sh` (single quality gate; `set -euo pipefail`; exit non-zero on any failure)

1. `cargo fmt --check`
2. **Boundary check:** fail if `grep -rnE '\b(macroquad|miniquad)\b' src/physics src/tables src/game` finds anything.
3. `cargo test --all-targets`
4. `cargo clippy --all-targets -- -D warnings`
5. `cargo clippy --target wasm32-unknown-unknown --release -- -D warnings`
6. `scripts/build_web.sh`
7. **Size budget:** `gzip -9 -c dist/twin_deck_flipper.wasm | wc -c` must be ≤ **286 720** bytes (280 KiB). Print the raw and gzipped size of every `dist/` file.
8. **Percent scan:** fail if `grep -rnE '"[^"]*%[^"]*"' src/ui src/render src/game` finds anything. This matches string literals only, so the `%` modulo operator is allowed. Also fail if the embedded font subset contains the U+0025 glyph, checked by `tests/font_has_no_percent.rs`.
9. **E2E:** serve `dist/` on `127.0.0.1:4173` with `python3 -m http.server`, then run `cd e2e && npx playwright test`. Fail on any test failure **or** on any `console.error` or `pageerror` (a global fixture asserts this).
10. Print the summary: tests passed, gz size against the budget, and the screenshot count.

---

## 12. Acceptance Tests

### 12.1 Rust unit and integration tests (`cargo test`)

All physics tests build a minimal `World` straight from `physics` types (no rendering) or from a `tables::*` definition.

| ID | Test | Pass criteria |
|---|---|---|
| U-01 | `flipper_hit_launches_ball_upfield` | A ball resting at 60% of the left flipper's length is struck by a flipper going rest→up. Within 30 ticks: v_y < −2.5 W/s, the velocity direction is within ±25° of the expected launch angle, and a `FlipperHit` event is emitted |
| U-01b | `linked_flippers_fire_together` | `InputFrame{left:true}` puts the lower-left **and** upper-left flipper targets up and leaves the right ones down (and the same mirrored) |
| U-02a | `no_tunnel_walls_at_vmax` | 10 000 seeded shots at V_MAX at random angles into every wall segment and arc of all 4 tables: the ball never ends a substep on the far side, as checked by the signed distance against `prev_pos` |
| U-02b | `no_tunnel_flipper_swing_at_vmax` | A ball at V_MAX aimed at the flipper sweep region while the flipper moves at ω_up, across 2 000 phase offsets: the ball never crosses the flipper centreline within its extent |
| U-02c | `no_tunnel_bumper_at_vmax` | A ball at V_MAX at a bumper across 720 angles: never inside `r_bumper` at any substep end |
| U-02d | `no_tunnel_moving_shield_and_nuggets` | Moving and bobbing colliders checked with the same criteria |
| U-03 | `ramp_transition_lower_to_upper` | Per table, for each Lower→Upper path: a ball fired into the mouth at `v_min + 0.3` with the gate open ends `Free{deck: Upper}` at the landing point ±0.01, with a `DeckChange{Lower→Upper}` event. At `v_min − 0.3` it emits `RampReject` and stays on Lower. With the gate closed (Sauna unlit, Canyon spiral) it follows the alternate path and stays on Lower |
| U-04 | `drop_hole_and_upper_drain_return_to_lower` | A slow ball over each drop-hole is captured and routed to its Lower exit (`DeckChange{Upper→Lower}`). An upper-drain ball returns via the Centre Return Rail and produces **no** `Drained` event and no ball loss |
| U-05 | `multiball_starts_with_correct_ball_count` | Scripted lock events per table: Löyly → 3 free balls, Reactor → 3, Ferry → 2, Gold Rush → 4. Never more than 4 |
| U-06 | `multiball_ends_at_one_ball_and_clears_jackpots` | Drain balls one by one: the mode ends when 1 ball remains, the jackpot flags clear, and draining the last ball ends the turn |
| U-07 | `nudge_applies_lateral_impulse_both_decks` | Free balls on Lower and Upper each gain Δv_x = ±0.55 ± 1e-4. Captured, transit and plunger balls are unaffected |
| U-08 | `tilt_warning_then_tilt` | Bumps at t = 0, 1.0 and 2.0 s give WARNING, DANGER, then TILT. While tilted, the flippers stay down regardless of input and scoring events add 0 |
| U-09 | `tilt_decay_and_cooldown_are_fair` | Bumps 3.1 s apart never escalate past WARNING. A bump 0.2 s after another is ignored (count unchanged). The tilt clears after the drain and the next ball plays normally |
| U-10 | `ball_save_returns_ball_within_window` | A drain at 7.9 s after the gate crossing returns the ball and keeps the ball count. A drain at 8.1 s loses it. Tilt cancels the save |
| U-11 | `combo_and_multiplier_math` | Shots at 0, 3.9 and 7.8 s give combo n = 3. A gap of 4.1 s resets it. The ladder goes 1→2→3→4→6→8 and caps. Overdrive at 4× gives eff 8× (capped). The bonus equals the sum of lines × table multiplier, and 0 when tilted |
| U-12 | `plunger_power_mapping_and_skill_band` | p = 0.3 does not reach the top lane and the ball returns `InPlunger`. p = 0.6 reaches it. Releasing inside the band and reaching the top lane awards the skill shot |
| U-13 | `determinism_replay_hash` | A 20 000-tick replay with a fixed seed and input script, run twice, gives identical `state_hash` |
| U-14 | `hiscore_insert_sort_trim` | Inserting into 5 entries keeps the top 5 sorted, ties keep insertion order, and corrupt JSON gives an empty list |
| U-15 | `pass_and_play_turn_order` | 3 players × 3 balls give the order P1B1, P2B1, P3B1, P1B2, …. An extra ball repeats the same player. Game over comes after P3B3 |
| U-16 | `layout_reference_viewports` | `ui::layout::compute` (a pure function) matches §8.1 reference outcomes within ±2 px: plate within the top 42–48%, buttons ≥ 64 px, zones non-overlapping, cabinet fully on-screen |
| U-17 | `tables_are_well_formed` | Every table: element IDs are unique, every path's endpoints sit on valid decks, every ramp mouth has a path, there are no flipper overlaps, every element is within `0..1`, and the plate bounds are respected |

### 12.2 Playwright e2e (`e2e/tests/`, Chromium; phone projects use `hasTouch`, `isMobile`)

A global fixture collects `console` messages of type `error` and `pageerror` events. Any occurrence fails the test.

| ID | Spec | Steps → Pass criteria |
|---|---|---|
| AT-01 | `boot.spec` | Load `/` → the picker renders within 5 s, `__tdf.state.screen == "Picker"`, and there are zero console errors |
| AT-02 | `screenshots.spec` (matrix) | Run 5 viewports (360×780, 412×915, 844×390, 820×1180, 1440×900) × `colorScheme` light/dark × 5 scenes (picker plus each table via `?table=<id>&players=1&autostart=1&seed=7&test=1`, waited until 60 ticks in). That is **50 screenshots** saved to `e2e/artifacts/screens/<vp>-<scheme>-<scene>.png`. For each, assert from `layout`: the cabinet is fully inside the viewport, the plate's top and bottom are within the top 48% of the cabinet with height ≥ 40%, all 4 flippers are inside the viewport, `btnL.r*2 ≥ 64` and `btnR.r*2 ≥ 64`, and `theme` matches the scheme. Compare against committed baselines with `toHaveScreenshot({maxDiffPixelRatio: 0.02})` |
| AT-03 | `decks.spec` | With `?test=1&seed=3`, press keys to plunge and play scripted until a `DeckChange` to Upper, or force it via a 4-input `?scenario=ramp` replay. `balls[].deck` becomes `"Upper"` and later `"Lower"` |
| AT-04 | `touch_buttons.spec` | Use CDP `Input.dispatchTouchEvent` with **two simultaneous touch points** on btnL and btnR: all 4 flippers report `up:true`. Releasing one leaves only that side down |
| AT-05 | `linked_flippers.spec` | Holding `Z` puts the lower-left and upper-left flippers up and both right flippers down. `/` does the mirror |
| AT-06 | `nudge_tilt.spec` | Tap the nudge zone and `shake > 0` within 2 frames. Taps at 0, 0.6 and 1.2 s give `tilt.count` 1, then 2, then `tilted:true`. Holding Z then keeps the flippers down. After the drain (with `speed=8`) the next ball's flippers work |
| AT-07 | `plunger.spec` | Touch-drag down 120 px in the plunger zone: `plungerPower` > 0 and rises monotonically. Every `texts` entry is free of `%`. On release the ball leaves `InPlunger` and y decreases |
| AT-08 | `keyboard.spec` | Every key in §8.3 triggers its action in the state (flippers, plunger hold/release, nudges, `muted` toggle, `screen=="Paused"`) |
| AT-09 | `players.spec` | Start 2 players with `speed=8` and let balls drain. The pass card shows "PLAYER 2", `current` alternates, and `ball` goes up to 3, then `GameOver` |
| AT-10 | `hiscores.spec` | Pre-seed localStorage with 5 entries for `canyon-vault` and finish a game whose score beats the 5th (`?scenario=score`). Enter initials "QA1" and reload: the picker card and the high-score screen show the updated top 5 and the old 5th is gone |
| AT-11 | `ballsave.spec` | Plunge, then drain without flipping (`speed=4`) within 8 s: "BALL SAVED" is in `texts`, the ball count is unchanged and the ball is auto-plunged |
| AT-12 | `bonus.spec` | At the end of a ball, the tally lines appear in `texts`. Holding both flippers skips to the total within 0.5 s |
| AT-13 | `multiball.spec` | For each table, `?scenario=multiball` (a pre-recorded lock replay) gives the expected free-ball counts 3/3/2/4. Balls appear on both decks and stay within the cabinet rect |
| AT-14 | `audio.spec` | Stub `AudioContext` via an init script that records `tdf_sfx` calls. Flipping records `FlipperUp`, plunging records `PlungerPull` and `PlungerRelease`. After `M`, no voices start; after reload, `muted` is still true |
| AT-15 | `pause.spec` | Esc → `Paused`, and the physics tick counter stops. Resume → it continues |
| AT-16 | `picker.spec` | 4 cards with exactly these names: "Sauna & Frost", "Orbital Foundry", "Archipelago Express" and "Canyon Vault". `PREVIEW` and "Newborg Game Labs" appear in `texts` |
| AT-17 | `no_percent.spec` | Across all scenes above, no string in `texts` contains `%` |

> `?scenario=<name>` is a **test-mode-only** deterministic input replay (seed plus a scripted `InputFrame` list in `game::scenarios`). It drives the real simulation through real inputs; it never sets state directly. It is ignored unless `test=1`.

### 12.3 Definition of Done (v0.1.0)

* `scripts/verify.sh` exits 0 on a clean checkout (Linux, with Rust stable plus the `wasm32-unknown-unknown` target, Node 20+, Python 3).
* The gzipped WASM is ≤ 280 KiB, all U-* and AT-* tests pass, the 50 screenshots are produced and match their baselines, and there are zero console errors.
* A manual playtest on at least one real iOS device and one real Android device confirms the following:
  * 60 fps with 4 balls.
  * Both buttons respond together.
  * Nudge zones are reachable with the phone held one-handed.
  * The upper and lower decks read clearly in both themes.
* `README` badges: **Preview**, **Proprietary**, version 0.1.0.

---

## 13. Performance Budgets

| Metric | Budget |
|---|---|
| Physics tick (8 substeps, 4 balls) | ≤ 1.5 ms on a mid-range 2022 phone |
| Frame time | ≤ 16.6 ms p95. Fewer than 900 draw calls per frame (batch shapes per layer) |
| Boot to picker | ≤ 1.5 s on 4G (WASM ≤ 280 KiB gz, no other assets) |
| Memory | No per-tick heap allocation in physics. Event `Vec`s are reused |
