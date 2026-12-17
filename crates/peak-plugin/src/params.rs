//! Host-facing parameters.
//!
//! Generated from the same `P` table the engine and the panel use, so a range
//! can never drift between what the UI draws and what the host automates. The
//! `parameter_ranges_match_core` test in `lib.rs` enforces that.

use std::sync::{Arc, Mutex};

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use peak_core::params::{format, ModSlot, ParamSpec, Unit, MOD_SLOTS, P};
use peak_ui::{FirmwareStamp, PANEL_H, PANEL_W};

/// Persisted firmware link: what was validated last time this session ran.
pub type FirmwareStore = Arc<Mutex<Option<FirmwareStamp>>>;
/// Persisted 16-slot modulation matrix.
pub type ModMatrixStore = Arc<Mutex<[ModSlot; MOD_SLOTS]>>;

#[derive(Params)]
pub struct PeakParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,

    #[persist = "firmware"]
    pub firmware: FirmwareStore,

    #[persist = "mod-matrix"]
    pub mod_matrix: ModMatrixStore,

    #[id = "osc1_level"]
    pub osc1_level: FloatParam,
    #[id = "osc1_shape"]
    pub osc1_shape: FloatParam,
    #[id = "osc1_tune"]
    pub osc1_tune: FloatParam,
    #[id = "osc1_fine"]
    pub osc1_fine: FloatParam,
    #[id = "osc2_level"]
    pub osc2_level: FloatParam,
    #[id = "osc2_shape"]
    pub osc2_shape: FloatParam,
    #[id = "osc2_tune"]
    pub osc2_tune: FloatParam,
    #[id = "osc2_fine"]
    pub osc2_fine: FloatParam,
    #[id = "osc3_level"]
    pub osc3_level: FloatParam,
    #[id = "osc3_shape"]
    pub osc3_shape: FloatParam,
    #[id = "osc3_tune"]
    pub osc3_tune: FloatParam,
    #[id = "osc3_fine"]
    pub osc3_fine: FloatParam,
    #[id = "noise_level"]
    pub noise_level: FloatParam,
    #[id = "ring_level"]
    pub ring_level: FloatParam,
    #[id = "cutoff"]
    pub cutoff: FloatParam,
    #[id = "reso"]
    pub reso: FloatParam,
    #[id = "drive"]
    pub drive: FloatParam,
    #[id = "filter_env"]
    pub filter_env: FloatParam,
    #[id = "keytrack"]
    pub keytrack: FloatParam,
    #[id = "filter_type"]
    pub filter_type: FloatParam,
    #[id = "amp_attack"]
    pub amp_attack: FloatParam,
    #[id = "amp_decay"]
    pub amp_decay: FloatParam,
    #[id = "amp_sustain"]
    pub amp_sustain: FloatParam,
    #[id = "amp_release"]
    pub amp_release: FloatParam,
    #[id = "filter_attack"]
    pub filter_attack: FloatParam,
    #[id = "filter_decay"]
    pub filter_decay: FloatParam,
    #[id = "filter_sustain"]
    pub filter_sustain: FloatParam,
    #[id = "filter_release"]
    pub filter_release: FloatParam,
    #[id = "lfo1_rate"]
    pub lfo1_rate: FloatParam,
    #[id = "lfo1_shape"]
    pub lfo1_shape: FloatParam,
    #[id = "lfo1_depth"]
    pub lfo1_depth: FloatParam,
    #[id = "lfo1_dest"]
    pub lfo1_dest: FloatParam,
    #[id = "lfo2_rate"]
    pub lfo2_rate: FloatParam,
    #[id = "lfo2_shape"]
    pub lfo2_shape: FloatParam,
    #[id = "lfo2_depth"]
    pub lfo2_depth: FloatParam,
    #[id = "lfo2_dest"]
    pub lfo2_dest: FloatParam,
    #[id = "dist"]
    pub dist: FloatParam,
    #[id = "chorus"]
    pub chorus: FloatParam,
    #[id = "delay_time"]
    pub delay_time: FloatParam,
    #[id = "delay_fb"]
    pub delay_fb: FloatParam,
    #[id = "delay_mix"]
    pub delay_mix: FloatParam,
    #[id = "reverb_size"]
    pub reverb_size: FloatParam,
    #[id = "reverb_mix"]
    pub reverb_mix: FloatParam,
    #[id = "glide"]
    pub glide: FloatParam,
    #[id = "polyphony"]
    pub polyphony: FloatParam,
    #[id = "bend_range"]
    pub bend_range: FloatParam,
    #[id = "volume"]
    pub volume: FloatParam,
    #[id = "osc1_shape_amt"]
    pub osc1_shape_amt: FloatParam,
    #[id = "osc2_shape_amt"]
    pub osc2_shape_amt: FloatParam,
    #[id = "osc3_shape_amt"]
    pub osc3_shape_amt: FloatParam,
    #[id = "osc3_filter_mod"]
    pub osc3_filter_mod: FloatParam,
    #[id = "amp_hold"]
    pub amp_hold: FloatParam,
    #[id = "filter_hold"]
    pub filter_hold: FloatParam,
    #[id = "lfo1_fade"]
    pub lfo1_fade: FloatParam,
    #[id = "lfo2_fade"]
    pub lfo2_fade: FloatParam,
    #[id = "fm12"]
    pub fm12: FloatParam,
    #[id = "fm23"]
    pub fm23: FloatParam,
    #[id = "drift"]
    pub drift: FloatParam,
    #[id = "diverge"]
    pub diverge: FloatParam,
    #[id = "noise_tone"]
    pub noise_tone: FloatParam,
    #[id = "osc1_vsync"]
    pub osc1_vsync: FloatParam,
    #[id = "osc2_vsync"]
    pub osc2_vsync: FloatParam,
    #[id = "osc3_vsync"]
    pub osc3_vsync: FloatParam,
    #[id = "osc1_saw_density"]
    pub osc1_saw_density: FloatParam,
    #[id = "osc2_saw_density"]
    pub osc2_saw_density: FloatParam,
    #[id = "osc3_saw_density"]
    pub osc3_saw_density: FloatParam,
    #[id = "saw_density_detune"]
    pub saw_density_detune: FloatParam,
    #[id = "fm31"]
    pub fm31: FloatParam,
    #[id = "post_filter_dist"]
    pub post_filter_dist: FloatParam,
    #[id = "mod_env2_attack"]
    pub mod_env2_attack: FloatParam,
    #[id = "mod_env2_hold"]
    pub mod_env2_hold: FloatParam,
    #[id = "mod_env2_decay"]
    pub mod_env2_decay: FloatParam,
    #[id = "mod_env2_sustain"]
    pub mod_env2_sustain: FloatParam,
    #[id = "mod_env2_release"]
    pub mod_env2_release: FloatParam,
    #[id = "amp_vel_sens"]
    pub amp_vel_sens: FloatParam,
    #[id = "filter_vel_sens"]
    pub filter_vel_sens: FloatParam,
    #[id = "lfo3_rate"]
    pub lfo3_rate: FloatParam,
    #[id = "lfo3_shape"]
    pub lfo3_shape: FloatParam,
    #[id = "lfo4_rate"]
    pub lfo4_rate: FloatParam,
    #[id = "lfo4_shape"]
    pub lfo4_shape: FloatParam,
    #[id = "voice_mode"]
    pub voice_mode: FloatParam,
    #[id = "unison_voices"]
    pub unison_voices: FloatParam,
    #[id = "unison_detune"]
    pub unison_detune: FloatParam,
    #[id = "unison_spread"]
    pub unison_spread: FloatParam,
    #[id = "animate1"]
    pub animate1: FloatParam,
    #[id = "animate2"]
    pub animate2: FloatParam,
    #[id = "chorus_type"]
    pub chorus_type: FloatParam,
    #[id = "reverb_type"]
    pub reverb_type: FloatParam,
    #[id = "reverb_damp"]
    pub reverb_damp: FloatParam,
    #[id = "reverb_mod"]
    pub reverb_mod: FloatParam,
    #[id = "delay_ratio"]
    pub delay_ratio: FloatParam,
    #[id = "oversample"]
    pub oversample: FloatParam,
}

