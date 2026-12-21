use crate::game::rules::RuleOut;
use crate::game::{FxEvent, FxKind, MultiballState, PlayerProgress, ScoringState, SfxEvent, SfxKind};
use crate::physics::{ColliderKind, Deck, PhysCmd, PhysEvent};
use crate::tables::TableDef;

pub fn objective(prog: &PlayerProgress, mb: &MultiballState) -> String {
    if mb.active {
        if mb.super_lit {
            "FROZEN LOCK FOR SUPER JP".to_string()
        } else {
            "SHOOT STEAM RAMP JACKPOT".to_string()
        }
    } else if prog.ice_bath_hurry > 0.0 {
        "SHOOT ICE BATH HURRY UP".to_string()
    } else if prog.lock_lit {
        "STEAM RAMP -> FROZEN LOCK".to_string()
    } else {
        "HIT BIRCH DROPS".to_string()
    }
}

pub fn handle_event(
    table: &TableDef,
    ev: &PhysEvent,
    prog: &mut PlayerProgress,
    scoring: &mut ScoringState,
    mb: &mut MultiballState,
    fx_id: &mut u32,
) -> RuleOut {
    let mut out = RuleOut::default();
    match *ev {
        PhysEvent::Hit { collider, pos, deck, .. } => {
            if Some(collider) == table.handles.kiuas_toy_collider {
                scoring.targets_hit += 1;
                out.score += scoring.award(3_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BumperPop, pos.x, 1.0));
                if prog.sauna_heat >= 30 && !prog.kiuas_2x_lit {
                    prog.kiuas_hits += 1;
                    if prog.kiuas_hits >= 3 {
                        prog.kiuas_2x_lit = true;
                        prog.hot_stones_timer = 20.0;
                        out.advance_mult = true;
                        out.callout = Some(("2X BONUS".to_string(), 1, 1.6));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    }
                }
                *fx_id += 1;
                out.fx.push(FxEvent {
                    kind: FxKind::SteamBurst,
                    nx: pos.x,
                    ny: pos.y * 0.5,
                    deck,
                    color: [1.0, 0.45, 0.16],
                    intensity: 1.5,
                    id: *fx_id,
                });
                return out;
            }
            if let Some(ii) = table.handles.upper_standups.iter().position(|&c| c == collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(4_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 0.9));
                if ii < 3 {
                    prog.icicles_hit[ii] = true;
                    if prog.icicles_hit.iter().all(|&x| x) {
                        prog.icicles_hit = [false; 3];
                        out.advance_mult = true;
                        out.score += scoring.award(25_000);
                        out.callout = Some(("BONUS X UP".to_string(), 1, 1.5));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    }
                }
                return out;
            }
            if let Some(bi) = table.handles.bonus_standups.iter().position(|&c| c == collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(10_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 0.95));
                if bi < 3 {
                    prog.sauna_upper_bonus[bi] = true;
                    if prog.sauna_upper_bonus.iter().all(|&x| x) {
                        prog.sauna_upper_bonus = [false; 3];
                        out.score += scoring.award(35_000);
                        out.callout = Some(("UPPER BONUS 35K!".to_string(), 2, 1.6));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    } else {
                        out.callout = Some(("UPPER BONUS 10K!".to_string(), 1, 1.0));
                    }
                }
                return out;
            }
            if let Some(fi) = table.handles.bonus_upper_targets.iter().position(|&c| c == collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(12_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 1.0));
                if fi < 3 {
                    prog.frost_bonus_hit[fi] = true;
                    if prog.frost_bonus_hit.iter().all(|&x| x) {
                        prog.frost_bonus_hit = [false; 3];
                        let next_idx = (scoring.mult_step + 1).min(crate::game::scoring::MULT_LADDER.len() - 1);
                        let next_m = crate::game::scoring::MULT_LADDER[next_idx];
                        out.advance_mult = true;
                        out.score += scoring.award(50_000);
                        out.callout = Some((format!("FROST BONUS {}X!", next_m), 3, 1.8));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    } else {
                        out.callout = Some(("FROST BONUS 12K!".to_string(), 1, 1.0));
                    }
                }
                return out;
            }
            let Some(col) = table
                .lower
                .colliders
                .iter()
                .chain(table.upper.colliders.iter())
                .find(|c| c.id == collider)
            else {
                return out;
            };
            match col.kind {
                ColliderKind::Bumper => {
                    prog.sauna_heat += 1;
                    let base = if prog.hot_stones_timer > 0.0 { 5_000 } else { 1_000 };
                    out.score += scoring.award(base);
                    scoring.targets_hit += 1;
                    out.sfx.push(SfxEvent::at_nx(SfxKind::BumperPop, pos.x, 1.0));
                    *fx_id += 1;
                    out.fx.push(FxEvent {
                        kind: FxKind::SteamBurst,
                        nx: pos.x,
                        ny: pos.y * 0.5,
                        deck,
                        color: [1.0, 0.48, 0.24],
                        intensity: if prog.hot_stones_timer > 0.0 { 2.0 } else { 1.0 },
                        id: *fx_id,
                    });
                }
                ColliderKind::DropTarget { idx, .. } => {
                    let i = (idx as usize).min(2);
                    if !prog.birch_down[i] {
                        prog.birch_down[i] = true;
                        scoring.targets_hit += 1;
                        out.score += scoring.award(5_000);
                        out.cmds.push(PhysCmd::SetTarget { collider, up: false });
                        out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 1.0));
                        if prog.birch_down.iter().all(|&d| d) {
                            out.score += scoring.award(25_000);
                            prog.lock_lit = true;
                            prog.birch_reset_timer = 1.5;
                            out.callout = Some((format!("LOCK {} LIT!", prog.locks + 1), 3, 1.8));
                            out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                        }
                    }
                }
                ColliderKind::Sling { .. } => {
                    out.score += scoring.award(250);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::SlingKick, pos.x, 0.9));
                    *fx_id += 1;
                    out.fx.push(FxEvent {
                        kind: FxKind::SlingFlash,
                        nx: pos.x,
                        ny: pos.y * 0.5,
                        deck,
                        color: [0.44, 0.90, 1.0],
                        intensity: 1.0,
                        id: *fx_id,
                    });
                }
                _ => {}
            }
        }
        PhysEvent::Spin { ticks, pos, .. } => {
            out.score += scoring.award(500 * ticks as u64);
            out.sfx.push(SfxEvent::at_nx(SfxKind::SpinnerTick, pos.x, 0.8));
        }
        PhysEvent::SensorEnter { sensor, pos, deck, .. } => {
            if table.handles.ramp_sensors.contains(&sensor) {
                scoring.ramps_orbits += 1;
                if mb.active {
                    let jp = 1_000_000 + mb.jackpots_scored as u64 * 250_000;
                    out.score += scoring.award(jp);
                    mb.jackpots_scored += 1;
                    if mb.jackpots_scored >= 3 {
                        mb.super_lit = true;
                    }
                    out.callout = Some((format!("JACKPOT {}", fmt_short(jp)), 5, 2.0));
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                } else {
                    out.score += scoring.award(20_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::RampWhoosh, pos.x, 1.0));
                }
                *fx_id += 1;
                out.fx.push(FxEvent {
                    kind: FxKind::SteamBurst,
                    nx: pos.x,
                    ny: pos.y * 0.5,
                    deck,
                    color: [0.60, 0.93, 1.0],
                    intensity: 1.4,
                    id: *fx_id,
                });
            } else if Some(sensor) == table.handles.bonus_upper_lane {
                prog.aurora_count += 1;
                let pts = if prog.frost_bonus_hit.iter().any(|&x| x) { 50_000 } else { 25_000 };
                out.score += scoring.award(pts);
                out.callout = Some((format!("AURORA BONUS {}K!", pts / 1_000), 3, 1.6));
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 1.0));
                *fx_id += 1;
                out.fx.push(FxEvent {
                    kind: FxKind::SteamBurst,
                    nx: pos.x,
                    ny: pos.y * 0.5,
                    deck,
                    color: [0.39, 1.0, 0.72],
                    intensity: 1.5,
                    id: *fx_id,
                });
            } else if sensor == table.handles.left_orbit_sensor || sensor == table.handles.right_orbit_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 0.9));
            } else if let Some(li) = table.handles.rollovers.iter().position(|&s| s == sensor) {
                out.score += scoring.award(2_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 0.9));
                if !prog.skill_shot_done && prog.plunge_elapsed < 4.5 && prog.leaf_lit[li] {
                    prog.skill_shot_done = true;
                    out.score += 500_000;
                    out.callout = Some(("SKILL SHOT 500K".to_string(), 5, 2.0));
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                }
                if li < 3 {
                    prog.leaf_lit[li] = true;
                    if prog.leaf_lit.iter().all(|&b| b) {
                        prog.leaf_lit = [false; 3];
                        prog.ice_bath_hurry = 20.0;
                        out.score += scoring.award(25_000);
                        out.callout = Some(("HURRY UP 250K".to_string(), 3, 2.0));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    }
                }
            }
        }
        PhysEvent::Captured { hole, pos, .. } if Some(hole) == table.handles.lower_hole => {
            if prog.ice_bath_hurry > 0.0 {
                let frac = (prog.ice_bath_hurry / 20.0).clamp(0.0, 1.0);
                let pts = (50_000.0 + 200_000.0 * frac) as u64;
                prog.ice_bath_hurry = 0.0;
                out.score += scoring.award(pts);
                out.callout = Some((format!("ICE BATH {}", fmt_short(pts)), 5, 1.8));
                out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
            } else {
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::LockChime, pos.x, 0.8));
            }
        }
        PhysEvent::Captured { hole, pos, .. } if Some(hole) == table.handles.primary_hole => {
            if mb.active && mb.super_lit {
                out.score += scoring.award(2_000_000);
                mb.super_lit = false;
                mb.jackpots_scored = 0;
                out.callout = Some(("SUPER JACKPOT".to_string(), 5, 2.2));
                out.sfx.push(SfxEvent::center(SfxKind::SuperJackpot));
            } else if prog.lock_lit && !mb.active {
                prog.lock_lit = false;
                prog.locks += 1;
                out.score += scoring.award(25_000);
                if prog.locks >= 3 {
                    prog.locks = 0;
                    out.start_multiball = Some(3);
                    out.callout = Some(("LOYLY MULTIBALL".to_string(), 7, 2.5));
                    out.sfx.push(SfxEvent::center(SfxKind::MultiballFanfare));
                } else {
                    out.callout = Some(("BALL LOCKED".to_string(), 3, 1.8));
                    out.sfx.push(SfxEvent::at_nx(SfxKind::LockChime, pos.x, 1.0));
                }
            } else {
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::LockChime, pos.x, 0.7));
            }
            *fx_id += 1;
            out.fx.push(FxEvent {
                kind: FxKind::SteamBurst,
                nx: pos.x,
                ny: pos.y * 0.5,
                deck: Deck::Upper,
                color: [0.44, 0.90, 1.0],
                intensity: 1.8,
                id: *fx_id,
            });
        }
        _ => {}
    }
    out
}

pub fn tick_timers(table: &TableDef, prog: &mut PlayerProgress, dt: f32) -> Vec<PhysCmd> {
    let mut cmds = Vec::new();
    if prog.hot_stones_timer > 0.0 {
        prog.hot_stones_timer = (prog.hot_stones_timer - dt).max(0.0);
    }
    if prog.ice_bath_hurry > 0.0 {
        prog.ice_bath_hurry = (prog.ice_bath_hurry - dt).max(0.0);
    }
    if prog.birch_reset_timer > 0.0 {
        prog.birch_reset_timer -= dt;
        if prog.birch_reset_timer <= 0.0 {
            prog.birch_reset_timer = 0.0;
            prog.birch_down = [false; 3];
            for &cid in &table.handles.drop_targets {
                cmds.push(PhysCmd::SetTarget { collider: cid, up: true });
            }
        }
    }
    cmds
}

pub fn rotate_lanes(prog: &mut PlayerProgress, right: bool) {
    if right {
        prog.leaf_lit.rotate_right(1);
    } else {
        prog.leaf_lit.rotate_left(1);
    }
}

fn fmt_short(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else {
        format!("{}K", n / 1_000)
    }
}
