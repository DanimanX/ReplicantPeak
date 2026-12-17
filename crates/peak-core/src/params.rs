//! The parameter set, shared by the DSP engine, the plugin wrapper and the panel.
//!
//! Every parameter is stored as a real-world value (Hz, ms, semitones). The UI
//! works in normalised 0..1 space via [`Patch::normalised`] so a knob drag is
//! independent of the parameter's taper.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    Hz,
    Rate,
    Ms,
    Percent,
    Semitones,
    Cents,
    Db,
    Index,
    Choice(&'static [&'static str]),
}

#[derive(Clone, Copy, Debug)]
pub struct ParamSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: Unit,
    /// Logarithmic taper for frequency and time controls.
    pub log: bool,
    pub section: Section,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Osc,
    Mixer,
    Filter,
    AmpEnv,
    FilterEnv,
    Lfo,
    Fx,
    Voice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum P {
    // Oscillators 1-3
    Osc1Level,
    Osc1Shape,
    Osc1Tune,
    Osc1Fine,
    Osc2Level,
    Osc2Shape,
    Osc2Tune,
    Osc2Fine,
    Osc3Level,
    Osc3Shape,
    Osc3Tune,
    Osc3Fine,
    // Mixer
    NoiseLevel,
    RingLevel,
    // Filter
    Cutoff,
    Reso,
    Drive,
    FilterEnvAmt,
    Keytrack,
    FilterType,
    // Amp envelope
    AmpAttack,
    AmpDecay,
    AmpSustain,
    AmpRelease,
    // Filter envelope
    FilterAttack,
    FilterDecay,
    FilterSustain,
    FilterRelease,
    // LFO 1
    Lfo1Rate,
    Lfo1Shape,
    Lfo1Depth,
    Lfo1Dest,
    // LFO 2
    Lfo2Rate,
    Lfo2Shape,
    Lfo2Depth,
    Lfo2Dest,
    // FX
    Dist,
    Chorus,
    DelayTime,
    DelayFeedback,
    DelayMix,
    ReverbSize,
    ReverbMix,
    // Voice
    Glide,
    Polyphony,
    BendRange,
    Volume,
    // Peak fidelity pass. Appended so v1.0.0 preset arrays keep their layout.
    Osc1ShapeAmt,
    Osc2ShapeAmt,
    Osc3ShapeAmt,
    Osc3FilterMod,
    AmpHold,
    FilterHold,
    Lfo1Fade,
    Lfo2Fade,
    Fm12,
    Fm23,
    Drift,
    Diverge,
    NoiseTone,
    // Peak v1.2 fidelity overhaul. Appended so v1.0 presets keep their layout.
    Osc1Vsync,
    Osc2Vsync,
    Osc3Vsync,
    Osc1SawDensity,
    Osc2SawDensity,
    Osc3SawDensity,
    SawDensityDetune,
    Fm31,
    PostFilterDist,
    ModEnv2Attack,
    ModEnv2Hold,
    ModEnv2Decay,
    ModEnv2Sustain,
    ModEnv2Release,
    AmpVelSens,
    FilterVelSens,
    Lfo3Rate,
    Lfo3Shape,
    Lfo4Rate,
    Lfo4Shape,
    VoiceMode,
    UnisonVoices,
    UnisonDetune,
    UnisonSpread,
    Animate1,
    Animate2,
    ChorusType,
    ReverbType,
    ReverbDamp,
    ReverbMod,
    DelayRatio,
    Oversample,
}

/// 64 oscillator shapes: 4 classic NCO waveforms, 56 Peak-inspired procedural
/// 5-frame wavetables, and 4 firmware-seeded / user `.wav` wavetable slots.
/// Indices 0..=7 match v1.0.x so existing presets keep their exact timbre.
pub const WAVE_NAMES: &[&str] = &[
    // 0..=3: classic NCO shapes
    "SINE", "TRI", "SAW", "SQUARE",
    // 4..=7: v1.0.x factory tables (kept at original indices)
    "PULSE 25", "PULSE 12", "HARMONIC", "FORMANT",
    // 8..=59: 52 additional Peak-inspired 5-frame wavetables
    "BS SINE", "OCTAVES", "CHORDS", "ORGAN", "E.PIANO", "VOX OOO", "VOX YAH", "WINDS", "SOFTCLAV",
    "STRING", "BASSORGN", "ACID", "BUZZY", "CHORAL", "DEEP", "DUB", "FLAME", "GLASSSAW", "GLASSY",
    "GRIME", "HEAVY", "LADDERS", "LEAD", "MODEM", "MONSTER", "SCREECH", "SEABASE", "SPIRALS",
    "STEEL", "SUNRISE", "SWELL", "THICKER", "TIDES", "TOKYO", "V.CHORD", "VOCALOID", "VOWELLED",
    "WEIRDVOX", "YEAH", "ZING", "TUBEY", "WOBBLER", "DIDGERY", "HARSH", "CAROUSEL", "CLIMBING",
    "FM BELL", "BRASS", "METALLIC", "HOLLOW", "SUB HARM", "SHIMMER",
    // 60..=63: firmware-seeded / user `.wav` slots
    "USER A", "USER B", "USER C", "USER D",
];
// Keep the first four entries in place: v1.0.0 presets store the index.
pub const FILTER_NAMES: &[&str] = &["LP 12", "LP 24", "BP 12", "HP 24", "BP 24", "HP 12"];
pub const LFO_SHAPES: &[&str] = &["SINE", "TRI", "SAW", "SQUARE", "S&H"];
pub const LFO_DESTS: &[&str] = &["PITCH", "FILTER", "SHAPE", "AMP"];
pub const VOICE_MODES: &[&str] = &["POLY", "POLY 2", "MONO", "MONO LG"];
pub const CHORUS_TYPES: &[&str] = &["2-TAP", "4-TAP", "ENSEMBLE"];
pub const REVERB_TYPES: &[&str] = &["SMALL", "MEDIUM", "LARGE"];
pub const DELAY_RATIOS: &[&str] = &["1/1", "3/4", "2/3", "1/2", "3/2"];
pub const OVERSAMPLE_MODES: &[&str] = &["2X HQ", "1X ECO"];
pub const SHAPE_NAMES: &[&str] = WAVE_NAMES;

