use crate::game::{
    rules, BallSave, BonusTally, FxEvent, FxKind, HighScoreTable, InputFrame, MultiballState,
    PlayerState, PlungerState, Rng, ScoringState, SfxEvent, SfxKind, TiltLevel, TiltState,
};
use crate::physics::{BallMode, Deck, PhysCmd, PhysEvent, Side, SpawnPoint, World, DT_TICK};
use crate::tables::art::{
    INSERT_EXTRA_BALL, INSERT_JACKPOT_L, INSERT_JACKPOT_R, INSERT_LOCK_1, INSERT_LOCK_2,
    INSERT_LOCK_3, INSERT_MULT_2X, INSERT_MULT_3X, INSERT_MULT_4X, INSERT_MULT_6X,
    INSERT_MULT_8X, INSERT_SHOOT_AGAIN, INSERT_SUPER_JACKPOT,
};
use crate::tables::{
    archipelago_express, canyon_vault, orbital_foundry, sauna_frost, RulesId, TableDef, TableId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamePhase {
    TablePicker,
    PassCard,
    BallReady,
    Live,
    BonusTally,
    GameOver,
    InitialsEntry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertState {
    Off,
    On,
    BlinkSlow,
    BlinkFast,
    Pulse,
}

pub struct Game {
    pub table_id: TableId,
    pub phase: GamePhase,
    pub players: Vec<PlayerState>,
    pub current_player: usize,
    pub balls_per_game: u8,
    pub scoring: ScoringState,
    pub bonus: BonusTally,
    pub ball_save: BallSave,
    pub tilt: TiltState,
    pub plunger: PlungerState,
    pub multiball: MultiballState,
    pub rng: Rng,
    pub banner: Option<(String, f32)>,
    pub inserts: [InsertState; 65],
    pub high_scores: [HighScoreTable; 4],
    pub sfx_queue: Vec<SfxEvent>,
    pub fx_queue: Vec<FxEvent>,
    pub hold_timers: Vec<(u32, f32)>,
    pub pending_auto_launch: Option<(f32, f32)>,
    pub next_fx_id: u32,
    pub time: f32,
    pub nudge_edge_flash: (f32, f32), // (left, right)
    pub paused: bool,
    pub left_down: bool,
    pub right_down: bool,
    pub prev_left: bool,
    pub prev_right: bool,
    pub pending_turn_advance: bool,
}

impl Game {
    pub fn new(table_id: TableId, seed: u32) -> Self {
        Self {
            table_id,
            phase: GamePhase::TablePicker,
            players: vec![PlayerState::new(0)],
            current_player: 0,
            balls_per_game: 3,
            scoring: ScoringState::new(),
            bonus: BonusTally::default(),
            ball_save: BallSave::default(),
            tilt: TiltState::new(),
            plunger: PlungerState::new(),
            multiball: MultiballState::default(),
            rng: Rng::new(seed),
            banner: None,
            inserts: [InsertState::Off; 65],
            high_scores: [
                HighScoreTable::seeded(),
                HighScoreTable::seeded(),
                HighScoreTable::seeded(),
                HighScoreTable::seeded(),
            ],
            sfx_queue: Vec::new(),
            fx_queue: Vec::new(),
            hold_timers: Vec::new(),
            pending_auto_launch: None,
            next_fx_id: 1,
            time: 0.0,
            nudge_edge_flash: (0.0, 0.0),
            paused: false,
            left_down: false,
            right_down: false,
            prev_left: false,
            prev_right: false,
            pending_turn_advance: false,
        }
    }

    pub fn cur_player(&self) -> &PlayerState {
        &self.players[self.current_player]
    }

    pub fn cur_player_mut(&mut self) -> &mut PlayerState {
        &mut self.players[self.current_player]
    }

    pub fn start_game(&mut self, num_players: usize, table: &TableDef, world: &mut World) {
        let count = num_players.clamp(1, 4);
        self.table_id = table.id;
        self.players = (0..count).map(PlayerState::new).collect();
        self.current_player = 0;
        self.scoring.reset_for_ball();
        self.ball_save.reset();
        self.tilt.reset();
        self.multiball.end();
        self.hold_timers.clear();
        self.pending_auto_launch = None;
        self.paused = false;
        self.banner = None;
        self.prepare_turn(table, world, false);
    }

    pub fn prepare_turn(&mut self, table: &TableDef, world: &mut World, is_extra_ball: bool) {
        *world = table.build_world();
        self.scoring.reset_for_ball();
        self.ball_save.reset();
        self.tilt.reset();
        self.multiball.end();
        self.hold_timers.clear();
        self.pending_auto_launch = None;
        self.plunger.roll_skill_band(&mut self.rng);

        if is_extra_ball {
            self.players[self.current_player].progress.extra_ball_pending = false;
            self.set_banner("SHOOT AGAIN", 2.0);
        }
        let prog = &mut self.players[self.current_player].progress;
        prog.extra_ball_awarded_this_ball = false;
        prog.cracks_this_ball = 0;

        // Sync persisted collider states (drop targets, gates, kickback, vault door)
        let mut init_cmds = Vec::new();
        match table.rules {
            RulesId::Sauna => {
                for (i, &cid) in table.handles.drop_targets.iter().enumerate() {
                    if i < 3 {
                        init_cmds.push(PhysCmd::SetTarget { collider: cid, up: !prog.birch_down[i] });
                    }
                }
                if let Some(&rs) = table.handles.ramp_sensors.first() {
                    init_cmds.push(PhysCmd::SetGate { sensor: rs, open: prog.steam_gate_open });
                }
            }
            RulesId::Archipelago => {
                prog.kickback_lit = true;
                for (i, &cid) in table.handles.drop_targets.iter().enumerate() {
                    if i < 4 {
                        init_cmds.push(PhysCmd::SetTarget { collider: cid, up: !prog.lighthouse_down[i] });
                    }
                }
                if let Some(kb) = table.handles.kickback_sensor {
                    init_cmds.push(PhysCmd::SetKickback { sensor: kb, armed: true });
                }
                if let Some(dv) = table.handles.diverter_sensor {
                    init_cmds.push(PhysCmd::SetDiverter { sensor: dv, open: prog.ferry_lift_timer > 0.0 });
                }
            }
            RulesId::Canyon => {
                if let Some(dv) = table.handles.diverter_sensor {
                    init_cmds.push(PhysCmd::SetDiverter { sensor: dv, open: prog.spiral_gate_open });
                }
                if let Some(vd) = table.handles.vault_door_collider {
                    init_cmds.push(PhysCmd::SetDoor { collider: vd, open: prog.vault_open });
                }
            }
            RulesId::Foundry => {}
        }

        let mut evs = Vec::new();
        for c in init_cmds {
            world.apply_cmd(c, &mut evs);
        }
        world.spawn_ball(SpawnPoint::Plunger);

        if self.players.len() > 1 && !is_extra_ball {
            self.phase = GamePhase::PassCard;
        } else {
            self.phase = GamePhase::BallReady;
        }
        self.update_inserts(table);
    }

    pub fn set_banner(&mut self, msg: impl Into<String>, secs: f32) {
        self.banner = Some((msg.into(), secs));
    }

    pub fn pre_tick(&mut self, input: &InputFrame, table: &TableDef, world: &World) -> Vec<PhysCmd> {
        let mut cmds = Vec::new();
        if self.paused {
            return cmds;
        }
        let dt = DT_TICK;
        self.time += dt;
        self.nudge_edge_flash.0 = (self.nudge_edge_flash.0 - dt * 3.0).max(0.0);
        self.nudge_edge_flash.1 = (self.nudge_edge_flash.1 - dt * 3.0).max(0.0);

        if let Some((_, t)) = &mut self.banner {
            *t -= dt;
            if *t <= 0.0 {
                self.banner = None;
            }
        }

        self.prev_left = self.left_down;
        self.prev_right = self.right_down;
        self.left_down = input.left_flipper;
        self.right_down = input.right_flipper;

        // PassCard dismissal
        if self.phase == GamePhase::PassCard {
            if input.left_just_pressed || input.right_just_pressed {
                self.phase = GamePhase::BallReady;
            }
            self.update_inserts(table);
            return cmds;
        }

        // BonusTally countdown
        if self.phase == GamePhase::BonusTally {
            if input.left_flipper && input.right_flipper {
                self.bonus.skip();
            } else if self.bonus.tick(dt) {
                self.sfx_queue.push(SfxEvent::center(SfxKind::BonusTick));
            }
            if self.bonus.finished {
                self.pending_turn_advance = true;
            }
            self.update_inserts(table);
            return cmds;
        }

        // Live & BallReady simulation
        if !matches!(self.phase, GamePhase::BallReady | GamePhase::Live) {
            self.update_inserts(table);
            return cmds;
        }

        // Flippers
        if !self.tilt.tilted {
            if input.left_just_pressed && !self.prev_left {
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::FlipperUp, 0.30, 0.9));
                // Rotate upper rollover lanes if a ball is on the Upper Deck
                let upper_active = world
                    .balls
                    .iter()
                    .any(|b| matches!(b.mode, BallMode::Free { deck: Deck::Upper }));
                if upper_active {
                    let prog = &mut self.players[self.current_player].progress;
                    match table.rules {
                        RulesId::Sauna => rules::sauna::rotate_lanes(prog, false),
                        RulesId::Archipelago => rules::archipelago::rotate_lanes(prog, false),
                        _ => {}
                    }
                }
            } else if !input.left_flipper && self.prev_left {
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::FlipperDown, 0.30, 0.55));
            }
            if input.right_just_pressed && !self.prev_right {
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::FlipperUp, 0.65, 0.9));
                let upper_active = world
                    .balls
                    .iter()
                    .any(|b| matches!(b.mode, BallMode::Free { deck: Deck::Upper }));
                if upper_active {
                    let prog = &mut self.players[self.current_player].progress;
                    match table.rules {
                        RulesId::Sauna => rules::sauna::rotate_lanes(prog, true),
                        RulesId::Archipelago => rules::archipelago::rotate_lanes(prog, true),
                        _ => {}
                    }
                }
            } else if !input.right_flipper && self.prev_right {
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::FlipperDown, 0.65, 0.55));
            }
        }
        cmds.push(PhysCmd::FlipperTarget { side: Side::Left, up: input.left_flipper && !self.tilt.tilted });
        cmds.push(PhysCmd::FlipperTarget { side: Side::Right, up: input.right_flipper && !self.tilt.tilted });

        // Nudge / tilt
        self.tilt.tick(dt);
        let in_plunger = world.balls.iter().any(|b| matches!(b.mode, BallMode::InPlunger));
        enum NudgeDir { Left, Right, Up }
        let nudge_dir = if input.nudge_left {
            Some(NudgeDir::Left)
        } else if input.nudge_right {
            Some(NudgeDir::Right)
        } else if input.nudge_up {
            Some(NudgeDir::Up)
        } else {
            None
        };
        if let Some(dir) = nudge_dir {
            if let Some(lvl) = self.tilt.try_nudge(in_plunger) {
                match dir {
                    NudgeDir::Left => cmds.push(PhysCmd::Nudge(Side::Left)),
                    NudgeDir::Right => cmds.push(PhysCmd::Nudge(Side::Right)),
                    NudgeDir::Up => cmds.push(PhysCmd::NudgeUp),
                }
                self.sfx_queue.push(SfxEvent::center(SfxKind::NudgeThump));
                self.next_fx_id += 1;
                match dir {
                    NudgeDir::Left => {
                        self.nudge_edge_flash.0 = 1.0;
                        self.fx_queue.push(FxEvent {
                            kind: FxKind::NudgeLeft,
                            nx: 0.05,
                            ny: 0.5,
                            deck: Deck::Lower,
                            color: [1.0, 0.72, 0.25],
                            intensity: 1.0,
                            id: self.next_fx_id,
                        });
                    }
                    NudgeDir::Right => {
                        self.nudge_edge_flash.1 = 1.0;
                        self.fx_queue.push(FxEvent {
                            kind: FxKind::NudgeRight,
                            nx: 0.95,
                            ny: 0.5,
                            deck: Deck::Lower,
                            color: [1.0, 0.72, 0.25],
                            intensity: 1.0,
                            id: self.next_fx_id,
                        });
                    }
                    NudgeDir::Up => {
                        self.nudge_edge_flash.0 = 0.7;
                        self.nudge_edge_flash.1 = 0.7;
                        self.fx_queue.push(FxEvent {
                            kind: FxKind::NudgeUp,
                            nx: 0.5,
                            ny: 0.9,
                            deck: Deck::Lower,
                            color: [1.0, 0.72, 0.25],
                            intensity: 1.0,
                            id: self.next_fx_id,
                        });
                    }
                }
                match lvl {
                    TiltLevel::Warning => {
                        self.set_banner("WARNING", 0.85);
                        self.sfx_queue.push(SfxEvent::center(SfxKind::TiltWarn));
                    }
                    TiltLevel::Danger => {
                        self.set_banner("DANGER", 0.95);
                        self.sfx_queue.push(SfxEvent::center(SfxKind::TiltBuzz));
                    }
                    TiltLevel::Tilted => {
                        cmds.push(PhysCmd::LockFlippers(true));
                        self.ball_save.cancel();
                        for h in &world.holes {
                            cmds.push(PhysCmd::ReleaseCaptured { hole: h.id });
                        }
                        self.set_banner("TILT", 99.0);
                        self.sfx_queue.push(SfxEvent::center(SfxKind::TiltBuzz));
                        self.next_fx_id += 1;
                        self.fx_queue.push(FxEvent {
                            kind: FxKind::TiltDim,
                            nx: 0.5,
                            ny: 0.5,
                            deck: Deck::Lower,
                            color: [1.0, 0.2, 0.2],
                            intensity: 1.0,
                            id: self.next_fx_id,
                        });
                    }
                    TiltLevel::Clear => {}
                }
            }
        }

        // Plunger control
        if in_plunger {
            if let Some(drag_p) = input.plunger_drag {
                self.plunger.power = drag_p.clamp(0.0, 1.0);
                self.plunger.charging = true;
            } else if input.plunger_held {
                self.plunger.charging = true;
                self.plunger.power = (self.plunger.power + dt * 1.15).min(1.0);
            }
            if input.plunger_released {
                let explicit = if input.launch_power > 0.01 {
                    Some(input.launch_power)
                } else {
                    None
                };
                let p = self.plunger.release(explicit).max(0.35);
                cmds.push(PhysCmd::PlungerRelease(p));
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::PlungerRelease, 0.93, 1.0));
                self.phase = GamePhase::Live;
            }
        } else {
            self.plunger.power = 0.0;
            self.plunger.charging = false;
        }

        // Pending auto-launch (Ball Save or debug)
        if let Some((timer, power)) = &mut self.pending_auto_launch {
            *timer -= dt;
            if *timer <= 0.0 {
                let p = *power;
                self.pending_auto_launch = None;
                cmds.push(PhysCmd::SpawnBall { at: SpawnPoint::Plunger });
                cmds.push(PhysCmd::PlungerRelease(p));
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::PlungerRelease, 0.93, 0.9));
            }
        }

        // Ball save timer
        if self.ball_save.tick(dt) {
            self.pending_auto_launch = Some((0.01, 0.75));
        }

        // Multiball staggered ball launches
        if self.multiball.tick(dt) {
            cmds.push(PhysCmd::SpawnBall { at: SpawnPoint::Plunger });
            cmds.push(PhysCmd::PlungerRelease(0.78 + self.rng.f32_01() * 0.14));
            self.sfx_queue.push(SfxEvent::at_nx(SfxKind::PlungerRelease, 0.93, 0.9));
        }

        // Captured hole eject timers (virtual locks hold 0.6s)
        let mut released_idx = Vec::new();
        for (idx, (hid, rem)) in self.hold_timers.iter_mut().enumerate() {
            *rem -= dt;
            if *rem <= 0.0 {
                cmds.push(PhysCmd::ReleaseCaptured { hole: *hid });
                released_idx.push(idx);
            }
        }
        for idx in released_idx.into_iter().rev() {
            self.hold_timers.remove(idx);
        }

        // Scoring & rule timers
        self.scoring.tick(dt);
        let prog = &mut self.players[self.current_player].progress;
        match table.rules {
            RulesId::Sauna => cmds.extend(rules::sauna::tick_timers(table, prog, dt)),
            RulesId::Archipelago => cmds.extend(rules::archipelago::tick_timers(table, prog, dt)),
            RulesId::Canyon => rules::canyon::tick_timers(prog, dt),
            RulesId::Foundry => {}
        }

        self.update_inserts(table);
        cmds
    }

    /// Process physics events emitted by the step, returning follow-up physics commands.
    pub fn handle(
        &mut self,
        events: &[PhysEvent],
        table: &TableDef,
        world: &mut World,
    ) {
        let mut follow_cmds = Vec::new();
        for ev in events {
            match *ev {
                PhysEvent::SensorEnter { sensor, .. } if sensor == table.handles.plunger_gate_sensor => {
                    if self.phase == GamePhase::BallReady {
                        self.phase = GamePhase::Live;
                    }
                    if !self.tilt.tilted && !self.ball_save.is_active() {
                        self.ball_save.arm(BallSave::LAUNCH_SECS);
                    }
                    if self.plunger.skill_shot_armed && !self.tilt.tilted {
                        self.plunger.skill_shot_armed = false;
                        let ball_num = self.cur_player().ball as u64;
                        self.cur_player_mut().score += 100_000 * ball_num;
                        self.set_banner("SKILL SHOT", 1.8);
                        self.sfx_queue.push(SfxEvent::center(SfxKind::Jackpot));
                    }
                }
                PhysEvent::DeckChange { to: Deck::Upper, .. } => {
                    if !self.tilt.tilted {
                        self.scoring.upper_visits += 1;
                    }
                }
                PhysEvent::RampReject { pos, .. } => {
                    self.sfx_queue.push(SfxEvent::at_nx(SfxKind::RampReject, pos.x, 0.7));
                }
                PhysEvent::Captured { hole, .. } => {
                    // Virtual lock hold time 0.6 s
                    if !self.hold_timers.iter().any(|(h, _)| *h == hole) {
                        self.hold_timers.push((hole, 0.6));
                    }
                }
                PhysEvent::Drained { .. } => {
                    if world.balls.is_empty() && self.pending_auto_launch.is_none() && self.multiball.pending_spawns == 0 {
                        if !self.tilt.tilted && self.ball_save.try_save() {
                            self.set_banner("BALL SAVED", 1.4);
                            self.sfx_queue.push(SfxEvent::center(SfxKind::BallSaved));
                        } else {
                            self.sfx_queue.push(SfxEvent::center(SfxKind::Drain));
                            self.begin_bonus_tally(table);
                        }
                    } else if self.multiball.active && world.balls.len() <= 1 && self.multiball.pending_spawns == 0 {
                        self.multiball.end();
                        self.scoring.overdrive_locked = false;
                        if table.rules == RulesId::Canyon {
                            let prog = &mut self.players[self.current_player].progress;
                            prog.vault_open = false;
                            prog.vault_cracks = 0;
                            if let Some(vd) = table.handles.vault_door_collider {
                                follow_cmds.push(PhysCmd::SetDoor { collider: vd, open: false });
                            }
                        }
                    }
                }
                _ => {}
            }

            if self.tilt.tilted {
                continue;
            }

            // Major shot combo tracking
            if let PhysEvent::SensorEnter { sensor, .. } = *ev {
                if table.is_major_shot(sensor).is_some() {
                    if let Some(combo_pts) = self.scoring.register_major_shot() {
                        self.cur_player_mut().score += combo_pts;
                        self.sfx_queue.push(SfxEvent::center(SfxKind::ChimeHigh));
                    }
                }
            }

            // Table-specific rule evaluation
            let prog = &mut self.players[self.current_player].progress;
            let rule_out = match table.rules {
                RulesId::Sauna => rules::sauna::handle_event(table, ev, prog, &mut self.scoring, &mut self.multiball, &mut self.next_fx_id),
                RulesId::Foundry => rules::foundry::handle_event(table, ev, prog, &mut self.scoring, &mut self.multiball, &mut self.next_fx_id),
                RulesId::Archipelago => rules::archipelago::handle_event(table, ev, prog, &mut self.scoring, &mut self.multiball, &mut self.next_fx_id),
                RulesId::Canyon => rules::canyon::handle_event(table, ev, prog, &mut self.scoring, &mut self.multiball, &mut self.next_fx_id),
            };
            if rule_out.score > 0 {
                self.players[self.current_player].score += rule_out.score;
            }
            if rule_out.advance_mult {
                let m = self.scoring.advance_multiplier();
                if rule_out.banner.is_none() {
                    self.set_banner(format!("{}X MULTIPLIER", m), 1.4);
                }
            }
            if let Some(msg) = rule_out.banner {
                self.set_banner(msg, 1.8);
            }
            follow_cmds.extend(rule_out.cmds);
            self.sfx_queue.extend(rule_out.sfx);
            self.fx_queue.extend(rule_out.fx);
            if let Some(mb_count) = rule_out.start_multiball {
                self.multiball.start(mb_count, world.balls.len());
                self.ball_save.arm(BallSave::MULTIBALL_SECS);
            }
        }

        let mut dummy = Vec::new();
        for c in follow_cmds {
            world.apply_cmd(c, &mut dummy);
        }
        self.update_inserts(table);
    }

    pub fn begin_bonus_tally(&mut self, table: &TableDef) {
        let p = &self.players[self.current_player];
        let (lbl, units, val) = match table.rules {
            RulesId::Sauna => ("Sauna Heat", p.progress.sauna_heat, 500),
            RulesId::Foundry => ("Spinner Ticks", p.progress.spinner_ticks, 100),
            RulesId::Archipelago => ("Islands Lit", p.progress.islands_lit_count_bonus, 2_000),
            RulesId::Canyon => ("Vault Cracks", p.progress.cracks_this_ball, 10_000),
        };
        self.bonus = BonusTally::build(
            self.scoring.targets_hit,
            self.scoring.ramps_orbits,
            self.scoring.upper_visits,
            self.scoring.total_combos,
            lbl,
            units,
            val,
            self.scoring.table_mult(),
            self.tilt.tilted,
        );
        self.phase = GamePhase::BonusTally;
    }

    pub fn finish_bonus_and_advance(&mut self, table: &TableDef, world: &mut World) {
        let bonus_pts = self.bonus.grand_total;
        self.players[self.current_player].score += bonus_pts;

        if self.players[self.current_player].progress.extra_ball_pending && !self.tilt.tilted {
            self.prepare_turn(table, world, true);
            return;
        }

        // Advance turn: P1 B1 -> P2 B1 -> ... -> P1 B2 ...
        let n = self.players.len();
        let next_p = (self.current_player + 1) % n;
        if next_p == 0 {
            if self.players[0].ball >= self.balls_per_game {
                // Game over! Check if any player qualifies for high score
                let top = self.players.iter().map(|p| p.score).max().unwrap_or(0);
                if self.high_scores[table.id.index()].qualifies(top) {
                    self.phase = GamePhase::InitialsEntry;
                } else {
                    self.phase = GamePhase::GameOver;
                }
                return;
            }
            for p in &mut self.players {
                p.ball += 1;
            }
        }
        self.current_player = next_p;
        self.prepare_turn(table, world, false);
    }

    pub fn submit_initials(&mut self, initials: [char; 3]) {
        let idx = self.table_id.index();
        let mut best = 0u64;
        for p in &self.players {
            if p.score > best {
                best = p.score;
            }
        }
        self.high_scores[idx].insert(initials, best);
        self.phase = GamePhase::GameOver;
    }

    pub fn update_inserts(&mut self, table: &TableDef) {
        self.inserts = [InsertState::Off; 65];
        if self.tilt.tilted {
            return;
        }
        let prog = &self.players[self.current_player].progress;
        let m = self.scoring.table_mult();
        self.inserts[INSERT_MULT_2X as usize] = if m >= 2 { InsertState::On } else { InsertState::Off };
        self.inserts[INSERT_MULT_3X as usize] = if m >= 3 { InsertState::On } else { InsertState::Off };
        self.inserts[INSERT_MULT_4X as usize] = if m >= 4 { InsertState::On } else { InsertState::Off };
        self.inserts[INSERT_MULT_6X as usize] = if m >= 6 { InsertState::On } else { InsertState::Off };
        self.inserts[INSERT_MULT_8X as usize] = if m >= 8 { InsertState::On } else { InsertState::Off };

        if self.ball_save.is_active() {
            self.inserts[INSERT_SHOOT_AGAIN as usize] = if self.ball_save.is_blinking() {
                InsertState::BlinkFast
            } else {
                InsertState::BlinkSlow
            };
        }
        self.inserts[INSERT_LOCK_1 as usize] = if prog.locks >= 1 { InsertState::On } else if prog.lock_lit { InsertState::Pulse } else { InsertState::Off };
        self.inserts[INSERT_LOCK_2 as usize] = if prog.locks >= 2 { InsertState::On } else { InsertState::Off };
        self.inserts[INSERT_LOCK_3 as usize] = if prog.locks >= 3 { InsertState::On } else { InsertState::Off };
        if self.multiball.active {
            self.inserts[INSERT_JACKPOT_L as usize] = InsertState::BlinkFast;
            self.inserts[INSERT_JACKPOT_R as usize] = InsertState::BlinkFast;
        }
        if self.multiball.super_lit {
            self.inserts[INSERT_SUPER_JACKPOT as usize] = InsertState::BlinkFast;
        }
        if prog.extra_ball_lit {
            self.inserts[INSERT_EXTRA_BALL as usize] = InsertState::BlinkSlow;
        }

        match table.rules {
            RulesId::Sauna => {
                for i in 0..3 {
                    self.inserts[(sauna_frost::INSERT_LEAF_1 + i as u8) as usize] =
                        if prog.leaf_lit[i] { InsertState::On } else { InsertState::Off };
                }
                self.inserts[sauna_frost::INSERT_STEAM_LIT as usize] =
                    if prog.steam_gate_open { InsertState::BlinkFast } else { InsertState::Pulse };
                self.inserts[sauna_frost::INSERT_HOT_STONES as usize] =
                    if prog.hot_stones_timer > 0.0 { InsertState::BlinkFast } else { InsertState::Pulse };
                self.inserts[sauna_frost::INSERT_ICE_LOCK as usize] =
                    if prog.lock_lit { InsertState::BlinkFast } else { InsertState::Pulse };
            }
            RulesId::Foundry => {
                self.inserts[orbital_foundry::INSERT_CONDUIT_L as usize] =
                    if prog.conduit_lit[0] { InsertState::On } else { InsertState::Pulse };
                self.inserts[orbital_foundry::INSERT_CONDUIT_R as usize] =
                    if prog.conduit_lit[1] { InsertState::On } else { InsertState::Pulse };
                self.inserts[orbital_foundry::INSERT_OVERDRIVE as usize] =
                    if self.scoring.overdrive_active() { InsertState::BlinkFast } else { InsertState::Pulse };
                self.inserts[orbital_foundry::INSERT_CORE_RING as usize] =
                    if self.scoring.overdrive_active() { InsertState::BlinkFast } else { InsertState::Pulse };
                self.inserts[orbital_foundry::INSERT_HAZARD_L as usize] = InsertState::Pulse;
                self.inserts[orbital_foundry::INSERT_HAZARD_R as usize] = InsertState::Pulse;
            }
            RulesId::Archipelago => {
                for i in 0..5 {
                    self.inserts[(archipelago_express::INSERT_ISLAND_BASE + i as u8) as usize] =
                        if prog.islands_lit[i] { InsertState::On } else { InsertState::Off };
                }
                self.inserts[archipelago_express::INSERT_KICKBACK as usize] =
                    if prog.kickback_lit { InsertState::On } else { InsertState::Off };
                self.inserts[archipelago_express::INSERT_FERRY_LIFT as usize] =
                    if prog.ferry_lift_timer > 0.0 { InsertState::BlinkFast } else { InsertState::Pulse };
                self.inserts[archipelago_express::INSERT_BELL_JACKPOT as usize] =
                    if prog.lock_lit || self.multiball.active { InsertState::BlinkFast } else { InsertState::Pulse };
            }
            RulesId::Canyon => {
                for i in 0..4 {
                    self.inserts[(canyon_vault::INSERT_TNT_BASE + i as u8) as usize] =
                        if prog.tnt_hit[i] { InsertState::On } else { InsertState::Pulse };
                }
                self.inserts[canyon_vault::INSERT_SPIRAL_LIT as usize] =
                    if prog.spiral_gate_open { InsertState::BlinkFast } else { InsertState::Pulse };
                for i in 0..4 {
                    self.inserts[(canyon_vault::INSERT_CRACK_BASE + i) as usize] =
                        if prog.vault_cracks > i { InsertState::On } else { InsertState::Off };
                }
                self.inserts[canyon_vault::INSERT_VAULT_OPEN as usize] =
                    if prog.vault_open { InsertState::BlinkFast } else { InsertState::Off };
            }
        }
    }

    pub fn insert_brightness(&self, id: u8, t: f32) -> f32 {
        if id == 0 || id as usize >= self.inserts.len() {
            return 0.0;
        }
        match self.inserts[id as usize] {
            InsertState::Off => 0.0,
            InsertState::On => 1.0,
            InsertState::BlinkSlow => if (t * 2.2).sin() > 0.0 { 1.0 } else { 0.12 },
            InsertState::BlinkFast => if (t * 7.5).sin() > 0.0 { 1.0 } else { 0.08 },
            InsertState::Pulse => 0.45 + 0.55 * (0.5 + 0.5 * (t * 3.0).sin()),
        }
    }
}
