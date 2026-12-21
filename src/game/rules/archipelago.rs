use crate::game::rules::RuleOut;
use crate::game::{FxEvent, FxKind, MultiballState, PlayerProgress, ScoringState, SfxEvent, SfxKind};
use crate::physics::{ColliderKind, Deck, PhysCmd, PhysEvent};
use crate::tables::TableDef;

const ISLAND_LABELS: [&str; 6] = [
    "ISLAND 1 · CAPTIVE BALL",
    "ISLAND 2 · BELL TOWER",
    "ISLAND 3 · 5-BANK DROPS",
    "ISLAND 4 · TIDE TARGETS",
    "ISLAND 5 · RIGHT ORBIT",
    "ISLAND 6 · HARBOR RAMP",
];

pub fn objective(prog: &PlayerProgress) -> String {
    if prog.extra_ball_lit {
        "BELL TOWER FOR EXTRA BALL".to_string()
    } else {
        ISLAND_LABELS[(prog.island_idx as usize).min(5)].to_string()
    }
}

fn advance_island_gate(prog: &mut PlayerProgress, out: &mut RuleOut) {
    if prog.island_bonus_chain < 5 {
        prog.island_bonus_chain += 1;
        out.callout = Some((format!("ISLAND GATE {}X!", prog.island_bonus_chain), 3, 1.7));
        out.sfx.push(SfxEvent::center(SfxKind::ChimeHigh));
    }
}

fn advance_island(prog: &mut PlayerProgress, scoring: &ScoringState, out: &mut RuleOut) {
    let n = (prog.island_idx + 1) as u64;
    out.score += scoring.award(100_000 * n);
    prog.islands_lit_count_bonus += 1;
    prog.island_sub_hits = 0;
    prog.island_idx = (prog.island_idx + 1) % 6;
    if prog.island_bonus_chain < 5 {
        prog.island_bonus_chain += 1;
    }
    out.callout = Some((ISLAND_LABELS[prog.island_idx as usize].to_string(), 3, 1.9));
    out.sfx.push(SfxEvent::center(SfxKind::BellToll));
}