impl Default for PeakParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(PANEL_W as u32, PANEL_H as u32),
            firmware: Arc::new(Mutex::new(None)),
            mod_matrix: Arc::new(Mutex::new([ModSlot::default(); MOD_SLOTS])),
            osc1_level: make_param(P::Osc1Level),
            osc1_shape: make_param(P::Osc1Shape),
            osc1_tune: make_param(P::Osc1Tune),
            osc1_fine: make_param(P::Osc1Fine),
            osc2_level: make_param(P::Osc2Level),
            osc2_shape: make_param(P::Osc2Shape),
            osc2_tune: make_param(P::Osc2Tune),
            osc2_fine: make_param(P::Osc2Fine),
            osc3_level: make_param(P::Osc3Level),
            osc3_shape: make_param(P::Osc3Shape),
            osc3_tune: make_param(P::Osc3Tune),
            osc3_fine: make_param(P::Osc3Fine),
            noise_level: make_param(P::NoiseLevel),
            ring_level: make_param(P::RingLevel),
            cutoff: make_param(P::Cutoff),
            reso: make_param(P::Reso),
            drive: make_param(P::Drive),
            filter_env: make_param(P::FilterEnvAmt),
            keytrack: make_param(P::Keytrack),
            filter_type: make_param(P::FilterType),
            amp_attack: make_param(P::AmpAttack),
            amp_decay: make_param(P::AmpDecay),
            amp_sustain: make_param(P::AmpSustain),
            amp_release: make_param(P::AmpRelease),
            filter_attack: make_param(P::FilterAttack),
            filter_decay: make_param(P::FilterDecay),
            filter_sustain: make_param(P::FilterSustain),
            filter_release: make_param(P::FilterRelease),
            lfo1_rate: make_param(P::Lfo1Rate),
            lfo1_shape: make_param(P::Lfo1Shape),
            lfo1_depth: make_param(P::Lfo1Depth),
            lfo1_dest: make_param(P::Lfo1Dest),
            lfo2_rate: make_param(P::Lfo2Rate),
            lfo2_shape: make_param(P::Lfo2Shape),
            lfo2_depth: make_param(P::Lfo2Depth),
            lfo2_dest: make_param(P::Lfo2Dest),
            dist: make_param(P::Dist),
            chorus: make_param(P::Chorus),
            delay_time: make_param(P::DelayTime),
            delay_fb: make_param(P::DelayFeedback),
            delay_mix: make_param(P::DelayMix),
            reverb_size: make_param(P::ReverbSize),
            reverb_mix: make_param(P::ReverbMix),
            glide: make_param(P::Glide),
            polyphony: make_param(P::Polyphony),
            bend_range: make_param(P::BendRange),
            volume: make_param(P::Volume),
            osc1_shape_amt: make_param(P::Osc1ShapeAmt),
            osc2_shape_amt: make_param(P::Osc2ShapeAmt),
            osc3_shape_amt: make_param(P::Osc3ShapeAmt),
            osc3_filter_mod: make_param(P::Osc3FilterMod),
            amp_hold: make_param(P::AmpHold),
            filter_hold: make_param(P::FilterHold),
            lfo1_fade: make_param(P::Lfo1Fade),
            lfo2_fade: make_param(P::Lfo2Fade),
            fm12: make_param(P::Fm12),
            fm23: make_param(P::Fm23),
            drift: make_param(P::Drift),
            diverge: make_param(P::Diverge),
            noise_tone: make_param(P::NoiseTone),
            osc1_vsync: make_param(P::Osc1Vsync),
            osc2_vsync: make_param(P::Osc2Vsync),
            osc3_vsync: make_param(P::Osc3Vsync),
            osc1_saw_density: make_param(P::Osc1SawDensity),
            osc2_saw_density: make_param(P::Osc2SawDensity),
            osc3_saw_density: make_param(P::Osc3SawDensity),
            saw_density_detune: make_param(P::SawDensityDetune),
            fm31: make_param(P::Fm31),
            post_filter_dist: make_param(P::PostFilterDist),
            mod_env2_attack: make_param(P::ModEnv2Attack),
            mod_env2_hold: make_param(P::ModEnv2Hold),
            mod_env2_decay: make_param(P::ModEnv2Decay),
            mod_env2_sustain: make_param(P::ModEnv2Sustain),
            mod_env2_release: make_param(P::ModEnv2Release),
            amp_vel_sens: make_param(P::AmpVelSens),
            filter_vel_sens: make_param(P::FilterVelSens),
            lfo3_rate: make_param(P::Lfo3Rate),
            lfo3_shape: make_param(P::Lfo3Shape),
            lfo4_rate: make_param(P::Lfo4Rate),
            lfo4_shape: make_param(P::Lfo4Shape),
            voice_mode: make_param(P::VoiceMode),
            unison_voices: make_param(P::UnisonVoices),
            unison_detune: make_param(P::UnisonDetune),
            unison_spread: make_param(P::UnisonSpread),
            animate1: make_param(P::Animate1),
            animate2: make_param(P::Animate2),
            chorus_type: make_param(P::ChorusType),
            reverb_type: make_param(P::ReverbType),
            reverb_damp: make_param(P::ReverbDamp),
            reverb_mod: make_param(P::ReverbMod),
            delay_ratio: make_param(P::DelayRatio),
            oversample: make_param(P::Oversample),
        }
    }
}

