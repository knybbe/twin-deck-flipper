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
                ColliderKind::Standup { tag } => {
                    let i = (tag as usize).min(3);
                    prog.tnt_hit[i] = true;
                    scoring.targets_hit += 1;
                    out.score += scoring.award(5_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 1.0));
                    if prog.tnt_hit.iter().all(|&t| t) {
                        prog.tnt_hit = [false; 4];
                        prog.spiral_gate_open = true;
                        out.score += scoring.award(40_000);
                        out.advance_mult = true;
                        if let Some(dv) = table.handles.diverter_sensor {
                            out.cmds.push(PhysCmd::SetDiverter { sensor: dv, open: true });
                        }
                        out.banner = Some("SPIRAL GATE OPEN".to_string());
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    }
                }
                ColliderKind::Bobbing { .. } => {
                    out.score += scoring.award(2_500);
                    scoring.targets_hit += 1;
                    out.sfx.push(SfxEvent::at_nx(SfxKind::BumperPop, pos.x, 1.0));
                    *fx_id += 1;
                    out.fx.push(FxEvent {
                        kind: FxKind::GoldSparkle,
                        nx: pos.x,
                        ny: pos.y * 0.5,
                        deck,
                        color: [1.0, 0.83, 0.30],
                        intensity: 1.6,
                        id: *fx_id,
                    });
                }
                ColliderKind::Sling { .. } => {
                    out.score += scoring.award(250);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::SlingKick, pos.x, 0.9));
                }
                _ => {}
            }
        }
        PhysEvent::SensorEnter { sensor, pos, .. } => {
            // Track cross-shot tags for Vault Cracks
            let side_tag = table.is_major_shot(sensor).unwrap_or(0);
            if side_tag != 0 && !mb.active {
                if prog.cross_timer > 0.0 && prog.last_cross_side != 0 && prog.last_cross_side != side_tag {
                    prog.vault_cracks = (prog.vault_cracks + 1).min(4);
                    prog.cracks_this_ball += 1;
                    prog.cracks_total_game += 1;
                    out.score += scoring.award(40_000 * prog.vault_cracks as u64);
                    if prog.cracks_total_game == 2 && !prog.extra_ball_once_game {
                        prog.extra_ball_lit = true;
                        out.banner = Some("EXTRA BALL AT SHAFT".to_string());
                    }
                    if prog.vault_cracks >= 4 && !prog.vault_open {
                        prog.vault_open = true;
                        if let Some(vd) = table.handles.vault_door_collider {
                            out.cmds.push(PhysCmd::SetDoor { collider: vd, open: true });
                        }
                        out.banner = Some("VAULT CRACKED".to_string());
                        out.sfx.push(SfxEvent::center(SfxKind::VaultOpen));
                    } else {
                        out.banner = Some(format!("VAULT CRACK {}", prog.vault_cracks));
                        out.sfx.push(SfxEvent::center(SfxKind::VaultCrack));
                    }
                } else if prog.cross_timer > 0.0 && prog.last_cross_side == side_tag {
                    // Same-side repeat resets chain
                    prog.vault_cracks = 0;
                }
                prog.last_cross_side = side_tag;
                prog.cross_timer = 7.0;
            }

            if Some(sensor) == table.handles.diverter_sensor {
                scoring.ramps_orbits += 1;
                if mb.active {
                    out.score += scoring.award(300_000);
                    mb.jackpots_scored += 1;
                    if mb.jackpots_scored >= 4 {
                        mb.super_lit = true;
                    }
                    out.banner = Some("GOLD JACKPOT".to_string());
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                } else {
                    out.score += scoring.award(30_000);
                    prog.spiral_gate_open = false;
                    if !mb.active {
                        out.cmds.push(PhysCmd::SetDiverter { sensor, open: false });
                    }
                    out.sfx.push(SfxEvent::at_nx(SfxKind::RampWhoosh, pos.x, 1.0));
                }
            } else if table.handles.ramp_sensors.contains(&sensor) {
                scoring.ramps_orbits += 1;
                if mb.active {
                    out.score += scoring.award(300_000);
                    mb.jackpots_scored += 1;
                    if mb.jackpots_scored >= 4 {
                        mb.super_lit = true;
                    }
                    out.banner = Some("SHAFT JACKPOT".to_string());
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                } else {
                    out.score += scoring.award(25_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::RampWhoosh, pos.x, 1.0));
                }
            } else if Some(sensor) == table.handles.cart_lane_sensor {
                prog.cart_anim = 1.0;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 1.0));
            } else if sensor == table.handles.left_orbit_sensor || sensor == table.handles.right_orbit_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 0.85));
            }
        }
        PhysEvent::Captured { hole, pos, .. } => {
            if Some(hole) == table.handles.primary_hole {
                if mb.active && mb.super_lit {
                    out.score += scoring.award(2_000_000);
                    mb.super_lit = false;
                    mb.jackpots_scored = 0;
                    out.banner = Some("MOTHER LODE".to_string());
                    out.sfx.push(SfxEvent::center(SfxKind::SuperJackpot));
                } else if prog.vault_open && !mb.active {
                    out.start_multiball = Some(4);
                    if let Some(dv) = table.handles.diverter_sensor {
                        out.cmds.push(PhysCmd::SetDiverter { sensor: dv, open: true });
                    }
                    out.banner = Some("GOLD RUSH".to_string());
                    out.sfx.push(SfxEvent::center(SfxKind::MultiballFanfare));
                } else {
                    out.score += scoring.award(20_000);
                }
                *fx_id += 1;
                out.fx.push(FxEvent {
                    kind: FxKind::GoldSparkle,
                    nx: pos.x,
                    ny: pos.y * 0.5,
                    deck: Deck::Upper,
                    color: [1.0, 0.83, 0.30],
                    intensity: 2.4,
                    id: *fx_id,
                });
            } else if Some(hole) == table.handles.drop_hole && prog.extra_ball_lit && !prog.extra_ball_once_game {
                prog.extra_ball_lit = false;
                prog.extra_ball_once_game = true;
                prog.extra_ball_pending = true;
                prog.extra_ball_awarded_this_ball = true;
                out.banner = Some("EXTRA BALL".to_string());
                out.sfx.push(SfxEvent::center(SfxKind::ExtraBall));
            }
        }
        _ => {}
    }
    out
}

pub fn tick_timers(prog: &mut PlayerProgress, dt: f32) {
    if prog.cross_timer > 0.0 {
        prog.cross_timer = (prog.cross_timer - dt).max(0.0);
        if prog.cross_timer == 0.0 {
            prog.vault_cracks = 0;
            prog.last_cross_side = 0;
        }
    }
    if prog.cart_anim > 0.0 {
        prog.cart_anim = (prog.cart_anim - dt * 0.85).max(0.0);
    }
}
