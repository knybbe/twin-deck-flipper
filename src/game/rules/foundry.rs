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
        PhysEvent::Spin { ticks, pos, .. } => {
            prog.spinner_ticks += ticks;
            out.score += scoring.award(500 * prog.plasma_level as u64 * ticks as u64);
            out.sfx.push(SfxEvent::at_nx(SfxKind::SpinnerTick, pos.x, 0.85));
        }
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
                ColliderKind::Standup { .. } => {
                    prog.plasma_level = (prog.plasma_level + 1).min(5);
                    scoring.targets_hit += 1;
                    out.score += scoring.award(5_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 1.0));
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
                }
                ColliderKind::Bumper => {
                    // Check if it's the Reactor Core (upper deck)
                    if deck == Deck::Upper {
                        scoring.targets_hit += 1;
                        if mb.active && mb.super_lit {
                            out.score += scoring.award(750_000);
                            mb.super_lit = false;
                            mb.left_ramp_jp = false;
                            mb.right_ramp_jp = false;
                            out.banner = Some("SUPER JACKPOT".to_string());
                            out.sfx.push(SfxEvent::center(SfxKind::SuperJackpot));
                        } else if scoring.overdrive_active() && !mb.active {
                            scoring.overdrive_locked = true;
                            out.start_multiball = Some(3);
                            out.banner = Some("REACTOR MULTIBALL".to_string());
                            out.sfx.push(SfxEvent::center(SfxKind::MultiballFanfare));
                        } else {
                            prog.core_hits += 1;
                            out.score += scoring.award(50_000);
                            if prog.core_hits >= 3 {
                                prog.core_hits = 0;
                                prog.overdrives_earned += 1;
                                scoring.overdrive_timer = ScoringState::OVERDRIVE_SECS;
                                if let Some(sid) = table.handles.shield_collider {
                                    let period = (2.4 - 0.3 * prog.overdrives_earned as f32).max(1.5);
                                    out.cmds.push(PhysCmd::SetShieldPeriod { collider: sid, period });
                                }
                                out.banner = Some("OVERDRIVE".to_string());
                                out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                            } else {
                                out.sfx.push(SfxEvent::at_nx(SfxKind::BumperPop, pos.x, 1.0));
                            }
                        }
                        *fx_id += 1;
                        out.fx.push(FxEvent {
                            kind: FxKind::PlasmaFlash,
                            nx: pos.x,
                            ny: pos.y * 0.5,
                            deck: Deck::Upper,
                            color: [0.0, 0.90, 1.0],
                            intensity: 2.2,
                            id: *fx_id,
                        });
                    } else {
                        out.score += scoring.award(2_000);
                        out.sfx.push(SfxEvent::at_nx(SfxKind::BumperPop, pos.x, 0.9));
                    }
                }
                ColliderKind::Sling { .. } => {
                    out.score += scoring.award(250);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::SlingKick, pos.x, 0.9));
                }
                _ => {}
            }
        }
        PhysEvent::SensorEnter { sensor, pos, .. } => {
            if let Some(ri) = table.handles.ramp_sensors.iter().position(|&s| s == sensor) {
                scoring.ramps_orbits += 1;
                if mb.active {
                    out.score += scoring.award(200_000);
                    if ri == 0 {
                        mb.left_ramp_jp = true;
                    } else {
                        mb.right_ramp_jp = true;
                    }
                    if mb.left_ramp_jp && mb.right_ramp_jp {
                        mb.super_lit = true;
                    }
                    out.banner = Some("REACTOR JACKPOT".to_string());
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                } else {
                    prog.ramp_charge += 1;
                    out.score += scoring.award(30_000);
                    if prog.ramp_charge.is_multiple_of(3) {
                        out.advance_mult = true;
                        out.banner = Some("BONUS X UP".to_string());
                    }
                    out.sfx.push(SfxEvent::at_nx(SfxKind::RampWhoosh, pos.x, 1.0));
                }
            } else if let Some(ci) = table.handles.rollovers.iter().position(|&s| s == sensor) {
                if ci < 2 {
                    prog.conduit_lit[ci] = true;
                    out.score += scoring.award(5_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 0.9));
                    if prog.conduit_lit[0] && prog.conduit_lit[1] && !prog.extra_ball_once_game {
                        prog.extra_ball_lit = true;
                        out.banner = Some("EXTRA BALL AT VENT".to_string());
                    }
                }
            } else if sensor == table.handles.left_orbit_sensor || sensor == table.handles.right_orbit_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 0.85));
            }
        }
        PhysEvent::Captured { hole, .. }
            if Some(hole) == table.handles.drop_hole && prog.extra_ball_lit && !prog.extra_ball_once_game =>
        {
            prog.extra_ball_lit = false;
            prog.extra_ball_once_game = true;
            prog.extra_ball_pending = true;
            prog.extra_ball_awarded_this_ball = true;
            out.banner = Some("EXTRA BALL".to_string());
            out.sfx.push(SfxEvent::center(SfxKind::ExtraBall));
        }
        _ => {}
    }
    out
}
