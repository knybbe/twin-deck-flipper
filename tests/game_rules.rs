use twin_deck_flipper::app::App;
use twin_deck_flipper::game::{Game, GamePhase, InputFrame, TiltLevel};
use twin_deck_flipper::physics::{PhysCmd, SpawnPoint};
use twin_deck_flipper::tables::{build_table, TableId};

#[test]
fn nudge_cooldown_and_tilt_progression() {
    let table = build_table(TableId::CanyonVault);
    let mut world = table.build_world();
    let mut game = Game::new(TableId::CanyonVault, 123);
    game.start_game(1, &table, &mut world);
    game.phase = GamePhase::Live;
    world.balls.clear();
    world.spawn_ball(SpawnPoint::Pos {
        deck: twin_deck_flipper::physics::Deck::Lower,
        pos: twin_deck_flipper::physics::n_to_world(0.45, 0.70),
        vel: twin_deck_flipper::physics::Vec2::ZERO,
    });

    let nudge = InputFrame { nudge_left: true, ..Default::default() };
    let idle = InputFrame::default();

    // 1st nudge -> WARNING
    game.pre_tick(&nudge, &table, &world);
    assert_eq!(game.tilt.level(), TiltLevel::Warning);

    // Immediate nudge during cooldown -> ignored!
    game.pre_tick(&nudge, &table, &world);
    assert_eq!(game.tilt.level(), TiltLevel::Warning);

    // Wait out 0.35 s cooldown (24 ticks)
    for _ in 0..24 {
        game.pre_tick(&idle, &table, &world);
    }

    // 2nd nudge -> DANGER
    game.pre_tick(&nudge, &table, &world);
    assert_eq!(game.tilt.level(), TiltLevel::Danger);

    for _ in 0..24 {
        game.pre_tick(&idle, &table, &world);
    }

    // 3rd nudge -> TILT + flippers locked + bonus forfeited
    let cmds = game.pre_tick(&nudge, &table, &world);
    assert_eq!(game.tilt.level(), TiltLevel::Tilted);
    assert!(cmds.iter().any(|c| matches!(c, PhysCmd::LockFlippers(true))));

    game.begin_bonus_tally(&table);
    assert!(game.bonus.tilted);
    assert_eq!(game.bonus.grand_total, 0);
}

#[test]
fn upward_nudge_emits_cmd_and_applies_impulse() {
    let table = build_table(TableId::SaunaFrost);
    let mut world = table.build_world();
    let mut game = Game::new(TableId::SaunaFrost, 99);
    game.start_game(1, &table, &mut world);
    game.phase = GamePhase::Live;
    world.balls.clear();
    world.spawn_ball(SpawnPoint::Pos {
        deck: twin_deck_flipper::physics::Deck::Lower,
        pos: twin_deck_flipper::physics::n_to_world(0.45, 0.70),
        vel: twin_deck_flipper::physics::Vec2::ZERO,
    });

    let nudge_up = InputFrame { nudge_up: true, ..Default::default() };
    let cmds = game.pre_tick(&nudge_up, &table, &world);
    assert_eq!(game.tilt.level(), TiltLevel::Warning);
    assert!(cmds.iter().any(|c| matches!(c, PhysCmd::NudgeUp)));

    let mut events = Vec::new();
    for cmd in cmds {
        world.apply_cmd(cmd, &mut events);
    }
    assert!(world.balls[0].vel.y < -0.3);
    assert_eq!(world.balls[0].vel.x, 0.0);
}

#[test]
fn multiball_spawn_and_app_loop() {
    let mut app = App::new(TableId::CanyonVault, 42, true);
    app.debug_spawn_multiball(4);
    assert_eq!(app.world.balls.len(), 4);
    assert!(app.game.multiball.active);
    for _ in 0..15 {
        let _ = app.step_frame(1.0 / 60.0);
    }
    let st = app.debug_state_json();
    assert!(st.contains("\"multiball\":true"));
}

#[test]
fn pass_and_play_turn_rotation_no_ai() {
    let table = build_table(TableId::SaunaFrost);
    let mut world = table.build_world();
    let mut game = Game::new(TableId::SaunaFrost, 7);
    game.start_game(3, &table, &mut world);
    assert_eq!(game.players.len(), 3);
    assert_eq!(game.phase, GamePhase::PassCard);
    assert_eq!(game.current_player, 0);

    game.begin_bonus_tally(&table);
    game.bonus.skip();
    game.finish_bonus_and_advance(&table, &mut world);
    assert_eq!(game.current_player, 1);
    assert_eq!(game.players[1].ball, 1);
}
