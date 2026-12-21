use crate::game::rules::RuleOut;
use crate::game::{FxEvent, FxKind, MultiballState, PlayerProgress, ScoringState, SfxEvent, SfxKind};
use crate::physics::{ColliderKind, Deck, PhysCmd, PhysEvent};
use crate::tables::TableDef;

pub fn objective(prog: &PlayerProgress, mb: &MultiballState) -> String {
    if mb.active {
        if mb.super_lit {
            "RAMP R -> RAMP L SUPER JP".to_string()
        } else {
            "SHOOT ALTERNATING RAMPS".to_string()
        }
    } else if prog.lock_lit {
        "RAMP R -> CORE LOCK".to_string()
    } else if prog.overdrive_lit {
        "SHOOT OVERDRIVE SCOOP".to_string()
    } else {
        "HIT CAPACITORS / CORE".to_string()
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
        PhysEvent::Spin { ticks, pos, .. } => {
            prog.spinner_ticks += ticks;
            out.score += scoring.award(500 * prog.plasma_level as u64 * ticks as u64);
            out.sfx.push(SfxEvent::at_nx(SfxKind::SpinnerTick, pos.x, 0.85));
        }
        PhysEvent::KickbackFired { pos, .. } => {
            prog.kickback_lit = false;
            out.score += scoring.award(10_000);
            out.callout = Some(("KICKBACK".to_string(), 1, 1.3));
            out.sfx.push(SfxEvent::at_nx(SfxKind::Kickback, pos.x, 1.0));
        }
        PhysEvent::Hit { collider, pos, deck, .. } => {
            if let Some(ci) = table.handles.standups.iter().position(|&c| c == collider) {
                if ci < 4 {
                    prog.cap_hit[ci] = true;
                }
                prog.plasma_level = (prog.plasma_level + 1).min(5);
                scoring.targets_hit += 1;
                out.score += scoring.award(5_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 1.0));
                if prog.cap_hit.iter().all(|&x| x) {
                    prog.cap_hit = [false; 4];
                    prog.overdrive_lit = true;
                    out.callout = Some(("OVERDRIVE LIT".to_string(), 3, 1.8));
                    out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                }
                *fx_id += 1;
                out.fx.push(FxEvent {
                    kind: FxKind::PlasmaFlash,
                    nx: pos.x,
                    ny: pos.y * 0.5,
                    deck,
                    color: [1.0, 0.69, 0.0],
                    intensity: 1.4,
                    id: *fx_id,
                });
                return out;
            }
            if Some(collider) == table.handles.core_collider {
                scoring.targets_hit += 1;
                prog.core_hits += 1;
                out.score += scoring.award(50_000);
                if prog.core_hits >= 3 {
                    prog.core_hits = 0;
                    prog.lock_lit = true;
                    out.callout = Some((format!("LOCK {} LIT!", prog.locks + 1), 3, 1.8));
                    out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                } else {
                    out.sfx.push(SfxEvent::at_nx(SfxKind::BumperPop, pos.x, 1.0));
                }
                *fx_id += 1;
                out.fx.push(FxEvent {
                    kind: FxKind::PlasmaFlash,
                    nx: pos.x,
                    ny: pos.y * 0.5,
                    deck: Deck::Upper,
                    color: [0.0, 0.94, 1.0],
                    intensity: 2.2,
                    id: *fx_id,
                });
                return out;
            }
            if table.handles.upper_standups.contains(&collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(8_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 0.9));
                return out;
            }
            if let Some(pi) = table.handles.bonus_upper_targets.iter().position(|&c| c == collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(12_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 1.0));
                if pi < 3 {
                    prog.plasma_bonus_hit[pi] = true;
                    if prog.plasma_bonus_hit.iter().all(|&x| x) {
                        prog.plasma_bonus_hit = [false; 3];
                        out.advance_mult = true;
                        out.score += scoring.award(60_000);
                        out.callout = Some(("PLASMA BONUS 60K!".to_string(), 3, 1.8));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    } else {
                        out.callout = Some(("PLASMA BONUS 12K!".to_string(), 1, 1.0));
                    }
                }
                return out;
            }
            if let Some(bi) = table.handles.bonus_standups.iter().position(|&c| c == collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(10_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 0.95));
                if bi < 3 {
                    prog.bonus_x_hit[bi] = true;
                    if prog.bonus_x_hit.iter().all(|&x| x) {
                        prog.bonus_x_hit = [false; 3];
                        let next_idx = (scoring.mult_step + 1).min(crate::game::scoring::MULT_LADDER.len() - 1);
                        let next_m = crate::game::scoring::MULT_LADDER[next_idx];
                        out.advance_mult = true;
                        out.score += scoring.award(50_000);
                        out.callout = Some((format!("BONUS {}X!", next_m), 3, 1.6));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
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
            if let ColliderKind::Sling { .. } = col.kind {
                out.score += scoring.award(250);
                out.sfx.push(SfxEvent::at_nx(SfxKind::SlingKick, pos.x, 0.9));
            } else if let ColliderKind::MovingShield { .. } = col.kind {
                out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 0.8));
            }
        }
        PhysEvent::SensorEnter { sensor, pos, .. } => {
            if Some(sensor) == table.handles.skill_rollover_sensor
                && !prog.skill_shot_done
                && prog.plunge_elapsed < 4.5
            {
                prog.skill_shot_done = true;
                out.score += 350_000;
                out.callout = Some(("SKILL SHOT 350K".to_string(), 5, 2.0));
                out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
            } else if let Some(ri) = table.handles.ramp_sensors.iter().position(|&s| s == sensor) {
                scoring.ramps_orbits += 1;
                if ri == 0 {
                    prog.ramp_l_hits += 1;
                    if prog.ramp_l_hits.is_multiple_of(2) && !prog.kickback_lit {
                        prog.kickback_lit = true;
                        if let Some(kb) = table.handles.kickback_sensor {
                            out.cmds.push(PhysCmd::SetKickback { sensor: kb, armed: true });
                        }
                        out.callout = Some(("KICKBACK LIT".to_string(), 1, 1.5));
                    }
                    if mb.active && prog.last_ramp_r_timer > 0.0 {
                        prog.last_ramp_r_timer = 0.0;
                        out.score += scoring.award(1_500_000);
                        out.callout = Some(("SUPER JACKPOT".to_string(), 5, 2.2));
                        out.sfx.push(SfxEvent::center(SfxKind::SuperJackpot));
                        return out;
                    }
                } else {
                    prog.last_ramp_r_timer = 4.0;
                }
                if mb.active {
                    out.score += scoring.award(300_000);
                    mb.jackpots_scored += 1;
                    out.callout = Some(("JACKPOT 300K".to_string(), 5, 1.8));
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                } else {
                    prog.ramp_charge += 1;
                    out.score += scoring.award(30_000);
                    if prog.ramp_charge.is_multiple_of(3) {
                        out.advance_mult = true;
                        out.callout = Some(("BONUS X UP".to_string(), 1, 1.5));
                    }
                    out.sfx.push(SfxEvent::at_nx(SfxKind::RampWhoosh, pos.x, 1.0));
                }
            } else if let Some(ci) = table.handles.bonus_rollovers.iter().position(|&s| s == sensor) {
                out.score += scoring.award(5_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 0.9));
                if ci < 3 {
                    prog.coolant_lanes_lit[ci] = true;
                    if prog.coolant_lanes_lit.iter().all(|&x| x) {
                        prog.coolant_lanes_lit = [false; 3];
                        out.advance_mult = true;
                        out.score += scoring.award(40_000);
                        out.callout = Some(("COOLANT BONUS 40K!".to_string(), 3, 1.7));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    }
                }
            } else if sensor == table.handles.left_orbit_sensor || sensor == table.handles.right_orbit_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 0.85));
            }
        }
        PhysEvent::Captured { hole, pos, .. } if Some(hole) == table.handles.lower_hole => {
            if prog.overdrive_lit {
                prog.overdrive_lit = false;
                prog.overdrives_earned += 1;
                scoring.overdrive_timer = ScoringState::OVERDRIVE_SECS;
                out.score += 100_000;
                out.callout = Some(("OVERDRIVE 3X".to_string(), 5, 2.2));
                out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
            } else {
                out.score += scoring.award(20_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::LockChime, pos.x, 0.8));
            }
        }
        PhysEvent::Captured { hole, pos, .. } if Some(hole) == table.handles.primary_hole => {
            if prog.lock_lit && !mb.active {
                prog.lock_lit = false;
                prog.locks += 1;
                out.score += scoring.award(30_000);
                if prog.locks >= 3 {
                    prog.locks = 0;
                    out.start_multiball = Some(3);
                    out.callout = Some(("CORE MELTDOWN".to_string(), 7, 2.5));
                    out.sfx.push(SfxEvent::center(SfxKind::MultiballFanfare));
                } else {
                    out.callout = Some(("BALL LOCKED".to_string(), 3, 1.8));
                    out.sfx.push(SfxEvent::at_nx(SfxKind::LockChime, pos.x, 1.0));
                }
            } else {
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::LockChime, pos.x, 0.8));
            }
        }
        _ => {}
    }
    out
}

pub fn tick_timers(prog: &mut PlayerProgress, dt: f32) {
    if prog.last_ramp_r_timer > 0.0 {
        prog.last_ramp_r_timer = (prog.last_ramp_r_timer - dt).max(0.0);
    }
}

pub fn rotate_lanes(prog: &mut PlayerProgress, right: bool) {
    if right {
        prog.coolant_lanes_lit.rotate_right(1);
    } else {
        prog.coolant_lanes_lit.rotate_left(1);
    }
}