pub const MOD_SLOTS: usize = 16;

/// Modulation matrix source, matching the Novation Peak source catalogue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ModSource {
    #[default]
    Direct = 0,
    ModWheel = 1,
    Aftertouch = 2,
    Velocity = 3,
    Keyboard = 4,
    Lfo1Uni = 5,
    Lfo1Bi = 6,
    Lfo2Uni = 7,
    Lfo2Bi = 8,
    AmpEnv = 9,
    ModEnv1 = 10,
    ModEnv2 = 11,
    Animate1 = 12,
    Animate2 = 13,
    Lfo3Uni = 14,
    Lfo3Bi = 15,
    Lfo4Uni = 16,
    Lfo4Bi = 17,
    BendUp = 18,
    BendDown = 19,
    Noise = 20,
}

impl ModSource {
    pub const ALL: &'static [ModSource] = &[
        ModSource::Direct,
        ModSource::ModWheel,
        ModSource::Aftertouch,
        ModSource::Velocity,
        ModSource::Keyboard,
        ModSource::Lfo1Uni,
        ModSource::Lfo1Bi,
        ModSource::Lfo2Uni,
        ModSource::Lfo2Bi,
        ModSource::AmpEnv,
        ModSource::ModEnv1,
        ModSource::ModEnv2,
        ModSource::Animate1,
        ModSource::Animate2,
        ModSource::Lfo3Uni,
        ModSource::Lfo3Bi,
        ModSource::Lfo4Uni,
        ModSource::Lfo4Bi,
        ModSource::BendUp,
        ModSource::BendDown,
        ModSource::Noise,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ModSource::Direct => "DIRECT",
            ModSource::ModWheel => "MODWHL",
            ModSource::Aftertouch => "AFTCH",
            ModSource::Velocity => "VELOC",
            ModSource::Keyboard => "KEYBD",
            ModSource::Lfo1Uni => "LFO1+",
            ModSource::Lfo1Bi => "LFO1+-",
            ModSource::Lfo2Uni => "LFO2+",
            ModSource::Lfo2Bi => "LFO2+-",
            ModSource::AmpEnv => "AMPENV",
            ModSource::ModEnv1 => "MENV1",
            ModSource::ModEnv2 => "MENV2",
            ModSource::Animate1 => "ANIM 1",
            ModSource::Animate2 => "ANIM 2",
            ModSource::Lfo3Uni => "LFO3+",
            ModSource::Lfo3Bi => "LFO3+-",
            ModSource::Lfo4Uni => "LFO4+",
            ModSource::Lfo4Bi => "LFO4+-",
            ModSource::BendUp => "BEND+",
            ModSource::BendDown => "BEND-",
            ModSource::Noise => "NOISE",
        }
    }

    /// Decode a Peak SysEx modulation source byte (0x00..=0x17).
    pub fn from_syx(code: u8) -> Self {
        match code {
            0x00 => ModSource::Direct,
            0x01 => ModSource::ModWheel,
            0x02 => ModSource::Aftertouch,
            0x03 | 0x04 => ModSource::ModWheel, // Expr/Breath pedals fall back to ModWheel
            0x05 => ModSource::Velocity,
            0x06 => ModSource::Keyboard,
            0x07 => ModSource::Lfo1Uni,
            0x08 => ModSource::Lfo1Bi,
            0x09 => ModSource::Lfo2Uni,
            0x0A => ModSource::Lfo2Bi,
            0x0B => ModSource::AmpEnv,
            0x0C => ModSource::ModEnv1,
            0x0D => ModSource::ModEnv2,
            0x0E => ModSource::Animate1,
            0x0F => ModSource::Animate2,
            0x11 => ModSource::Lfo3Uni,
            0x12 => ModSource::Lfo3Bi,
            0x13 => ModSource::Lfo4Uni,
            0x14 => ModSource::Lfo4Bi,
            0x15 => ModSource::BendUp,
            0x16 => ModSource::BendDown,
            0x17 => ModSource::Noise,
            _ => ModSource::Direct,
        }
    }
}

/// Modulation matrix destination, matching Peak's core synthesis destinations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ModDest {
    #[default]
    Osc123Pitch = 0,
    Osc1Pitch = 1,
    Osc2Pitch = 2,
    Osc3Pitch = 3,
    Osc1Vsync = 4,
    Osc2Vsync = 5,
    Osc3Vsync = 6,
    Osc1Shape = 7,
    Osc2Shape = 8,
    Osc3Shape = 9,
    Osc123Shape = 10,
    Osc1Level = 11,
    Osc2Level = 12,
    Osc3Level = 13,
    NoiseLevel = 14,
    RingLevel = 15,
    VcaLevel = 16,
    FilterDrive = 17,
    PostFilterDist = 18,
    FilterCutoff = 19,
    FilterReso = 20,
    Lfo1Rate = 21,
    Lfo2Rate = 22,
    Fm12 = 23,
    Fm23 = 24,
    Fm31 = 25,
    Osc3FilterMod = 26,
    NoiseFilterMod = 27,
    Pan = 28,
}

