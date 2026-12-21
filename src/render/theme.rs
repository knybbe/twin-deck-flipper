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
    pub fn from_dark(is_dark: bool) -> Self {
        if is_dark {
            Self {
                is_dark: true,
                exposure: 1.12,
                bloom_strength: 0.24,
                bloom_threshold: 1.65,
                bg_top: [0.016, 0.022, 0.044],
                bg_bottom: [0.005, 0.008, 0.016],
                key_color: [1.0, 0.96, 0.91],
                key_intensity: 3.80,
                fill_color: [0.38, 0.56, 0.96],
                fill_intensity: 0.48,
                ambient_gi: 0.42,
                env_intensity: 0.85,
                shadow_bias: 0.0020,
            }
        } else {
            Self {
                is_dark: false,
                exposure: 1.00,
                bloom_strength: 0.18,
                bloom_threshold: 1.85,
                bg_top: [0.64, 0.70, 0.78],
                bg_bottom: [0.42, 0.48, 0.58],
                key_color: [1.0, 0.97, 0.92],
                key_intensity: 3.85,
                fill_color: [0.62, 0.76, 1.0],
                fill_intensity: 0.55,
                ambient_gi: 0.50,
                env_intensity: 0.76,
                shadow_bias: 0.0020,
            }
        }
    }
}
