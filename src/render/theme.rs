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
                exposure: 1.05,
                bloom_strength: 0.30,
                bloom_threshold: 1.45,
                bg_top: [0.022, 0.030, 0.060],
                bg_bottom: [0.008, 0.011, 0.024],
                key_color: [1.0, 0.95, 0.89],
                key_intensity: 2.85,
                fill_color: [0.46, 0.64, 0.98],
                fill_intensity: 0.65,
                ambient_gi: 0.72,
                env_intensity: 0.62,
                shadow_bias: 0.0022,
            }
        } else {
            Self {
                is_dark: false,
                exposure: 0.94,
                bloom_strength: 0.16,
                bloom_threshold: 1.75,
                bg_top: [0.76, 0.80, 0.86],
                bg_bottom: [0.56, 0.61, 0.69],
                key_color: [1.0, 0.97, 0.92],
                key_intensity: 3.10,
                fill_color: [0.72, 0.84, 1.0],
                fill_intensity: 0.80,
                ambient_gi: 0.95,
                env_intensity: 0.56,
                shadow_bias: 0.0022,
            }
        }
    }
}