impl ModDest {
    pub const ALL: &'static [ModDest] = &[
        ModDest::Osc123Pitch,
        ModDest::Osc1Pitch,
        ModDest::Osc2Pitch,
        ModDest::Osc3Pitch,
        ModDest::Osc1Vsync,
        ModDest::Osc2Vsync,
        ModDest::Osc3Vsync,
        ModDest::Osc1Shape,
        ModDest::Osc2Shape,
        ModDest::Osc3Shape,
        ModDest::Osc123Shape,
        ModDest::Osc1Level,
        ModDest::Osc2Level,
        ModDest::Osc3Level,
        ModDest::NoiseLevel,
        ModDest::RingLevel,
        ModDest::VcaLevel,
        ModDest::FilterDrive,
        ModDest::PostFilterDist,
        ModDest::FilterCutoff,
        ModDest::FilterReso,
        ModDest::Lfo1Rate,
        ModDest::Lfo2Rate,
        ModDest::Fm12,
        ModDest::Fm23,
        ModDest::Fm31,
        ModDest::Osc3FilterMod,
        ModDest::NoiseFilterMod,
        ModDest::Pan,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ModDest::Osc123Pitch => "O123 PTCH",
            ModDest::Osc1Pitch => "OSC1 PTCH",
            ModDest::Osc2Pitch => "OSC2 PTCH",
            ModDest::Osc3Pitch => "OSC3 PTCH",
            ModDest::Osc1Vsync => "OSC1 VSYN",
            ModDest::Osc2Vsync => "OSC2 VSYN",
            ModDest::Osc3Vsync => "OSC3 VSYN",
            ModDest::Osc1Shape => "OSC1 SHPE",
            ModDest::Osc2Shape => "OSC2 SHPE",
            ModDest::Osc3Shape => "OSC3 SHPE",
            ModDest::Osc123Shape => "O123 SHPE",
            ModDest::Osc1Level => "OSC1 LVL",
            ModDest::Osc2Level => "OSC2 LVL",
            ModDest::Osc3Level => "OSC3 LVL",
            ModDest::NoiseLevel => "NOISE LVL",
            ModDest::RingLevel => "RING LVL",
            ModDest::VcaLevel => "VCA LVL",
            ModDest::FilterDrive => "FILT DRV",
            ModDest::PostFilterDist => "POST DST",
            ModDest::FilterCutoff => "CUTOFF",
            ModDest::FilterReso => "RESO",
            ModDest::Lfo1Rate => "LFO1 RTE",
            ModDest::Lfo2Rate => "LFO2 RTE",
            ModDest::Fm12 => "FM 1>2",
            ModDest::Fm23 => "FM 2>3",
            ModDest::Fm31 => "FM 3>1",
            ModDest::Osc3FilterMod => "O3>FILT",
            ModDest::NoiseFilterMod => "NS>FILT",
            ModDest::Pan => "PAN",
        }
    }

    /// Decode a Peak SysEx modulation destination byte (0x00..=0x30).
    pub fn from_syx(code: u8) -> Option<Self> {
        Some(match code {
            0x00 => ModDest::Osc123Pitch,
            0x01 => ModDest::Osc1Pitch,
            0x02 => ModDest::Osc2Pitch,
            0x03 => ModDest::Osc3Pitch,
            0x04 => ModDest::Osc1Vsync,
            0x05 => ModDest::Osc2Vsync,
            0x06 => ModDest::Osc3Vsync,
            0x07 => ModDest::Osc1Shape,
            0x08 => ModDest::Osc2Shape,
            0x09 => ModDest::Osc3Shape,
            0x0A => ModDest::Osc1Level,
            0x0B => ModDest::Osc2Level,
            0x0C => ModDest::Osc3Level,
            0x0D => ModDest::NoiseLevel,
            0x0E => ModDest::RingLevel,
            0x0F => ModDest::VcaLevel,
            0x10 => ModDest::FilterDrive,
            0x11 => ModDest::PostFilterDist,
            0x12 => ModDest::FilterCutoff,
            0x13 => ModDest::FilterReso,
            0x14 => ModDest::Lfo1Rate,
            0x15 => ModDest::Lfo2Rate,
            0x1F => ModDest::Fm12,
            0x20 => ModDest::Fm23,
            0x21 => ModDest::Fm31,
            0x23 => ModDest::Osc3FilterMod,
            0x24 => ModDest::NoiseFilterMod,
            0x26 => ModDest::Pan,
            0x27 => ModDest::Osc123Shape,
            _ => return None,
        })
    }
}

/// One row of the 16-slot modulation matrix: `src1 * src2 * depth -> dest`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModSlot {
    pub src1: ModSource,
    pub src2: ModSource,
    /// Bipolar depth in `-1.0..=1.0` (`0.0` = inactive).
    pub depth: f32,
    pub dest: ModDest,
}

