pub mod camera;
pub mod envmap;
pub mod interp;
pub mod lights;
pub mod mesh;
pub mod particles;
pub mod scene;
pub mod texgen;
pub mod theme;

#[cfg(target_arch = "wasm32")]
pub mod gpu;

pub use camera::Camera;
pub use envmap::EnvMapData;
pub use interp::InterpState;
pub use lights::{LightRig, PointLight};
pub use mesh::{MeshData, Vertex};
pub use particles::{Particle, ParticleSystem};
pub use scene::{DrawCmd, FrameScene, MaterialKind, ObjectUniforms, FrameUniforms, StaticMeshId};
pub use theme::{QualityMode, RenderTheme, ThemeMode};
