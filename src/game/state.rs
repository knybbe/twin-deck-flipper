use crate::game::{
    rules, BallSave, BonusTally, FxEvent, FxKind, HighScoreTable, InputFrame, MultiballState,
    PlayerState, PlungerState, Rng, ScoringState, SfxEvent, SfxKind, TiltLevel, TiltState,
};
use crate::physics::{BallMode, Deck, PhysCmd, PhysEvent, Side, SpawnPoint, World, DT_TICK};
use crate::tables::art::{
    INSERT_ARROW_HERO, INSERT_ARROW_L_ORBIT, INSERT_ARROW_RAMP_1, INSERT_ARROW_RAMP_2,
    INSERT_ARROW_R_ORBIT, INSERT_ARROW_SCOOP, INSERT_EXTRA_BALL, INSERT_LOCK_1, INSERT_LOCK_2,
    INSERT_LOCK_3, INSERT_MULT_2X, INSERT_MULT_3X, INSERT_MULT_4X, INSERT_MULT_6X,
    INSERT_MULT_8X, INSERT_SHOOT_AGAIN,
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
    Blink4Hz,
    Pulse,
}

#[derive(Clone, Debug)]
pub struct CalloutEntry {
    pub text: String,
    pub pri: u8,
    pub ttl: f32,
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
    /// Callout queue (§4.2): max 4 entries; index 0 is active. Higher pri pre-empts; equal pri queues.
    pub callouts: Vec<CalloutEntry>,
    pub objective: String,
    pub inserts: [InsertState; 65],
    pub high_scores: [HighScoreTable; 4],
    pub sfx_queue: Vec<SfxEvent>,
    pub fx_queue: Vec<FxEvent>,
    pub hold_timers: Vec<(u32, f32)>,
    pub pending_auto_launch: Option<(f32, f32)>,
    pub next_fx_id: u32,
    pub time: f32,
    pub nudge_edge_flash: (f32, f32),
    pub paused: bool,
    pub left_down: bool,
    pub right_down: bool,
    pub prev_left: bool,
    pub prev_right: bool,
    pub pending_turn_advance: bool,
}

impl Game {
    pub fn new(table_id: TableId, seed: u32) -> Self {
        let mut g = Self {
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
            callouts: Vec::with_capacity(4),
            objective: String::new(),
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
        };
        g.refresh_objective(table_id);
        g
    }

    pub fn cur_player(&self) -> &PlayerState {
        &self.players[self.current_player]
    }

    pub fn cur_player_mut(&mut self) -> &mut PlayerState {
        &mut self.players[self.current_player]
    }

    /// Push a DMD callout into the 4-entry priority queue (§4.2).
    pub fn callout(&mut self, text: impl Into<String>, pri: u8, secs: f32) {
        let entry = CalloutEntry {
            text: text.into(),
            pri,
            ttl: secs.max(0.25),
        };
        if let Some(active) = self.callouts.first() {
            if entry.pri > active.pri {
                self.callouts.insert(0, entry);
                if self.callouts.len() > 4 {
                    self.callouts.truncate(4);
                }
                return;
            }
        }
        if self.callouts.len() < 4 {
            // Insert ordered after items with >= pri
            let pos = self
                .callouts
                .iter()
                .position(|c| c.pri < entry.pri)
                .unwrap_or(self.callouts.len());
            self.callouts.insert(pos, entry);
        } else if let Some(last) = self.callouts.last_mut() {
            if entry.pri >= last.pri {
                *last = entry;
            }
        }
    }

    pub fn set_objective(&mut self, text: String) {
        self.objective = text;
    }

    /// Legacy alias routing into the priority queue.
    pub fn set_banner(&mut self, msg: impl Into<String>, secs: f32) {
        self.callout(msg, 3, secs);
    }

    pub fn active_callout(&self) -> Option<&CalloutEntry> {
        self.callouts.first()
    }

    pub fn refresh_objective(&mut self, table_id: TableId) {
        let prog = &self.players[self.current_player].progress;
        let obj = match table_id {
            TableId::SaunaFrost => rules::sauna::objective(prog, &self.multiball),
            TableId::OrbitalFoundry => rules::foundry::objective(prog, &self.multiball),
            TableId::ArchipelagoExpress => rules::archipelago::objective(prog),
            TableId::CanyonVault => rules::canyon::objective(prog, &self.multiball),
        };
        self.set_objective(obj);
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
        self.callouts.clear();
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
            self.callout("EXTRA BALL", 7, 2.0);
        }
        let prog = &mut self.players[self.current_player].progress;
        prog.extra_ball_awarded_this_ball = false;
        prog.cracks_this_ball = 0;
        prog.first_playfield_contact = false;
        prog.plunge_elapsed = 0.0;
        prog.skill_shot_done = false;
        prog.vari_best_detent = 0;