impl Default for ModSlot {
    fn default() -> Self {
        Self {
            src1: ModSource::Direct,
            src2: ModSource::Direct,
            depth: 0.0,
            dest: ModDest::FilterCutoff,
        }
    }
}

impl ModSlot {
    pub const fn new(src1: ModSource, src2: ModSource, depth: f32, dest: ModDest) -> Self {
        Self {
            src1,
            src2,
            depth,
            dest,
        }
    }

    pub fn is_active(&self) -> bool {
        self.depth.abs() > 1e-4
    }
}

impl P {
    pub const COUNT: usize = 92;

    pub const ALL: [P; Self::COUNT] = [
        P::Osc1Level,
        P::Osc1Shape,
        P::Osc1Tune,
        P::Osc1Fine,
        P::Osc2Level,
        P::Osc2Shape,
        P::Osc2Tune,
        P::Osc2Fine,
        P::Osc3Level,
        P::Osc3Shape,
        P::Osc3Tune,
        P::Osc3Fine,
        P::NoiseLevel,
        P::RingLevel,
        P::Cutoff,
        P::Reso,
        P::Drive,
        P::FilterEnvAmt,
        P::Keytrack,
        P::FilterType,
        P::AmpAttack,
        P::AmpDecay,
        P::AmpSustain,
        P::AmpRelease,
        P::FilterAttack,
        P::FilterDecay,
        P::FilterSustain,
        P::FilterRelease,
        P::Lfo1Rate,
        P::Lfo1Shape,
        P::Lfo1Depth,
        P::Lfo1Dest,
        P::Lfo2Rate,
        P::Lfo2Shape,
        P::Lfo2Depth,
        P::Lfo2Dest,
        P::Dist,
        P::Chorus,
        P::DelayTime,
        P::DelayFeedback,
        P::DelayMix,
        P::ReverbSize,
        P::ReverbMix,
        P::Glide,
        P::Polyphony,
        P::BendRange,
        P::Volume,
        P::Osc1ShapeAmt,
        P::Osc2ShapeAmt,
        P::Osc3ShapeAmt,
        P::Osc3FilterMod,
        P::AmpHold,
        P::FilterHold,
        P::Lfo1Fade,
        P::Lfo2Fade,
        P::Fm12,
        P::Fm23,
        P::Drift,
        P::Diverge,
        P::NoiseTone,
        P::Osc1Vsync,
        P::Osc2Vsync,
        P::Osc3Vsync,
        P::Osc1SawDensity,
        P::Osc2SawDensity,
        P::Osc3SawDensity,
        P::SawDensityDetune,
        P::Fm31,
        P::PostFilterDist,
        P::ModEnv2Attack,
        P::ModEnv2Hold,
        P::ModEnv2Decay,
        P::ModEnv2Sustain,
        P::ModEnv2Release,
        P::AmpVelSens,
        P::FilterVelSens,
        P::Lfo3Rate,
        P::Lfo3Shape,
        P::Lfo4Rate,
        P::Lfo4Shape,
        P::VoiceMode,
        P::UnisonVoices,
        P::UnisonDetune,
        P::UnisonSpread,
        P::Animate1,
        P::Animate2,
        P::ChorusType,
        P::ReverbType,
        P::ReverbDamp,
        P::ReverbMod,
        P::DelayRatio,
        P::Oversample,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn spec(self) -> ParamSpec {
        use Section::*;
        use Unit::*;
        let (id, label, min, max, default, unit, log, section) = match self {
            P::Osc1Level => ("osc1_level", "LEVEL", 0.0, 1.0, 0.72, Percent, false, Osc),
            P::Osc1Shape => (
                "osc1_shape",
                "WAVE",
                0.0,
                63.0,
                2.0,
                Choice(WAVE_NAMES),
                false,
                Osc,
            ),
            P::Osc1Tune => (
                "osc1_tune",
                "COARSE",
                -24.0,
                24.0,
                0.0,
                Semitones,
                false,
                Osc,
            ),
            P::Osc1Fine => ("osc1_fine", "FINE", -100.0, 100.0, 0.0, Cents, false, Osc),
            P::Osc2Level => ("osc2_level", "LEVEL", 0.0, 1.0, 0.0, Percent, false, Osc),
            P::Osc2Shape => (
                "osc2_shape",
                "WAVE",
                0.0,
                63.0,
                2.0,
                Choice(WAVE_NAMES),
                false,
                Osc,
            ),
            P::Osc2Tune => (
                "osc2_tune",
                "COARSE",
                -24.0,
                24.0,
                0.0,
                Semitones,
                false,
                Osc,
            ),
            P::Osc2Fine => ("osc2_fine", "FINE", -100.0, 100.0, 7.0, Cents, false, Osc),
            P::Osc3Level => ("osc3_level", "LEVEL", 0.0, 1.0, 0.0, Percent, false, Osc),
            P::Osc3Shape => (
                "osc3_shape",
                "WAVE",
                0.0,
                63.0,
                2.0,
                Choice(WAVE_NAMES),
                false,
                Osc,
            ),
            P::Osc3Tune => (
                "osc3_tune",
                "COARSE",
                -24.0,
                24.0,
                -12.0,
                Semitones,
                false,
                Osc,
            ),
            P::Osc3Fine => ("osc3_fine", "FINE", -100.0, 100.0, 0.0, Cents, false, Osc),
            P::NoiseLevel => ("noise_level", "NOISE", 0.0, 1.0, 0.0, Percent, false, Mixer),
            P::RingLevel => ("ring_level", "RING", 0.0, 1.0, 0.0, Percent, false, Mixer),
            P::Cutoff => (
                "cutoff", "CUTOFF", 20.0, 18_000.0, 6_400.0, Hz, true, Filter,
            ),
            P::Reso => ("reso", "RESO", 0.0, 1.0, 0.12, Percent, false, Filter),
            P::Drive => ("drive", "DRIVE", 0.0, 1.0, 0.18, Percent, false, Filter),
            P::FilterEnvAmt => ("filter_env", "ENV", -1.0, 1.0, 0.30, Percent, false, Filter),
            P::Keytrack => ("keytrack", "KEYTRK", 0.0, 1.0, 0.30, Percent, false, Filter),
            P::FilterType => (
                "filter_type",
                "TYPE",
                0.0,
                5.0,
                1.0,
                Choice(FILTER_NAMES),
                false,
                Filter,
            ),
            P::AmpAttack => ("amp_attack", "ATTACK", 1.0, 20_000.0, 4.0, Ms, true, AmpEnv),
            P::AmpDecay => ("amp_decay", "DECAY", 5.0, 25_000.0, 620.0, Ms, true, AmpEnv),
            P::AmpSustain => (
                "amp_sustain",
                "SUSTAIN",
                0.0,
                1.0,
                0.85,
                Percent,
                false,
                AmpEnv,
            ),
            P::AmpRelease => (
                "amp_release",
                "RELEASE",
                5.0,
                25_000.0,
                340.0,
                Ms,
                true,
                AmpEnv,
            ),
            P::FilterAttack => (
                "filter_attack",
                "ATTACK",
                1.0,
                20_000.0,
                3.0,
                Ms,
                true,
                FilterEnv,
            ),
            P::FilterDecay => (
                "filter_decay",
                "DECAY",
                5.0,
                25_000.0,
                480.0,
                Ms,
                true,
                FilterEnv,
            ),
            P::FilterSustain => (
                "filter_sustain",
                "SUSTAIN",
                0.0,
                1.0,
                0.25,
                Percent,
                false,
                FilterEnv,
            ),
            P::FilterRelease => (
                "filter_release",
                "RELEASE",
                5.0,
                25_000.0,
                260.0,
                Ms,
                true,
                FilterEnv,
            ),
            P::Lfo1Rate => ("lfo1_rate", "RATE", 0.05, 30.0, 1.2, Rate, true, Lfo),
            P::Lfo1Shape => (
                "lfo1_shape",
                "SHAPE",
                0.0,
                3.0,
                0.0,
                Choice(LFO_SHAPES),
                false,
                Lfo,
            ),
            P::Lfo1Depth => ("lfo1_depth", "DEPTH", 0.0, 1.0, 0.0, Percent, false, Lfo),
            P::Lfo1Dest => (
                "lfo1_dest",
                "DEST",
                0.0,
                3.0,
                0.0,
                Choice(LFO_DESTS),
                false,
                Lfo,
            ),
            P::Lfo2Rate => ("lfo2_rate", "RATE", 0.05, 30.0, 0.35, Rate, true, Lfo),
            P::Lfo2Shape => (
                "lfo2_shape",
                "SHAPE",
                0.0,
                3.0,
                1.0,
                Choice(LFO_SHAPES),
                false,
                Lfo,
            ),
            P::Lfo2Depth => ("lfo2_depth", "DEPTH", 0.0, 1.0, 0.0, Percent, false, Lfo),
            P::Lfo2Dest => (
                "lfo2_dest",
                "DEST",
                0.0,
                3.0,
                1.0,
                Choice(LFO_DESTS),
                false,
                Lfo,
            ),
            P::Dist => ("dist", "DRIVE", 0.0, 1.0, 0.0, Percent, false, Fx),
            P::Chorus => ("chorus", "CHORUS", 0.0, 1.0, 0.12, Percent, false, Fx),
            P::DelayTime => ("delay_time", "TIME", 20.0, 1_500.0, 330.0, Ms, true, Fx),
            P::DelayFeedback => ("delay_fb", "FEEDBACK", 0.0, 0.95, 0.34, Percent, false, Fx),
            P::DelayMix => ("delay_mix", "DELAY", 0.0, 1.0, 0.14, Percent, false, Fx),
            P::ReverbSize => ("reverb_size", "SIZE", 0.0, 1.0, 0.55, Percent, false, Fx),
            P::ReverbMix => ("reverb_mix", "REVERB", 0.0, 1.0, 0.18, Percent, false, Fx),
            P::Glide => ("glide", "GLIDE", 0.0, 2_000.0, 0.0, Ms, true, Voice),
            P::Polyphony => ("polyphony", "VOICES", 1.0, 16.0, 8.0, Index, false, Voice),
            P::BendRange => (
                "bend_range",
                "BEND",
                0.0,
                24.0,
                2.0,
                Semitones,
                false,
                Voice,
            ),
            P::Volume => ("volume", "VOL", -36.0, 6.0, -3.0, Db, false, Voice),
            P::Osc1ShapeAmt => (
                "osc1_shape_amt",
                "SHAPE",
                -1.0,
                1.0,
                0.0,
                Percent,
                false,
                Osc,
            ),
            P::Osc2ShapeAmt => (
                "osc2_shape_amt",
                "SHAPE",
                -1.0,
                1.0,
                0.0,
                Percent,
                false,
                Osc,
            ),
            P::Osc3ShapeAmt => (
                "osc3_shape_amt",
                "SHAPE",
                -1.0,
                1.0,
                0.0,
                Percent,
                false,
                Osc,
            ),
            P::Osc3FilterMod => (
                "osc3_filter_mod",
                "O3 MOD",
                -1.0,
                1.0,
                0.0,
                Percent,
                false,
                Filter,
            ),
            P::AmpHold => ("amp_hold", "HOLD", 0.0, 5_000.0, 0.0, Ms, false, AmpEnv),
            P::FilterHold => (
                "filter_hold",
                "HOLD",
                0.0,
                5_000.0,
                0.0,
                Ms,
                false,
                FilterEnv,
            ),
            P::Lfo1Fade => ("lfo1_fade", "FADE", 0.0, 5_000.0, 0.0, Ms, false, Lfo),
            P::Lfo2Fade => ("lfo2_fade", "FADE", 0.0, 5_000.0, 0.0, Ms, false, Lfo),
            P::Fm12 => ("fm12", "FM 1>2", 0.0, 1.0, 0.0, Percent, false, Osc),
            P::Fm23 => ("fm23", "FM 2>3", 0.0, 1.0, 0.0, Percent, false, Osc),
            P::Drift => ("drift", "DRFT", 0.0, 1.0, 0.06, Percent, false, Voice),
            P::Diverge => ("diverge", "DIV", 0.0, 1.0, 0.04, Percent, false, Voice),
            P::NoiseTone => ("noise_tone", "NOISE", 0.0, 1.0, 1.0, Percent, false, Mixer),
            P::Osc1Vsync => ("osc1_vsync", "VSYNC", 0.0, 1.0, 0.0, Percent, false, Osc),
            P::Osc2Vsync => ("osc2_vsync", "VSYNC", 0.0, 1.0, 0.0, Percent, false, Osc),
            P::Osc3Vsync => ("osc3_vsync", "VSYNC", 0.0, 1.0, 0.0, Percent, false, Osc),
            P::Osc1SawDensity => (
                "osc1_saw_density",
                "DENSITY",
                0.0,
                1.0,
                0.0,
                Percent,
                false,
                Osc,
            ),
            P::Osc2SawDensity => (
                "osc2_saw_density",
                "DENSITY",
                0.0,
                1.0,
                0.0,
                Percent,
                false,
                Osc,
            ),
            P::Osc3SawDensity => (
                "osc3_saw_density",
                "DENSITY",
                0.0,
                1.0,
                0.0,
                Percent,
                false,
                Osc,
            ),
            P::SawDensityDetune => (
                "saw_density_detune",
                "DENS DET",
                0.0,
                1.0,
                0.35,
                Percent,
                false,
                Osc,
            ),
            P::Fm31 => ("fm31", "FM 3>1", 0.0, 1.0, 0.0, Percent, false, Osc),
            P::PostFilterDist => (
                "post_filter_dist",
                "POST",
                0.0,
                1.0,
                0.0,
                Percent,
                false,
                Filter,
            ),
            P::ModEnv2Attack => (
                "mod_env2_attack",
                "ATTACK",
                1.0,
                18_000.0,
                15.0,
                Ms,
                true,
                FilterEnv,
            ),
            P::ModEnv2Hold => (
                "mod_env2_hold",
                "HOLD",
                0.0,
                5_000.0,
                0.0,
                Ms,
                false,
                FilterEnv,
            ),
            P::ModEnv2Decay => (
                "mod_env2_decay",
                "DECAY",
                10.0,
                22_000.0,
                600.0,
                Ms,
                true,
                FilterEnv,
            ),
            P::ModEnv2Sustain => (
                "mod_env2_sustain",
                "SUSTAIN",
                0.0,
                1.0,
                0.35,
                Percent,
                false,
                FilterEnv,
            ),
            P::ModEnv2Release => (
                "mod_env2_release",
                "RELEASE",
                10.0,
                24_000.0,
                500.0,
                Ms,
                true,
                FilterEnv,
            ),
            P::AmpVelSens => (
                "amp_vel_sens",
                "AMP VEL",
                -1.0,
                1.0,
                0.25,
                Percent,
                false,
                AmpEnv,
            ),
            P::FilterVelSens => (
                "filter_vel_sens",
                "FLT VEL",
                -1.0,
                1.0,
                0.15,
                Percent,
                false,
                FilterEnv,
            ),
            P::Lfo3Rate => ("lfo3_rate", "RATE", 0.02, 200.0, 0.6, Rate, true, Lfo),
            P::Lfo3Shape => (
                "lfo3_shape",
                "SHAPE",
                0.0,
                4.0,
                0.0,
                Choice(LFO_SHAPES),
                false,
                Lfo,
            ),
            P::Lfo4Rate => ("lfo4_rate", "RATE", 0.02, 200.0, 1.8, Rate, true, Lfo),
            P::Lfo4Shape => (
                "lfo4_shape",
                "SHAPE",
                0.0,
                4.0,
                0.0,
                Choice(LFO_SHAPES),
                false,
                Lfo,
            ),
            P::VoiceMode => (
                "voice_mode",
                "MODE",
                0.0,
                3.0,
                0.0,
                Choice(VOICE_MODES),
                false,
                Voice,
            ),
            P::UnisonVoices => ("unison_voices", "UNI", 1.0, 8.0, 1.0, Index, false, Voice),
            P::UnisonDetune => (
                "unison_detune",
                "DET",
                0.0,
                1.0,
                0.20,
                Percent,
                false,
                Voice,
            ),
            P::UnisonSpread => (
                "unison_spread",
                "SPRD",
                0.0,
                1.0,
                0.50,
                Percent,
                false,
                Voice,
            ),
            P::Animate1 => ("animate1", "ANIM 1", 0.0, 1.0, 0.0, Percent, false, Voice),
            P::Animate2 => ("animate2", "ANIM 2", 0.0, 1.0, 0.0, Percent, false, Voice),
            P::ChorusType => (
                "chorus_type",
                "CH TYPE",
                0.0,
                2.0,
                1.0,
                Choice(CHORUS_TYPES),
                false,
                Fx,
            ),
            P::ReverbType => (
                "reverb_type",
                "REV TYPE",
                0.0,
                2.0,
                1.0,
                Choice(REVERB_TYPES),
                false,
                Fx,
            ),
            P::ReverbDamp => ("reverb_damp", "DAMP", 0.0, 1.0, 0.40, Percent, false, Fx),
            P::ReverbMod => ("reverb_mod", "MOD", 0.0, 1.0, 0.45, Percent, false, Fx),
            P::DelayRatio => (
                "delay_ratio",
                "RATIO",
                0.0,
                4.0,
                1.0,
                Choice(DELAY_RATIOS),
                false,
                Fx,
            ),
            P::Oversample => (
                "oversample",
                "HQ OS",
                0.0,
                1.0,
                0.0,
                Choice(OVERSAMPLE_MODES),
                false,
                Voice,
            ),
        };
        ParamSpec {
            id,
            label,
            min,
            max,
            default,
            unit,
            log,
            section,
        }
    }

    pub fn from_index(i: usize) -> Option<P> {
        P::ALL.get(i).copied()
    }

    pub fn from_id(id: &str) -> Option<P> {
        P::ALL.iter().copied().find(|p| p.spec().id == id)
    }
}

/// A parameter value in 0..1 space.
pub fn to_norm(spec: ParamSpec, value: f32) -> f32 {
    let v = value.clamp(spec.min, spec.max);
    if spec.log {
        let (lo, hi) = (spec.min.max(1e-4).ln(), spec.max.ln());
        ((v.ln() - lo) / (hi - lo)).clamp(0.0, 1.0)
    } else {
        ((v - spec.min) / (spec.max - spec.min)).clamp(0.0, 1.0)
    }
}

pub fn from_norm(spec: ParamSpec, norm: f32) -> f32 {
    let n = norm.clamp(0.0, 1.0);
    let value = if spec.log {
        let (lo, hi) = (spec.min.max(1e-4).ln(), spec.max.ln());
        (lo + n * (hi - lo)).exp()
    } else {
        spec.min + n * (spec.max - spec.min)
    };
    value.clamp(spec.min, spec.max)
}

/// Human readable value, e.g. `6.40 kHz`, `-12.0 st`, `SAW`.
pub fn format(spec: ParamSpec, value: f32) -> String {
    match spec.unit {
        Unit::Hz => {
            if value >= 1_000.0 {
                format!("{:.2} kHz", value / 1_000.0)
            } else {
                format!("{value:.0} Hz")
            }
        }
        Unit::Rate => format!("{value:.2} Hz"),
        Unit::Ms => {
            if value >= 1_000.0 {
                format!("{:.2} s", value / 1_000.0)
            } else {
                format!("{value:.0} ms")
            }
        }
        Unit::Percent => {
            if spec.min < 0.0 {
                format!("{:+.0}%", value * 100.0)
            } else if spec.id == "filter_type" {
                format!("{value:.0}")
            } else {
                format!("{:.0}%", value * 100.0)
            }
        }
        Unit::Semitones => format!("{value:+.1} st"),
        Unit::Cents => format!("{value:+.0} ct"),
        Unit::Db => format!("{value:+.1} dB"),
        Unit::Index => format!("{value:.0}"),
        Unit::Choice(names) => {
            let i = (value.round() as usize).min(names.len().saturating_sub(1));
            names.get(i).copied().unwrap_or("?").to_string()
        }
    }
}

/// The complete patch: one real-world value per parameter.
///
/// `[f32; 60]` cannot derive serde (arrays only go to 32), so this round-trips
/// through a slice and repairs short or long documents on load.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    values: [f32; P::COUNT],
    pub name: String,
    pub mod_matrix: [ModSlot; MOD_SLOTS],
}

