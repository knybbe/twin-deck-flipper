use crate::game::{Game, TiltLevel};
use crate::physics::{ColliderKind, Deck, SensorKind, World, BALL_R};
use crate::render::camera::{table_rotation_mat, table_to_world, Camera};
use crate::render::lights::{LightRig, PointLight, MAX_POINT_LIGHTS};
use crate::render::particles::ParticleGpu;
use crate::render::theme::RenderTheme;
use crate::render::InterpState;
use crate::tables::geom3::{phys_to_table3, to_table3, upper_z_for_table, LOWER_DECK_Z};
use crate::tables::{PostStyle, PropKind, TableDef, TableId};
use glam::{Mat4, Quat, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FrameUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub light_view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],      // xyz + time
    pub key_dir_inten: [f32; 4],   // xyz (to light) + key_intensity
    pub key_color_amb: [f32; 4],   // rgb + ambient_gi
    pub fill_color_env: [f32; 4],  // rgb + env_intensity
    pub bg_top_exp: [f32; 4],      // rgb + exposure
    pub bg_bot_bloom: [f32; 4],    // rgb + bloom_strength
    pub post_params: [f32; 4],     // bloom_threshold, shadow_bias, encode_srgb, tilt_dim
    pub accent_pad: [f32; 4],      // table accent rgb for moody arcade bokeh backdrop
    pub light_count_pad: [u32; 4], // x = point light count
    pub sh9: [[f32; 4]; 9],
    pub lights: [PointLight; MAX_POINT_LIGHTS],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ObjectUniforms {
    pub model: [[f32; 4]; 4],
    pub normal_mat: [[f32; 4]; 4],
    pub base_color: [f32; 4],     // rgb + alpha
    pub pbr_params: [f32; 4],     // roughness, metallic, clearcoat, normal_strength
    pub emissive_clip: [f32; 4],  // rgb * intensity, clip_z (table frame)
    pub flags: [f32; 4],          // x = tex_mode (0=const,1=lower_pf,2=upper_pf,3=props,4=cab), y = fresnel_glass, z = uv_tile_idx, w = unlit/emissive_boost
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MaterialKind {
    Opaque,
    Translucent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StaticMeshId {
    LowerPlayfield,
    UpperPlayfield,
    UpperFrame,
    CabinetBody,
    CabinetRails,
    CabinetGlass,
    LowerWalls,
    UpperWalls,
    Slingshots,
    PlasticTrim,
    Screws,
    Pillar,
    HexPillar,
    LowerFlipperL,
    LowerFlipperR,
    LowerFlipperUpper,
    UpperFlipperL,
    UpperFlipperR,
    LowerFlipperRubberL,
    LowerFlipperRubberR,
    LowerFlipperUpperRubber,
    UpperFlipperRubberL,
    UpperFlipperRubberR,
    BallSphere,
    BallShadow,
    Spring,
    PlungerRod,
    KiuasStones,
    BumperSkirt,
    BumperCap,
    HoleRim,
    PlasmaTurbine,
    SpinnerBlade,
    DropSlot,
    CoilCore,
    ReactorCore,
    GimbalRing,
    ArmorShield,
    UnitBox,
    Bell,
    BellTower,
    Dynamite,
    MineArch,
    VaultWheel,
    GoldNugget,
    NeonLeft,
    NeonRight,
    RampFloor(usize),
    RampRails(usize),
    Insert(usize),
    GateFrame(usize),
    GateLoop(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct DrawCmd {
    pub mesh: StaticMeshId,
    pub pass: MaterialKind,
    pub uniforms: ObjectUniforms,
    pub cast_shadow: bool,
}

#[derive(Clone, Debug)]
pub struct FrameScene {
    pub frame: FrameUniforms,
    pub draws: Vec<DrawCmd>,
    pub particles: Vec<ParticleGpu>,
}

#[allow(clippy::too_many_arguments)]
pub fn make_obj(
    model: Mat4,
    base_color: [f32; 4],
    roughness: f32,
    metallic: f32,
    clearcoat: f32,
    emissive: [f32; 3],
    tex_mode: f32,
    fresnel_glass: f32,
    clip_z: f32,
) -> ObjectUniforms {
    let nm = model.inverse().transpose();
    ObjectUniforms {
        model: model.to_cols_array_2d(),
        normal_mat: nm.to_cols_array_2d(),
        base_color,
        pbr_params: [roughness, metallic, clearcoat, 1.0],
        emissive_clip: [emissive[0], emissive[1], emissive[2], clip_z],
        flags: [tex_mode, fresnel_glass, 0.0, 0.0],
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_frame_scene(
    table: &TableDef,
    game: &Game,
    world: &World,
    interp: &InterpState,
    camera: &Camera,
    theme: &RenderTheme,
    lights: &mut LightRig,
    sh9: [[f32; 4]; 9],
    particles: Vec<ParticleGpu>,
    anim_time: f32,
    shake_table: [f32; 2],
    encode_srgb: bool,
) -> FrameScene {
    let table_xf = Mat4::from_translation(Vec3::new(shake_table[0], shake_table[1], 0.0)) * table_rotation_mat();
    let (light_vp, key_dir) = Camera::light_view_proj(theme.is_dark);
    let pal = &table.art.palette;

    let tilted = game.tilt.level() == TiltLevel::Tilted;
    let overdrive = game.scoring.overdrive_active();
    let hot_stones = game.players[game.current_player].progress.hot_stones_timer > 0.0;
    let gi_col = if theme.is_dark { table.art.gi_color_dark } else { table.art.gi_color_light };
    lights.build(table, anim_time, overdrive, hot_stones, tilted, gi_col);

    let tilt_dim = if tilted { 0.25 } else { 1.0 };
    let frame = FrameUniforms {
        view_proj: camera.view_proj.to_cols_array_2d(),
        light_view_proj: light_vp.to_cols_array_2d(),
        camera_pos: [camera.eye.x, camera.eye.y, camera.eye.z, anim_time],
        key_dir_inten: [key_dir.x, key_dir.y, key_dir.z, theme.key_intensity * tilt_dim],
        key_color_amb: [
            theme.key_color[0],
            theme.key_color[1],
            theme.key_color[2],
            theme.ambient_gi * tilt_dim,
        ],
        fill_color_env: [theme.fill_color[0], theme.fill_color[1], theme.fill_color[2], theme.env_intensity],
        bg_top_exp: [theme.bg_top[0], theme.bg_top[1], theme.bg_top[2], theme.exposure],
        bg_bot_bloom: [theme.bg_bottom[0], theme.bg_bottom[1], theme.bg_bottom[2], theme.bloom_strength],
        post_params: [
            theme.bloom_threshold,
            theme.shadow_bias,
            if encode_srgb { 1.0 } else { 0.0 },
            tilt_dim,
        ],
        accent_pad: [pal.accent[0], pal.accent[1], pal.accent[2], 1.0],
        light_count_pad: [lights.count as u32, 0, 0, 0],
        sh9,
        lights: lights.lights,
    };

    let mut particles = particles;
    let mut draws = Vec::with_capacity(220);

    // 1. Cabinet shell & mitered rails
    let cab_base_col = if table.brass_cabinet { [0.46, 0.24, 0.11, 1.0] } else { [0.20, 0.15, 0.12, 1.0] };
    draws.push(DrawCmd {
        mesh: StaticMeshId::CabinetBody,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(table_xf, cab_base_col, 0.40, 0.10, 0.3, [0.0; 3], 4.0, 0.0, -5.0),
        cast_shadow: true,
    });
    draws.push(DrawCmd {
        mesh: StaticMeshId::CabinetRails,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(
            table_xf,
            [pal.rail_metal[0] * 0.85, pal.rail_metal[1] * 0.85, pal.rail_metal[2] * 0.85, 1.0],
            pal.rail_rough.max(0.20),
            0.94,
            0.25,
            [0.0; 3],
            0.0,
            0.0,
            -5.0,
        ),
        cast_shadow: true,
    });

    // 2. Lower Playfield (1024x2048 PBR composite from WebP art or clean procedural fallback)
    draws.push(DrawCmd {
        mesh: StaticMeshId::LowerPlayfield,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(table_xf, [1.0, 1.0, 1.0, 1.0], 0.12, 0.0, 0.95, [0.0; 3], 1.0, 0.0, -5.0),
        cast_shadow: false,
    });

    // 3. Lower & Upper deck guide walls
    draws.push(DrawCmd {
        mesh: StaticMeshId::LowerWalls,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(
            table_xf,
            [pal.rail_metal[0] * 0.9, pal.rail_metal[1] * 0.9, pal.rail_metal[2] * 0.9, 1.0],
            0.22,
            0.88,
            0.2,
            [0.0; 3],
            0.0,
            0.0,
            -5.0,
        ),
        cast_shadow: true,
    });
    draws.push(DrawCmd {
        mesh: StaticMeshId::UpperWalls,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(
            table_xf,
            [pal.rail_metal[0], pal.rail_metal[1], pal.rail_metal[2], 1.0],
            0.18,
            0.94,
            0.2,
            [0.0; 3],
            0.0,
            0.0,
            -5.0,
        ),
        cast_shadow: true,
    });

    // 4. Translucent beveled playfield plastics (slings, orbit guides, chute covers) + chrome screws
    draws.push(DrawCmd {
        mesh: StaticMeshId::Slingshots,
        pass: MaterialKind::Translucent,
        uniforms: make_obj(
            table_xf,
            [pal.accent[0] * 0.8 + 0.2, pal.accent[1] * 0.8 + 0.2, pal.accent[2] * 0.8 + 0.2, 0.56],
            0.12,
            0.04,
            0.95,
            [pal.accent[0] * 0.25 * tilt_dim, pal.accent[1] * 0.25 * tilt_dim, pal.accent[2] * 0.25 * tilt_dim],
            0.0,
            0.6,
            -5.0,
        ),
        cast_shadow: true,
    });
    draws.push(DrawCmd {
        mesh: StaticMeshId::PlasticTrim,
        pass: MaterialKind::Translucent,
        uniforms: make_obj(
            table_xf,
            [pal.accent[0] * 0.7 + 0.3, pal.accent[1] * 0.7 + 0.3, pal.accent[2] * 0.7 + 0.3, 0.42],
            0.12,
            0.02,
            0.95,
            [pal.accent[0] * 0.14 * tilt_dim, pal.accent[1] * 0.14 * tilt_dim, pal.accent[2] * 0.14 * tilt_dim],
            0.0,
            0.7,
            -5.0,
        ),
        cast_shadow: false,
    });
    draws.push(DrawCmd {
        mesh: StaticMeshId::Screws,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(table_xf, [0.94, 0.96, 0.99, 1.0], 0.14, 0.98, 0.2, [0.0; 3], 0.0, 0.0, -5.0),
        cast_shadow: false,
    });

    // 5. Recessed plunger 3D coiled helical spring & shooter rod
    let pull = game.plunger.power * 0.070;
    let tip_y = 2.0 - 1.89 - pull;
    let spring_len = (tip_y + 0.02).max(0.035);
    let spring_xf = table_xf
        * Mat4::from_translation(Vec3::new(0.93, -0.02, 0.026))
        * Mat4::from_scale(Vec3::new(1.0, spring_len, 1.0));
    draws.push(DrawCmd {
        mesh: StaticMeshId::Spring,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(spring_xf, [0.85, 0.87, 0.90, 1.0], 0.22, 0.95, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
        cast_shadow: true,
    });
    let rod_xf = table_xf * Mat4::from_translation(Vec3::new(0.93, tip_y, 0.026));
    draws.push(DrawCmd {
        mesh: StaticMeshId::PlungerRod,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(rod_xf, [0.92, 0.94, 0.97, 1.0], 0.12, 0.98, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
        cast_shadow: true,
    });

    // 6. Sculpted vertex posts at EVERY polygon vertex of the custom mini-deck (§3.2)
    let (post_mesh_id, post_col, post_rough, post_met, post_pass) = match table.upper_post_style {
        PostStyle::FrostedAcrylic => (StaticMeshId::Pillar, [0.80, 0.96, 1.0, 0.72], 0.34, 0.05, MaterialKind::Translucent),
        PostStyle::HexChrome => (StaticMeshId::HexPillar, [0.90, 0.94, 0.98, 1.0], 0.16, 0.98, MaterialKind::Opaque),
        PostStyle::Brass => (StaticMeshId::HexPillar, [0.94, 0.76, 0.30, 1.0], 0.20, 0.98, MaterialKind::Opaque),
    };
    for &(px, py) in &table.footprint {
        let p_xf = table_xf * Mat4::from_translation(Vec3::from_array(to_table3(px, py, 0.0)));
        draws.push(DrawCmd {
            mesh: post_mesh_id,
            pass: post_pass,
            uniforms: make_obj(
                p_xf,
                post_col,
                post_rough,
                post_met,
                0.35,
                if table.upper_post_style == PostStyle::FrostedAcrylic {
                    [pal.rim_glow[0] * 0.25 * tilt_dim, pal.rim_glow[1] * 0.25 * tilt_dim, pal.rim_glow[2] * 0.25 * tilt_dim]
                } else {
                    [0.0; 3]
                },
                0.0,
                0.0,
                -5.0,
            ),
            cast_shadow: true,
        });
    }

    // 7. Custom-shaped beveled clear-acrylic mini-deck + animated edge-lit LED rail (§3.2)
    draws.push(DrawCmd {
        mesh: StaticMeshId::UpperPlayfield,
        pass: MaterialKind::Translucent,
        uniforms: make_obj(
            table_xf,
            [pal.upper_tint[0], pal.upper_tint[1], pal.upper_tint[2], 1.0],
            0.05,
            0.04,
            0.98,
            [pal.rim_glow[0] * 0.02 * tilt_dim, pal.rim_glow[1] * 0.02 * tilt_dim, pal.rim_glow[2] * 0.02 * tilt_dim],
            2.0,
            0.78,
            -5.0,
        ),
        cast_shadow: false,
    });
    let prog = &game.players[game.current_player].progress;
    let feature_lit = prog.lock_lit || game.multiball.active || prog.vault_open || overdrive;
    let chase_pulse = if feature_lit {
        1.15 + 0.85 * (0.5 + 0.5 * (anim_time * 8.0).sin())
    } else {
        0.95 + 0.20 * (0.5 + 0.5 * (anim_time * 2.5).sin())
    };
    draws.push(DrawCmd {
        mesh: StaticMeshId::UpperFrame,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(
            table_xf,
            [pal.rim_glow[0] * 0.9 + 0.1, pal.rim_glow[1] * 0.9 + 0.1, pal.rim_glow[2] * 0.9 + 0.1, 1.0],
            0.12,
            0.25,
            0.92,
            [pal.rim_glow[0] * chase_pulse * tilt_dim, pal.rim_glow[1] * chase_pulse * tilt_dim, pal.rim_glow[2] * chase_pulse * tilt_dim],
            0.0,
            0.0,
            -5.0,
        ),
        cast_shadow: false,
    });

    // 8. Molded 3D flippers + dark rough rubber ring (0.7) + chrome pivot cap (§3.2)
    //    Upper flippers use table accent colour!
    let lower_body_col = [0.96, 0.95, 0.91, 1.0];
    let upper_body_col = [pal.accent[0], pal.accent[1], pal.accent[2], 1.0];
    let dark_rubber = [0.09, 0.09, 0.10, 1.0];

    let mut upper_seen = 0usize;
    for fl in &world.flippers {
        let ang_phys = interp.flipper_angle(fl.id, 1.0, fl.angle);
        let z_base = match fl.deck {
            Deck::Lower => LOWER_DECK_Z + 0.004,
            Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, fl.pivot.y * 0.5) + 0.004,
        };
        let tpos = Vec3::from_array(phys_to_table3(fl.pivot, z_base));
        let xf = table_xf * Mat4::from_translation(tpos) * Mat4::from_rotation_z(-ang_phys);
        let (core_id, rub_id, body_col) = match fl.deck {
            Deck::Lower => {
                if fl.len < 0.11 {
                    (StaticMeshId::LowerFlipperUpper, StaticMeshId::LowerFlipperUpperRubber, upper_body_col)
                } else if fl.side == crate::physics::Side::Left {
                    (StaticMeshId::LowerFlipperL, StaticMeshId::LowerFlipperRubberL, lower_body_col)
                } else {
                    (StaticMeshId::LowerFlipperR, StaticMeshId::LowerFlipperRubberR, lower_body_col)
                }
            }
            Deck::Upper => {
                let is_first = upper_seen == 0;
                upper_seen += 1;
                if is_first {
                    (StaticMeshId::UpperFlipperL, StaticMeshId::UpperFlipperRubberL, upper_body_col)
                } else {
                    (StaticMeshId::UpperFlipperR, StaticMeshId::UpperFlipperRubberR, upper_body_col)
                }
            }
        };
        draws.push(DrawCmd {
            mesh: core_id,
            pass: MaterialKind::Opaque,
            uniforms: make_obj(xf, body_col, 0.22, 0.18, 0.85, [body_col[0] * 0.10 * tilt_dim, body_col[1] * 0.10 * tilt_dim, body_col[2] * 0.10 * tilt_dim], 0.0, 0.0, -5.0),
            cast_shadow: true,
        });
        draws.push(DrawCmd {
            mesh: rub_id,
            pass: MaterialKind::Opaque,
            uniforms: make_obj(xf, dark_rubber, 0.70, 0.02, 0.05, [0.0; 3], 0.0, 0.0, -5.0),
            cast_shadow: true,
        });
    }

    // 9. Playfield lit inserts (independent emissive bloom discs + 4 Hz objective arrows!)
    for (i, ins) in table.art.inserts.iter().enumerate() {
        let bright = game.insert_brightness(ins.id, anim_time);
        let z = match ins.deck {
            Deck::Lower => 0.0,
            Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, ins.ny),
        };
        let xf = table_xf
            * Mat4::from_translation(Vec3::from_array(to_table3(ins.nx, ins.ny, z)))
            * Mat4::from_rotation_z(-ins.rot);
        let base_alpha = 0.22 + 0.72 * bright;
        let glow_mul = (0.08 + 2.5 * bright) * tilt_dim;
        draws.push(DrawCmd {
            mesh: StaticMeshId::Insert(i),
            pass: MaterialKind::Translucent,
            uniforms: make_obj(
                xf,
                [ins.color[0] * 0.45 + 0.12, ins.color[1] * 0.45 + 0.12, ins.color[2] * 0.45 + 0.12, base_alpha],
                0.14,
                0.0,
                0.85,
                [ins.color[0] * glow_mul, ins.color[1] * glow_mul, ins.color[2] * glow_mul],
                0.0,
                0.0,
                -5.0,
            ),
            cast_shadow: false,
        });
    }

    // 10. Ramps, wireforms (cross-ties every 0.05 W), helix & lifts
    for (i, _tp) in table.paths.iter().enumerate() {
        draws.push(DrawCmd {
            mesh: StaticMeshId::RampFloor(i),
            pass: MaterialKind::Translucent,
            uniforms: make_obj(
                table_xf,
                [pal.accent[0] * 0.65 + 0.25, pal.accent[1] * 0.65 + 0.25, pal.accent[2] * 0.65 + 0.25, 0.34],
                0.09,
                0.08,
                0.92,
                [pal.accent[0] * 0.10 * tilt_dim, pal.accent[1] * 0.10 * tilt_dim, pal.accent[2] * 0.10 * tilt_dim],
                0.0,
                0.9,
                -5.0,
            ),
            cast_shadow: true,
        });
        draws.push(DrawCmd {
            mesh: StaticMeshId::RampRails(i),
            pass: MaterialKind::Opaque,
            uniforms: make_obj(
                table_xf,
                [pal.rail_metal[0], pal.rail_metal[1], pal.rail_metal[2], 1.0],
                pal.rail_rough * 0.72,
                0.98,
                0.0,
                [0.0; 3],
                0.0,
                0.0,
                -5.0,
            ),
            cast_shadow: true,
        });
    }

    // 11. Sculpted 3D hardware & hero toys per table (§3.2)
    for prop in &table.props {
        let z_deck = match prop.deck {
            Deck::Lower => 0.0,
            Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, prop.ny),
        };
        let pos = Vec3::from_array(to_table3(prop.nx, prop.ny, z_deck + prop.z_off));
        let base_xf = table_xf * Mat4::from_translation(pos) * Mat4::from_rotation_z(prop.rot) * Mat4::from_scale(Vec3::splat(prop.scale));
        let col_ref = prop.collider_id.and_then(|cid| world.collider_by_id(cid));
        let flash = col_ref.map_or(0.0, |c| (c.flash_timer / 0.12).clamp(0.0, 1.0));

        match prop.kind {
            PropKind::KiuasBumper | PropKind::KiuasBashToy => {
                let off = col_ref.map_or(Vec3::ZERO, |c| Vec3::new(c.dynamic_offset.x, -c.dynamic_offset.y, 0.0));
                let k_xf = base_xf * Mat4::from_translation(off);
                let flicker = 0.8 + 0.35 * (anim_time * 9.0 + prop.idx as f32).sin();
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperSkirt,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(k_xf, [0.85, 0.88, 0.92, 1.0], 0.22, 0.98, 0.0, [1.0 * flash * tilt_dim, 0.4 * flash * tilt_dim, 0.1 * flash * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                draws.push(DrawCmd {
                    mesh: StaticMeshId::KiuasStones,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(k_xf, [0.28, 0.25, 0.24, 1.0], 0.85, 0.05, 0.0, [0.55 * flicker * tilt_dim, 0.16 * flicker * tilt_dim, 0.03 * flicker * tilt_dim], 3.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                let boost = (if hot_stones { 2.6 } else { 1.15 } + 2.8 * flash) * tilt_dim;
                let cap_xf = k_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.048));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperCap,
                    pass: MaterialKind::Translucent,
                    uniforms: make_obj(cap_xf, [1.0, 0.48, 0.20, 0.86], 0.14, 0.0, 0.9, [1.0 * boost, 0.42 * boost, 0.14 * boost], 0.0, 0.5, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::BirchDropTarget | PropKind::LighthouseTarget | PropKind::DynamiteDropTarget => {
                // Physical sink (0 -> 1 over 80 ms) by sink * 0.03 W + slot cover!
                let sink = col_ref.and_then(|c| if let ColliderKind::DropTarget { sink, .. } = c.kind { Some(sink) } else { None }).unwrap_or(0.0);
                let dz = -sink * 0.03;
                // Dark slot cover on playfield
                draws.push(DrawCmd {
                    mesh: StaticMeshId::DropSlot,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf, [0.05, 0.05, 0.06, 1.0], 0.78, 0.1, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
                let (col_rgb, mesh_id, sc) = match prop.kind {
                    PropKind::BirchDropTarget => ([0.93, 0.89, 0.82, 1.0], StaticMeshId::UnitBox, Vec3::new(0.044, 0.011, 0.038)),
                    PropKind::LighthouseTarget => ([0.94, 0.22, 0.18, 1.0], StaticMeshId::UnitBox, Vec3::new(0.042, 0.011, 0.038)),
                    _ => ([0.88, 0.16, 0.12, 1.0], StaticMeshId::Dynamite, Vec3::splat(0.85)),
                };
                let target_xf = if mesh_id == StaticMeshId::UnitBox {
                    base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.020 + dz)) * Mat4::from_scale(sc)
                } else {
                    base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, dz)) * Mat4::from_scale(sc)
                };
                draws.push(DrawCmd {
                    mesh: mesh_id,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(target_xf, col_rgb, 0.36, 0.06, 0.4, [0.0; 3], 0.0, 0.0, z_deck),
                    cast_shadow: sink < 0.7,
                });
            }
            PropKind::IcicleStandup | PropKind::AssayStandup | PropKind::HazardStandup | PropKind::BonusStandup => {
                let col_rgb = match prop.kind {
                    PropKind::IcicleStandup => [0.58, 0.94, 1.0, 1.0],
                    PropKind::AssayStandup => [1.0, 0.84, 0.32, 1.0],
                    PropKind::BonusStandup => [
                        pal.accent[0] * 0.55 + 0.45,
                        pal.accent[1] * 0.55 + 0.45,
                        pal.accent[2] * 0.55 + 0.45,
                        1.0,
                    ],
                    _ => [1.0, 0.68, 0.05, 1.0],
                };
                let base_em = if prop.kind == PropKind::BonusStandup { 0.46 } else { 0.28 };
                let em = [col_rgb[0] * (base_em + 1.8 * flash) * tilt_dim, col_rgb[1] * (base_em + 1.8 * flash) * tilt_dim, col_rgb[2] * (base_em + 1.8 * flash) * tilt_dim];
                let xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.022)) * Mat4::from_scale(Vec3::new(0.044, 0.011, 0.040));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(xf, col_rgb, 0.22, 0.24, 0.72, em, 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::IceHoleCup | PropKind::IceBathSaucer | PropKind::VentHoleCup | PropKind::OverdriveScoop | PropKind::VaultScoopCup | PropKind::MinecartKickout | PropKind::VaultVukPocket => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::HoleRim,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.005)), [pal.rail_metal[0], pal.rail_metal[1], pal.rail_metal[2], 1.0], 0.14, 0.98, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                let cup_xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.001)) * Mat4::from_scale(Vec3::new(0.048, 0.048, 0.004));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(cup_xf, [0.02, 0.03, 0.04, 1.0], 0.9, 0.0, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
            }
            PropKind::LeafRollover | PropKind::IslandGate => {
                let wire_xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.020)) * Mat4::from_scale(Vec3::new(0.030, 0.004, 0.004));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(wire_xf, [pal.rail_metal[0], pal.rail_metal[1], pal.rail_metal[2], 1.0], 0.16, 0.95, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
            }
            PropKind::NeonTubeLeft => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::NeonLeft,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(table_xf, [0.65, 0.96, 1.0, 1.0], 0.15, 0.0, 0.9, [0.8 * tilt_dim, 2.3 * tilt_dim, 3.0 * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
            }
            PropKind::NeonTubeRight => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::NeonRight,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(table_xf, [0.65, 0.96, 1.0, 1.0], 0.15, 0.0, 0.9, [0.8 * tilt_dim, 2.3 * tilt_dim, 3.0 * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
            }
            PropKind::SpinnerBlade | PropKind::PlasmaTurbine => {
                let (spin_ang, spin_vel) = prop
                    .sensor_id
                    .and_then(|sid| world.sensor_by_id(sid))
                    .and_then(|s| if let SensorKind::Spinner { angle, ang_vel, .. } = s.kind { Some((angle, ang_vel)) } else { None })
                    .unwrap_or((0.0, 0.0));
                let blur_alpha = if spin_vel.abs() > 30.0 { 0.42 } else { 1.0 };
                let pass = if blur_alpha < 0.99 { MaterialKind::Translucent } else { MaterialKind::Opaque };
                let xf = base_xf * Mat4::from_rotation_x(spin_ang);
                let mesh_id = if prop.kind == PropKind::PlasmaTurbine { StaticMeshId::PlasmaTurbine } else { StaticMeshId::SpinnerBlade };
                let glow = if prop.kind == PropKind::PlasmaTurbine {
                    [0.08 * tilt_dim, 1.2 * tilt_dim, 1.5 * tilt_dim]
                } else {
                    [pal.accent[0] * 0.25 * tilt_dim, pal.accent[1] * 0.25 * tilt_dim, pal.accent[2] * 0.25 * tilt_dim]
                };
                draws.push(DrawCmd {
                    mesh: mesh_id,
                    pass,
                    uniforms: make_obj(xf, [0.90, 0.94, 0.98, blur_alpha], 0.16, 0.95, 0.2, glow, 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::ReactorCore => {
                // Rotates 1 rev/s (§3.2) with pulsing cyan/amber glow
                let rot_xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.052)) * Mat4::from_rotation_z(anim_time * core::f32::consts::TAU);
                let pulse = 2.2 + 1.1 * (anim_time * 1.5 * core::f32::consts::TAU).sin() + 2.5 * flash;
                let em_col = if overdrive { [1.0, 0.62, 0.05] } else { [0.0, 0.90, 1.0] };
                draws.push(DrawCmd {
                    mesh: StaticMeshId::ReactorCore,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(rot_xf, [em_col[0], em_col[1], em_col[2], 1.0], 0.15, 0.2, 0.9, [em_col[0] * pulse * tilt_dim, em_col[1] * pulse * tilt_dim, em_col[2] * pulse * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                for (si, tilt) in [(1.0f32, 0.65f32), (-1.2f32, -0.65f32)] {
                    let g_xf = base_xf
                        * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.052))
                        * Mat4::from_quat(Quat::from_rotation_z(anim_time * si * core::f32::consts::TAU) * Quat::from_rotation_x(tilt));
                    draws.push(DrawCmd {
                        mesh: StaticMeshId::GimbalRing,
                        pass: MaterialKind::Opaque,
                        uniforms: make_obj(g_xf, [0.90, 0.94, 0.98, 1.0], 0.14, 0.98, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                        cast_shadow: true,
                    });
                }
            }
            PropKind::ArmorShield => {
                let off = col_ref.map_or(Vec3::ZERO, |c| Vec3::new(c.dynamic_offset.x, -c.dynamic_offset.y, 0.0));
                let xf = base_xf * Mat4::from_translation(off + Vec3::new(0.0, 0.0, 0.025));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::ArmorShield,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(xf, [0.95, 0.68, 0.05, 1.0], 0.34, 0.72, 0.2, [0.25 * tilt_dim, 0.16 * tilt_dim, 0.0], 3.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::BuoyBumper | PropKind::ChimeBumper => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperSkirt,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_scale(Vec3::splat(0.95)), [0.94, 0.90, 0.80, 1.0], 0.22, 0.88, 0.4, [1.0 * flash * tilt_dim, 0.8 * flash * tilt_dim, 0.3 * flash * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                let boost = (0.35 + 3.0 * flash) * tilt_dim;
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperCap,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.024)) * Mat4::from_scale(Vec3::splat(0.95)), [0.94, 0.74, 0.26, 1.0], 0.16, 0.92, 0.3, [1.0 * boost, 0.78 * boost, 0.25 * boost], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::BellTowerScoop => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::HoleRim,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.005)), [0.92, 0.76, 0.34, 1.0], 0.20, 0.98, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BellTower,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf, [0.92, 0.76, 0.34, 1.0], 0.24, 0.98, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                let saucer_kick = prop
                    .hole_id
                    .and_then(|hid| world.holes.iter().find(|h| h.id == hid))
                    .map_or(0.0, |h| (h.cooldown / 0.65).clamp(0.0, 1.0));
                let swing_amp = 0.08 + 0.38 * saucer_kick;
                let swing = (anim_time * (2.2 + 9.0 * saucer_kick)).sin() * swing_amp;
                let bell_xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.125)) * Mat4::from_rotation_x(swing);
                draws.push(DrawCmd {
                    mesh: StaticMeshId::Bell,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(bell_xf, [0.98, 0.82, 0.38, 1.0], 0.18, 0.98, 0.2, [0.18 * tilt_dim, 0.12 * tilt_dim, 0.0], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::CaptiveBallToy => {
                let off = col_ref.map_or(Vec3::ZERO, |c| Vec3::new(c.dynamic_offset.x, -c.dynamic_offset.y, 0.0));
                let c_xf = base_xf * Mat4::from_translation(off + Vec3::new(0.0, 0.0, BALL_R));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BallSphere,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(c_xf, [0.95, 0.82, 0.36, 1.0], 0.08, 0.98, 0.9, [0.15 * flash, 0.12 * flash, 0.0], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::VariTargetToy => {
                let off = col_ref.map_or(Vec3::ZERO, |c| Vec3::new(c.dynamic_offset.x, -c.dynamic_offset.y, 0.0));
                let xf = base_xf * Mat4::from_translation(off + Vec3::new(0.0, 0.0, 0.022)) * Mat4::from_scale(Vec3::new(0.060, 0.012, 0.036));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(xf, [0.94, 0.72, 0.24, 1.0], 0.22, 0.96, 0.2, [0.3 * flash, 0.2 * flash, 0.0], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::KickbackPost => {
                let lit = prog.kickback_lit;
                let em = if lit { [1.4 * tilt_dim, 0.2 * tilt_dim, 0.1 * tilt_dim] } else { [0.0; 3] };
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.020)) * Mat4::from_scale(Vec3::new(0.020, 0.036, 0.036)), [0.92, 0.74, 0.30, 1.0], 0.25, 0.92, 0.0, em, 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::GoldNuggetBumper => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperSkirt,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf, [0.85, 0.68, 0.26, 1.0], 0.24, 0.98, 0.0, [1.0 * flash * tilt_dim, 0.7 * flash * tilt_dim, 0.1 * flash * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                let boost = (0.28 + 2.8 * flash) * tilt_dim;
                let n_xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.042)) * Mat4::from_rotation_z(anim_time * 0.5 + prop.idx as f32);
                draws.push(DrawCmd {
                    mesh: StaticMeshId::GoldNugget,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(n_xf, [1.0, 0.80, 0.28, 1.0], 0.16, 1.0, 0.30, [1.0 * boost, 0.76 * boost, 0.18 * boost], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::VaultWheelDoor => {
                let open_prog = if prog.vault_open {
                    (1.0 - col_ref.map_or(0.0, |c| (c.flash_timer / 0.6).clamp(0.0, 1.0))).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let open_ang = open_prog * 1.72;
                let spin = col_ref.map_or(0.0, |c| c.door_spin);
                let hinge_xf = base_xf
                    * Mat4::from_translation(Vec3::new(-0.042, 0.0, 0.044))
                    * Mat4::from_rotation_z(open_ang)
                    * Mat4::from_translation(Vec3::new(0.042, 0.0, 0.0))
                    * Mat4::from_rotation_y(spin);
                draws.push(DrawCmd {
                    mesh: StaticMeshId::VaultWheel,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(hinge_xf, [0.90, 0.72, 0.28, 1.0], 0.20, 0.98, 0.1, [0.22 * tilt_dim, 0.15 * tilt_dim, 0.02 * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::MineCartArch => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::MineArch,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf, [0.46, 0.26, 0.12, 1.0], 0.72, 0.02, 0.1, [0.0; 3], 3.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::MineLantern => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::CoilCore,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_scale(Vec3::splat(0.45)), [1.0, 0.78, 0.28, 1.0], 0.2, 0.1, 0.8, [2.6 * tilt_dim, 1.5 * tilt_dim, 0.3 * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
            }
            PropKind::CoilKicker | PropKind::PlasticDeckTrim => {}
        }
    }

    // Subtle steam wisps from Sauna Kiuas toy / ember glow
    let _ = TableId::SaunaFrost;

    // 11b. Real visible hinged 3D one-way wire gates (chrome on silver cabinets, brass on brass/gold trim)
    let is_brass_wire = table.brass_cabinet || table.upper_post_style == PostStyle::Brass;
    let wire_col = if is_brass_wire {
        [0.95, 0.78, 0.30, 1.0]
    } else {
        [0.92, 0.96, 1.0, 1.0]
    };
    let wire_rough = if is_brass_wire { 0.17 } else { 0.12 };
    for (gi, &gid) in table.handles.gates.iter().enumerate() {
        let Some(col) = world.collider_by_id(gid) else { continue };
        let crate::physics::Shape::Segment { a, b, .. } = col.shape else { continue };
        let deck_z = match col.deck {
            Deck::Lower => 0.0,
            Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, 0.5 * (a.y + b.y) * 0.5),
        };
        let pa = Vec3::new(a.x, 2.0 - a.y, deck_z);
        let pb = Vec3::new(b.x, 2.0 - b.y, deck_z);
        let mid = 0.5 * (pa + pb);
        let dx = pb.x - pa.x;
        let dy = pb.y - pa.y;
        let rot_z = dy.atan2(dx);
        let local_y_x = -rot_z.sin();
        let local_y_y = rot_z.cos();
        let swing_sign = if let Some(ad) = col.one_way {
            let dot = ad.x * local_y_x + (-ad.y) * local_y_y;
            if dot >= 0.0 { 1.0 } else { -1.0 }
        } else {
            1.0
        };
        let flash = (col.flash_timer / 0.14).clamp(0.0, 1.0);
        let em = [wire_col[0] * 0.45 * flash * tilt_dim, wire_col[1] * 0.45 * flash * tilt_dim, wire_col[2] * 0.45 * flash * tilt_dim];
        let frame_xf = table_xf * Mat4::from_translation(mid) * Mat4::from_rotation_z(rot_z);
        draws.push(DrawCmd {
            mesh: StaticMeshId::GateFrame(gi),
            pass: MaterialKind::Opaque,
            uniforms: make_obj(frame_xf, wire_col, wire_rough, 0.98, 0.15, [0.0; 3], 0.0, 0.0, -5.0),
            cast_shadow: true,
        });
        let loop_xf = frame_xf
            * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.050))
            * Mat4::from_rotation_x(swing_sign * col.gate_angle);
        draws.push(DrawCmd {
            mesh: StaticMeshId::GateLoop(gi),
            pass: MaterialKind::Opaque,
            uniforms: make_obj(loop_xf, wire_col, wire_rough * 0.85, 0.99, 0.25, em, 0.0, 0.0, -5.0),
            cast_shadow: true,
        });
    }

    // 12. High-contrast mirror-chrome balls + contact shadows + subtle motion trails
    for bp in interp.balls_at(1.0) {
        let shadow_xf = table_xf * Mat4::from_translation(Vec3::new(bp.pos_table.x, bp.pos_table.y, bp.deck_z + 0.0022));
        let mut sh_u = make_obj(shadow_xf, [0.0, 0.0, 0.0, 0.72], 1.0, 0.0, 0.0, [0.0; 3], 0.0, 0.0, -5.0);
        sh_u.flags[3] = -1.0;
        draws.push(DrawCmd {
            mesh: StaticMeshId::BallShadow,
            pass: MaterialKind::Translucent,
            uniforms: sh_u,
            cast_shadow: false,
        });

        let xf = table_xf * Mat4::from_translation(bp.pos_table) * Mat4::from_quat(bp.rot);
        draws.push(DrawCmd {
            mesh: StaticMeshId::BallSphere,
            pass: MaterialKind::Opaque,
            uniforms: make_obj(xf, [0.99, 0.995, 1.0, 1.0], 0.032, 1.0, 1.0, [0.04, 0.045, 0.055], 0.0, 0.0, -5.0),
            cast_shadow: true,
        });

        if bp.speed > 0.85 {
            if let Some((_, hist)) = interp.trails.iter().find(|(id, _)| *id == bp.id) {
                let spd_fac = ((bp.speed - 0.85) / 3.5).clamp(0.0, 1.0);
                let n = hist.len();
                for (ti, &tp) in hist.iter().take(n.saturating_sub(1)).enumerate() {
                    let u = (ti + 1) as f32 / n.max(1) as f32;
                    let wp = table_to_world(tp) + Vec3::new(shake_table[0], shake_table[1], 0.0);
                    let size = crate::render::interp::VISUAL_BALL_R * (0.9 + 1.15 * u);
                    let alpha = u * u * 0.34 * spd_fac;
                    particles.push(ParticleGpu {
                        pos_size: [wp.x, wp.y, wp.z, size],
                        color_alpha: [
                            pal.accent[0] * 0.55 + 0.45,
                            pal.accent[1] * 0.55 + 0.45,
                            pal.accent[2] * 0.55 + 0.45,
                            alpha,
                        ],
                    });
                }
            }
        }
    }

    // 13. Subtle cabinet top glass reflection
    draws.push(DrawCmd {
        mesh: StaticMeshId::CabinetGlass,
        pass: MaterialKind::Translucent,
        uniforms: make_obj(table_xf, [0.95, 0.98, 1.0, 0.035], 0.04, 0.04, 1.0, [0.0; 3], 0.0, 0.65, -5.0),
        cast_shadow: false,
    });

    FrameScene { frame, draws, particles }
}
