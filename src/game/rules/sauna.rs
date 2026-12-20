use crate::game::rules::RuleOut;
use crate::game::{FxEvent, FxKind, MultiballState, PlayerProgress, ScoringState, SfxEvent, SfxKind};
use crate::physics::{ColliderKind, Deck, PhysCmd, PhysEvent};
use crate::tables::TableDef;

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
                    if prog.sauna_heat >= 40 && prog.hot_stones_timer <= 0.0 {
                        prog.hot_stones_timer = 20.0;
                        out.banner = Some("HOT STONES".to_string());
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    }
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
                            prog.steam_gate_open = true;
                            prog.birch_reset_timer = 1.5;
                            if let Some(&rs) = table.handles.ramp_sensors.first() {
                                out.cmds.push(PhysCmd::SetGate { sensor: rs, open: true });
                            }
                            out.banner = Some("STEAM RAMP LIT".to_string());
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
        PhysEvent::SensorEnter { sensor, pos, deck, .. } => {
            if table.handles.ramp_sensors.contains(&sensor) {
                scoring.ramps_orbits += 1;
                if mb.active {
                    out.score += scoring.award(250_000);
                    mb.jackpots_scored += 1;
                    if mb.jackpots_scored >= 3 {
                        mb.super_lit = true;
                    }
                    out.banner = Some("JACKPOT".to_string());
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                } else if prog.steam_gate_open {
                    out.score += scoring.award(50_000);
                    prog.steam_gate_open = false;
                    prog.lock_lit = true;
                    out.cmds.push(PhysCmd::SetGate { sensor, open: false });
                    out.banner = Some("LOCK LIT".to_string());
                    out.sfx.push(SfxEvent::at_nx(SfxKind::RampWhoosh, pos.x, 1.0));
                } else {
                    out.score += scoring.award(10_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::RampWhoosh, pos.x, 0.8));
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
            } else if sensor == table.handles.left_orbit_sensor || sensor == table.handles.right_orbit_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 0.9));
            } else if let Some(li) = table.handles.rollovers.iter().position(|&s| s == sensor) {
                out.score += scoring.award(2_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 0.9));
                if li < 3 {
                    prog.leaf_lit[li] = true;
                    if prog.leaf_lit.iter().all(|&b| b) {
                        prog.leaf_lit = [false; 3];
                        out.score += scoring.award(20_000);
                        if scoring.table_mult() >= 8 && !prog.extra_ball_awarded_this_ball {
                            prog.extra_ball_lit = true;
                            out.banner = Some("EXTRA BALL LIT".to_string());
                        } else {
                            out.advance_mult = true;
                            out.banner = Some("BONUS X UP".to_string());
                        }
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    }
                }
            }
        }
        PhysEvent::Captured { hole, pos, .. } if Some(hole) == table.handles.primary_hole => {
            if mb.active && mb.super_lit {
                out.score += scoring.award(1_000_000);
                mb.super_lit = false;
                mb.jackpots_scored = 0;
                out.banner = Some("SUPER JACKPOT".to_string());
                out.sfx.push(SfxEvent::center(SfxKind::SuperJackpot));
            } else if prog.extra_ball_lit && !prog.extra_ball_awarded_this_ball {
                prog.extra_ball_lit = false;
                prog.extra_ball_pending = true;
                prog.extra_ball_awarded_this_ball = true;
                out.banner = Some("EXTRA BALL".to_string());
                out.sfx.push(SfxEvent::center(SfxKind::ExtraBall));
            } else if prog.lock_lit && !mb.active {
                prog.lock_lit = false;
                prog.locks += 1;
                out.score += scoring.award(25_000);
                if prog.locks >= 3 {
                    prog.locks = 0;
                    out.start_multiball = Some(3);
                    out.banner = Some("LOYLY MULTIBALL".to_string());
                    out.sfx.push(SfxEvent::center(SfxKind::MultiballFanfare));
                } else {
                    out.banner = Some(format!("BALL {} LOCKED", prog.locks));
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