        // Sync persisted collider states
        let mut init_cmds = Vec::new();
        if let Some(kb) = table.handles.kickback_sensor {
            self.players[self.current_player].progress.kickback_lit = true;
            init_cmds.push(PhysCmd::SetKickback { sensor: kb, armed: true });
        }
        let prog = &mut self.players[self.current_player].progress;
        match table.rules {
            RulesId::Sauna => {
                prog.leaf_lit = [false, true, false];
                for (i, &cid) in table.handles.drop_targets.iter().enumerate() {
                    if i < 3 {
                        init_cmds.push(PhysCmd::SetTarget { collider: cid, up: !prog.birch_down[i] });
                    }
                }
            }
            RulesId::Foundry => {}
            RulesId::Archipelago => {
                prog.abcd_lit = [false, true, false, false];
                for (i, &cid) in table.handles.drop_targets.iter().enumerate() {
                    if i < 5 {
                        init_cmds.push(PhysCmd::SetTarget { collider: cid, up: !prog.lighthouse_down[i] });
                    }
                }
            }
            RulesId::Canyon => {
                for (i, &cid) in table.handles.drop_targets.iter().enumerate() {
                    if i < 3 {
                        init_cmds.push(PhysCmd::SetTarget { collider: cid, up: !prog.dynamite_down[i] });
                    }
                }
                if let Some(vd) = table.handles.vault_door_collider {
                    init_cmds.push(PhysCmd::SetDoor { collider: vd, open: prog.vault_open });
                }
            }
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
        self.refresh_objective(table.id);
        self.update_inserts(table);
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

        if let Some(active) = self.callouts.first_mut() {
            active.ttl -= dt;
            if active.ttl <= 0.0 {
                self.callouts.remove(0);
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

        // Flippers + lane change
        if !self.tilt.tilted {
            if input.left_just_pressed && !self.prev_left {
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::FlipperUp, 0.30, 0.9));
                let prog = &mut self.players[self.current_player].progress;
                match table.rules {
                    RulesId::Sauna => rules::sauna::rotate_lanes(prog, false),
                    RulesId::Foundry => rules::foundry::rotate_lanes(prog, false),
                    RulesId::Archipelago => rules::archipelago::rotate_lanes(prog, false),
                    RulesId::Canyon => rules::canyon::rotate_lanes(prog, false),
                }
            } else if !input.left_flipper && self.prev_left {
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::FlipperDown, 0.30, 0.55));
            }
            if input.right_just_pressed && !self.prev_right {
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::FlipperUp, 0.65, 0.9));
                let prog = &mut self.players[self.current_player].progress;
                match table.rules {
                    RulesId::Sauna => rules::sauna::rotate_lanes(prog, true),
                    RulesId::Foundry => rules::foundry::rotate_lanes(prog, true),
                    RulesId::Archipelago => rules::archipelago::rotate_lanes(prog, true),
                    RulesId::Canyon => rules::canyon::rotate_lanes(prog, true),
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
                        self.fx_queue.push(FxEvent { kind: FxKind::NudgeLeft, nx: 0.05, ny: 0.5, deck: Deck::Lower, color: [1.0, 0.72, 0.25], intensity: 1.0, id: self.next_fx_id });
                    }
                    NudgeDir::Right => {
                        self.nudge_edge_flash.1 = 1.0;
                        self.fx_queue.push(FxEvent { kind: FxKind::NudgeRight, nx: 0.95, ny: 0.5, deck: Deck::Lower, color: [1.0, 0.72, 0.25], intensity: 1.0, id: self.next_fx_id });
                    }
                    NudgeDir::Up => {
                        self.nudge_edge_flash.0 = 0.7;
                        self.nudge_edge_flash.1 = 0.7;
                        self.fx_queue.push(FxEvent { kind: FxKind::NudgeUp, nx: 0.5, ny: 0.9, deck: Deck::Lower, color: [1.0, 0.72, 0.25], intensity: 1.0, id: self.next_fx_id });
                    }
                }
                match lvl {
                    TiltLevel::Warning => {
                        self.callout("WARNING", 5, 0.9);
                        self.sfx_queue.push(SfxEvent::center(SfxKind::TiltWarn));
                    }
                    TiltLevel::Danger => {
                        self.callout("DANGER", 7, 1.0);
                        self.sfx_queue.push(SfxEvent::center(SfxKind::TiltBuzz));
                    }
                    TiltLevel::Tilted => {
                        cmds.push(PhysCmd::LockFlippers(true));
                        self.ball_save.cancel();
                        for h in &world.holes {
                            cmds.push(PhysCmd::ReleaseCaptured { hole: h.id });
                        }
                        self.callout("TILT", 9, 99.0);
                        self.sfx_queue.push(SfxEvent::center(SfxKind::TiltBuzz));
                        self.next_fx_id += 1;
                        self.fx_queue.push(FxEvent { kind: FxKind::TiltDim, nx: 0.5, ny: 0.5, deck: Deck::Lower, color: [1.0, 0.2, 0.2], intensity: 1.0, id: self.next_fx_id });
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
                let explicit = if input.launch_power > 0.01 { Some(input.launch_power) } else { None };
                let p = self.plunger.release(explicit).max(0.35);
                cmds.push(PhysCmd::PlungerRelease(p));
                self.sfx_queue.push(SfxEvent::at_nx(SfxKind::PlungerRelease, 0.93, 1.0));
                self.phase = GamePhase::Live;
                self.players[self.current_player].progress.plunge_elapsed = 0.0;
            }
        } else {
            self.plunger.power = 0.0;
            self.plunger.charging = false;
            self.players[self.current_player].progress.plunge_elapsed += dt;
        }

        // Pending auto-launch (Ball Save)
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
            self.pending_auto_launch = Some((0.01, 0.78));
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
            RulesId::Foundry => rules::foundry::tick_timers(prog, dt),
            RulesId::Archipelago => cmds.extend(rules::archipelago::tick_timers(table, prog, dt)),
            RulesId::Canyon => cmds.extend(rules::canyon::tick_timers(table, prog, dt)),
        }

        self.refresh_objective(table.id);
        self.update_inserts(table);
        cmds
    }

    pub fn handle(&mut self, events: &[PhysEvent], table: &TableDef, world: &mut World) {
        let mut follow_cmds = Vec::new();
        for ev in events {
            match *ev {
                PhysEvent::SensorEnter { sensor, .. } if sensor == table.handles.plunger_gate_sensor => {
                    if self.phase == GamePhase::BallReady {
                        self.phase = GamePhase::Live;
                    }
                    self.players[self.current_player].progress.plunge_elapsed = 0.0;
                }
                PhysEvent::Hit { collider, pos, .. } => {
                    let prog = &mut self.players[self.current_player].progress;
                    if !prog.first_playfield_contact && pos.x < 0.885 && !self.tilt.tilted {
                        prog.first_playfield_contact = true;
                        self.ball_save.arm(BallSave::LAUNCH_SECS);
                    }
                    if table.handles.gates.contains(&collider) {
                        self.sfx_queue.push(SfxEvent::at_nx(SfxKind::GateClink, pos.x, 0.65));
                    }
                }
                PhysEvent::FlipperHit { pos, .. } => {
                    // Arm 10s ball saver from FIRST playfield contact after plunge (§1.1, §2.6)
                    let prog = &mut self.players[self.current_player].progress;
                    if !prog.first_playfield_contact && pos.x < 0.885 && !self.tilt.tilted {
                        prog.first_playfield_contact = true;
                        self.ball_save.arm(BallSave::LAUNCH_SECS);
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
                PhysEvent::GatePass { pos, .. } => {
                    self.sfx_queue.push(SfxEvent::at_nx(SfxKind::GateClink, pos.x, 0.8));
                }
                PhysEvent::Captured { hole, .. } => {
                    if !self.hold_timers.iter().any(|(h, _)| *h == hole) {
                        self.hold_timers.push((hole, 0.6));
                    }
                }
                PhysEvent::Drained { .. } => {
                    if world.balls.is_empty() && self.pending_auto_launch.is_none() && self.multiball.pending_spawns == 0 {
                        if !self.tilt.tilted && self.ball_save.try_save() {
                            self.callout("BALL SAVED", 1, 1.4);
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
                            prog.door_armed = false;
                            prog.door_hits = 0;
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

            if let PhysEvent::SensorEnter { sensor, .. } = *ev {
                if table.is_major_shot(sensor).is_some() {
                    if let Some(combo_pts) = self.scoring.register_major_shot() {
                        self.cur_player_mut().score += combo_pts;
                        self.sfx_queue.push(SfxEvent::center(SfxKind::ChimeHigh));
                    }
                }
            }

            let prog = &mut self.players[self.current_player].progress;
            let rule_out = match table.rules {
                RulesId::Sauna => rules::sauna::handle_event(table, ev, prog, &mut self.scoring, &mut self.multiball, &mut self.next_fx_id),
                RulesId::Foundry => rules::foundry::handle_event(table, ev, prog, &mut self.scoring, &mut self.multiball, &mut self.next_fx_id),
                RulesId::Archipelago => rules::archipelago::handle_event(table, ev, prog, &mut self.scoring, &mut self.multiball, &mut self.next_fx_id),
                RulesId::Canyon => rules::canyon::handle_event(table, world, ev, prog, &mut self.scoring, &mut self.multiball, &mut self.next_fx_id),
            };
            if rule_out.score > 0 {
                self.players[self.current_player].score += rule_out.score;
            }
            if rule_out.advance_mult {
                let m = self.scoring.advance_multiplier();
                if rule_out.callout.is_none() {
                    self.callout(format!("{}X BONUS", m), 1, 1.4);
                }
            }
            if let Some((msg, pri, secs)) = rule_out.callout {
                self.callout(msg, pri, secs);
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
        self.refresh_objective(table.id);
        self.update_inserts(table);
    }

    pub fn begin_bonus_tally(&mut self, table: &TableDef) {
        let p = &self.players[self.current_player];
        let (lbl, units, val) = match table.rules {
            RulesId::Sauna => ("Sauna Heat", p.progress.sauna_heat, 500),
            RulesId::Foundry => ("Spinner Ticks", p.progress.spinner_ticks, 100),
            RulesId::Archipelago => ("Islands", p.progress.islands_lit_count_bonus + p.progress.island_bonus_chain as u32, 5_000),
            RulesId::Canyon => ("Vault Hits", p.progress.cracks_this_ball, 10_000),
        };
        let bonus_mult = if table.rules == RulesId::Archipelago {
            self.scoring.table_mult().max(p.progress.island_bonus_chain.clamp(1, 5))
        } else {
            self.scoring.table_mult()
        };
        self.bonus = BonusTally::build(
            self.scoring.targets_hit,
            self.scoring.ramps_orbits,
            self.scoring.upper_visits,
            self.scoring.total_combos,
            lbl,
            units,
            val,
            bonus_mult,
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

        let n = self.players.len();
        let next_p = (self.current_player + 1) % n;
        if next_p == 0 {
            if self.players[0].ball >= self.balls_per_game {
                let top = self.players.iter().map(|p| p.score).max().unwrap_or(0);
                self.callout("GAME OVER", 9, 99.0);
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
        let best = self.players.iter().map(|p| p.score).max().unwrap_or(0);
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
        if prog.extra_ball_lit {
            self.inserts[INSERT_EXTRA_BALL as usize] = InsertState::Blink4Hz;
        }

        // Guiding arrows (§2.6): solid when lit, 4 Hz blink for active objective!
        self.inserts[INSERT_ARROW_L_ORBIT as usize] = InsertState::On;
        self.inserts[INSERT_ARROW_R_ORBIT as usize] = InsertState::On;
        self.inserts[INSERT_ARROW_RAMP_1 as usize] = InsertState::On;
        self.inserts[INSERT_ARROW_RAMP_2 as usize] = InsertState::On;
        self.inserts[INSERT_ARROW_SCOOP as usize] = InsertState::On;
        self.inserts[INSERT_ARROW_HERO as usize] = InsertState::On;

        match table.rules {
            RulesId::Sauna => {
                for i in 0..3 {
                    self.inserts[(sauna_frost::INSERT_LEAF_1 + i as u8) as usize] =
                        if prog.leaf_lit[i] { InsertState::On } else { InsertState::Off };
                    self.inserts[(sauna_frost::INSERT_ICICLE_BASE + i as u8) as usize] =
                        if prog.icicles_hit[i] { InsertState::On } else { InsertState::Pulse };
                }
                self.inserts[sauna_frost::INSERT_STEAM_LIT as usize] = InsertState::On;
                self.inserts[sauna_frost::INSERT_HOT_STONES as usize] =
                    if prog.hot_stones_timer > 0.0 { InsertState::BlinkFast } else { InsertState::Pulse };
                self.inserts[sauna_frost::INSERT_ICE_LOCK as usize] =
                    if prog.lock_lit || self.multiball.super_lit { InsertState::Blink4Hz } else { InsertState::Pulse };
                self.inserts[sauna_frost::INSERT_ICE_BATH as usize] =
                    if prog.ice_bath_hurry > 0.0 { InsertState::Blink4Hz } else { InsertState::Pulse };
                for i in 0..3 {
                    self.inserts[(sauna_frost::INSERT_UPPER_BONUS_BASE + i as u8) as usize] =
                        if prog.sauna_upper_bonus[i] { InsertState::On } else { InsertState::Pulse };
                    self.inserts[(sauna_frost::INSERT_FROST_BASE + i as u8) as usize] =
                        if prog.frost_bonus_hit[i] { InsertState::On } else { InsertState::BlinkSlow };
                }
                self.inserts[sauna_frost::INSERT_AURORA as usize] =
                    if prog.aurora_count > 0 { InsertState::BlinkFast } else { InsertState::Pulse };
                if self.multiball.active || prog.lock_lit {
                    self.inserts[INSERT_ARROW_RAMP_1 as usize] = InsertState::Blink4Hz;
                } else if prog.ice_bath_hurry > 0.0 {
                    self.inserts[INSERT_ARROW_SCOOP as usize] = InsertState::Blink4Hz;
                } else {
                    self.inserts[INSERT_ARROW_HERO as usize] = InsertState::Blink4Hz;
                }
            }
            RulesId::Foundry => {
                self.inserts[orbital_foundry::INSERT_OVERDRIVE as usize] =
                    if prog.overdrive_lit || self.scoring.overdrive_active() { InsertState::Blink4Hz } else { InsertState::Pulse };
                self.inserts[orbital_foundry::INSERT_CORE_RING as usize] =
                    if prog.lock_lit || self.scoring.overdrive_active() { InsertState::Blink4Hz } else { InsertState::Pulse };
                self.inserts[orbital_foundry::INSERT_CORE_LOCK as usize] =
                    if prog.lock_lit { InsertState::Blink4Hz } else { InsertState::Pulse };
                self.inserts[orbital_foundry::INSERT_KICKBACK as usize] =
                    if prog.kickback_lit { InsertState::On } else { InsertState::Off };
                for i in 0..4 {
                    self.inserts[(orbital_foundry::INSERT_CAP_BASE + i as u8) as usize] =
                        if prog.cap_hit[i] { InsertState::On } else { InsertState::Pulse };
                }
                for i in 0..3 {
                    self.inserts[(orbital_foundry::INSERT_COOLANT_LANE_BASE + i as u8) as usize] =
                        if prog.coolant_lanes_lit[i] { InsertState::On } else { InsertState::Pulse };
                    self.inserts[(orbital_foundry::INSERT_PLASMA_BONUS_BASE + i as u8) as usize] =
                        if prog.plasma_bonus_hit[i] { InsertState::On } else { InsertState::BlinkSlow };
                    self.inserts[(orbital_foundry::INSERT_BONUS_X_BASE + i as u8) as usize] =
                        if prog.bonus_x_hit[i] { InsertState::On } else { InsertState::Pulse };
                }
                if self.multiball.active {
                    self.inserts[INSERT_ARROW_RAMP_1 as usize] = InsertState::Blink4Hz;
                    self.inserts[INSERT_ARROW_RAMP_2 as usize] = InsertState::Blink4Hz;
                } else if prog.overdrive_lit {
                    self.inserts[INSERT_ARROW_SCOOP as usize] = InsertState::Blink4Hz;
                } else {
                    self.inserts[INSERT_ARROW_HERO as usize] = InsertState::Blink4Hz;
                }
            }
            RulesId::Archipelago => {
                for i in 0..4 {
                    self.inserts[(archipelago_express::INSERT_ABCD_BASE + i as u8) as usize] =
                        if prog.abcd_lit[i] { InsertState::On } else { InsertState::Off };
                    self.inserts[(archipelago_express::INSERT_COMPASS_BASE + i as u8) as usize] =
                        if prog.compass_lit[i] { InsertState::On } else { InsertState::Pulse };
                }
                for i in 0..3 {
                    self.inserts[(archipelago_express::INSERT_HARBOR_BONUS_BASE + i as u8) as usize] =
                        if prog.harbor_bonus_hit[i] { InsertState::On } else { InsertState::BlinkSlow };
                }
                for i in 0..5 {
                    self.inserts[(archipelago_express::INSERT_ISLAND_GATE_BASE + i as u8) as usize] =
                        if i < prog.island_bonus_chain as usize { InsertState::On } else { InsertState::Off };
                }
                self.inserts[archipelago_express::INSERT_BELL_TOWER as usize] =
                    if prog.island_idx == 1 || prog.extra_ball_lit { InsertState::Blink4Hz } else { InsertState::Pulse };
                self.inserts[archipelago_express::INSERT_BEACON as usize] = InsertState::Pulse;
                self.inserts[archipelago_express::INSERT_CAPTIVE as usize] =
                    if prog.island_idx == 0 { InsertState::Blink4Hz } else { InsertState::Pulse };
                self.inserts[archipelago_express::INSERT_HARBOR_RAMP as usize] =
                    if prog.island_idx == 5 { InsertState::Blink4Hz } else { InsertState::Pulse };
                match prog.island_idx {
                    0 => self.inserts[INSERT_ARROW_HERO as usize] = InsertState::Blink4Hz,
                    1 => self.inserts[INSERT_ARROW_SCOOP as usize] = InsertState::Blink4Hz,
                    4 => self.inserts[INSERT_ARROW_R_ORBIT as usize] = InsertState::Blink4Hz,
                    5 => self.inserts[INSERT_ARROW_RAMP_1 as usize] = InsertState::Blink4Hz,
                    _ => self.inserts[INSERT_ARROW_RAMP_1 as usize] = InsertState::Blink4Hz,
                }
            }
            RulesId::Canyon => {
                for i in 0..3 {
                    self.inserts[(canyon_vault::INSERT_DYN_BASE + i as u8) as usize] =
                        if prog.dynamite_down[i] { InsertState::On } else { InsertState::Blink4Hz };
                    self.inserts[(canyon_vault::INSERT_PROSPECTOR_BASE + i as u8) as usize] =
                        if prog.prospector_lit[i] { InsertState::On } else { InsertState::Pulse };
                    self.inserts[(canyon_vault::INSERT_ASSAY_BONUS_BASE + i as u8) as usize] =
                        if prog.assay_bonus_hit[i] { InsertState::On } else { InsertState::Pulse };
                }
                for i in 0..4 {
                    self.inserts[(canyon_vault::INSERT_GOLD_VEIN_BASE + i as u8) as usize] =
                        if prog.gold_vein_hit[i] { InsertState::On } else { InsertState::BlinkSlow };
                }
                self.inserts[canyon_vault::INSERT_VAULT_OPEN as usize] =
                    if prog.door_armed || prog.vault_open { InsertState::Blink4Hz } else { InsertState::Pulse };
                self.inserts[canyon_vault::INSERT_GOLD_LOCK as usize] =
                    if prog.vault_open || self.multiball.active { InsertState::Blink4Hz } else { InsertState::Pulse };
                self.inserts[canyon_vault::INSERT_VARI as usize] =
                    if prog.minecart_hurry > 0.0 { InsertState::Blink4Hz } else { InsertState::Pulse };
                if prog.door_armed || prog.vault_open {
                    self.inserts[INSERT_ARROW_HERO as usize] = InsertState::Blink4Hz;
                } else if prog.minecart_hurry > 0.0 {
                    self.inserts[INSERT_ARROW_SCOOP as usize] = InsertState::Blink4Hz;
                } else {
                    self.inserts[INSERT_ARROW_RAMP_1 as usize] = InsertState::Blink4Hz;
                }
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
            InsertState::Blink4Hz => if (t * 4.0 * core::f32::consts::TAU).sin() > 0.0 { 1.0 } else { 0.08 },
            InsertState::Pulse => 0.45 + 0.55 * (0.5 + 0.5 * (t * 3.0).sin()),
        }
    }
}
