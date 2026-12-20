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
                ColliderKind::DropTarget { idx, .. } => {
                    let i = (idx as usize).min(3);
                    if !prog.lighthouse_down[i] {
                        prog.lighthouse_down[i] = true;
                        scoring.targets_hit += 1;
                        out.score += scoring.award(3_000);
                        out.cmds.push(PhysCmd::SetTarget { collider, up: false });
                        out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeMid, pos.x, 1.0));
                        if prog.lighthouse_down.iter().all(|&d| d) {
                            prog.lighthouse_completions += 1;
                            prog.lighthouse_reset_timer = 1.5;
                            prog.kickback_lit = true;
                            prog.ferry_lift_timer = 10.0;
                            out.score += scoring.award(30_000);
                            out.advance_mult = true;
                            if let Some(kb) = table.handles.kickback_sensor {
                                out.cmds.push(PhysCmd::SetKickback { sensor: kb, armed: true });
                            }
                            if let Some(dv) = table.handles.diverter_sensor {
                                out.cmds.push(PhysCmd::SetDiverter { sensor: dv, open: true });
                            }
                            if prog.lighthouse_completions == 2 && !prog.extra_ball_awarded_this_ball {
                                prog.extra_ball_lit = true;
                                out.banner = Some("EXTRA BALL LIT".to_string());
                            } else {
                                out.banner = Some("FERRY LIFT OPEN".to_string());
                            }
                            out.sfx.push(SfxEvent::center(SfxKind::BellToll));
                        }
                    }
                }
                ColliderKind::Bumper => {
                    out.score += scoring.award(1_500);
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
        PhysEvent::KickbackFired { pos, .. } => {
            prog.kickback_lit = false;
            out.score += scoring.award(10_000);
            out.banner = Some("KICKBACK".to_string());
            out.sfx.push(SfxEvent::at_nx(SfxKind::Kickback, pos.x, 1.0));
        }
        PhysEvent::SensorEnter { sensor, pos, .. } => {
            if table.handles.ramp_sensors.contains(&sensor) {
                scoring.ramps_orbits += 1;
                if mb.active {
                    out.score += scoring.award(150_000);
                    out.banner = Some("FERRY JACKPOT".to_string());
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                } else {
                    prog.harbor_ramps += 1;
                    out.score += scoring.award(25_000);
                    if prog.harbor_ramps.is_multiple_of(2) {
                        prog.lock_lit = true;
                        out.banner = Some("FERRY LOCK LIT".to_string());
                    }
                    out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeHigh, pos.x, 1.0));
                }
            } else if Some(sensor) == table.handles.diverter_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(20_000);
                out.banner = Some("FERRY LIFT".to_string());
                out.sfx.push(SfxEvent::at_nx(SfxKind::BellToll, pos.x, 1.0));
            } else if let Some(ii) = table.handles.rollovers.iter().position(|&s| s == sensor) {
                if ii < 5 {
                    if !prog.islands_lit[ii] {
                        prog.islands_lit[ii] = true;
                        prog.islands_lit_count_bonus += 1;
                    }
                    out.score += scoring.award(4_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeMid, pos.x, 0.9));
                    if prog.islands_lit.iter().all(|&b| b) {
                        prog.islands_lit = [false; 5];
                        prog.island_completions += 1;
                        out.banner = Some("ARCHIPELAGO JACKPOT LIT".to_string());
                        out.sfx.push(SfxEvent::center(SfxKind::BellToll));
                    }
                }
            } else if sensor == table.handles.left_orbit_sensor || sensor == table.handles.right_orbit_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(12_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::ChimeHigh, pos.x, 0.85));
            }
        }
        PhysEvent::Captured { hole, pos, .. } if Some(hole) == table.handles.primary_hole => {
            if mb.active {
                out.score += scoring.award(300_000);
                out.banner = Some("DOUBLE JACKPOT".to_string());
                out.sfx.push(SfxEvent::center(SfxKind::SuperJackpot));
            } else if prog.extra_ball_lit && !prog.extra_ball_awarded_this_ball {
                prog.extra_ball_lit = false;
                prog.extra_ball_pending = true;
                prog.extra_ball_awarded_this_ball = true;
                out.banner = Some("EXTRA BALL".to_string());
                out.sfx.push(SfxEvent::center(SfxKind::ExtraBall));
            } else if prog.island_completions > 0 && !prog.islands_lit.iter().any(|&x| x) {
                out.score += scoring.award(500_000 * prog.island_completions as u64);
                out.banner = Some("ARCHIPELAGO JACKPOT".to_string());
                out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
            } else if prog.lock_lit {
                prog.lock_lit = false;
                prog.locks += 1;
                if prog.locks >= 2 {
                    prog.locks = 0;
                    out.start_multiball = Some(2);
                    out.banner = Some("FERRY MULTIBALL".to_string());
                    out.sfx.push(SfxEvent::center(SfxKind::MultiballFanfare));
                } else {
                    out.score += scoring.award(25_000);
                    out.banner = Some("FERRY LOCKED".to_string());
                    out.sfx.push(SfxEvent::at_nx(SfxKind::BellToll, pos.x, 1.0));
                }
            } else {
                out.score += scoring.award(20_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BellToll, pos.x, 0.8));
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
    if prog.ferry_lift_timer > 0.0 {
        prog.ferry_lift_timer -= dt;
        if prog.ferry_lift_timer <= 0.0 {
            prog.ferry_lift_timer = 0.0;
            if let Some(dv) = table.handles.diverter_sensor {
                cmds.push(PhysCmd::SetDiverter { sensor: dv, open: false });
            }
        }
    }
    if prog.lighthouse_reset_timer > 0.0 {
        prog.lighthouse_reset_timer -= dt;
        if prog.lighthouse_reset_timer <= 0.0 {
            prog.lighthouse_reset_timer = 0.0;
            prog.lighthouse_down = [false; 4];
            for &cid in &table.handles.drop_targets {
                cmds.push(PhysCmd::SetTarget { collider: cid, up: true });
            }
        }
    }
    cmds
}

pub fn rotate_lanes(prog: &mut PlayerProgress, right: bool) {
    if right {
        prog.islands_lit.rotate_right(1);
    } else {
        prog.islands_lit.rotate_left(1);
    }
}
