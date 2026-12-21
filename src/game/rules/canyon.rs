use crate::game::rules::RuleOut;
use crate::game::{FxEvent, FxKind, MultiballState, PlayerProgress, ScoringState, SfxEvent, SfxKind};
use crate::physics::{ColliderKind, Deck, PhysCmd, PhysEvent, World};
use crate::tables::TableDef;

pub fn objective(prog: &PlayerProgress, mb: &MultiballState) -> String {
    if mb.active {
        "MINE-SHAFT JACKPOT · VUK SUPER".to_string()
    } else if prog.minecart_hurry > 0.0 {
        "MINECART KICKOUT HURRY UP".to_string()
    } else if prog.vault_open && prog.locks >= 3 {
        "ENTER VAULT FOR GOLD RUSH".to_string()
    } else if prog.vault_open {
        "MINE-SHAFT / VUK -> GOLD LOCK".to_string()
    } else if prog.door_armed {
        "HIT VAULT DOOR".to_string()
    } else {
        "HIT DYNAMITE DROPS".to_string()
    }
}

pub fn handle_event(
    table: &TableDef,
    world: &World,
    ev: &PhysEvent,
    prog: &mut PlayerProgress,
    scoring: &mut ScoringState,
    mb: &mut MultiballState,
    fx_id: &mut u32,
) -> RuleOut {
    let mut out = RuleOut::default();
    match *ev {
        PhysEvent::Hit { collider, pos, deck, .. } => {
            if Some(collider) == table.handles.vault_door_collider {
                scoring.targets_hit += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::center(SfxKind::VaultCrack));
                if !prog.skill_shot_done && prog.plunge_elapsed < 4.0 {
                    prog.skill_shot_done = true;
                    out.score += 1_000_000;
                    out.callout = Some(("SKILL SHOT 1M".to_string(), 5, 2.2));
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                }
                if prog.door_armed && !prog.vault_open {
                    prog.door_hits += 1;
                    prog.vault_cracks = prog.door_hits;
                    prog.cracks_this_ball += 1;
                    if prog.door_hits >= 3 {
                        prog.vault_open = true;
                        out.cmds.push(PhysCmd::SetDoor { collider, open: true });
                        out.callout = Some(("VAULT OPEN".to_string(), 3, 2.0));
                        out.sfx.push(SfxEvent::center(SfxKind::VaultOpen));
                    } else {
                        out.callout = Some((format!("VAULT HIT {}/3", prog.door_hits), 3, 1.5));
                    }
                }
                return out;
            }
            if Some(collider) == table.handles.vari_collider {
                if let Some(c) = world.collider_by_id(collider) {
                    let d = c.vari_detent;
                    if d > prog.vari_best_detent {
                        prog.vari_best_detent = d;
                    }
                    let pts = match d {
                        1 => 25_000,
                        2 => 50_000,
                        3 => 100_000,
                        4 => {
                            prog.minecart_hurry = 18.0;
                            out.callout = Some(("HURRY UP 250K".to_string(), 3, 1.8));
                            150_000
                        }
                        _ => 10_000,
                    };
                    out.score += scoring.award(pts);
                    scoring.targets_hit += 1;
                    out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 1.0));
                }
                return out;
            }
            if table.handles.upper_standups.contains(&collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 0.9));
                return out;
            }
            if let Some(gi) = table.handles.bonus_upper_targets.iter().position(|&c| c == collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 1.0));
                if gi < 4 {
                    prog.gold_vein_hit[gi] = true;
                    if prog.gold_vein_hit.iter().all(|&x| x) {
                        prog.gold_vein_hit = [false; 4];
                        out.advance_mult = true;
                        out.score += scoring.award(75_000);
                        out.callout = Some(("GOLD VEIN 75K!".to_string(), 3, 1.9));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    } else {
                        out.callout = Some(("GOLD VEIN 15K!".to_string(), 1, 1.0));
                    }
                }
                return out;
            }
            if let Some(ai) = table.handles.bonus_standups.iter().position(|&c| c == collider) {
                scoring.targets_hit += 1;
                out.score += scoring.award(10_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 0.95));
                if ai < 3 {
                    prog.assay_bonus_hit[ai] = true;
                    if prog.assay_bonus_hit.iter().all(|&x| x) {
                        prog.assay_bonus_hit = [false; 3];
                        out.advance_mult = true;
                        out.score += scoring.award(50_000);
                        out.callout = Some(("ASSAY BONUS 50K!".to_string(), 3, 1.7));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    } else {
                        out.callout = Some(("ASSAY BONUS 10K!".to_string(), 1, 1.0));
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
                    let i = (idx as usize).min(2);
                    if !prog.dynamite_down[i] {
                        prog.dynamite_down[i] = true;
                        scoring.targets_hit += 1;
                        out.score += scoring.award(5_000);
                        out.cmds.push(PhysCmd::SetTarget { collider, up: false });
                        out.sfx.push(SfxEvent::at_nx(SfxKind::TargetHit, pos.x, 1.0));
                        if prog.dynamite_down.iter().all(|&d| d) {
                            prog.door_armed = true;
                            prog.dynamite_reset_timer = 1.6;
                            out.score += scoring.award(30_000);
                            out.callout = Some(("VAULT DOOR ARMED".to_string(), 3, 1.8));
                            out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                        }
                    }
                }
                ColliderKind::Bumper => {
                    let val = 2_000 * prog.spiral_nugget_val as u64;
                    out.score += scoring.award(val);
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
            if let Some(ri) = table.handles.ramp_sensors.iter().position(|&s| s == sensor) {
                scoring.ramps_orbits += 1;
                if ri == 1 {
                    // Left Spiral Wireform Orbit adds +1 nugget value
                    prog.spiral_nugget_val += 1;
                    out.score += scoring.award(25_000);
                    out.callout = Some((format!("NUGGET {}X", prog.spiral_nugget_val), 1, 1.3));
                    out.sfx.push(SfxEvent::at_nx(SfxKind::RampWhoosh, pos.x, 1.0));
                } else if mb.active {
                    out.score += scoring.award(500_000);
                    mb.jackpots_scored += 1;
                    mb.super_lit = true;
                    out.callout = Some(("JACKPOT 500K".to_string(), 5, 1.8));
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                } else {
                    out.score += scoring.award(30_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::RampWhoosh, pos.x, 1.0));
                }
            } else if let Some(pi) = table.handles.bonus_rollovers.iter().position(|&s| s == sensor) {
                out.score += scoring.award(5_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::BonusPing, pos.x, 0.9));
                if pi < 3 {
                    prog.prospector_lit[pi] = true;
                    if prog.prospector_lit.iter().all(|&x| x) {
                        prog.prospector_lit = [false; 3];
                        out.advance_mult = true;
                        out.score += scoring.award(50_000);
                        out.callout = Some(("PROSPECTOR BONUS 50K!".to_string(), 3, 1.8));
                        out.sfx.push(SfxEvent::center(SfxKind::BankComplete));
                    }
                }
            } else if sensor == table.handles.right_orbit_sensor {
                scoring.ramps_orbits += 1;
                out.score += scoring.award(15_000);
                out.sfx.push(SfxEvent::at_nx(SfxKind::Rollover, pos.x, 0.85));
            }
        }
        PhysEvent::Captured { hole, pos, .. } => {
            if Some(hole) == table.handles.vuk_hole {
                if mb.active {
                    out.score += scoring.award(1_500_000);
                    out.callout = Some(("SUPER JACKPOT".to_string(), 5, 2.2));
                    out.sfx.push(SfxEvent::center(SfxKind::SuperJackpot));
                } else if prog.locks >= 3 {
                    prog.locks = 0;
                    out.start_multiball = Some(4);
                    out.callout = Some(("GOLD RUSH".to_string(), 7, 2.5));
                    out.sfx.push(SfxEvent::center(SfxKind::MultiballFanfare));
                } else {
                    out.score += scoring.award(40_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::VaultOpen, pos.x, 0.9));
                }
            } else if Some(hole) == table.handles.lower_hole {
                if prog.minecart_hurry > 0.0 {
                    prog.minecart_hurry = 0.0;
                    out.score += scoring.award(250_000);
                    out.callout = Some(("MINECART 250K".to_string(), 5, 1.8));
                    out.sfx.push(SfxEvent::center(SfxKind::Jackpot));
                } else {
                    out.score += scoring.award(20_000);
                    out.sfx.push(SfxEvent::at_nx(SfxKind::LockChime, pos.x, 0.9));
                }
            } else if Some(hole) == table.handles.primary_hole {
                if !mb.active {
                    prog.locks = (prog.locks + 1).min(3);
                    out.score += scoring.award(35_000);
                    out.callout = Some((
                        if prog.locks >= 3 {
                            "SHOOT VAULT FOR GOLD RUSH".to_string()
                        } else {
                            "BALL LOCKED".to_string()
                        },
                        3,
                        1.8,
                    ));
                    out.sfx.push(SfxEvent::at_nx(SfxKind::LockChime, pos.x, 1.0));
                } else {
                    out.score += scoring.award(100_000);
                }
                *fx_id += 1;
                out.fx.push(FxEvent {
                    kind: FxKind::GoldSparkle,
                    nx: pos.x,
                    ny: pos.y * 0.5,
                    deck: Deck::Upper,
                    color: [1.0, 0.83, 0.30],
                    intensity: 2.2,
                    id: *fx_id,
                });
            }
        }
        _ => {}
    }
    out
}

pub fn tick_timers(table: &TableDef, prog: &mut PlayerProgress, dt: f32) -> Vec<PhysCmd> {
    let mut cmds = Vec::new();
    if prog.minecart_hurry > 0.0 {
        prog.minecart_hurry = (prog.minecart_hurry - dt).max(0.0);
    }
    if prog.dynamite_reset_timer > 0.0 {
        prog.dynamite_reset_timer -= dt;
        if prog.dynamite_reset_timer <= 0.0 {
            prog.dynamite_reset_timer = 0.0;
            prog.dynamite_down = [false; 3];
            for &cid in &table.handles.drop_targets {
                cmds.push(PhysCmd::SetTarget { collider: cid, up: true });
            }
        }
    }
    cmds
}

pub fn rotate_lanes(prog: &mut PlayerProgress, right: bool) {
    if right {
        prog.prospector_lit.rotate_right(1);
    } else {
        prog.prospector_lit.rotate_left(1);
    }
}
