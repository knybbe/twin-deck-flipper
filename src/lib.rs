pub mod app;
pub mod game;
pub mod physics;
pub mod render;
pub mod tables;

#[cfg(target_arch = "wasm32")]
mod wasm_entry {
    use crate::app::{App, HudSnapshot};
    use crate::game::SfxEvent;
    use crate::render::camera::Camera;
    use crate::render::gpu::GpuRenderer;
    use crate::render::{QualityMode, ThemeMode};
    use crate::tables::TableId;
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;

    struct Engine {
        app: App,
        gpu: GpuRenderer,
    }

    thread_local! {
        static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
    }

    fn with_engine<R>(f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
        ENGINE.with(|cell| cell.borrow_mut().as_mut().map(f))
    }

    #[wasm_bindgen]
    #[allow(clippy::too_many_arguments)]
    pub async fn tdf_init(
        canvas: web_sys::HtmlCanvasElement,
        width: u32,
        height: u32,
        table_slug: String,
        seed: u32,
        system_dark: bool,
        freeze: bool,
        speed_mul: u32,
        prefer_webgpu: bool,
    ) -> Result<String, JsValue> {
        console_error_panic_hook::set_once();

        let table_id = TableId::from_slug(&table_slug).unwrap_or(TableId::SaunaFrost);
        let mut app = App::new(table_id, seed, system_dark);
        if freeze {
            app.freeze_time = Some(1.25);
        }
        app.speed_mul = speed_mul.clamp(1, 8);

        let gpu = GpuRenderer::init(canvas, width, height, &app.table, &app.env_cache, prefer_webgpu)
            .await
            .map_err(|e| JsValue::from_str(&e))?;
        let backend = gpu.backend_name.to_string();
        app.table_dirty = false;
        app.env_dirty = false;

        ENGINE.with(|cell| {
            *cell.borrow_mut() = Some(Engine { app, gpu });
        });
        Ok(backend)
    }

    #[wasm_bindgen]
    pub fn tdf_resize(width: u32, height: u32) {
        with_engine(|e| e.gpu.resize(width, height));
    }

