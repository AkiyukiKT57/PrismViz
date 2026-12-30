use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneConfig {
    pub name: String,
    pub background: BackgroundConfig,
    pub stage3d: Stage3DConfig,
    pub spectrum: SpectrumConfig,
    pub particles: ParticlesConfig,
    pub info_panel: InfoPanelConfig,
    pub meters: RetroMetersConfig,
    pub postfx: PostFxConfig,
    pub dsp: SceneDspConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackgroundMode {
    CustomImage,
    CoverBlur,
    FluidMesh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BackgroundFit {
    /// Traditional center aspect-fill crop (fills canvas, crops mismatched sides)
    #[default]
    FillCrop,
    /// 流光扩图: keeps entire image intact and seamlessly outpaints outer wings with flowing luminous light
    AmbientGlow,
    /// 柔焦扩图: keeps entire image intact with a calm, smoothly blurred mirror extension
    SoftMirror,
}

fn default_ambient_feather() -> f32 {
    0.10
}

fn default_ambient_glow() -> f32 {
    0.78
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackgroundConfig {
    pub mode: BackgroundMode,
    /// Aspect adaptation for non-matching image ratios (FillCrop / AmbientGlow / SoftMirror)
    #[serde(default)]
    pub fit_mode: BackgroundFit,
    /// Soft feathered transition width between intact image and outpainted wings (0.01..0.35)
    #[serde(default = "default_ambient_feather")]
    pub ambient_feather: f32,
    /// Luminous flowing light-ribbon intensity in extended wings (0.0..1.5)
    #[serde(default = "default_ambient_glow")]
    pub ambient_glow: f32,
    /// Blur radius 0.0..1.0
    pub blur: f32,
    pub brightness: f32,
    pub saturation: f32,
    pub beat_zoom: f32,
    pub drift_speed: f32,
    /// 4-color palette used by FluidMesh and ambient lighting
    pub colors: [[f32; 3]; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShowcaseStyle {
    /// Thick bevelled 3D translucent glass / acrylic slab with embedded album art
    GlassSlab,
    /// Transparent CD jewel case with half-ejected spinning rainbow disc
    CdJewel,
    /// Matte vinyl sleeve with half-ejected spinning grooved vinyl record
    VinylSleeve,
    /// Translucent retro cassette shell with dual rotating reels
    RetroCassette,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stage3DConfig {
    pub enabled: bool,
    pub style: ShowcaseStyle,
    /// Normalized screen offset: X in [-1.0, 1.0] (negative = left), Y in [-1.0, 1.0]
    pub position: [f32; 2],
    pub scale: f32,
    /// Horizontal turn in degrees. Positive = slanted facing RIGHT (e.g. +24 deg).
    pub yaw_deg: f32,
    /// Vertical tilt in degrees.
    pub pitch_deg: f32,
    /// In-plane roll in degrees.
    pub roll_deg: f32,
    /// Glass/acrylic thickness along local Z axis (0.02..0.35).
    pub slab_thickness: f32,
    /// Rounded corner radius of the glass plate (0.01..0.18).
    pub corner_radius: f32,
    /// Index of refraction for glass front refraction & Fresnel (1.2..2.0).
    pub glass_ior: f32,
    /// Frosted translucency on edges & backing (0.0..1.0).
    pub glass_frosted: f32,
    /// Edge tint color for acrylic/glass dispersion.
    pub glass_tint: [f32; 3],
    /// Fresnel rim light intensity (0.0..2.0).
    pub rim_glow: f32,
    /// Animated diagonal studio specular sweep strength (0.0..2.0).
    pub specular_sweep: f32,
    /// Gentle hovering vertical float amplitude.
    pub float_amp: f32,
    /// Gentle hovering angular sway (degrees).
    pub float_sway_deg: f32,
    /// Beat-reactive forward push & tilt strength.
    pub beat_bounce: f32,
    /// Mirror reflection strength on virtual stage floor (0.0..1.0).
    pub floor_reflection: f32,
    /// Vertical distance from card center to reflective floor.
    pub floor_offset: f32,
    /// Disc extraction amount for CdJewel / VinylSleeve (0.0..1.0).
    pub disc_extrude: f32,
    /// Disc / reel spin speed in RPM.
    pub disc_rpm: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpectrumLayout {
    RightDocked,
    BottomFull,
    CircleCenter,
    CircleHalo,
    PolygonCenter,
    WaveformLine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarStyle {
    RoundBars,
    Bars,
    SharpBars,
    Line,
    MirrorBars,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpectrumConfig {
    pub enabled: bool,
    pub layout: SpectrumLayout,
    pub style: BarStyle,
    /// Normalized anchor `[x, y]` in `0..1` screen UV space
    pub anchor: [f32; 2],
    /// Normalized `[width, height]` for linear layouts, or `[radius, radial_height]` for circular
    pub extent: [f32; 2],
    pub bar_count: usize,
    pub bar_width_ratio: f32,
    pub height_scale: f32,
    pub color_from: [f32; 3],
    pub color_to: [f32; 3],
    pub opacity: f32,
    pub glow: f32,
    pub polygon_sides: u32,
    pub rotation_speed: f32,
    pub beat_radius_pulse: f32,
    /// Optional crisp mini live waveform directly underneath a left-docked flat cover (Editorial style).
    #[serde(default)]
    pub mini_waveform_under_cover: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParticlesConfig {
    pub enabled: bool,
    pub count: usize,
    /// > 0 enables true 3D perspective depth particles
    pub depth_3d: f32,
    pub speed: f32,
    pub beat_boost: f32,
    pub vortex: f32,
    pub size: f32,
    pub trail: f32,
    pub color_from: [f32; 3],
    pub color_to: [f32; 3],
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InfoLayout {
    RightOfCover,
    GlassCardRight,
    CenterOverlay,
    BottomBar,
    MinorityLowerThird,
    CenterRingPlayer,
    EditorialHeader,
    Hidden,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InfoPanelConfig {
    pub enabled: bool,
    pub layout: InfoLayout,
    pub glass_card_bg: bool,
    pub glass_opacity: f32,
    pub show_title: bool,
    pub show_artist: bool,
    pub show_album: bool,
    pub show_badge: bool,
    pub show_progress: bool,
    pub show_lyrics: bool,
    #[serde(default = "default_true")]
    pub karaoke_wipe: bool,
    #[serde(default = "default_true")]
    pub show_translation: bool,
    #[serde(default)]
    pub lyric_offset_sec: f32,
    pub title_override: String,
    pub artist_override: String,
    pub album_override: String,
    pub badge_override: String,
    pub accent_color: [f32; 3],
    pub text_color: [f32; 3],
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RetroMetersConfig {
    pub show_vu: bool,
    pub show_lissajous: bool,
    /// Anchor in normalized `0..1` coordinates
    pub vu_anchor: [f32; 2],
    pub lissajous_anchor: [f32; 2],
    pub scale: f32,
    pub phosphor_color: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MirrorMode {
    None,
    Horizontal,
    Vertical,
    Quad,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PostFxConfig {
    pub bloom_strength: f32,
    pub bloom_threshold: f32,
    pub rgb_split_amount: f32,
    pub rgb_split_beat_react: f32,
    pub motion_blur_amount: f32,
    pub mirror_mode: MirrorMode,
    pub film_grain: f32,
    pub vignette: f32,
    pub exposure: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneBeatMode {
    KickTransient,
    LowFreqEnvelope,
    SpectrumRange,
}

impl Default for SceneBeatMode {
    fn default() -> Self {
        Self::KickTransient
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneDspConfig {
    pub fft_size: usize,
    pub min_hz: f32,
    pub max_hz: f32,
    pub hz_linear_factor: f32,
    pub a_weight: f32,
    pub gain: f32,
    pub smooth: f32,
    pub mirror: bool,
    #[serde(default)]
    pub beat_mode: SceneBeatMode,
    #[serde(default = "default_kick_sens")]
    pub kick_sensitivity: f32,
    pub beat_range_first: f32,
    pub beat_range_last: f32,
    pub beat_smooth: f32,
    #[serde(default = "default_auto_level")]
    pub auto_level: f32,
    #[serde(default = "default_transient_beat")]
    pub transient_beat: f32,
    #[serde(default = "default_eq")]
    pub eq_low: f32,
    #[serde(default = "default_eq")]
    pub eq_mid: f32,
    #[serde(default = "default_eq")]
    pub eq_high: f32,
}

fn default_kick_sens() -> f32 {
    1.15
}
fn default_auto_level() -> f32 {
    0.75
}
fn default_transient_beat() -> f32 {
    0.78
}
fn default_eq() -> f32 {
    1.0
}

impl Default for SceneDspConfig {
    fn default() -> Self {
        Self {
            fft_size: 2048,
            min_hz: 26.0,
            max_hz: 16000.0,
            hz_linear_factor: 0.14,
            a_weight: 0.20,
            gain: 1.45,
            smooth: 0.74,
            mirror: false,
            beat_mode: SceneBeatMode::KickTransient,
            kick_sensitivity: 1.15,
            beat_range_first: 0.0,
            beat_range_last: 0.16,
            beat_smooth: 0.78,
            auto_level: 0.75,
            transient_beat: 0.78,
            eq_low: 1.0,
            eq_mid: 1.0,
            eq_high: 1.0,
        }
    }
}

impl SceneConfig {
    /// Sync the scene's accent/background colors from an extracted 4-color cover palette.
    /// Preserves intentional monochrome/brand themes (e.g. pure-white bars on Minority/Editorial,
    /// signature cyan-blue ring on 8D Sky Halo).
    pub fn apply_palette(&mut self, colors: [[f32; 3]; 4]) {
        self.background.colors = colors;
        self.stage3d.glass_tint = colors[0];
        if self.info_panel.layout == InfoLayout::MinorityLowerThird {
            // Keep Minority's crisp pure-white spectrum bars & subtle cover-tinted deep slate card accent!
            let deep_accent = [
                (colors[3][0] * 1.45 + colors[0][0] * 0.22 + 0.14).clamp(0.16, 0.42),
                (colors[3][1] * 1.45 + colors[0][1] * 0.22 + 0.16).clamp(0.18, 0.46),
                (colors[3][2] * 1.45 + colors[0][2] * 0.22 + 0.20).clamp(0.22, 0.54),
            ];
            self.info_panel.accent_color = deep_accent;
            return;
        }
        if self.info_panel.layout == InfoLayout::EditorialHeader {
            // Keep Editorial OST's iconic crisp pure-white spectrum bars and serif typography
            return;
        }
        if self.info_panel.layout == InfoLayout::CenterRingPlayer {
            // Blend sky-cyan halo subtly with cover primary while keeping vivid luminous cyan identity
            self.spectrum.color_from = [
                0.46 * 0.72 + colors[0][0] * 0.28,
                0.96 * 0.72 + colors[0][1] * 0.28,
                1.00 * 0.72 + colors[0][2] * 0.28,
            ];
            self.spectrum.color_to = [
                0.22 * 0.72 + colors[1][0] * 0.28,
                0.48 * 0.72 + colors[1][1] * 0.28,
                0.98 * 0.72 + colors[1][2] * 0.28,
            ];
            self.info_panel.accent_color = self.spectrum.color_from;
            return;
        }
        self.spectrum.color_from = colors[0];
        self.spectrum.color_to = colors[1];
        self.particles.color_from = colors[0];
        self.particles.color_to = colors[2];
        self.info_panel.accent_color = colors[0];
    }
}
