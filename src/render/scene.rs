use crate::game::{Game, TiltLevel};
use crate::physics::{Deck, SensorKind, World};
use crate::render::camera::{table_rotation_mat, table_to_world, Camera};
use crate::render::lights::{LightRig, PointLight, MAX_POINT_LIGHTS};
use crate::render::particles::ParticleGpu;
use crate::render::theme::RenderTheme;
use crate::render::InterpState;
use crate::tables::geom3::{phys_to_table3, to_table3, upper_z_for_table, LOWER_DECK_Z};
use crate::tables::{PropKind, TableDef};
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
    Pillar,
    LowerFlipperL,
    LowerFlipperR,
    UpperFlipperL,
    UpperFlipperR,
    LowerFlipperRubberL,
    LowerFlipperRubberR,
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
    CoilCore,
    ReactorCore,
    GimbalRing,
    ArmorShield,
    UnitBox,
    Bell,
    BellTower,
    FerryCage,
    Dynamite,
    MineArch,
    VaultWheel,
    GoldNugget,
    NeonLeft,
    NeonRight,
    RampFloor(usize),
    RampRails(usize),
    Insert(usize),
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
        light_count_pad: [lights.count as u32, 0, 0, 0],
        sh9,
        lights: lights.lights,
    };

    let mut particles = particles;
    let mut draws = Vec::with_capacity(160);
    let pal = &table.art.palette;

    // 1. Cabinet shell & mitered walls
    let cab_base_col = if table.brass_cabinet { [0.46, 0.24, 0.11, 1.0] } else { [0.22, 0.16, 0.13, 1.0] };
    draws.push(DrawCmd {
        mesh: StaticMeshId::CabinetBody,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(table_xf, cab_base_col, 0.40, 0.10, 0.3, [0.0; 3], 4.0, 0.0, -5.0),
        cast_shadow: true,
    });
    // Beveled chrome / brass siderails & lockbar
    draws.push(DrawCmd {
        mesh: StaticMeshId::CabinetRails,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(
            table_xf,
            [pal.rail_metal[0] * 0.85, pal.rail_metal[1] * 0.85, pal.rail_metal[2] * 0.85, 1.0],
            pal.rail_rough.max(0.24),
            0.92,
            0.25,
            [0.0; 3],
            0.0,
            0.0,
            -5.0,
        ),
        cast_shadow: true,
    });

    // 2. Lower Playfield (1024x2048 PBR maps)
    draws.push(DrawCmd {
        mesh: StaticMeshId::LowerPlayfield,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(table_xf, [1.0, 1.0, 1.0, 1.0], 0.32, 0.0, 0.5, [0.0; 3], 1.0, 0.0, -5.0),
        cast_shadow: false,
    });

    // 3. Lower & Upper deck guide walls
    draws.push(DrawCmd {
        mesh: StaticMeshId::LowerWalls,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(
            table_xf,
            [pal.rail_metal[0] * 0.9, pal.rail_metal[1] * 0.9, pal.rail_metal[2] * 0.9, 1.0],
            0.24,
            0.85,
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
            0.20,
            0.92,
            0.2,
            [0.0; 3],
            0.0,
            0.0,
            -5.0,
        ),
        cast_shadow: true,
    });

    // 4. Translucent slingshot covers
    draws.push(DrawCmd {
        mesh: StaticMeshId::Slingshots,
        pass: MaterialKind::Translucent,
        uniforms: make_obj(
            table_xf,
            [pal.accent[0] * 0.9 + 0.1, pal.accent[1] * 0.9 + 0.1, pal.accent[2] * 0.9 + 0.1, 0.85],
            0.18,
            0.05,
            0.85,
            [pal.accent[0] * 0.45 * tilt_dim, pal.accent[1] * 0.45 * tilt_dim, pal.accent[2] * 0.45 * tilt_dim],
            0.0,
            0.4,
            -5.0,
        ),
        cast_shadow: true,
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

    // 6. Four turned metal pillars under Upper Deck
    for &(px, py) in &[(0.125f32, 0.075f32), (0.775, 0.075), (0.125, 0.445), (0.775, 0.445)] {
        let h_target = upper_z_for_table(table.upper_extra_pitch_deg, py) - 0.012;
        let sc_z = h_target / 0.148;
        let p_xf = table_xf
            * Mat4::from_translation(Vec3::from_array(to_table3(px, py, 0.0)))
            * Mat4::from_scale(Vec3::new(1.0, 1.0, sc_z));
        draws.push(DrawCmd {
            mesh: StaticMeshId::Pillar,
            pass: MaterialKind::Opaque,
            uniforms: make_obj(
                p_xf,
                [pal.rail_metal[0], pal.rail_metal[1], pal.rail_metal[2], 1.0],
                pal.rail_rough * 0.8,
                0.98,
                0.2,
                [0.0; 3],
                0.0,
                0.0,
                -5.0,
            ),
            cast_shadow: true,
        });
    }

    // 7. Crystal-clear Elevated Upper Deck Plate (no milky haze!) + bold neon/brass frame
    draws.push(DrawCmd {
        mesh: StaticMeshId::UpperPlayfield,
        pass: MaterialKind::Translucent,
        uniforms: make_obj(
            table_xf,
            [pal.upper_tint[0], pal.upper_tint[1], pal.upper_tint[2], 1.0],
            0.06,
            0.04,
            0.95,
            [pal.rim_glow[0] * 0.03 * tilt_dim, pal.rim_glow[1] * 0.03 * tilt_dim, pal.rim_glow[2] * 0.03 * tilt_dim],
            2.0,
            0.72,
            -5.0,
        ),
        cast_shadow: false,
    });
    let frame_is_neon = matches!(table.id, crate::tables::TableId::SaunaFrost | crate::tables::TableId::OrbitalFoundry);
    let frame_em = if frame_is_neon {
        [pal.rim_glow[0] * 1.35 * tilt_dim, pal.rim_glow[1] * 1.35 * tilt_dim, pal.rim_glow[2] * 1.35 * tilt_dim]
    } else {
        [pal.rim_glow[0] * 0.28 * tilt_dim, pal.rim_glow[1] * 0.28 * tilt_dim, pal.rim_glow[2] * 0.28 * tilt_dim]
    };
    draws.push(DrawCmd {
        mesh: StaticMeshId::UpperFrame,
        pass: MaterialKind::Opaque,
        uniforms: make_obj(
            table_xf,
            [pal.rim_glow[0] * 0.92 + 0.08, pal.rim_glow[1] * 0.92 + 0.08, pal.rim_glow[2] * 0.92 + 0.08, 1.0],
            if frame_is_neon { 0.14 } else { 0.16 },
            if frame_is_neon { 0.20 } else { 0.96 },
            0.90,
            frame_em,
            0.0,
            0.0,
            -5.0,
        ),
        cast_shadow: true,
    });

    // 8. Bold high-contrast two-tone sculpted 3D Flippers (bright core + thick rubber band wrap!)
    let (fl_core, fl_rubber, fl_rub_em) = match table.id {
        crate::tables::TableId::SaunaFrost => (
            [1.0, 0.96, 0.86, 1.0],
            [0.94, 0.20, 0.08, 1.0],
            [0.34, 0.06, 0.02],
        ),
        crate::tables::TableId::OrbitalFoundry => (
            [0.96, 0.99, 1.0, 1.0],
            [1.0, 0.72, 0.02, 1.0],
            [0.38, 0.22, 0.0],
        ),
        crate::tables::TableId::ArchipelagoExpress => (
            [1.0, 0.94, 0.78, 1.0],
            [0.92, 0.14, 0.12, 1.0],
            [0.28, 0.03, 0.02],
        ),
        crate::tables::TableId::CanyonVault => (
            [1.0, 0.93, 0.68, 1.0],
            [0.10, 0.08, 0.08, 1.0],
            [0.16, 0.04, 0.02],
        ),
    };
    for (idx, fl) in world.flippers.iter().enumerate() {
        let ang_phys = interp.flipper_angle(fl.id, 1.0, fl.angle);
        // Physics frame +y is down; table frame +Y is up -> angle_table = -ang_phys
        let z_base = match fl.deck {
            Deck::Lower => LOWER_DECK_Z + 0.004,
            Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, fl.pivot.y * 0.5) + 0.004,
        };
        let tpos = Vec3::from_array(phys_to_table3(fl.pivot, z_base));
        let xf = table_xf * Mat4::from_translation(tpos) * Mat4::from_rotation_z(-ang_phys);
        let (core_id, rub_id) = match (fl.deck, idx % 2) {
            (Deck::Lower, 0) => (StaticMeshId::LowerFlipperL, StaticMeshId::LowerFlipperRubberL),
            (Deck::Lower, _) => (StaticMeshId::LowerFlipperR, StaticMeshId::LowerFlipperRubberR),
            (Deck::Upper, 0) => (StaticMeshId::UpperFlipperL, StaticMeshId::UpperFlipperRubberL),
            (Deck::Upper, _) => (StaticMeshId::UpperFlipperR, StaticMeshId::UpperFlipperRubberR),
        };
        let core_em = [fl_core[0] * 0.18 * tilt_dim, fl_core[1] * 0.18 * tilt_dim, fl_core[2] * 0.18 * tilt_dim];
        draws.push(DrawCmd {
            mesh: core_id,
            pass: MaterialKind::Opaque,
            uniforms: make_obj(xf, fl_core, 0.16, 0.18, 0.85, core_em, 0.0, 0.0, -5.0),
            cast_shadow: true,
        });
        draws.push(DrawCmd {
            mesh: rub_id,
            pass: MaterialKind::Opaque,
            uniforms: make_obj(
                xf,
                fl_rubber,
                0.34,
                0.08,
                0.65,
                [fl_rub_em[0] * tilt_dim, fl_rub_em[1] * tilt_dim, fl_rub_em[2] * tilt_dim],
                0.0,
                0.0,
                -5.0,
            ),
            cast_shadow: true,
        });
    }

    // 9. Playfield lit inserts (independent emissive bloom discs on both decks!)
    for (i, ins) in table.art.inserts.iter().enumerate() {
        let bright = game.insert_brightness(ins.id, anim_time);
        let z = match ins.deck {
            Deck::Lower => 0.0,
            Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, ins.ny),
        };
        let xf = table_xf
            * Mat4::from_translation(Vec3::from_array(to_table3(ins.nx, ins.ny, z)))
            * Mat4::from_rotation_z(-ins.rot);
        let base_alpha = 0.22 + 0.68 * bright;
        let glow_mul = (0.08 + 2.4 * bright) * tilt_dim;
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

    // 10. Ramps, wireforms, helix & lift tubes
    for (i, _tp) in table.paths.iter().enumerate() {
        draws.push(DrawCmd {
            mesh: StaticMeshId::RampFloor(i),
            pass: MaterialKind::Translucent,
            uniforms: make_obj(
                table_xf,
                [pal.accent[0] * 0.65 + 0.25, pal.accent[1] * 0.65 + 0.25, pal.accent[2] * 0.65 + 0.25, 0.36],
                0.10,
                0.08,
                0.9,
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
                pal.rail_rough * 0.75,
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

    // 11. Table-specific hero 3D props
    let prog = &game.players[game.current_player].progress;
    for prop in &table.props {
        let z_deck = match prop.deck {
            Deck::Lower => 0.0,
            Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, prop.ny),
        };
        let pos = Vec3::from_array(to_table3(prop.nx, prop.ny, z_deck + prop.z_off));
        let base_xf = table_xf * Mat4::from_translation(pos) * Mat4::from_rotation_z(prop.rot) * Mat4::from_scale(Vec3::splat(prop.scale));

        match prop.kind {
            PropKind::KiuasBumper => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperSkirt,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf, [0.14, 0.15, 0.17, 1.0], 0.40, 0.96, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                draws.push(DrawCmd {
                    mesh: StaticMeshId::KiuasStones,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf, [0.34, 0.30, 0.28, 1.0], 0.85, 0.05, 0.0, [0.22 * tilt_dim, 0.06 * tilt_dim, 0.02 * tilt_dim], 3.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                let boost = if hot_stones { 2.8 } else { 1.35 } * tilt_dim;
                let cap_xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.048));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperCap,
                    pass: MaterialKind::Translucent,
                    uniforms: make_obj(cap_xf, [1.0, 0.48, 0.20, 0.82], 0.16, 0.0, 0.9, [1.0 * boost, 0.42 * boost, 0.14 * boost], 0.0, 0.5, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::BirchDropTarget => {
                let down = prog.birch_down.get(prop.idx as usize).copied().unwrap_or(false);
                let dz = if down { -0.042 } else { 0.0 };
                let xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.022 + dz)) * Mat4::from_scale(Vec3::new(0.050, 0.012, 0.045));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(xf, [0.92, 0.89, 0.84, 1.0], 0.65, 0.0, 0.15, [0.0; 3], 3.0, 0.0, z_deck),
                    cast_shadow: !down,
                });
            }
            PropKind::IceHoleCup | PropKind::VentHoleCup | PropKind::VaultScoopCup => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::HoleRim,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.005)), [pal.rail_metal[0], pal.rail_metal[1], pal.rail_metal[2], 1.0], 0.14, 0.98, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                let cup_xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.001)) * Mat4::from_scale(Vec3::new(0.050, 0.050, 0.004));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(cup_xf, [0.02, 0.03, 0.04, 1.0], 0.9, 0.0, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
            }
            PropKind::LeafRollover | PropKind::IslandGate => {
                let wire_xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.020)) * Mat4::from_scale(Vec3::new(0.032, 0.004, 0.004));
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
                    uniforms: make_obj(table_xf, [0.65, 0.96, 1.0, 1.0], 0.15, 0.0, 0.9, [0.8 * tilt_dim, 2.5 * tilt_dim, 3.2 * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
            }
            PropKind::NeonTubeRight => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::NeonRight,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(table_xf, [0.65, 0.96, 1.0, 1.0], 0.15, 0.0, 0.9, [0.8 * tilt_dim, 2.5 * tilt_dim, 3.2 * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
            }
            PropKind::PlasmaTurbine => {
                let spin_ang = prop
                    .sensor_id
                    .and_then(|sid| world.sensor_by_id(sid))
                    .and_then(|s| if let SensorKind::Spinner { angle, .. } = s.kind { Some(angle) } else { None })
                    .unwrap_or(0.0);
                let xf = base_xf * Mat4::from_rotation_x(spin_ang + anim_time * 0.4);
                let glow = if overdrive { 3.5 } else { 1.8 } * tilt_dim;
                draws.push(DrawCmd {
                    mesh: StaticMeshId::PlasmaTurbine,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(xf, [0.75, 0.85, 0.92, 1.0], 0.22, 0.92, 0.0, [0.05 * glow, 0.85 * glow, 1.0 * glow], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::CoilKicker => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperSkirt,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_scale(Vec3::splat(0.75)), [0.78, 0.42, 0.22, 1.0], 0.28, 0.96, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                draws.push(DrawCmd {
                    mesh: StaticMeshId::CoilCore,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.032)) * Mat4::from_scale(Vec3::splat(0.75)), [1.0, 0.65, 0.12, 1.0], 0.2, 0.1, 0.8, [1.8 * tilt_dim, 0.9 * tilt_dim, 0.1 * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: false,
                });
            }
            PropKind::ReactorCore => {
                let pulse = 2.4 + 1.2 * (anim_time * 1.2 * core::f32::consts::TAU).sin();
                let em_col = if overdrive { [1.0, 0.62, 0.05] } else { [0.0, 0.88, 1.0] };
                draws.push(DrawCmd {
                    mesh: StaticMeshId::ReactorCore,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(
                        base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.052)),
                        [em_col[0], em_col[1], em_col[2], 1.0],
                        0.15,
                        0.2,
                        0.9,
                        [em_col[0] * pulse * tilt_dim, em_col[1] * pulse * tilt_dim, em_col[2] * pulse * tilt_dim],
                        0.0,
                        0.0,
                        -5.0,
                    ),
                    cast_shadow: true,
                });
                // 2 counter-rotating chrome gimbal rings
                for (si, tilt) in [(1.0f32, 0.65f32), (-1.2f32, -0.65f32)] {
                    let g_xf = base_xf
                        * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.052))
                        * Mat4::from_quat(Quat::from_rotation_z(anim_time * si) * Quat::from_rotation_x(tilt));
                    draws.push(DrawCmd {
                        mesh: StaticMeshId::GimbalRing,
                        pass: MaterialKind::Opaque,
                        uniforms: make_obj(g_xf, [0.90, 0.94, 0.98, 1.0], 0.14, 0.98, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                        cast_shadow: true,
                    });
                }
            }
            PropKind::ArmorShield => {
                let off = prop
                    .collider_id
                    .and_then(|cid| world.collider_by_id(cid))
                    .map_or(Vec3::ZERO, |c| Vec3::new(c.dynamic_offset.x, -c.dynamic_offset.y, 0.0));
                let xf = base_xf * Mat4::from_translation(off + Vec3::new(0.0, 0.0, 0.025));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::ArmorShield,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(xf, [0.95, 0.68, 0.05, 1.0], 0.34, 0.72, 0.2, [0.25 * tilt_dim, 0.16 * tilt_dim, 0.0], 3.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::HazardStandup => {
                let xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.024)) * Mat4::from_scale(Vec3::new(0.052, 0.012, 0.044));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(xf, [1.0, 0.68, 0.05, 1.0], 0.38, 0.2, 0.3, [0.25 * tilt_dim, 0.14 * tilt_dim, 0.0], 3.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::LighthouseTarget => {
                let down = prog.lighthouse_down.get(prop.idx as usize).copied().unwrap_or(false);
                let dz = if down { -0.042 } else { 0.0 };
                let xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.022 + dz)) * Mat4::from_scale(Vec3::new(0.048, 0.012, 0.044));
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(xf, [0.94, 0.25, 0.20, 1.0], 0.30, 0.08, 0.7, [0.0; 3], 3.0, 0.0, z_deck),
                    cast_shadow: !down,
                });
            }
            PropKind::BuoyBumper => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperSkirt,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_scale(Vec3::splat(0.9)), [0.94, 0.88, 0.76, 1.0], 0.28, 0.1, 0.65, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
                draws.push(DrawCmd {
                    mesh: StaticMeshId::BumperCap,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.025)) * Mat4::from_scale(Vec3::splat(0.9)), [0.85, 0.22, 0.18, 1.0], 0.20, 0.08, 0.8, [0.9 * tilt_dim, 0.38 * tilt_dim, 0.12 * tilt_dim], 0.0, 0.0, -5.0),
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
                let swing = (anim_time * 1.8).sin() * 0.06;
                let bell_xf = base_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.125)) * Mat4::from_rotation_x(swing);
                draws.push(DrawCmd {
                    mesh: StaticMeshId::Bell,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(bell_xf, [0.98, 0.82, 0.38, 1.0], 0.18, 0.98, 0.2, [0.15 * tilt_dim, 0.10 * tilt_dim, 0.0], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::FerryLiftCage => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::FerryCage,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf, [0.92, 0.76, 0.34, 1.0], 0.22, 0.96, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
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
                let off = prop
                    .collider_id
                    .and_then(|cid| world.collider_by_id(cid))
                    .map_or(Vec3::ZERO, |c| Vec3::new(c.dynamic_offset.x, -c.dynamic_offset.y, 0.0));
                let bob_z = (anim_time * 3.0 + prop.idx as f32).sin() * 0.008;
                let n_xf = base_xf * Mat4::from_translation(off + Vec3::new(0.0, 0.0, 0.034 + bob_z)) * Mat4::from_rotation_z(anim_time * 0.7 + prop.idx as f32);
                draws.push(DrawCmd {
                    mesh: StaticMeshId::GoldNugget,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(n_xf, [1.0, 0.79, 0.28, 1.0], 0.18, 1.0, 0.25, [0.35 * tilt_dim, 0.24 * tilt_dim, 0.04 * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::VaultWheelDoor => {
                let open_ang = if prog.vault_open { 1.74 } else { 0.0 };
                let spin = if prog.vault_open { 1.8 } else { 0.0 };
                let hinge_xf = base_xf
                    * Mat4::from_translation(Vec3::new(-0.042, 0.0, 0.044))
                    * Mat4::from_rotation_z(open_ang)
                    * Mat4::from_translation(Vec3::new(0.042, 0.0, 0.0))
                    * Mat4::from_rotation_y(spin);
                draws.push(DrawCmd {
                    mesh: StaticMeshId::VaultWheel,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(hinge_xf, [0.90, 0.72, 0.28, 1.0], 0.22, 0.98, 0.1, [0.18 * tilt_dim, 0.12 * tilt_dim, 0.02 * tilt_dim], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
            PropKind::DynamiteStandup => {
                draws.push(DrawCmd {
                    mesh: StaticMeshId::Dynamite,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf, [0.85, 0.16, 0.12, 1.0], 0.55, 0.05, 0.2, [0.18 * tilt_dim, 0.02 * tilt_dim, 0.0], 0.0, 0.0, -5.0),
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
            PropKind::MiniMineCart => {
                let cx = -0.02 + prog.cart_anim * 0.04;
                draws.push(DrawCmd {
                    mesh: StaticMeshId::UnitBox,
                    pass: MaterialKind::Opaque,
                    uniforms: make_obj(base_xf * Mat4::from_translation(Vec3::new(cx, 0.0, 0.015)) * Mat4::from_scale(Vec3::new(0.032, 0.020, 0.018)), [0.85, 0.65, 0.22, 1.0], 0.28, 0.92, 0.0, [0.0; 3], 0.0, 0.0, -5.0),
                    cast_shadow: true,
                });
            }
        }
    }

    // 12. High-contrast mirror-chrome balls + soft contact shadows + glowing additive motion trails
    for bp in interp.balls_at(1.0) {
        // Crisp dark soft contact shadow disc directly beneath the ball on its deck
        let shadow_xf = table_xf * Mat4::from_translation(Vec3::new(bp.pos_table.x, bp.pos_table.y, bp.deck_z + 0.0022));
        let mut sh_u = make_obj(shadow_xf, [0.0, 0.0, 0.0, 0.72], 1.0, 0.0, 0.0, [0.0; 3], 0.0, 0.0, -5.0);
        sh_u.flags[3] = -1.0; // unlit soft contact shadow path in pbr.wgsl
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

        // Subtle glowing additive motion trail behind fast-moving balls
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
        uniforms: make_obj(table_xf, [0.95, 0.98, 1.0, 0.045], 0.04, 0.04, 1.0, [0.0; 3], 0.0, 0.65, -5.0),
        cast_shadow: false,
    });

    FrameScene { frame, draws, particles }
}
