use std::collections::HashMap;
use std::fs;
use std::path::Path;
use twin_deck_flipper::game::Rng;
use twin_deck_flipper::physics::{
    inside_outer_hull, n_to_world, point_in_poly, BallMode, Deck, PhysCmd, PhysEvent,
    SensorKind, Shape, Side, SpawnPoint, Vec2, BALL_PASSAGE_MIN, BALL_R, DT_TICK, V_MAX,
};
use twin_deck_flipper::tables::{build_table, ShotTarget, TableDef, TableId};

fn seg_seg_dist(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f32 {
    let pt_seg = |p: Vec2, s0: Vec2, s1: Vec2| -> f32 {
        let ab = s1 - s0;
        let lsq = ab.len_sq();
        let t = if lsq > 1e-10 {
            ((p - s0).dot(ab) / lsq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p.dist(s0 + ab * t)
    };
    let o = |p: Vec2, q: Vec2, r: Vec2| (q - p).cross(r - p);
    let d1 = o(c, d, a);
    let d2 = o(c, d, b);
    let d3 = o(a, b, c);
    let d4 = o(a, b, d);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return 0.0;
    }
    pt_seg(a, c, d)
        .min(pt_seg(b, c, d))
        .min(pt_seg(c, a, b))
        .min(pt_seg(d, a, b))
}

fn shape_clearance(s1: Shape, s2: Shape) -> f32 {
    let pt_seg = |p: Vec2, a: Vec2, b: Vec2| -> f32 {
        let ab = b - a;
        let lsq = ab.len_sq();
        let t = if lsq > 1e-10 {
            ((p - a).dot(ab) / lsq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p.dist(a + ab * t)
    };
    match (s1, s2) {
        (Shape::Segment { a, b, thick: t1 }, Shape::Segment { a: c, b: d, thick: t2 }) => {
            (seg_seg_dist(a, b, c, d) - t1 - t2).max(0.0)
        }
        (Shape::Circle { c, r }, Shape::Segment { a, b, thick })
        | (Shape::Segment { a, b, thick }, Shape::Circle { c, r }) => {
            (pt_seg(c, a, b) - r - thick).max(0.0)
        }
        (Shape::Circle { c: c1, r: r1 }, Shape::Circle { c: c2, r: r2 }) => {
            (c1.dist(c2) - r1 - r2).max(0.0)
        }
        _ => 1.0,
    }
}

fn static_checks(table: &TableDef) {
    let slug = table.id.slug();

    // 1. Footprint area must be 12..=20% of playfield area (0.865 * 1.0)
    let area_pct = table.footprint_area_fraction() * 100.0;
    println!("static [{slug}]: footprint_area={area_pct:.2}% shots={} gates={}", table.shots.len(), table.handles.gates.len());
    assert!(
        (12.0..=20.0).contains(&area_pct),
        "{slug}: footprint area {area_pct:.2}% outside [12, 20]%"
    );

    // 2. Shot count >= 12
    assert!(
        table.shots.len() >= 12,
        "{slug}: shot count {} < 12",
        table.shots.len()
    );

    // 3. Every ramp mouth chute has 2 side walls, a Rubber backstop, and a RampMouth sensor
    assert!(!table.chutes.is_empty(), "{slug}: missing ramp chutes");
    for (ci, ch) in table.chutes.iter().enumerate() {
        assert!(
            table.lower.colliders.iter().any(|c| c.id == ch.left_wall_id),
            "{slug} chute #{ci}: missing left wall"
        );
        assert!(
            table.lower.colliders.iter().any(|c| c.id == ch.right_wall_id),
            "{slug} chute #{ci}: missing right wall"
        );
        assert!(
            table.lower.colliders.iter().any(|c| c.id == ch.backstop_id),
            "{slug} chute #{ci}: missing backstop"
        );
        assert!(
            table.lower.sensors.iter().any(|s| s.id == ch.sensor_id && matches!(s.kind, SensorKind::RampMouth { .. })),
            "{slug} chute #{ci}: missing RampMouth sensor"
        );
    }

    // 4. Ball-passage clearance audit (report any non-zero gap < 0.068 W excluding intentional drain/gate/dynamic pairs)
    let mut tight = Vec::new();
    let lower_static: Vec<_> = table
        .lower
        .colliders
        .iter()
        .filter(|c| !c.is_dynamic() && c.one_way.is_none())
        .collect();
    for i in 0..lower_static.len() {
        for j in (i + 1)..lower_static.len() {
            let a = lower_static[i];
            let b = lower_static[j];
            let gap = shape_clearance(a.shape, b.shape);
            if gap > 0.002 && gap < BALL_PASSAGE_MIN - 0.004 {
                // Ignore intentional closed/joined corner caps, slingshot internal posts, and drop/standup backing gaps
                let both_post_or_wall = matches!(
                    (a.kind, b.kind),
                    (twin_deck_flipper::physics::ColliderKind::Wall, twin_deck_flipper::physics::ColliderKind::Rubber)
                        | (twin_deck_flipper::physics::ColliderKind::Rubber, twin_deck_flipper::physics::ColliderKind::Wall)
                        | (twin_deck_flipper::physics::ColliderKind::Rubber, twin_deck_flipper::physics::ColliderKind::Rubber)
                        | (twin_deck_flipper::physics::ColliderKind::Sling { .. }, twin_deck_flipper::physics::ColliderKind::Rubber)
                        | (twin_deck_flipper::physics::ColliderKind::Rubber, twin_deck_flipper::physics::ColliderKind::Sling { .. })
                        | (twin_deck_flipper::physics::ColliderKind::DropTarget { .. }, _)
                        | (_, twin_deck_flipper::physics::ColliderKind::DropTarget { .. })
                        | (twin_deck_flipper::physics::ColliderKind::Standup { .. }, _)
                        | (_, twin_deck_flipper::physics::ColliderKind::Standup { .. })
                        | (twin_deck_flipper::physics::ColliderKind::RotatingDoor { .. }, _)
                        | (_, twin_deck_flipper::physics::ColliderKind::RotatingDoor { .. })
                        | (twin_deck_flipper::physics::ColliderKind::Wall, twin_deck_flipper::physics::ColliderKind::Wall)
                );
                if !both_post_or_wall {
                    let msg = format!("({},{:?} @ {:?}, {},{:?} @ {:?}, gap={gap:.4})", a.id, a.kind, a.shape, b.id, b.kind, b.shape);
                    tight.push(msg);
                }
            }
        }
    }
    assert!(
        tight.is_empty(),
        "{slug}: narrow ball-passage gaps (< {BALL_PASSAGE_MIN:.3} W): {tight:?}"
    );
}

fn spawn_is_clear(world: &twin_deck_flipper::physics::World, deck: Deck, pos: Vec2) -> bool {
    if !inside_outer_hull(pos) {
        return false;
    }
    if deck == Deck::Lower
        && world.footprint.len() >= 3
        && point_in_poly(pos, &world.footprint)
        && !world.under_lanes.iter().any(|&[mn, mx]| {
            pos.x >= mn.x && pos.x <= mx.x && pos.y >= mn.y && pos.y <= mx.y
        })
    {
        return false;
    }
    if deck == Deck::Upper && (world.footprint.len() < 3 || !point_in_poly(pos, &world.footprint)) {
        return false;
    }
    for c in &world.colliders {
        if c.deck != deck || !c.enabled {
            continue;
        }
        let (cp, thick) = twin_deck_flipper::physics::collide::closest_point(pos, c.shape);
        if pos.dist(cp) < BALL_R + thick + 0.008 {
            return false;
        }
    }
    for fl in &world.flippers {
        if fl.deck != deck {
            continue;
        }
        let tip = fl.tip();
        let ab = tip - fl.pivot;
        let t = ((pos - fl.pivot).dot(ab) / ab.len_sq().max(1e-8)).clamp(0.0, 1.0);
        let q = fl.pivot + ab * t;
        if pos.dist(q) < BALL_R + fl.radius_at(t) + 0.01 {
            return false;
        }
    }
    true
}

#[test]
fn ccd_stress() {
    let mut ccd_failures: Vec<String> = Vec::new();
    for id in TableId::ALL {
        let table = build_table(id);
        static_checks(&table);
        let slug = id.slug();
        let mut rng = Rng::new(0xCCD0_4000 + id.index() as u32 * 997);

        let mut total_tunnels = 0u32;
        let mut total_contain = 0u32;
        let mut total_under = 0u32;
        let mut spawned = 0usize;

        let base_world = table.build_world();
        let mut events = Vec::new();

        // 450 balls on free Lower Deck + 50 balls on Upper Deck = 500 per table (2,000 total)
        let mut targets: Vec<(Deck, Vec2)> = Vec::with_capacity(500);

        let mut tries = 0usize;
        while targets.len() < 450 && tries < 20_000 {
            tries += 1;
            let nx = 0.06 + rng.f32_01() * 0.80;
            let ny = 0.08 + rng.f32_01() * 0.82;
            let p = n_to_world(nx, ny);
            if spawn_is_clear(&base_world, Deck::Lower, p) {
                targets.push((Deck::Lower, p));
            }
        }
        let mut upper_tries = 0usize;
        while targets.len() < 500 && upper_tries < 20_000 {
            upper_tries += 1;
            let nx = 0.08 + rng.f32_01() * 0.78;
            let ny = 0.11 + rng.f32_01() * 0.33;
            let p = n_to_world(nx, ny);
            if spawn_is_clear(&base_world, Deck::Upper, p) {
                targets.push((Deck::Upper, p));
            }
        }
        assert_eq!(targets.len(), 500, "{slug}: could not place 500 clear spawn points (got {})", targets.len());

        // Simulate in batches of 1 (exact isolation, zero ball-ball mask) for 3s each @ random 2-8 Hz flipper toggling
        for (bi, (deck, pos)) in targets.into_iter().enumerate() {
            let mut world = table.build_world();
            let spd = V_MAX * (0.5 + rng.f32_01() * 1.5); // [0.5, 2.0] * V_MAX pre-clamp injection
            let ang = rng.f32_01() * core::f32::consts::TAU;
            let vel = Vec2::from_angle(ang) * spd;
            world.spawn_ball(SpawnPoint::Pos { deck, pos, vel });
            spawned += 1;

            let flip_freq_l = 2.0 + rng.f32_01() * 6.0;
            let flip_freq_r = 2.0 + rng.f32_01() * 6.0;
            for tick in 0..180 {
                let t = tick as f32 * DT_TICK;
                let cmds = [
                    PhysCmd::FlipperTarget { side: Side::Left, up: (t * flip_freq_l).sin() > 0.0 },
                    PhysCmd::FlipperTarget { side: Side::Right, up: (t * flip_freq_r).sin() > 0.0 },
                ];
                world.step(&cmds, &mut events);
                for b in &world.balls {
                    if let BallMode::Free { .. } = b.mode {
                        assert!(
                            inside_outer_hull(b.pos),
                            "{slug} ball #{bi} escaped hull at tick {tick}: {:?}",
                            b.pos
                        );
                    }
                }
                events.clear();
            }
            total_tunnels += world.stats.tunnels;
            total_contain += world.stats.contain_fixes;
            total_under += world.stats.under_deck;
        }

        println!(
            "ccd_stress [{slug}]: balls={spawned} tunnels={total_tunnels} contain_fixes={total_contain} under_deck={total_under}"
        );
        if total_tunnels != 0 { ccd_failures.push(format!("{slug}: tunnels={total_tunnels}")); }
        if total_contain != 0 { ccd_failures.push(format!("{slug}: contain_fixes={total_contain}")); }
        if total_under != 0 { ccd_failures.push(format!("{slug}: under_deck={total_under}")); }
    }
    assert!(ccd_failures.is_empty(), "ccd_stress failures:\n  {}", ccd_failures.join("\n  "));
}

fn dist_ball_to_flipper_blade(pos: Vec2, fl: &twin_deck_flipper::physics::Flipper) -> f32 {
    let tip = fl.tip();
    let ab = tip - fl.pivot;
    let t = ((pos - fl.pivot).dot(ab) / ab.len_sq().max(1e-8)).clamp(0.0, 1.0);
    let q = fl.pivot + ab * t;
    pos.dist(q) - fl.radius_at(t)
}

#[test]
fn bot_play() {
    let mut md = String::from("# Twin-Deck Flipper v0.4.1 — Gameplay Analysis\n\n");
    md.push_str("| Table | Mean (s) | Median (s) | Mean Spd | Peak Spd | <3s Drains | L-Out / C / R-Out | Azimuth Spread | Cradles | WD/ball | Tunnels / Contain / Under |\n");
    md.push_str("|---|---|---|---|---|---|---|---|---|---|---|\n");

    let mut all_shot_sections = String::new();

    let mut failures: Vec<String> = Vec::new();
    for id in TableId::ALL {
        let table = build_table(id);
        let slug = id.slug();
        let mut rng = Rng::new(0xB070_4000 + id.index() as u32 * 1337);

        let mut durations = Vec::with_capacity(50);
        let mut fast_drains = 0u32;
        let mut drain_l = 0u32;
        let mut drain_c = 0u32;
        let mut drain_r = 0u32;
        let mut total_tunnels = 0u32;
        let mut total_contain = 0u32;
        let mut total_under = 0u32;
        let mut total_wd = 0u32;
        let mut total_cradles = 0u32;
        let mut speed_sum = 0.0f64;
        let mut speed_samples = 0u64;
        let mut peak_speed = 0.0f32;
        let mut launch_azimuths_deg: Vec<f32> = Vec::new();

        let mut shot_hits: HashMap<&'static str, u32> = HashMap::new();
        for s in &table.shots {
            shot_hits.insert(s.name, 0);
        }
        let mut gate_passes: HashMap<u32, u32> = HashMap::new();
        for &gid in &table.handles.gates {
            gate_passes.insert(gid, 0);
        }

        let upper_fl_ids: Vec<u32> = table.upper.flippers.iter().map(|f| f.id).collect();
        let lower_fl_ids: Vec<u32> = table
            .lower
            .flippers
            .iter()
            .filter(|f| f.len > 0.11)
            .map(|f| f.id)
            .collect();

        let mut events = Vec::new();
        const BALLS: usize = 50;
        const MAX_TICKS: usize = 180 * 60; // 180s cap

        let mut game = twin_deck_flipper::game::Game::new(id, 0xB070_9000);
        let mut world = table.build_world();

        for ball_i in 0..BALLS {
            if ball_i % 3 == 0 {
                game = twin_deck_flipper::game::Game::new(id, 0xB070_9000 + ball_i as u32);
                game.start_game(1, &table, &mut world);
            } else {
                game.prepare_turn(&table, &mut world, false);
            }
            game.phase = twin_deck_flipper::game::GamePhase::Live;
            game.ball_save.cancel();

            // Plunge power: uniform segments 4..=12, 20% in skill-shot band (6..=8)
            let power = if ball_i % 5 == 0 {
                0.50 + rng.f32_01() * 0.25
            } else {
                (4.0 + rng.f32_01() * 8.0) / 12.0
            };

            let mut left_hold_timer = 0.0f32;
            let mut right_hold_timer = 0.0f32;
            let mut left_delay = 0.0f32;
            let mut right_delay = 0.0f32;
            let mut left_pending = false;
            let mut right_pending = false;
            let mut left_release_flip = false;
            let mut right_release_flip = false;
            let mut last_lower_flip_tick: Option<(usize, u32)> = None;
            let mut entered_upper_this_ball = false;
            let mut drained_pos = None;
            let mut play_ticks = 0usize;
            let mut prev_fl_l = false;
            let mut prev_fl_r = false;

            let mut last_outlane: Option<Side> = None;
            for tick in 0..MAX_TICKS {
                // Keep ball save strictly disabled for duration stats (§7.2)
                game.ball_save.cancel();

                // Tick bot timers
                if left_hold_timer > 0.0 {
                    left_hold_timer -= DT_TICK;
                    if left_hold_timer <= 0.0 {
                        left_release_flip = true;
                        left_delay = 0.025;
                    }
                }
                if right_hold_timer > 0.0 {
                    right_hold_timer -= DT_TICK;
                    if right_hold_timer <= 0.0 {
                        right_release_flip = true;
                        right_delay = 0.025;
                    }
                }

                let mut flip_l_now = left_hold_timer > 0.0;
                let mut flip_r_now = right_hold_timer > 0.0;

                if let Some(b) = world.balls.first() {
                    if let BallMode::Free { deck } = b.mode {
                        for fl in &world.flippers {
                            if fl.deck != deck {
                                continue;
                            }
                            let d = dist_ball_to_flipper_blade(b.pos, fl);
                            let approach_spd = b.vel.y.max(0.0);
                            let approaching = b.vel.y > -0.15;
                            // Exact §7.2 math: flip at BALL_R + 0.03 with U(-25, +25)ms offset
                            let trigger_d = BALL_R + 0.03 + approach_spd * 0.025;
                            if d < trigger_d && approaching {
                                match fl.side {
                                    Side::Left => {
                                        if left_hold_timer <= 0.0 && !left_pending {
                                            if rng.f32_01() < 0.40 {
                                                left_hold_timer = 0.30 + rng.f32_01() * 0.60;
                                                flip_l_now = true;
                                            } else {
                                                left_pending = true;
                                                left_delay = rng.f32_01() * 0.050;
                                            }
                                        }
                                    }
                                    Side::Right => {
                                        if right_hold_timer <= 0.0 && !right_pending {
                                            if rng.f32_01() < 0.40 {
                                                right_hold_timer = 0.30 + rng.f32_01() * 0.60;
                                                flip_r_now = true;
                                            } else {
                                                right_pending = true;
                                                right_delay = rng.f32_01() * 0.050;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if left_pending {
                    left_delay -= DT_TICK;
                    if left_delay <= 0.0 {
                        flip_l_now = true;
                        left_pending = false;
                    }
                }
                if right_pending {
                    right_delay -= DT_TICK;
                    if right_delay <= 0.0 {
                        flip_r_now = true;
                        right_pending = false;
                    }
                }
                if left_release_flip {
                    left_delay -= DT_TICK;
                    if left_delay <= 0.0 {
                        flip_l_now = true;
                        left_release_flip = false;
                    } else {
                        flip_l_now = false;
                    }
                }
                if right_release_flip {
                    right_delay -= DT_TICK;
                    if right_delay <= 0.0 {
                        flip_r_now = true;
                        right_release_flip = false;
                    } else {
                        flip_r_now = false;
                    }
                }

                let input = twin_deck_flipper::game::InputFrame {
                    left_flipper: flip_l_now,
                    right_flipper: flip_r_now,
                    left_just_pressed: flip_l_now && !prev_fl_l,
                    right_just_pressed: flip_r_now && !prev_fl_r,
                    plunger_released: tick == 0,
                    launch_power: if tick == 0 { power } else { 0.0 },
                    ..Default::default()
                };
                prev_fl_l = flip_l_now;
                prev_fl_r = flip_r_now;

                let cmds = game.pre_tick(&input, &table, &world);
                world.step(&cmds, &mut events);
                game.handle(&events, &table, &mut world);
                game.ball_save.cancel();
                play_ticks = tick + 1;

                // Capture launch azimuth shortly after lower flipper hits
                if let Some((ht, _fid)) = last_lower_flip_tick {
                    if tick == ht + 3 {
                        if let Some(b) = world.balls.first() {
                            if b.vel.y < -0.5 {
                                let az = b.vel.x.atan2(-b.vel.y).to_degrees();
                                launch_azimuths_deg.push(az);
                            }
                        }
                        last_lower_flip_tick = None;
                    }
                }

                for ev in &events {
                    match *ev {
                        PhysEvent::SensorEnter { sensor, .. } => {
                            for s in &table.shots {
                                match &s.kind {
                                    ShotTarget::Sensor(sid) if *sid == sensor => {
                                        *shot_hits.entry(s.name).or_insert(0) += 1;
                                    }
                                    ShotTarget::AnySensor(list) if list.contains(&sensor) => {
                                        *shot_hits.entry(s.name).or_insert(0) += 1;
                                    }
                                    _ => {}
                                }
                            }
                        }
                        PhysEvent::Hit { collider, .. } => {
                            for s in &table.shots {
                                match &s.kind {
                                    ShotTarget::Collider(cid) if *cid == collider => {
                                        *shot_hits.entry(s.name).or_insert(0) += 1;
                                    }
                                    ShotTarget::AnyCollider(list) if list.contains(&collider) => {
                                        *shot_hits.entry(s.name).or_insert(0) += 1;
                                    }
                                    _ => {}
                                }
                            }
                        }
                        PhysEvent::Captured { hole, .. } => {
                            for s in &table.shots {
                                if let ShotTarget::Hole(hid) = s.kind {
                                    if hid == hole {
                                        *shot_hits.entry(s.name).or_insert(0) += 1;
                                    }
                                }
                            }
                        }
                        PhysEvent::FlipperHit { flipper, speed, .. } => {
                            if upper_fl_ids.contains(&flipper) {
                                for s in &table.shots {
                                    if s.kind == ShotTarget::UpperFlipperHit {
                                        *shot_hits.entry(s.name).or_insert(0) += 1;
                                    }
                                }
                            } else if lower_fl_ids.contains(&flipper) && speed > 0.45 {
                                last_lower_flip_tick = Some((tick, flipper));
                            }
                        }
                        PhysEvent::GatePass { collider, .. } => {
                            *gate_passes.entry(collider).or_insert(0) += 1;
                        }
                        PhysEvent::DeckChange { to: Deck::Upper, .. } => {
                            entered_upper_this_ball = true;
                            for s in &table.shots {
                                if s.kind == ShotTarget::UpperDeckEntry {
                                    *shot_hits.entry(s.name).or_insert(0) += 1;
                                }
                            }
                        }
                        PhysEvent::Drained { pos, .. } => {
                            drained_pos = Some(pos);
                        }
                        _ => {}
                    }
                }
                events.clear();

                if let Some(b) = world.balls.first() {
                    if let BallMode::Free { deck: Deck::Lower } = b.mode {
                        let spd = b.vel.len();
                        speed_sum += spd as f64;
                        speed_samples += 1;
                        if spd > peak_speed {
                            peak_speed = spd;
                        }
                        let ny = b.pos.y * 0.5;
                        if (0.76..0.88).contains(&ny) {
                            if b.pos.x < 0.118 {
                                last_outlane = Some(Side::Left);
                            } else if b.pos.x > 0.782 && b.pos.x < 0.885 {
                                last_outlane = Some(Side::Right);
                            }
                        } else if ny < 0.70 {
                            last_outlane = None;
                        }
                    } else if let BallMode::Free { deck: Deck::Upper } = b.mode {
                        let spd = b.vel.len();
                        speed_sum += spd as f64;
                        speed_samples += 1;
                        if spd > peak_speed {
                            peak_speed = spd;
                        }
                    }
                }
                if drained_pos.is_some() || world.balls.is_empty() {
                    break;
                }
            }
            let _ = entered_upper_this_ball;
            let dur = play_ticks as f32 * DT_TICK;
            durations.push(dur);
            if dur < 3.0 && drained_pos.is_some() {
                fast_drains += 1;
            }
            if drained_pos.is_some() {
                match last_outlane {
                    Some(Side::Left) => drain_l += 1,
                    Some(Side::Right) => drain_r += 1,
                    None => drain_c += 1,
                }
            }
            total_tunnels += world.stats.tunnels;
            total_contain += world.stats.contain_fixes;
            total_under += world.stats.under_deck;
            total_wd += world.stats.watchdog_kicks;
            total_cradles += world.stats.cradles;
        }

        durations.sort_by(|a, b| a.total_cmp(b));
        let mean_dur = durations.iter().sum::<f32>() / BALLS as f32;
        let median_dur = durations[BALLS / 2];
        let total_drains = (drain_l + drain_c + drain_r).max(1);
        let left_pct = (drain_l as f32 / total_drains as f32) * 100.0;
        let wd_per_ball = total_wd as f32 / BALLS as f32;

        let (min_az, max_az) = if launch_azimuths_deg.is_empty() {
            (0.0f32, 0.0f32)
        } else {
            launch_azimuths_deg
                .iter()
                .fold((f32::MAX, f32::MIN), |(mn, mx), &v| (mn.min(v), mx.max(v)))
        };
        let az_spread = (max_az - min_az).max(0.0);

        let mean_speed = if speed_samples > 0 {
            (speed_sum / speed_samples as f64) as f32
        } else {
            0.0
        };
        println!(
            "bot_play [{slug}]: mean={mean_dur:.2}s median={median_dur:.2}s mean_spd={mean_speed:.2} peak_spd={peak_speed:.2} fast_drains={fast_drains} drains=(L:{drain_l},C:{drain_c},R:{drain_r}) left_pct={left_pct:.1}% az_spread={az_spread:.1}deg cradles={total_cradles} wd/ball={wd_per_ball:.3} tunnels={total_tunnels} contain={total_contain} under={total_under}"
        );
        for s in &table.shots {
            println!("    shot {:<22} hits={}", s.name, shot_hits.get(s.name).copied().unwrap_or(0));
        }
        for (gi, &gid) in table.handles.gates.iter().enumerate() {
            println!("    gate #{gi:<2} (id={gid:<3})          passes={}", gate_passes.get(&gid).copied().unwrap_or(0));
        }

        md.push_str(&format!(
            "| {} | {:.2} | {:.2} | {:.2} | {:.2} | {} | {} / {} / {} | {:.1} deg | {} | {:.3} | {} / {} / {} |\n",
            table.name,
            mean_dur,
            median_dur,
            mean_speed,
            peak_speed,
            fast_drains,
            drain_l,
            drain_c,
            drain_r,
            az_spread,
            total_cradles,
            wd_per_ball,
            total_tunnels,
            total_contain,
            total_under
        ));
        all_shot_sections.push_str(&format!("\n### {}\n\n| Shot / Gate | Hits / Passes |\n|---|---|\n", table.name));
        for s in &table.shots {
            all_shot_sections.push_str(&format!(
                "| `{}` | {} |\n",
                s.name,
                shot_hits.get(s.name).copied().unwrap_or(0)
            ));
        }
        for (gi, &gid) in table.handles.gates.iter().enumerate() {
            all_shot_sections.push_str(&format!(
                "| `gate_{gi}` (id {gid}) | {} |\n",
                gate_passes.get(&gid).copied().unwrap_or(0)
            ));
        }

        if total_tunnels != 0 { failures.push(format!("{slug}: tunnels={total_tunnels}")); }
        if total_contain != 0 { failures.push(format!("{slug}: contain_fixes={total_contain}")); }
        if total_under != 0 { failures.push(format!("{slug}: under_deck={total_under}")); }
        if fast_drains != 0 { failures.push(format!("{slug}: fast_drains={fast_drains}")); }
        if left_pct > 40.0 { failures.push(format!("{slug}: left_pct={left_pct:.1}% > 40%")); }
        if mean_dur < 15.0 { failures.push(format!("{slug}: mean_dur={mean_dur:.2}s < 15s")); }
        if wd_per_ball > 0.05 { failures.push(format!("{slug}: wd_per_ball={wd_per_ball:.3} > 0.05")); }
        if az_spread < 70.0 { failures.push(format!("{slug}: az_spread={az_spread:.1} < 70")); }
        if total_cradles < 25 { failures.push(format!("{slug}: cradles={total_cradles} < 25")); }
        for s in &table.shots {
            let h = shot_hits.get(s.name).copied().unwrap_or(0);
            if h < 3 {
                failures.push(format!("{slug}: shot '{}' only hit {h} times (< 3)", s.name));
            }
        }
        for (gi, &gid) in table.handles.gates.iter().enumerate() {
            let p = gate_passes.get(&gid).copied().unwrap_or(0);
            if p < 1 {
                failures.push(format!("{slug}: gate #{gi} (id={gid}) never traversed ({p} passes)"));
            }
        }
    }

    md.push_str(&all_shot_sections);
    let out_path = Path::new("target/gameplay-analysis.md");
    if let Some(p) = out_path.parent() {
        let _ = fs::create_dir_all(p);
    }
    fs::write(out_path, md).expect("write target/gameplay-analysis.md");
    println!("Wrote target/gameplay-analysis.md");
    assert!(failures.is_empty(), "bot_play failures:\n  {}", failures.join("\n  "));
}
