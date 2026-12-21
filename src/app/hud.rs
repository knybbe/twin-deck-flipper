use crate::app::App;
use crate::game::GamePhase;

pub struct HudSnapshot;

impl HudSnapshot {
    /// Serializes a compact JSON payload consumed by `web/js/hud.js`.
    /// Zero '%' characters anywhere in output!
    pub fn to_json(app: &App) -> String {
        let g = &app.game;
        let p = g.cur_player();
        let (callout, callout_pri, callout_ttl) = match g.active_callout() {
            Some(c) => (escape_json(&c.text), c.pri, c.ttl.max(0.0)),
            None => (String::new(), 0, 0.0),
        };
        let phase = match g.phase {
            GamePhase::TablePicker => "picker",
            GamePhase::PassCard => "pass",
            GamePhase::BallReady => "ready",
            GamePhase::Live => "live",
            GamePhase::BonusTally => "bonus",
            GamePhase::GameOver => "gameover",
            GamePhase::InitialsEntry => "initials",
        };
        let in_plunger = app.world.balls.iter().any(|b| matches!(b.mode, crate::physics::BallMode::InPlunger));
        let bonus_lines: Vec<String> = g
            .bonus
            .lines
            .iter()
            .take(g.bonus.revealed_lines)
            .map(|l| format!(r#"{{"label":"{}","count":{},"total":{}}}"#, escape_json(&l.label), l.count, l.total))
            .collect();
        let hs_entries: Vec<String> = g.high_scores[app.table.id.index()]
            .entries
            .iter()
            .map(|e| {
                let s: String = e.initials.iter().collect();
                format!(r#"{{"initials":"{}","score":{}}}"#, escape_json(&s), e.score)
            })
            .collect();

        format!(
            r#"{{"table":"{}","tableName":"{}","accent":"{}","phase":"{}","score":{},"ball":{},"ballsPerGame":{},"player":{},"playerName":"{}","playerColor":"{}","players":{},"mult":{},"combo":{},"comboShow":{},"tiltBumps":{},"tilted":{},"ballSave":{},"ballSaveBlink":{},"overdrive":{},"multiball":{},"inPlunger":{},"plungerSegs":{},"skillStart":{},"dmd":{{"callout":"{}","calloutPri":{},"calloutTtl":{:.2},"objective":"{}"}},"nudgeL":{:.2},"nudgeR":{:.2},"leftDown":{},"rightDown":{},"paused":{},"bonusTilted":{},"bonusTotal":{},"bonusMult":{},"bonusLines":[{}],"highScores":[{}]}}"#,
            app.table.id.slug(),
            escape_json(app.table.name),
            app.table.art.accent_hex,
            phase,
            p.score,
            p.ball,
            g.balls_per_game,
            g.current_player + 1,
            escape_json(&p.name),
            p.color_hex,
            g.players.len(),
            g.scoring.eff_mult(),
            g.scoring.combo_count,
            g.scoring.combo_banner_timer > 0.0,
            g.tilt.bumps,
            g.tilt.tilted,
            g.ball_save.is_active(),
            g.ball_save.is_blinking(),
            g.scoring.overdrive_active(),
            g.multiball.active,
            in_plunger,
            g.plunger.segments_lit(),
            g.plunger.skill_band_start,
            callout,
            callout_pri,
            callout_ttl,
            escape_json(&g.objective),
            g.nudge_edge_flash.0,
            g.nudge_edge_flash.1,
            g.left_down,
            g.right_down,
            g.paused,
            g.bonus.tilted,
            g.bonus.grand_total,
            g.bonus.multiplier,
            bonus_lines.join(","),
            hs_entries.join(",")
        )
    }
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "")
}
