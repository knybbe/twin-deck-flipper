use naga::back::glsl;
use naga::front::wgsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

fn check_wgsl_and_glsl_es300(name: &str, body: &str, entry_points: &[(&str, naga::ShaderStage)]) {
    let common = include_str!("../src/render/shaders/common.wgsl");
    let src = format!("{common}\n{body}");
    let module = wgsl::parse_str(&src)
        .unwrap_or_else(|e| panic!("WGSL parse failed for {name}: {}", e.emit_to_string(&src)));

    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("WGSL validation failed for {name}: {e:?}"));

    for &(ep, stage) in entry_points {
        let mut out = String::new();
        let options = glsl::Options {
            version: glsl::Version::Embedded {
                version: 300,
                is_webgl: true,
            },
            ..Default::default()
        };
        let pipeline_opts = glsl::PipelineOptions {
            shader_stage: stage,
            entry_point: ep.to_string(),
            multiview: None,
        };
        let mut writer = glsl::Writer::new(&mut out, &module, &info, &options, &pipeline_opts, Default::default())
            .unwrap_or_else(|e| panic!("GLSL writer init failed for {name}:{ep}: {e:?}"));
        writer
            .write()
            .unwrap_or_else(|e| panic!("GLSL ES 3.00 emit failed for {name}:{ep}: {e:?}"));
        assert!(out.contains("void main()"), "GLSL output missing main() for {name}:{ep}");
    }
}

#[test]
fn all_shaders_valid_wgsl_and_webgl2_glsl_es300() {
    use naga::ShaderStage::{Fragment, Vertex};
    check_wgsl_and_glsl_es300(
        "pbr.wgsl",
        include_str!("../src/render/shaders/pbr.wgsl"),
        &[("vs_main", Vertex), ("fs_main", Fragment)],
    );
    check_wgsl_and_glsl_es300(
        "shadow.wgsl",
        include_str!("../src/render/shaders/shadow.wgsl"),
        &[("vs_main", Vertex)],
    );
    check_wgsl_and_glsl_es300(
        "backdrop.wgsl",
        include_str!("../src/render/shaders/backdrop.wgsl"),
        &[("vs_main", Vertex), ("fs_main", Fragment)],
    );
    check_wgsl_and_glsl_es300(
        "particles.wgsl",
        include_str!("../src/render/shaders/particles.wgsl"),
        &[("vs_main", Vertex), ("fs_main", Fragment)],
    );
    check_wgsl_and_glsl_es300(
        "bloom_bright.wgsl",
        include_str!("../src/render/shaders/bloom_bright.wgsl"),
        &[("vs_main", Vertex), ("fs_main", Fragment)],
    );
    check_wgsl_and_glsl_es300(
        "bloom_blur.wgsl",
        include_str!("../src/render/shaders/bloom_blur.wgsl"),
        &[("vs_main", Vertex), ("fs_main", Fragment)],
    );
    check_wgsl_and_glsl_es300(
        "composite.wgsl",
        include_str!("../src/render/shaders/composite.wgsl"),
        &[("vs_main", Vertex), ("fs_main", Fragment)],
    );
}
