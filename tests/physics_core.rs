use twin_deck_flipper::physics::{
    n_to_world, BallMode, Deck, PhysCmd, PhysEvent, Side, SpawnPoint, Vec2, DT_TICK, V_MAX,
};
use twin_deck_flipper::tables::{build_table, TableId};

#[test]
fn flipper_hit_and_linked_both_decks() {
    let table = build_table(TableId::SaunaFrost);
    let mut world = table.build_world();

    // Place a ball just above the lower-left flipper blade and swing left side UP
    world.spawn_ball(SpawnPoint::Pos {
        deck: Deck::Lower,
        pos: n_to_world(0.36, 0.90),
        vel: Vec2::new(0.0, 0.6),
    });
    let mut events = Vec::new();
    let mut saw_flipper_hit = false;
    for i in 0..20 {
        let cmds = if i == 1 {
            vec![PhysCmd::FlipperTarget { side: Side::Left, up: true }]
        } else {
            vec![]
        };
        world.step(&cmds, &mut events);
        if events.iter().any(|e| matches!(e, PhysEvent::FlipperHit { .. })) {
            saw_flipper_hit = true;
        }
        events.clear();
    }
    assert!(saw_flipper_hit, "Expected lower-left flipper hit event");

    // Verify BOTH lower-left and upper-left flippers moved upward together
    let left_flippers: Vec<_> = world.flippers.iter().filter(|f| f.side == Side::Left).collect();
    assert_eq!(left_flippers.len(), 2);
    for fl in left_flippers {
        assert!((fl.angle - fl.up).abs() < 0.05, "Expected linked flipper {:?} at up angle", fl.deck);
    }
}

#[test]
fn no_tunneling_at_max_speed() {
    let table = build_table(TableId::OrbitalFoundry);
    let mut world = table.build_world();

    // Fire ball at exact V_MAX directly toward left outer wall
    world.spawn_ball(SpawnPoint::Pos {
        deck: Deck::Lower,
        pos: n_to_world(0.25, 0.60),
        vel: Vec2::new(-V_MAX, 0.0),
    });
    let mut events = Vec::new();
    for _ in 0..90 {
        world.step(&[], &mut events);
        for b in &world.balls {
            assert!(b.pos.x >= 0.015 && b.pos.x <= 0.985, "Ball tunneled X: {}", b.pos.x);
            assert!(b.pos.y >= 0.005 && b.pos.y <= 2.02, "Ball tunneled Y: {}", b.pos.y);
            assert!(b.vel.len() <= V_MAX + 1e-3, "Ball exceeded V_MAX: {}", b.vel.len());
        }
        events.clear();
    }

    // Fire ball at V_MAX down onto swinging left flipper
    world.balls.clear();
    world.spawn_ball(SpawnPoint::Pos {
        deck: Deck::Lower,
        pos: n_to_world(0.36, 0.80),
        vel: Vec2::new(0.0, V_MAX),
    });
    for i in 0..40 {
        let cmds = vec![PhysCmd::FlipperTarget { side: Side::Left, up: i % 10 < 5 }];
        world.step(&cmds, &mut events);
        for b in &world.balls {
            assert!(b.pos.y < 2.01, "Ball tunneled through flipper at tick {i}: {}", b.pos.y);
        }
        events.clear();
    }
}

#[test]
fn upper_deck_transit_and_return_rail() {
    let table = build_table(TableId::SaunaFrost);
    let mut world = table.build_world();
    let mut events = Vec::new();

    // Open Steam Ramp gate and shoot ball straight up into ramp mouth (0.215, 0.48)
    let steam_sen = table.handles.ramp_sensors[0];
    world.apply_cmd(PhysCmd::SetGate { sensor: steam_sen, open: true }, &mut events);
    world.spawn_ball(SpawnPoint::Pos {
        deck: Deck::Lower,
        pos: n_to_world(0.41, 0.485),
        vel: Vec2::new(0.0, -2.6),
    });

    let mut reached_upper = false;
    for _ in 0..180 {
        world.step(&[], &mut events);
        if world.balls.iter().any(|b| matches!(b.mode, BallMode::Free { deck: Deck::Upper })) {
            reached_upper = true;
            break;
        }
        events.clear();
    }
    assert!(reached_upper, "Ball should transit via Steam Ramp to Upper Deck");

    // Place ball right above Upper Drain (0.625, 0.436) and confirm it returns to Lower Deck (not a ball loss)
    world.balls.clear();
    world.spawn_ball(SpawnPoint::Pos {
        deck: Deck::Upper,
        pos: n_to_world(0.625, 0.410),
        vel: Vec2::new(0.0, 0.9),
    });
    let mut returned_lower = false;
    for _ in 0..180 {
        world.step(&[], &mut events);
        if world.balls.iter().any(|b| matches!(b.mode, BallMode::Free { deck: Deck::Lower })) {
            returned_lower = true;
            break;
        }
        events.clear();
    }
    assert!(returned_lower, "Upper drain should route ball back to Lower Deck");
}

#[test]
fn determinism_replay_bit_identical() {
    let run = || {
        let table = build_table(TableId::ArchipelagoExpress);
        let mut world = table.build_world();
        world.spawn_ball(SpawnPoint::Plunger);
        let mut events = Vec::new();
        for t in 0..240 {
            let mut cmds = Vec::new();
            if t == 5 {
                cmds.push(PhysCmd::PlungerRelease(0.82));
            }
            if t == 60 {
                cmds.push(PhysCmd::FlipperTarget { side: Side::Left, up: true });
            }
            if t == 75 {
                cmds.push(PhysCmd::FlipperTarget { side: Side::Left, up: false });
            }
            if t == 90 {
                cmds.push(PhysCmd::Nudge(Side::Right));
            }
            world.step(&cmds, &mut events);
            events.clear();
        }
        let _ = DT_TICK;
        world.state_hash()
    };
    assert_eq!(run(), run(), "Physics replay must be bit-identical");
}

#[test]
fn all_tables_valid_paths_and_slopes() {
    for id in TableId::ALL {
        let t = build_table(id);
        let w = t.build_world();
        assert!(!w.flippers.is_empty(), "{:?} missing flippers", id);
        assert!(!w.paths.is_empty(), "{:?} missing paths", id);
        for p in &w.paths {
            assert!(p.total_len > 0.05, "{:?} path {} degenerate", id, p.id);
            assert!(p.samples.len() >= 2);
        }
    }
}