impl PeakParams {
    pub fn float(&self, p: P) -> &FloatParam {
        match p {
            P::Osc1Level => &self.osc1_level,
            P::Osc1Shape => &self.osc1_shape,
            P::Osc1Tune => &self.osc1_tune,
            P::Osc1Fine => &self.osc1_fine,
            P::Osc2Level => &self.osc2_level,
            P::Osc2Shape => &self.osc2_shape,
            P::Osc2Tune => &self.osc2_tune,
            P::Osc2Fine => &self.osc2_fine,
            P::Osc3Level => &self.osc3_level,
            P::Osc3Shape => &self.osc3_shape,
            P::Osc3Tune => &self.osc3_tune,
            P::Osc3Fine => &self.osc3_fine,
            P::NoiseLevel => &self.noise_level,
            P::RingLevel => &self.ring_level,
            P::Cutoff => &self.cutoff,
            P::Reso => &self.reso,
            P::Drive => &self.drive,
            P::FilterEnvAmt => &self.filter_env,
            P::Keytrack => &self.keytrack,
            P::FilterType => &self.filter_type,
            P::AmpAttack => &self.amp_attack,
            P::AmpDecay => &self.amp_decay,
            P::AmpSustain => &self.amp_sustain,
            P::AmpRelease => &self.amp_release,
            P::FilterAttack => &self.filter_attack,
            P::FilterDecay => &self.filter_decay,
            P::FilterSustain => &self.filter_sustain,
            P::FilterRelease => &self.filter_release,
            P::Lfo1Rate => &self.lfo1_rate,
            P::Lfo1Shape => &self.lfo1_shape,
            P::Lfo1Depth => &self.lfo1_depth,
            P::Lfo1Dest => &self.lfo1_dest,
            P::Lfo2Rate => &self.lfo2_rate,
            P::Lfo2Shape => &self.lfo2_shape,
            P::Lfo2Depth => &self.lfo2_depth,
            P::Lfo2Dest => &self.lfo2_dest,
            P::Dist => &self.dist,
            P::Chorus => &self.chorus,
            P::DelayTime => &self.delay_time,
            P::DelayFeedback => &self.delay_fb,
            P::DelayMix => &self.delay_mix,
            P::ReverbSize => &self.reverb_size,
            P::ReverbMix => &self.reverb_mix,
            P::Glide => &self.glide,
            P::Polyphony => &self.polyphony,
            P::BendRange => &self.bend_range,
            P::Volume => &self.volume,
            P::Osc1ShapeAmt => &self.osc1_shape_amt,
            P::Osc2ShapeAmt => &self.osc2_shape_amt,
            P::Osc3ShapeAmt => &self.osc3_shape_amt,
            P::Osc3FilterMod => &self.osc3_filter_mod,
            P::AmpHold => &self.amp_hold,
            P::FilterHold => &self.filter_hold,
            P::Lfo1Fade => &self.lfo1_fade,
            P::Lfo2Fade => &self.lfo2_fade,
            P::Fm12 => &self.fm12,
            P::Fm23 => &self.fm23,
            P::Drift => &self.drift,
            P::Diverge => &self.diverge,
            P::NoiseTone => &self.noise_tone,
            P::Osc1Vsync => &self.osc1_vsync,
            P::Osc2Vsync => &self.osc2_vsync,
            P::Osc3Vsync => &self.osc3_vsync,
            P::Osc1SawDensity => &self.osc1_saw_density,
            P::Osc2SawDensity => &self.osc2_saw_density,
            P::Osc3SawDensity => &self.osc3_saw_density,
            P::SawDensityDetune => &self.saw_density_detune,
            P::Fm31 => &self.fm31,
            P::PostFilterDist => &self.post_filter_dist,
            P::ModEnv2Attack => &self.mod_env2_attack,
            P::ModEnv2Hold => &self.mod_env2_hold,
            P::ModEnv2Decay => &self.mod_env2_decay,
            P::ModEnv2Sustain => &self.mod_env2_sustain,
            P::ModEnv2Release => &self.mod_env2_release,
            P::AmpVelSens => &self.amp_vel_sens,
            P::FilterVelSens => &self.filter_vel_sens,
            P::Lfo3Rate => &self.lfo3_rate,
            P::Lfo3Shape => &self.lfo3_shape,
            P::Lfo4Rate => &self.lfo4_rate,
            P::Lfo4Shape => &self.lfo4_shape,
            P::VoiceMode => &self.voice_mode,
            P::UnisonVoices => &self.unison_voices,
            P::UnisonDetune => &self.unison_detune,
            P::UnisonSpread => &self.unison_spread,
            P::Animate1 => &self.animate1,
            P::Animate2 => &self.animate2,
            P::ChorusType => &self.chorus_type,
            P::ReverbType => &self.reverb_type,
            P::ReverbDamp => &self.reverb_damp,
            P::ReverbMod => &self.reverb_mod,
            P::DelayRatio => &self.delay_ratio,
            P::Oversample => &self.oversample,
        }
    }

