use crate::game::{Game, GamePhase, InputFrame, SfxEvent};
use crate::physics::{BallMode, Deck, PhysEvent, SpawnPoint, World, DT_TICK};
use crate::render::camera::{table_to_world, Camera};
use crate::render::particles::ParticleGpu;
use crate::render::scene::{build_frame_scene, FrameScene};
use crate::render::{EnvMapData, InterpState, LightRig, ParticleSystem, QualityMode, RenderTheme, ThemeMode};
use crate::tables::geom3::to_table3;
use crate::tables::{build_table, TableDef, TableId};
use glam::Vec3;

pub struct App {
    pub table: TableDef,
    pub world: World,
    pub game: Game,
    pub interp: InterpState,
    pub lights: LightRig,
    pub particles: ParticleSystem,
    pub theme_mode: ThemeMode,
    pub system_dark: bool,
    pub quality: QualityMode,
    pub env_cache: EnvMapData,
    pub accumulator: f32,
    pub dropped_ticks: u32,
    pub shake_vel: [f32; 2],
    pub shake_pos: [f32; 2],
    pub freeze_time: Option<f32>,
    pub speed_mul: u32,
    pub hud_dirty: bool,
    pub table_dirty: bool,
    pub env_dirty: bool,
    pub particle_buf: Vec<ParticleGpu>,
    pub input_latched_left: bool,
    pub input_latched_right: bool,
    pub input_nudge_left: bool,
    pub input_nudge_right: bool,
    pub input_nudge_up: bool,
    pub input_plunger_released: bool,
    pub input_launch_power: f32,
    pub input_left_held: bool,
    pub input_right_held: bool,
    pub input_plunger_held: bool,
    pub input_plunger_drag: Option<f32>,
}

impl App {
    pub fn new(initial_table: TableId, seed: u32, system_dark: bool) -> Self {
        let table = build_table(initial_table);
        let mut world = table.build_world();
        let mut game = Game::new(initial_table, seed);
        // Spawn a showcase ball in the plunger lane so live table preview behind picker looks authentic
        world.spawn_ball(SpawnPoint::Plunger);
        game.update_inserts(&table);
        let mut interp = InterpState::default();
        interp.snapshot(&world, &table);
        let env_cache = EnvMapData::generate(initial_table, system_dark);

        Self {
            table,
            world,
            game,
            interp,
            lights: LightRig::default(),
            particles: ParticleSystem::new(seed ^ 0x51EA_1234),
            theme_mode: ThemeMode::Auto,
            system_dark,
            quality: QualityMode::Auto,
            env_cache,
            accumulator: 0.0,
            dropped_ticks: 0,
            shake_vel: [0.0; 2],
            shake_pos: [0.0; 2],
            freeze_time: None,
            speed_mul: 1,
            hud_dirty: true,
            table_dirty: true,
            env_dirty: true,
            particle_buf: Vec::with_capacity(256),
            input_latched_left: false,
            input_latched_right: false,
            input_nudge_left: false,
            input_nudge_right: false,
            input_nudge_up: false,
            input_plunger_released: false,
            input_launch_power: 0.0,
            input_left_held: false,
            input_right_held: false,
            input_plunger_held: false,
            input_plunger_drag: None,
        }
    }

