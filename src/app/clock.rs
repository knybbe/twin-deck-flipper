use crate::game::{Game, GamePhase, InputFrame, SfxEvent};
use crate::physics::{BallMode, Deck, PhysEvent, SpawnPoint, World, DT_TICK};
use crate::render::camera::{table_to_world, Camera};
use crate::render::particles::ParticleGpu;
use crate::render::scene::{build_frame_scene, FrameScene};
use crate::render::texgen::ArtImage;
use crate::render::{EnvMapData, InterpState, LightRig, ParticleSystem, QualityMode, RenderTheme, ThemeMode};
use crate::tables::geom3::to_table3;
use crate::tables::{build_table, TableDef, TableId};
use glam::{Vec3, Vec4};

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
    pub art: [Option<ArtImage>; 4],
    pub accumulator: f32,
    pub dropped_ticks: u32,
    pub shake_vel: [f32; 2],
    pub shake_pos: [f32; 2],
    pub freeze_time: Option<f32>,
    pub speed_mul: u32,
    pub ball_speed_mode: &'static str,
    pub ball_speed_scale: f32,
    pub last_aspect: f32,
    pub hud_dirty: bool,
    pub table_dirty: bool,
    pub lower_art_dirty: bool,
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
            art: [None, None, None, None],
            accumulator: 0.0,
            dropped_ticks: 0,
            shake_vel: [0.0; 2],
            shake_pos: [0.0; 2],
            freeze_time: None,
            speed_mul: 1,
            ball_speed_mode: "standard",
            ball_speed_scale: BALL_SPEED_STANDARD,
            last_aspect: 16.0 / 9.0,
            hud_dirty: true,
            table_dirty: true,
            lower_art_dirty: false,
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

    pub fn active_art(&self) -> Option<&ArtImage> {
        self.art[self.table.id.index()].as_ref()
    }

    pub fn set_playfield_art(&mut self, table_idx: usize, w: u32, h: u32, rgba: Vec<u8>) {
        if table_idx >= 4 {
            return;
        }
        self.art[table_idx] = Some(ArtImage { w, h, rgba });
        if self.table.id.index() == table_idx {
            self.lower_art_dirty = true;
            self.hud_dirty = true;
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

    pub fn set_ball_speed(&mut self, mode: &str) {
        let (m, k) = ball_speed_for(mode);
        self.ball_speed_mode = m;
        self.ball_speed_scale = k;
        self.hud_dirty = true;
    }

    pub fn set_table(&mut self, id: TableId) {
        if self.table.id == id {
            return;
        }
        self.table = build_table(id);
        self.world = self.table.build_world();
        self.game.table_id = id;
        self.game.refresh_objective(id);
        self.world.spawn_ball(SpawnPoint::Plunger);
        self.game.update_inserts(&self.table);
        self.interp = InterpState::default();
        self.interp.snapshot(&self.world, &self.table);
        self.particles.clear();
        self.lights.flashes.clear();
        self.env_cache = EnvMapData::generate(id, self.is_dark());
        self.table_dirty = true;
        self.lower_art_dirty = false;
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
            (Deck::Lower, 0.45, 0.65, 0.5, -1.4),
            (Deck::Lower, 0.30, 0.68, 0.6, -1.1),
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
        self.game.callout("MULTIBALL", 7, 2.0);
        self.game.update_inserts(&self.table);
        self.hud_dirty = true;
    }

    pub fn step_frame(&mut self, dt_secs: f32) -> Vec<SfxEvent> {
        let dt_clamped = dt_secs.clamp(0.0, 0.05);
        self.accumulator += dt_clamped * self.ball_speed_scale;
        let mut ticks = 0u32;
        let max_ticks = 6 * self.speed_mul.clamp(1, 8);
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
        self.last_aspect = aspect;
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

    fn project_rect_json(&self, cam: &Camera, x0: f32, x1: f32, ny0: f32, ny1: f32, z: f32) -> String {
        let mut mn_x = 1.0f32;
        let mut mx_x = 0.0f32;
        let mut mn_y = 1.0f32;
        let mut mx_y = 0.0f32;
        for &nx in &[x0, x1] {
            for &ny in &[ny0, ny1] {
                let wp = table_to_world(Vec3::from_array(to_table3(nx, ny, z)));
                let clip = cam.view_proj * Vec4::from((wp, 1.0));
                if clip.w > 1e-4 {
                    let sx = 0.5 + 0.5 * (clip.x / clip.w);
                    let sy = 0.5 - 0.5 * (clip.y / clip.w);
                    mn_x = mn_x.min(sx);
                    mx_x = mx_x.max(sx);
                    mn_y = mn_y.min(sy);
                    mx_y = mx_y.max(sy);
                }
            }
        }
        format!(r#"{{"x0":{:.4},"x1":{:.4},"y0":{:.4},"y1":{:.4}}}"#, mn_x, mx_x, mn_y, mx_y)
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
        let cam = Camera::fit_cabinet(self.last_aspect, self.shake_pos[0], self.shake_pos[1]);
        let r_flippers = self.project_rect_json(&cam, 0.28, 0.62, 0.88, 0.96, 0.03);
        let r_slings = self.project_rect_json(&cam, 0.19, 0.71, 0.71, 0.85, 0.03);
        let r_plunger = self.project_rect_json(&cam, 0.90, 0.96, 0.91, 0.96, 0.03);
        let p = self.game.cur_player();
        let s = &self.world.stats;
        let art_loaded = self.art[self.table.id.index()].is_some();
        format!(
            r#"{{"table":"{}","phase":"{:?}","artLoaded":{},"score":{},"ball":{},"player":{},"players":{},"mult":{},"ballSpeed":"{}","tilt":"{:?}","ballSave":{},"multiball":{},"paused":{},"droppedTicks":{},"objective":"{}","stats":{{"tunnels":{},"containFixes":{},"underDeck":{},"watchdogKicks":{},"cradles":{}}},"rects":{{"flippers":{},"slings":{},"plungerTip":{}}},"balls":[{}]}}"#,
            self.table.id.slug(),
            self.game.phase,
            art_loaded,
            p.score,
            p.ball,
            self.game.current_player + 1,
            self.game.players.len(),
            self.game.scoring.eff_mult(),
            self.ball_speed_mode,
            self.game.tilt.level(),
            self.game.ball_save.is_active(),
            self.game.multiball.active,
            self.game.paused,
            self.dropped_ticks,
            self.game.objective.replace('"', "\\\"").replace('%', ""),
            s.tunnels,
            s.contain_fixes,
            s.under_deck,
            s.watchdog_kicks,
            s.cradles,
            r_flippers,
            r_slings,
            r_plunger,
            balls.join(",")
        )
    }
}

pub const BALL_SPEED_RELAXED: f32 = 0.50;
pub const BALL_SPEED_STANDARD: f32 = 0.65;
pub const BALL_SPEED_FAST: f32 = 0.95;

pub fn ball_speed_for(mode: &str) -> (&'static str, f32) {
    if mode.eq_ignore_ascii_case("fast") {
        ("fast", BALL_SPEED_FAST)
    } else if mode.eq_ignore_ascii_case("relaxed") {
        ("relaxed", BALL_SPEED_RELAXED)
    } else {
        ("standard", BALL_SPEED_STANDARD)
    }
}