    /// Copy the host's values into an existing patch. Allocation-free, so the
    /// audio thread can call it every block.
    pub fn write_into(&self, patch: &mut peak_core::Patch) {
        for p in P::ALL {
            patch.set(p, self.float(p).value());
        }
        if let Ok(guard) = self.mod_matrix.try_lock() {
            patch.mod_matrix = *guard;
        }
    }

    /// Snapshot the host's parameter values into a plain patch for the engine.
    #[allow(dead_code)]
    pub fn to_patch(&self) -> peak_core::Patch {
        let mut patch = peak_core::Patch::default();
        self.write_into(&mut patch);
        patch
    }
}

/// Logarithmic controls use a skewed range so the knob's midpoint is the
/// geometric mean instead of the arithmetic one.
fn log_factor(spec: ParamSpec) -> f32 {
    let mid = (spec.min.max(1e-4) * spec.max).sqrt();
    let y = ((mid - spec.min) / (spec.max - spec.min)).clamp(1e-4, 0.9999);
    0.5f32.log(y).clamp(0.1, 20.0)
}

fn unit_suffix(unit: Unit) -> &'static str {
    match unit {
        Unit::Hz | Unit::Rate => " Hz",
        Unit::Ms => " ms",
        Unit::Percent => "%",
        Unit::Semitones => " st",
        Unit::Cents => " ct",
        Unit::Db => " dB",
        Unit::Index | Unit::Choice(_) => "",
    }
}

