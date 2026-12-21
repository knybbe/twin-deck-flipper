use twin_deck_flipper::game::{Game, GamePhase, InputFrame};
use twin_deck_flipper::physics::{
    n_to_world, BallMode, Deck, PhysCmd, PhysEvent, SpawnPoint, Vec2, DT_TICK,
};
use twin_deck_flipper::tables::{build_table, TableId};

const SOAK_TICKS: usize = 3600; // 60 simulated seconds @ 60 Hz
const PLUNGE_COUNT: usize = 50;
const PLUNGE_TICKS: usize = 90; // 1.5 simulated seconds @ 60 Hz

#[test]
fn physics_soak_all_four_tables() {
    for id in TableId::ALL {
        let table = build_table(id);

        // 0. Ball sitting at rest in plunger launch pocket must NEVER trigger watchdog
        {
            let mut world = table.build_world();
            world.spawn_ball(SpawnPoint::Plunger);
            let mut evs = Vec::new();
            for _ in 0..180 {
                world.step(&[], &mut evs);
                evs.clear();
            }
            assert_eq!(world.watchdog_kicks, 0, "{} idle plunger ball triggered watchdog!", id.slug());
        }

        // 1. 50 plunges evenly spaced across [0.20, 1.00]
        let mut plunges_ok = 0usize;
        let mut failures = Vec::new();
        for i in 0..PLUNGE_COUNT {
            let p = 0.20 + 0.80 * (i as f32 / (PLUNGE_COUNT - 1) as f32);
            let mut world = table.build_world();
            world.spawn_ball(SpawnPoint::Plunger);
            let mut events = Vec::new();

            let mut exited_lane = false;
            let mut cleared_top = false;
            let mut drained = false;

            for tick in 0..PLUNGE_TICKS {
                let cmds = if tick == 0 {
                    vec![PhysCmd::PlungerRelease(p)]
                } else {
                    vec![]
                };
                world.step(&cmds, &mut events);
                for ev in &events {
                    if matches!(ev, PhysEvent::Drained { .. }) {
                        drained = true;
                    }
                    if matches!(ev, PhysEvent::DeckChange { to: Deck::Upper, .. }) {
                        cleared_top = true;
                    }
                }
                events.clear();

                for b in &world.balls {
                    assert!(
                        b.pos.x.is_finite() && b.pos.y.is_finite(),
                        "{} plunge #{i} (p={p:.3}) produced NaN pos {:?}",
                        id.slug(),
                        b.pos
                    );
                    assert!(
                        b.pos.x >= 0.015 && b.pos.x <= 0.985 && b.pos.y >= 0.01 && b.pos.y <= 2.02,
                        "{} plunge #{i} (p={p:.3}) out of bounds {:?}",
                        id.slug(),
                        b.pos
                    );
                    if b.pos.x < 0.885 || matches!(b.mode, BallMode::Transit { .. } | BallMode::Captured { .. }) {
                        exited_lane = true;
                    }
                    if exited_lane {
                        let ny = b.pos.y * 0.5;
                        if ny > 0.20 || matches!(b.mode, BallMode::Free { deck: Deck::Upper } | BallMode::Transit { .. }) {
                            cleared_top = true;
                        }
                    }
                }
            }
            if drained && exited_lane {
                cleared_top = true;
            }
            if exited_lane && cleared_top && world.watchdog_kicks == 0 {
                plunges_ok += 1;
            } else {
                failures.push(format!(
                    "#{i}(p={p:.3},exit={exited_lane},clear={cleared_top},wd={},pos={:?})",
                    world.watchdog_kicks,
                    world.balls.first().map(|b| (b.pos.x, b.pos.y * 0.5, b.vel.x, b.vel.y))
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "{} plunge failures ({}/{} ok): {:?}",
            id.slug(),
            plunges_ok,
            PLUNGE_COUNT,
            failures
        );

        // 2. 60 continuous simulated seconds (3600 ticks) of active play + multiball
        let mut world = table.build_world();
        let mut game = Game::new(id, 0x2026_0000 + id.index() as u32);
        game.start_game(1, &table, &mut world);
        game.phase = GamePhase::Live;
        world.balls.clear();

        // Spawn initial multiball spread across Lower and Upper decks
        world.spawn_ball(SpawnPoint::Plunger);
        world.spawn_ball(SpawnPoint::Pos {
            deck: Deck::Lower,
            pos: n_to_world(0.36, 0.60),
            vel: Vec2::new(0.4, -1.8),
        });
        world.spawn_ball(SpawnPoint::Pos {
            deck: Deck::Upper,
            pos: n_to_world(0.45, 0.24),
            vel: Vec2::new(0.5, -0.6),
        });
        game.multiball.start(3, world.balls.len());
        game.multiball.pending_spawns = 0;

        let mut events = Vec::new();
        let mut prev_left = false;
        let mut prev_right = false;
        let mut seen_lower = false;
        let mut seen_upper = false;
        let mut seen_upper_to_lower = false;
        let mut seen_lower_to_upper = false;
        let mut max_stall_secs = 0.0f32;
        let mut stall_track: std::collections::HashMap<u32, (Vec2, f32)> = std::collections::HashMap::new();
        let mut shot_ramp_done = false;

        for tick in 0..SOAK_TICKS {
            // Trigger one realistic ramp shot once during the soak if Lower->Upper hasn't happened yet
            if tick == 120 && !seen_lower_to_upper && !shot_ramp_done {
                shot_ramp_done = true;
                let ramp_nx = match id {
                    TableId::SaunaFrost => {
                        if let Some(&rs) = table.handles.ramp_sensors.first() {
                            world.apply_cmd(PhysCmd::SetGate { sensor: rs, open: true }, &mut events);
                        }
                        0.215
                    }
                    TableId::OrbitalFoundry => 0.205,
                    TableId::ArchipelagoExpress => 0.235,
                    TableId::CanyonVault => 0.660,
                };
                world.spawn_ball(SpawnPoint::Pos {
                    deck: Deck::Lower,
                    pos: n_to_world(ramp_nx, 0.505),
                    vel: Vec2::new(0.0, -3.5),
                });
            }

            // Realistic staggered periodic flipper presses
            let left_down = (tick % 47) < 9 || (tick % 113) < 7;
            let right_down = ((tick + 21) % 53) < 9 || ((tick + 13) % 127) < 7;
            let launch_now = tick == 0
                || world.balls.iter().any(|b| matches!(b.mode, BallMode::InPlunger));

            let input = InputFrame {
                left_flipper: left_down,
                right_flipper: right_down,
                left_just_pressed: left_down && !prev_left,
                right_just_pressed: right_down && !prev_right,
                plunger_released: launch_now,
                launch_power: if launch_now { 0.35 + ((tick % 13) as f32 / 12.0) * 0.65 } else { 0.0 },
                ..Default::default()
            };
            prev_left = left_down;
            prev_right = right_down;

            if game.phase != GamePhase::Live {
                game.phase = GamePhase::Live;
                game.ball_save.reset();
            }

            let prev_wd = world.watchdog_kicks;
            let cmds = game.pre_tick(&input, &table, &world);
            world.step(&cmds, &mut events);
            if world.watchdog_kicks > prev_wd && world.watchdog_kicks <= 8 {
                for b in &world.balls {
                    eprintln!(
                        "  WD {} #{} tick={tick} id={} mode={:?} x={:.3} ny={:.3} vel=({:.2},{:.2})",
                        id.slug(),
                        world.watchdog_kicks,
                        b.id,
                        b.mode,
                        b.pos.x,
                        b.pos.y * 0.5,
                        b.vel.x,
                        b.vel.y
                    );
                }
            }
            game.handle(&events, &table, &mut world);

            for ev in &events {
                if let PhysEvent::DeckChange { from, to, .. } = *ev {
                    if from == Deck::Upper && to == Deck::Lower {
                        seen_upper_to_lower = true;
                    }
                    if from == Deck::Lower && to == Deck::Upper {
                        seen_lower_to_upper = true;
                    }
                }
            }
            events.clear();

            // Keep active multiball pressure up if balls drain
            if world.balls.is_empty() {
                world.spawn_ball(SpawnPoint::Plunger);
            } else if world.balls.len() < 2 && tick % 180 == 0 {
                world.spawn_ball(SpawnPoint::Pos {
                    deck: if (tick / 180) % 2 == 0 { Deck::Upper } else { Deck::Lower },
                    pos: if (tick / 180) % 2 == 0 { n_to_world(0.45, 0.23) } else { n_to_world(0.45, 0.65) },
                    vel: Vec2::new(((tick as f32) * 0.3).sin() * 1.1, -1.5),
                });
            }

            // Track bounds, NaN, decks, and stall times
            for b in &world.balls {
                assert!(
                    b.pos.x.is_finite() && b.pos.y.is_finite() && b.vel.x.is_finite() && b.vel.y.is_finite(),
                    "{} tick {tick} NaN ball state: {:?}",
                    id.slug(),
                    b
                );
                assert!(
                    b.pos.x >= 0.015 && b.pos.x <= 0.985 && b.pos.y >= 0.01 && b.pos.y <= 2.02,
                    "{} tick {tick} out-of-bounds ball: {:?}",
                    id.slug(),
                    b
                );
                match b.mode {
                    BallMode::Free { deck: Deck::Lower } => {
                        seen_lower = true;
                        let entry = stall_track.entry(b.id).or_insert((b.pos, 0.0));
                        if b.pos.dist(entry.0) >= 0.04 {
                            *entry = (b.pos, 0.0);
                        } else {
                            entry.1 += DT_TICK;
                            max_stall_secs = max_stall_secs.max(entry.1);
                        }
                    }
                    BallMode::Free { deck: Deck::Upper } => {
                        seen_upper = true;
                        let entry = stall_track.entry(b.id).or_insert((b.pos, 0.0));
                        if b.pos.dist(entry.0) >= 0.04 {
                            *entry = (b.pos, 0.0);
                        } else {
                            entry.1 += DT_TICK;
                            max_stall_secs = max_stall_secs.max(entry.1);
                        }
                    }
                    _ => {
                        stall_track.remove(&b.id);
                    }
                }
            }
            stall_track.retain(|bid, _| world.balls.iter().any(|b| b.id == *bid));
        }

        let score = game.cur_player().score;
        println!(
            "soak [{}]: plunges={}/{} watchdog={} max_stall={:.2}s lower={} upper={} l2u={} u2l={} score={}",
            id.slug(),
            plunges_ok,
            PLUNGE_COUNT,
            world.watchdog_kicks,
            max_stall_secs,
            seen_lower,
            seen_upper,
            seen_lower_to_upper,
            seen_upper_to_lower,
            score
        );

        assert_eq!(world.watchdog_kicks, 0, "{} triggered watchdog {} times during 60s soak!", id.slug(), world.watchdog_kicks);
        assert!(max_stall_secs < 1.2, "{} had a stalled ball ({:.2}s)!", id.slug(), max_stall_secs);
        assert!(seen_lower, "{} never saw ball on Lower deck!", id.slug());
        assert!(seen_upper, "{} never saw ball on Upper deck!", id.slug());
        assert!(seen_lower_to_upper, "{} never transitioned Lower -> Upper!", id.slug());
        assert!(seen_upper_to_lower, "{} never transitioned Upper -> Lower!", id.slug());
        assert!(score > 0, "{} score did not increase!", id.slug());
    }
}
