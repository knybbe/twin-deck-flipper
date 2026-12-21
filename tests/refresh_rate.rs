use twin_deck_flipper::app::clock::{ball_speed_for, BALL_SPEED_FAST, BALL_SPEED_RELAXED, BALL_SPEED_STANDARD};
use twin_deck_flipper::app::App;
use twin_deck_flipper::physics::DT_TICK;
use twin_deck_flipper::tables::TableId;

fn launched(mode: &str) -> App {
    let mut app = App::new(TableId::SaunaFrost, 7, true);
    app.set_ball_speed(mode);
    app.start_game(1);
    app.input_plunger_released = true;
    app.input_launch_power = 0.8;
    app
}

fn run_real(hz: u32, seconds: f32, mode: &str) -> f32 {
    let mut app = launched(mode);
    let frames = (hz as f32 * seconds).round() as u32;
    for _ in 0..frames {
        app.step_frame(1.0 / hz as f32);
    }
    app.world.sim_time
}

fn run_to_sim(hz: u32, sim_target: f32, mode: &str) -> (f32, f32, f32) {
    let mut app = launched(mode);
    while app.world.sim_time + 1e-6 < sim_target {
        app.step_frame(1.0 / hz as f32);
    }
    let b = app.world.balls[0].pos;
    (app.world.sim_time, b.x, b.y)
}

#[test]
fn speed_scales_are_exact() {
    assert_eq!(BALL_SPEED_RELAXED, 0.50);
    assert_eq!(BALL_SPEED_STANDARD, 0.65);
    assert_eq!(BALL_SPEED_FAST, 0.95);
    assert_eq!(ball_speed_for("unknown").0, "standard");
}

#[test]
fn refresh_rate_invariance_60_90_120_144() {
    for mode in ["relaxed", "standard", "fast"] {
        let k = ball_speed_for(mode).1;
        let base = run_real(60, 3.0, mode);
        assert!((base - 3.0 * k).abs() <= DT_TICK + 1e-3, "{mode}: 60Hz sim {base} vs {}", 3.0 * k);
        for hz in [90, 120, 144] {
            let t = run_real(hz, 3.0, mode);
            assert!((t - base).abs() <= DT_TICK + 1e-4, "{mode} {hz}Hz elapsed sim {t} vs 60Hz {base}");
        }
        let a = run_to_sim(60, 1.5 * k, mode);
        for hz in [90, 120, 144] {
            let b = run_to_sim(hz, 1.5 * k, mode);
            assert!((a.0 - b.0).abs() < 1e-5, "{mode} {hz}Hz tick count differs");
            assert!((a.1 - b.1).abs() < 1e-5 && (a.2 - b.2).abs() < 1e-5, "{mode} {hz}Hz trajectory differs");
        }
        println!("{mode}: scale {k}, 3s real -> {base:.3}s sim at 60/90/120/144 Hz, identical trajectory");
    }
}