pub fn handle_event(
    table: &TableDef,
    ev: &PhysEvent,
    prog: &mut PlayerProgress,
    scoring: &mut ScoringState,
    _mb: &mut MultiballState,
    fx_id: &mut u32,
) -> RuleOut {
    let mut out = RuleOut::default();
    match *ev {
        PhysEvent::Hit { collider, pos, deck, .. } => {
            if Some(collider) == table.handles.captive_collider {
                scoring.targets_hit += 1;
                out.score += scoring.award(10_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeHigh, pos.x, 1.0));
                if prog.island_idx == 0 {
                    prog.island_sub_hits += 1;
                    if prog.island_sub_hits >= 2 {
                        advance_island(prog, scoring, &mut out);
                    }
                }
                return out;
            }
            if let Some(ti) = table.handles.standups.iter().position(|&c| c == collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(4_000);
                if ti < 2 {
                    prog.tide_hit[ti] = true;
                }
                out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 0.9));
                if prog.island_idx == 3 {
                    prog.island_sub_hits += 1;
                    if prog.island_sub_hits >= 2 {
                        advance_island(prog, scoring, &mut out);
                    }
                }
                return out;
            }
            if table.handles.upper_standups.contains(&collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeHigh, pos.x, 1.0));
                return out;
            }
            if let Some(hi) = table.handles.bonus_upper_targets.iter().position(|&c| c == collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(12_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 1.0));
                if hi < 3 {
                    prog.harbor_bonus_hit[hi] = true;
                    if prog.harbor_bonus_hit.iter().all(|&x| x) {
                        prog.harbor_bonus_hit = [false; 3];
                        out.advance_mult = true;
                        out.score += scoring.award(50_000);
                        advance_island_gate(prog, &mut out);
                        if out.callout.is_none() {
                            out.callout = Some(("HARBOR BONUS 50K!".to_string(), 3, 1.7));
                        }
                        out.sfx.push(SfxEvent::center(SfxKind::BellToll));
                    } else {
                        out.callout = Some(("HARBOR BONUS 12K!".to_string(), 1, 1.0));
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
                ColliderKind::DropTarget { idx, .. } => {
                    let i = (idx as usize).min(4);
                    if !prog.lighthouse_down[i] {
                        prog.lighthouse_down[i] = true;
                        scoring.targets_hit += 1;
                        out.score += scoring.award(3_000);
                        out.cmds.push(PhysCmd::SetTarget { collider, up: false });
                        out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeMid, pos.x, 1.0));
                        if prog.lighthouse_down.iter().all(|&d| d) {
                            prog.lighthouse_completions += 1;
                            prog.lighthouse_reset_timer = 1.6;
                            out.score += scoring.award(30_000);
                            if prog.island_idx == 2 {
                                advance_island(prog, scoring, &mut out);
                            } else {
                                out.callout = Some(("5-BANK COMPLETE".to_string(), 3, 1.6));
                                out.sfx.push(SfxEvent::center(SfxKind::BellToll));
                            }
                        }
                    }
                }
                ColliderKind::Bumper => {
                    out.score += scoring.award(10_000);
                    scoring.targets_hit += 1;
                    out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeMid, pos.x, 1.0));
                    *fx_id += 1;
                    out.fx.push(FxEvent {
                        kind: FxKind::BumperFlash,
                        nx: pos.x,
                        ny: pos.y * 0.5,
                        deck,
                        color: [1.0, 0.85, 0.42],
                        intensity: 1.3,
                        id: *fx_id,
                    });
                }
                ColliderKind::Sling { .. } => {
                    out.score += scoring.award(300);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeLow, pos.x, 0.9));
                }
                _ => {}
            }
        }
        PhysEvent::Spin { ticks, pos, .. } => {
            out.score += scoring.award(500 * ticks as u64);
            out.sfx.push(SfxEvent::at_nx(SfxKind::SpinnerTick, pos.x, 0.8));
        }
        PhysEvent::SensorEnter { sensor, pos, .. } => {
            if Some(sensor) == table.handles.beacon_sensor {
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BellToll, pos.x, 0.9));
                if prog.island_idx >= 5
                    && prog.lighthouse_down.iter().all(|&d| d)
                    && !prog.extra_ball_awarded_this_ball
                {
                    prog.extra_ball_lit = true;
                    out.callout = Some(("EXTRA BALL LIT".to_string(), 7, 2.0));
                }
            } else if table.handles.ramp_sensors.contains(&sensor) {
                scoring.ramps_orbits += 1;
                prog.harbor_ramps += 1;
                out.score += scoring.award(25_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeHigh, pos.x, 1.0));
                if prog.island_idx == 5 {
                    advance_island(prog, scoring, &mut out);
                }
            } else if let Some(ii) = table.handles.rollovers.iter().position(|&s| s == sensor) {
                if ii < 4 {
                    if !prog.skill_shot_done && prog.plunge_elapsed < 5.0 && prog.abcd_lit[ii] {
                        prog.skill_shot_done = true;
                        out.score += 400_000;
                        out.callout = Some(("SKILL SHOT 400K".to_string(), 5, 2.0));
                        out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                    }
                    prog.abcd_lit[ii] = true;
                    out.score += scoring.award(4_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeMid, pos.x, 0.9));
                    if prog.abcd_lit.iter().all(|&b| b) {
                        prog.abcd_lit = [false; 4];
                        out.advance_mult = true;
                        out.callout = Some(("BONUS X UP".to_string(), 1, 1.5));
                        out.sfx.push(SfxEvent::center(SfxKind::BellToll));
                    }
                }
            } else if let Some(ci) = table.handles.bonus_rollovers.iter().position(|&s| s == sensor) {
                out.score += scoring.award(5_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 0.9));
                if ci < 4 {
                    prog.compass_lit[ci] = true;
                    if prog.compass_lit.iter().all(|&x| x) {
                        prog.compass_lit = [false; 4];
                        out.advance_mult = true;
                        out.score += scoring.award(50_000);
                        advance_island_gate(prog, &mut out);
                        if out.callout.is_none() {
                            out.callout = Some(("COMPASS BONUS 50K!".to_string(), 3, 1.8));
                        }
                        out.sfx.push(SfxEvent::center(SfxKind::BellToll));
                    }
                }
            } else if sensor == table.handles.right_orbit_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(12_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeHigh, pos.x, 0.85));
                if prog.island_idx == 4 {
                    prog.island_sub_hits += 1;
                    if prog.island_sub_hits >= 3 {
                        advance_island(prog, scoring, &mut out);
                    }
                }
            } else if sensor == table.handles.left_orbit_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(12_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeHigh, pos.x, 0.85));
            }
        }
        PhysEvent::Captured { hole, pos, .. } if Some(hole) == table.handles.primary_hole => {
            if prog.extra_ball_lit && !prog.extra_ball_awarded_this_ball {
                prog.extra_ball_lit = false;
                prog.extra_ball_pending = true;
                prog.extra_ball_awarded_this_ball = true;
                out.callout = Some(("EXTRA BALL".to_string(), 7, 2.2));
                out.sfx.push(SfxEvent::center(SfxKind::ExtraBall));
            } else if prog.island_idx == 1 {
                advance_island(prog, scoring, &mut out);
            } else {
                out.score += scoring.award(25_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BellToll, pos.x, 0.9));
            }
            *fx_id += 1;
            out.fx.push(FxEvent {
                kind: FxKind::JackpotBurst,
                nx: pos.x,
                ny: pos.y * 0.5,
                deck: Deck::Upper,
                color: [1.0, 0.82, 0.30],
                intensity: 1.5,
                id: *fx_id,
            });
        }
        _ => {}
    }
    out
}

pub fn tick_timers(table: &TableDef, prog: &mut PlayerProgress, dt: f32) -> Vec<PhysCmd> {
    let mut cmds = Vec::new();
    if prog.lighthouse_reset_timer > 0.0 {
        prog.lighthouse_reset_timer -= dt;
        if prog.lighthouse_reset_timer <= 0.0 {
            prog.lighthouse_reset_timer = 0.0;
            prog.lighthouse_down = [false; 5];
            for &cid in &table.handles.drop_targets {
                cmds.push(PhysCmd::SetTarget { collider: cid, up: true });
            }
        }
    }
    cmds
}

pub fn rotate_lanes(prog: &mut PlayerProgress, right: bool) {
    if right {
        prog.abcd_lit.rotate_right(1);
        prog.compass_lit.rotate_right(1);
    } else {
        prog.abcd_lit.rotate_left(1);
        prog.compass_lit.rotate_left(1);
    }
}