    pub fn is_dark(&self) -> bool {
        match self.theme_mode {
            ThemeMode::Auto => self.system_dark,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        }
    }

    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        let was_dark = self.is_dark();
        self.theme_mode = mode;
        if self.is_dark() != was_dark {
            self.env_cache = EnvMapData::generate(self.table.id, self.is_dark());
            self.env_dirty = true;
        }
        self.hud_dirty = true;
    }

    pub fn set_system_dark(&mut self, dark: bool) {
        let was_dark = self.is_dark();
        self.system_dark = dark;
        if self.is_dark() != was_dark {
            self.env_cache = EnvMapData::generate(self.table.id, self.is_dark());
            self.env_dirty = true;
        }
    }

    pub fn set_table(&mut self, id: TableId) {
        if self.table.id == id {
            return;
        }
        self.table = build_table(id);
        self.world = self.table.build_world();
        self.game.table_id = id;
        self.world.spawn_ball(SpawnPoint::Plunger);
        self.game.update_inserts(&self.table);
        self.interp = InterpState::default();
        self.interp.snapshot(&self.world, &self.table);
        self.particles.clear();
        self.lights.flashes.clear();
        self.env_cache = EnvMapData::generate(id, self.is_dark());
        self.table_dirty = true;
        self.env_dirty = true;
        self.hud_dirty = true;
    }

    pub fn start_game(&mut self, num_players: usize) {
        self.particles.clear();
        self.lights.flashes.clear();
        self.game.start_game(num_players, &self.table, &mut self.world);
        self.interp = InterpState::default();
        self.interp.snapshot(&self.world, &self.table);
        self.hud_dirty = true;
    }

    pub fn debug_launch_ball(&mut self, power: f32) {
        if self.game.phase == GamePhase::TablePicker || self.game.phase == GamePhase::GameOver {
            self.start_game(1);
        }
        if self.game.phase == GamePhase::PassCard {
            self.game.phase = GamePhase::BallReady;
        }
        if !self.world.balls.iter().any(|b| matches!(b.mode, BallMode::InPlunger)) {
            self.world.spawn_ball(SpawnPoint::Plunger);
        }
        self.input_launch_power = power.clamp(0.55, 1.0);
        self.input_plunger_released = true;
        self.hud_dirty = true;
    }

    pub fn debug_spawn_multiball(&mut self, count: usize) {
        if self.game.phase == GamePhase::TablePicker || self.game.phase == GamePhase::GameOver {
            self.start_game(1);
        }
        self.game.phase = GamePhase::Live;
        let target = count.clamp(2, 4);
        let spots = [
            (Deck::Lower, 0.34, 0.56, 0.4, -1.2),
            (Deck::Lower, 0.56, 0.56, -0.5, -1.0),
            (Deck::Upper, 0.38, 0.25, 0.6, 0.4),
            (Deck::Upper, 0.55, 0.24, -0.6, 0.3),
        ];
        let mut i = 0;
        while self.world.balls.len() < target && i < spots.len() {
            let (deck, nx, ny, vx, vy) = spots[i];
            self.world.spawn_ball(SpawnPoint::Pos {
                deck,
                pos: crate::physics::n_to_world(nx, ny),
                vel: crate::physics::Vec2::new(vx, vy),
            });
            i += 1;
        }
        self.game.multiball.start(target as u8, self.world.balls.len());
        self.game.multiball.pending_spawns = 0;
        self.game.set_banner("MULTIBALL", 2.0);
        self.game.update_inserts(&self.table);
        self.hud_dirty = true;
    }

    pub fn step_frame(&mut self, dt_secs: f32) -> Vec<SfxEvent> {
        let dt_clamped = dt_secs.clamp(0.0, 0.1);
        self.accumulator += dt_clamped;
        let mut ticks = 0u32;
        let max_ticks = 4 * self.speed_mul.clamp(1, 8);
        let mut all_events = Vec::new();

        while self.accumulator >= DT_TICK && ticks < max_ticks {
            self.accumulator -= DT_TICK;
            ticks += 1;

            let input = InputFrame {
                left_flipper: self.input_left_held,
                right_flipper: self.input_right_held,
                left_just_pressed: self.input_latched_left,
                right_just_pressed: self.input_latched_right,
                nudge_left: self.input_nudge_left,
                nudge_right: self.input_nudge_right,
                nudge_up: self.input_nudge_up,
                plunger_held: self.input_plunger_held,
                plunger_drag: self.input_plunger_drag,
                plunger_released: self.input_plunger_released,
                launch_power: self.input_launch_power,
            };
            self.input_latched_left = false;
            self.input_latched_right = false;
            self.input_nudge_left = false;
            self.input_nudge_right = false;
            self.input_nudge_up = false;
            self.input_plunger_released = false;
            self.input_launch_power = 0.0;

            let cmds = self.game.pre_tick(&input, &self.table, &self.world);
            if self.game.pending_turn_advance {
                self.game.pending_turn_advance = false;
                self.game.finish_bonus_and_advance(&self.table, &mut self.world);
                self.hud_dirty = true;
            }
            if !self.game.paused && matches!(self.game.phase, GamePhase::BallReady | GamePhase::Live) {
                self.world.step(&cmds, &mut all_events);
                self.game.handle(&all_events, &self.table, &mut self.world);
            }

            // Emit impact light flashes and particles from physics + game FX
            for ev in &all_events {
                if let PhysEvent::Hit { pos, deck, speed, .. } = *ev {
                    if speed > 0.45 {
                        let z = if deck == Deck::Lower { 0.04 } else { 0.20 };
                        let wp = table_to_world(Vec3::from_array(to_table3(pos.x, pos.y * 0.5, z)));
                        self.lights.add_flash(wp, self.table.art.palette.glow, (speed * 1.4).min(5.0), 0.22);
                    }
                }
            }
            all_events.clear();

            for fx in self.game.fx_queue.drain(..) {
                match fx.kind {
                    crate::game::FxKind::NudgeLeft => self.shake_vel[0] += 0.26,
                    crate::game::FxKind::NudgeRight => self.shake_vel[0] -= 0.26,
                    crate::game::FxKind::NudgeUp => self.shake_vel[1] -= 0.26,
                    _ => self.particles.spawn_fx(&fx, &self.table),
                }
            }

            // Spring-damped cabinet nudge shake
            let k = 140.0f32;
            let damp = 14.0f32;
            for ax in 0..2 {
                let acc = -k * self.shake_pos[ax] - damp * self.shake_vel[ax];
                self.shake_vel[ax] += acc * DT_TICK;
                self.shake_pos[ax] += self.shake_vel[ax] * DT_TICK;
            }

            self.lights.tick(DT_TICK);
            self.particles.tick(DT_TICK, &self.table);
            self.interp.snapshot(&self.world, &self.table);
            self.hud_dirty = true;
        }

        if self.accumulator >= DT_TICK {
            self.accumulator %= DT_TICK;
            self.dropped_ticks += 1;
        }

        std::mem::take(&mut self.game.sfx_queue)
    }

    pub fn build_scene(&mut self, width: u32, height: u32, encode_srgb: bool) -> FrameScene {
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let cam = Camera::fit_cabinet(aspect, self.shake_pos[0], self.shake_pos[1]);
        let theme = RenderTheme::from_dark(self.is_dark());
        let anim_t = self.freeze_time.unwrap_or(self.game.time);
        self.particles.pack_gpu(&mut self.particle_buf);
        build_frame_scene(
            &self.table,
            &self.game,
            &self.world,
            &self.interp,
            &cam,
            &theme,
            &mut self.lights,
            self.env_cache.sh9,
            self.particle_buf.clone(),
            anim_t,
            self.shake_pos,
            encode_srgb,
        )
    }

    pub fn debug_state_json(&self) -> String {
        let balls: Vec<String> = self
            .world
            .balls
            .iter()
            .map(|b| {
                let deck = match b.mode {
                    BallMode::Free { deck: Deck::Lower } => "lower",
                    BallMode::Free { deck: Deck::Upper } => "upper",
                    BallMode::Transit { .. } => "transit",
                    BallMode::Captured { .. } => "captured",
                    BallMode::InPlunger => "plunger",
                };
                format!(
                    r#"{{"id":{},"deck":"{}","nx":{:.4},"ny":{:.4},"vx":{:.3},"vy":{:.3}}}"#,
                    b.id,
                    deck,
                    b.pos.x,
                    b.pos.y * 0.5,
                    b.vel.x,
                    b.vel.y
                )
            })
            .collect();
        let p = self.game.cur_player();
        format!(
            r#"{{"table":"{}","phase":"{:?}","score":{},"ball":{},"player":{},"players":{},"mult":{},"tilt":"{:?}","ballSave":{},"multiball":{},"paused":{},"droppedTicks":{},"balls":[{}]}}"#,
            self.table.id.slug(),
            self.game.phase,
            p.score,
            p.ball,
            self.game.current_player + 1,
            self.game.players.len(),
            self.game.scoring.eff_mult(),
            self.game.tilt.level(),
            self.game.ball_save.is_active(),
            self.game.multiball.active,
            self.game.paused,
            self.dropped_ticks,
            balls.join(",")
        )
    }
}