    #[wasm_bindgen]
    pub fn tdf_tick_and_render(dt_secs: f32) -> Result<String, JsValue> {
        let mut res = Ok(String::new());
        with_engine(|e| {
            let sfx: Vec<SfxEvent> = e.app.step_frame(dt_secs);
            if e.app.table_dirty {
                e.gpu.load_table(&e.app.table, e.app.active_art());
                e.app.table_dirty = false;
                e.app.lower_art_dirty = false;
            } else if e.app.lower_art_dirty {
                e.gpu.update_lower_art(&e.app.table, e.app.active_art());
                e.app.lower_art_dirty = false;
            }
            if e.app.env_dirty {
                e.gpu.update_envmap(&e.app.env_cache);
                e.app.env_dirty = false;
            }
            let w = e.gpu.config.width;
            let h = e.gpu.config.height;
            let scene = e.app.build_scene(w, h, e.gpu.encode_srgb);
            let cam = Camera::fit_cabinet(w.max(1) as f32 / h.max(1) as f32, e.app.shake_pos[0], e.app.shake_pos[1]);
            let fwd = (cam.target - cam.eye).normalize();
            let right = fwd.cross(cam.up).normalize();
            let up = right.cross(fwd).normalize();

            if let Err(err) = e.gpu.render_frame(&scene, right, up) {
                res = Err(JsValue::from_str(&err));
                return;
            }
            let hud_json = if e.app.hud_dirty {
                e.app.hud_dirty = false;
                HudSnapshot::to_json(&e.app)
            } else {
                String::new()
            };
            let sfx_json: Vec<String> = sfx
                .iter()
                .map(|s| format!(r#"{{"k":"{:?}","p":{:.2},"g":{:.2}}}"#, s.kind, s.pan, s.gain))
                .collect();
            res = Ok(format!(
                r#"{{"hud":{},"sfx":[{}]}}"#,
                if hud_json.is_empty() { "null" } else { &hud_json },
                sfx_json.join(",")
            ));
        });
        res
    }

    #[wasm_bindgen]
    pub fn tdf_set_table(slug: String) {
        if let Some(id) = TableId::from_slug(&slug) {
            with_engine(|e| e.app.set_table(id));
        }
    }

    #[wasm_bindgen]
    pub fn tdf_start_game(players: u32) {
        with_engine(|e| e.app.start_game(players as usize));
    }

    #[wasm_bindgen]
    pub fn tdf_return_to_picker() {
        with_engine(|e| {
            e.app.game.phase = crate::game::GamePhase::TablePicker;
            e.app.game.paused = false;
            e.app.hud_dirty = true;
        });
    }

    #[wasm_bindgen]
    pub fn tdf_set_paused(paused: bool) {
        with_engine(|e| {
            e.app.game.paused = paused;
            e.app.hud_dirty = true;
        });
    }

    #[wasm_bindgen]
    pub fn tdf_set_flipper(side: u8, down: bool) {
        with_engine(|e| {
            if side == 0 {
                if down && !e.app.input_left_held {
                    e.app.input_latched_left = true;
                }
                e.app.input_left_held = down;
            } else {
                if down && !e.app.input_right_held {
                    e.app.input_latched_right = true;
                }
                e.app.input_right_held = down;
            }
        });
    }

    #[wasm_bindgen]
    pub fn tdf_nudge(side: u8) {
        with_engine(|e| match side {
            0 => e.app.input_nudge_left = true,
            1 => e.app.input_nudge_right = true,
            2 => e.app.input_nudge_up = true,
            _ => {}
        });
    }

    #[wasm_bindgen]
    pub fn tdf_plunger_hold(held: bool) {
        with_engine(|e| {
            if e.app.input_plunger_held && !held {
                e.app.input_plunger_released = true;
            }
            e.app.input_plunger_held = held;
        });
    }

    #[wasm_bindgen]
    pub fn tdf_plunger_drag(power: f32) {
        with_engine(|e| {
            e.app.input_plunger_drag = Some(power.clamp(0.0, 1.0));
            e.app.input_plunger_held = true;
        });
    }

    #[wasm_bindgen]
    pub fn tdf_plunger_release(power: f32) {
        with_engine(|e| {
            e.app.input_plunger_drag = None;
            e.app.input_plunger_held = false;
            e.app.input_launch_power = power.clamp(0.0, 1.0);
            e.app.input_plunger_released = true;
        });
    }

    #[wasm_bindgen]
    pub fn tdf_set_theme(mode: String) {
        let tm = match mode.as_str() {
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::Auto,
        };
        with_engine(|e| e.app.set_theme_mode(tm));
    }

    #[wasm_bindgen]
    pub fn tdf_set_system_dark(dark: bool) {
        with_engine(|e| e.app.set_system_dark(dark));
    }

    #[wasm_bindgen]
    pub fn tdf_set_quality(mode: String) {
        let q = match mode.as_str() {
            "high" => QualityMode::High,
            "low" => QualityMode::Low,
            _ => QualityMode::Auto,
        };
        with_engine(|e| e.app.quality = q);
    }

    #[wasm_bindgen]
    pub fn tdf_set_ball_speed(mode: String) {
        with_engine(|e| e.app.set_ball_speed(&mode));
    }

    #[wasm_bindgen]
    pub fn tdf_submit_initials(initials: String) {
        let chars: Vec<char> = initials
            .to_uppercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(3)
            .collect();
        let arr = [
            chars.first().copied().unwrap_or('A'),
            chars.get(1).copied().unwrap_or('A'),
            chars.get(2).copied().unwrap_or('A'),
        ];
        with_engine(|e| {
            e.app.game.submit_initials(arr);
            e.app.hud_dirty = true;
        });
    }

    #[wasm_bindgen]
    pub fn tdf_launch_ball(power: f32) {
        with_engine(|e| e.app.debug_launch_ball(power));
    }

    #[wasm_bindgen]
    pub fn tdf_spawn_multiball(count: u32) {
        with_engine(|e| e.app.debug_spawn_multiball(count as usize));
    }

    #[wasm_bindgen]
    pub fn tdf_get_state() -> String {
        with_engine(|e| e.app.debug_state_json()).unwrap_or_else(|| "{}".to_string())
    }

    #[wasm_bindgen]
    pub fn tdf_set_playfield_art(
        table_idx: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), JsValue> {
        // Trust-boundary validation (§3.1)
        if table_idx >= 4 {
            return Err(JsValue::from_str("invalid table_idx"));
        }
        if !(16..=2048).contains(&width) || !(16..=4096).contains(&height) {
            return Err(JsValue::from_str("invalid art dimensions"));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|p| p.checked_mul(4))
            .ok_or_else(|| JsValue::from_str("dimension overflow"))?;
        if rgba.len() != expected {
            return Err(JsValue::from_str("rgba byte length mismatch"));
        }
        let bytes = rgba.to_vec();
        with_engine(|e| e.app.set_playfield_art(table_idx as usize, width, height, bytes));
        Ok(())
    }

    #[wasm_bindgen]
    pub fn tdf_get_backend() -> String {
        with_engine(|e| e.gpu.backend_name.to_string()).unwrap_or_default()
    }
}