impl Serialize for Patch {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("Patch", 3)?;
        state.serialize_field("values", &self.values[..])?;
        state.serialize_field("name", &self.name)?;
        state.serialize_field("mod_matrix", &self.mod_matrix[..])?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for Patch {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        struct Repr {
            #[serde(default)]
            values: Vec<f32>,
            #[serde(default = "default_name")]
            name: String,
            #[serde(default)]
            mod_matrix: Vec<ModSlot>,
        }
        let repr = Repr::deserialize(deserializer)?;
        let mut patch = Patch::default();
        for (slot, value) in patch.values.iter_mut().zip(repr.values.iter()) {
            *slot = *value;
        }
        for (dst, src) in patch.mod_matrix.iter_mut().zip(repr.mod_matrix.iter()) {
            *dst = *src;
        }
        patch.name = repr.name;
        patch.sanitise();
        Ok(patch)
    }
}

pub fn default_name() -> String {
    "INIT PATCH".to_string()
}

impl Default for Patch {
    fn default() -> Self {
        let mut values = [0.0f32; P::COUNT];
        for p in P::ALL {
            values[p.index()] = p.spec().default;
        }
        Self {
            values,
            name: default_name(),
            mod_matrix: [ModSlot::default(); MOD_SLOTS],
        }
    }
}

