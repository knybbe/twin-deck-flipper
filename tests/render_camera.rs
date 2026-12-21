use twin_deck_flipper::render::texgen::generate_table_textures;
use twin_deck_flipper::render::{Camera, EnvMapData};
use twin_deck_flipper::tables::{build_table, TableId};

#[test]
fn camera_frames_full_cabinet_all_viewports() {
    let viewports = [
        (390.0f32, 844.0f32),
        (430.0, 932.0),
        (768.0, 1024.0),
        (1024.0, 768.0),
        (1280.0, 720.0),
        (1440.0, 900.0),
        (1920.0, 1080.0),
        (2560.0, 1080.0),
    ];
    for (w, h) in viewports {
        let cam = Camera::fit_cabinet(w / h, 0.0, 0.0);
        assert!(
            cam.cabinet_fully_visible(),
            "Cabinet clipped at viewport {w}x{h}!"
        );
    }
    // Confirm portrait phones fill ~92-96% of viewport width
    for (w, h) in [(360.0f32, 780.0f32), (390.0, 844.0), (412.0, 915.0), (430.0, 932.0)] {
        let cam = Camera::fit_cabinet(w / h, 0.0, 0.0);
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        for x in [-0.056f32, 1.056] {
            for y in [-0.095f32, 2.04] {
                for z in [-0.01f32, 0.13] {
                    let clip = cam.view_proj * glam::Vec4::from((twin_deck_flipper::render::camera::table_to_world(glam::Vec3::new(x, y, z)), 1.0));
                    let nx = clip.x / clip.w;
                    min_x = min_x.min(nx);
                    max_x = max_x.max(nx);
                }
            }
        }
        let width_frac = 0.5 * (max_x - min_x);
        assert!(
            (0.90..=0.98).contains(&width_frac),
            "Portrait {w}x{h} cabinet width fraction {width_frac:.3} outside target 0.90..=0.98!"
        );
    }
}

#[test]
fn texgen_and_envmap_non_flat_all_tables() {
    for id in TableId::ALL {
        let t = build_table(id);
        let texs = generate_table_textures(&t);
        assert_eq!(texs.lower.width, 1024);
        assert_eq!(texs.lower.height, 2048);
        assert_eq!(texs.upper.width, 512);
        assert_eq!(texs.upper.height, 512);

        // Verify playfield art has real variance (not a flat color)
        let mut mn = 255u8;
        let mut mx = 0u8;
        for chunk in texs.lower.albedo.as_chunks::<{ 4 * 37 }>().0 {
            mn = mn.min(chunk[0]);
            mx = mx.max(chunk[0]);
        }
        assert!(mx - mn > 50, "{:?} playfield texture too flat!", id);

        let env = EnvMapData::generate(id, true);
        assert_eq!(env.mips.len(), 5);
        for coeff in &env.sh9 {
            for &c in coeff {
                assert!(c.is_finite(), "Non-finite SH9 coefficient on {:?}", id);
            }
        }
    }
}
