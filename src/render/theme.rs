#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityMode {
    Auto,
    High,
    Low,
}

#[derive(Clone, Copy, Debug)]
pub struct RenderTheme {
    pub is_dark: bool,
    pub exposure: f32,
    pub bloom_strength: f32,
    pub bloom_threshold: f32,
    pub bg_top: [f32; 3],
    pub bg_bottom: [f32; 3],
    pub key_color: [f32; 3],
    pub key_intensity: f32,
    pub fill_color: [f32; 3],
    pub fill_intensity: f32,
    pub ambient_gi: f32,
    pub env_intensity: f32,
    pub shadow_bias: f32,
}

impl RenderTheme {
    /// Both light and dark HUD themes keep the arcade room moody and dark (§3.2).
    pub fn from_dark(is_dark: bool) -> Self {
        Self {
            is_dark,
            exposure: if is_dark { 1.14 } else { 1.10 },
            bloom_strength: if is_dark { 0.26 } else { 0.22 },
            bloom_threshold: if is_dark { 1.55 } else { 1.65 },
            bg_top: [0.014, 0.018, 0.032],
            bg_bottom: [0.005, 0.007, 0.013],
            key_color: [1.0, 0.96, 0.90],
            key_intensity: 3.90,
            fill_color: [0.36, 0.54, 0.94],
            fill_intensity: 0.46,
            ambient_gi: 0.44,
            env_intensity: 0.90,
            shadow_bias: 0.0020,
        }
    }
}
