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