impl Patch {
    pub fn get(&self, p: P) -> f32 {
        self.values[p.index()]
    }

    pub fn set(&mut self, p: P, value: f32) {
        let spec = p.spec();
        self.values[p.index()] = if matches!(spec.unit, Unit::Choice(_)) {
            value.round().clamp(spec.min, spec.max)
        } else {
            value.clamp(spec.min, spec.max)
        };
    }

    pub fn normalised(&self, p: P) -> f32 {
        to_norm(p.spec(), self.get(p))
    }

    pub fn set_normalised(&mut self, p: P, norm: f32) {
        let spec = p.spec();
        let mut v = from_norm(spec, norm);
        if matches!(spec.unit, Unit::Choice(_)) {
            v = v.round();
        }
        self.set(p, v);
    }

    /// Restore a single control to its factory value.
    pub fn reset(&mut self, p: P) {
        self.set(p, p.spec().default);
    }

    /// Configure one slot of the 16-slot modulation matrix.
    pub fn set_mod_slot(&mut self, index: usize, slot: ModSlot) {
        if let Some(dst) = self.mod_matrix.get_mut(index) {
            let mut s = slot;
            s.depth = if s.depth.is_finite() {
                s.depth.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            *dst = s;
        }
    }

    /// Clamp and round choice parameters after deserialising untrusted state.
    pub fn sanitise(&mut self) {
        for p in P::ALL {
            let v = self.values[p.index()];
            let v = if v.is_finite() { v } else { p.spec().default };
            self.values[p.index()] = v;
            self.set(p, v);
        }
        for slot in self.mod_matrix.iter_mut() {
            if !slot.depth.is_finite() {
                slot.depth = 0.0;
            } else {
                slot.depth = slot.depth.clamp(-1.0, 1.0);
            }
        }
        if self.name.len() > 24 || self.name.trim().is_empty() {
            self.name = default_name();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_complete_and_indexes_match() {
        assert_eq!(P::ALL.len(), P::COUNT);
        for (i, p) in P::ALL.iter().enumerate() {
            assert_eq!(p.index(), i, "{p:?} is out of order");
            assert_eq!(P::from_index(i), Some(*p));
        }
        let mut ids: Vec<_> = P::ALL.iter().map(|p| p.spec().id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), P::COUNT, "duplicate parameter ids");
    }

    #[test]
    fn defaults_are_in_range_and_round_trip() {
        for p in P::ALL {
            let spec = p.spec();
            assert!(
                spec.default >= spec.min && spec.default <= spec.max,
                "{:?} default out of range",
                p
            );
            assert!(spec.min < spec.max, "{:?} has an empty range", p);
            let n = to_norm(spec, spec.default);
            let back = from_norm(spec, n);
            let tol = (spec.max - spec.min) * 1e-3;
            assert!(
                (back - spec.default).abs() <= tol,
                "{p:?}: {back} != {}",
                spec.default
            );
        }
    }

    #[test]
    fn normalised_space_is_clamped() {
        let spec = P::Cutoff.spec();
        assert_eq!(to_norm(spec, 1.0), 0.0);
        assert_eq!(to_norm(spec, 1e9), 1.0);
        assert_eq!(from_norm(spec, -1.0), spec.min);
        assert_eq!(from_norm(spec, 2.0), spec.max);
    }

    #[test]
    fn choice_parameters_snap() {
        let mut patch = Patch::default();
        patch.set_normalised(P::FilterType, 0.9);
        assert_eq!(patch.get(P::FilterType), 5.0);
        assert_eq!(format(P::FilterType.spec(), 5.0), "HP 12");
        // Mid-drag values snap to the nearest option instead of drifting.
        patch.set_normalised(P::FilterType, 0.4);
        assert_eq!(patch.get(P::FilterType), 2.0);
    }

    #[test]
    fn patch_sanitises_garbage() {
        let mut patch = Patch::default();
        patch.values[P::Cutoff.index()] = f32::NAN;
        patch.values[P::Osc1Level.index()] = 1e12;
        patch.name = " ".into();
        patch.sanitise();
        assert!(patch.get(P::Cutoff).is_finite());
        assert_eq!(patch.get(P::Osc1Level), 1.0);
        assert_eq!(patch.name, default_name());
    }

    #[test]
    fn formats_readable_values() {
        assert_eq!(format(P::Cutoff.spec(), 6400.0), "6.40 kHz");
        assert_eq!(format(P::AmpDecay.spec(), 620.0), "620 ms");
        assert_eq!(format(P::AmpRelease.spec(), 1_500.0), "1.50 s");
        assert_eq!(format(P::Volume.spec(), -3.0), "-3.0 dB");
        assert_eq!(format(P::FilterEnvAmt.spec(), 0.3), "+30%");
        assert_eq!(format(P::Osc1Shape.spec(), 2.0), "SAW");
        assert_eq!(format(P::Osc1ShapeAmt.spec(), 0.25), "+25%");
        assert_eq!(format(P::Lfo1Shape.spec(), 4.0), "S&H");
    }
}