fn param_name(p: P) -> String {
    let spec = p.spec();
    let prefix = match spec.id {
        id if id.starts_with("osc1_") => "OSC 1",
        id if id.starts_with("osc2_") => "OSC 2",
        id if id.starts_with("osc3_") => "OSC 3",
        "noise_level" | "ring_level" | "noise_tone" => "MIXER",
        "cutoff" | "reso" | "drive" | "post_filter_dist" | "filter_env" | "keytrack"
        | "filter_type" => "FILTER",
        id if id.starts_with("amp_") => "AMP ENV",
        "filter_attack" | "filter_decay" | "filter_sustain" | "filter_release" | "filter_hold"
        | "filter_vel_sens" => "FILTER ENV",
        id if id.starts_with("mod_env2_") => "MOD ENV 2",
        id if id.starts_with("lfo1_") => "LFO 1",
        id if id.starts_with("lfo2_") => "LFO 2",
        id if id.starts_with("lfo3_") => "LFO 3",
        id if id.starts_with("lfo4_") => "LFO 4",
        id if id.starts_with("delay_") => "DELAY",
        id if id.starts_with("reverb_") => "REVERB",
        "dist" | "chorus" | "chorus_type" => "FX",
        "glide" | "polyphony" | "bend_range" | "drift" | "diverge" | "voice_mode"
        | "unison_voices" | "unison_detune" | "unison_spread" | "animate1" | "animate2"
        | "oversample" => "VOICE",
        "fm12" | "fm23" | "fm31" | "saw_density_detune" => "OSC",
        _ => "MASTER",
    };
    format!("{prefix} {}", spec.label)
}

fn make_param(p: P) -> FloatParam {
    let spec = p.spec();
    let range = if matches!(spec.unit, Unit::Choice(_)) || spec.unit == Unit::Index {
        FloatRange::Linear {
            min: spec.min,
            max: spec.max,
        }
    } else if spec.log {
        FloatRange::Skewed {
            min: spec.min,
            max: spec.max,
            factor: log_factor(spec),
        }
    } else {
        FloatRange::Linear {
            min: spec.min,
            max: spec.max,
        }
    };

    let mut param = FloatParam::new(param_name(p), spec.default, range)
        .with_unit(unit_suffix(spec.unit))
        .with_value_to_string(Arc::new(move |value| format(spec, value)));

    if matches!(spec.unit, Unit::Choice(_)) || spec.unit == Unit::Index {
        param = param.with_step_size(1.0);
    } else if spec.unit != Unit::Ms && spec.unit != Unit::Hz && spec.unit != Unit::Rate {
        // Continuous controls get a short smoother so fast automation cannot
        // zipper the audio; the engine smooths the harshest ones again.
        param = param.with_smoother(SmoothingStyle::Linear(5.0));
    }
    param
}
