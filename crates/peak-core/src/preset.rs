//! Presets.
//!
//! A preset is a named [`Patch`]. The factory bank lives in this file so a
//! fresh install has something to play; user presets are individual JSON files
//! in a per-user directory, next to the plugin rather than inside the project,
//! so saving a patch never touches the repository.
//!
//! Peak's own factory patches are *not* here and cannot be: they ship as a
//! separate bank download from Novation Components, and the firmware `.syx`
//! this engine links contains no patch records at all (see the README).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::params::{ModDest, ModSlot, ModSource, Patch, MOD_SLOTS, P};

/// A factory preset: a name and only the values that differ from the init
/// patch, so adding a parameter later leaves old presets valid.
pub struct Preset {
    pub name: &'static str,
    pub values: &'static [(P, f32)],
}

impl Preset {
    /// Expand this preset into a complete patch.
    pub fn patch(&self) -> Patch {
        let mut patch = Patch::default();
        patch.name = self.name.to_string();
        for (param, value) in self.values {
            patch.set(*param, *value);
        }
        patch
    }
}

impl std::fmt::Debug for Preset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Preset")
            .field("name", &self.name)
            .field("values", &self.values.len())
            .finish()
    }
}

/// The presets that ship with the plugin.
///
/// Voiced against the reference build: these are patches for *this* engine, not
/// transcriptions of the Peak's factory bank.
pub const FACTORY: &[Preset] = &[
    Preset {
        name: "INIT PATCH",
        values: &[],
    },
    Preset {
        name: "PEAK BASS",
        values: &[
            (P::Osc1Level, 0.80),
            (P::Osc1Shape, 2.0),
            (P::Osc1Tune, -12.0),
            (P::Osc2Level, 0.45),
            (P::Osc2Shape, 3.0),
            (P::Osc2Fine, -8.0),
            (P::Cutoff, 520.0),
            (P::Reso, 0.22),
            (P::Drive, 0.42),
            (P::FilterEnvAmt, 0.45),
            (P::FilterType, 1.0),
            (P::AmpAttack, 2.0),
            (P::AmpDecay, 380.0),
            (P::AmpSustain, 0.62),
            (P::AmpRelease, 180.0),
            (P::FilterAttack, 1.0),
            (P::FilterDecay, 260.0),
            (P::FilterSustain, 0.20),
            (P::FilterRelease, 200.0),
            (P::ReverbMix, 0.06),
            (P::Volume, -4.0),
        ],
    },
    Preset {
        name: "WIDE SAW STACK",
        values: &[
            (P::Osc1Level, 0.62),
            (P::Osc1Shape, 2.0),
            (P::Osc2Level, 0.58),
            (P::Osc2Shape, 2.0),
            (P::Osc2Fine, 11.0),
            (P::Osc3Level, 0.54),
            (P::Osc3Shape, 2.0),
            (P::Osc3Tune, -12.0),
            (P::Osc3Fine, -9.0),
            (P::Cutoff, 3_400.0),
            (P::Reso, 0.10),
            (P::Keytrack, 0.55),
            (P::AmpAttack, 180.0),
            (P::AmpDecay, 900.0),
            (P::AmpSustain, 0.80),
            (P::AmpRelease, 700.0),
            (P::FilterEnvAmt, 0.28),
            (P::FilterDecay, 1_200.0),
            (P::FilterSustain, 0.45),
            (P::FilterRelease, 900.0),
            (P::Lfo2Rate, 0.22),
            (P::Lfo2Depth, 0.28),
            (P::Lfo2Dest, 1.0),
            (P::Chorus, 0.34),
            (P::ReverbMix, 0.30),
        ],
    },
    Preset {
        name: "GLASS PAD",
        values: &[
            (P::Osc1Level, 0.48),
            (P::Osc1Shape, 6.0),
            (P::Osc2Level, 0.42),
            (P::Osc2Shape, 8.0),
            (P::Osc2Tune, 7.0),
            (P::Osc3Level, 0.30),
            (P::Osc3Shape, 5.0),
            (P::Osc3Tune, 12.0),
            (P::Osc3Fine, 6.0),
            (P::Cutoff, 5_200.0),
            (P::Keytrack, 0.40),
            (P::AmpAttack, 1_400.0),
            (P::AmpDecay, 2_400.0),
            (P::AmpSustain, 0.75),
            (P::AmpRelease, 2_100.0),
            (P::FilterAttack, 1_800.0),
            (P::FilterSustain, 0.55),
            (P::FilterRelease, 2_400.0),
            (P::Lfo1Rate, 0.18),
            (P::Lfo1Depth, 0.32),
            (P::Lfo1Dest, 1.0),
            (P::Chorus, 0.48),
            (P::DelayMix, 0.22),
            (P::ReverbSize, 0.82),
            (P::ReverbMix, 0.42),
        ],
    },
    Preset {
        name: "FM BELL",
        values: &[
            (P::Osc1Level, 0.55),
            (P::Osc1Shape, 0.0),
            (P::Osc2Level, 0.40),
            (P::Osc2Shape, 0.0),
            (P::Osc2Tune, 19.0),
            (P::Osc3Level, 0.14),
            (P::Osc3Shape, 0.0),
            (P::Osc3Tune, 24.0),
            (P::RingLevel, 0.30),
            (P::Cutoff, 8_000.0),
            (P::AmpAttack, 1.0),
            (P::AmpDecay, 1_600.0),
            (P::AmpSustain, 0.0),
            (P::AmpRelease, 900.0),
            (P::FilterEnvAmt, 0.55),
            (P::FilterDecay, 700.0),
            (P::FilterSustain, 0.0),
            (P::DelayMix, 0.24),
            (P::ReverbMix, 0.34),
        ],
    },
    Preset {
        name: "RING METAL",
        values: &[
            (P::Osc1Level, 0.60),
            (P::Osc1Shape, 3.0),
            (P::Osc2Level, 0.52),
            (P::Osc2Shape, 3.0),
            (P::Osc2Tune, 7.0),
            (P::Osc2Fine, 34.0),
            (P::RingLevel, 0.62),
            (P::Cutoff, 1_900.0),
            (P::Reso, 0.34),
            (P::Drive, 0.28),
            (P::FilterType, 1.0),
            (P::AmpAttack, 4.0),
            (P::AmpDecay, 800.0),
            (P::AmpSustain, 0.42),
            (P::AmpRelease, 420.0),
            (P::Dist, 0.22),
            (P::DelayMix, 0.20),
            (P::ReverbMix, 0.16),
        ],
    },
    Preset {
        name: "ACID LEAD",
        values: &[
            (P::Osc1Level, 0.78),
            (P::Osc1Shape, 2.0),
            (P::Cutoff, 420.0),
            (P::Reso, 0.68),
            (P::Drive, 0.52),
            (P::FilterEnvAmt, 0.72),
            (P::FilterType, 1.0),
            (P::Keytrack, 0.45),
            (P::Glide, 60.0),
            (P::Polyphony, 1.0),
            (P::AmpAttack, 1.0),
            (P::AmpDecay, 300.0),
            (P::AmpSustain, 0.70),
            (P::AmpRelease, 120.0),
            (P::FilterAttack, 1.0),
            (P::FilterDecay, 220.0),
            (P::FilterSustain, 0.12),
            (P::FilterRelease, 180.0),
            (P::Dist, 0.38),
            (P::DelayMix, 0.18),
        ],
    },
    Preset {
        name: "SUB PLUCK",
        values: &[
            (P::Osc1Level, 0.70),
            (P::Osc1Shape, 0.0),
            (P::Osc1Tune, -12.0),
            (P::Osc2Level, 0.30),
            (P::Osc2Shape, 4.0),
            (P::Cutoff, 900.0),
            (P::Reso, 0.18),
            (P::FilterEnvAmt, 0.60),
            (P::AmpAttack, 1.0),
            (P::AmpDecay, 240.0),
            (P::AmpSustain, 0.0),
            (P::AmpRelease, 160.0),
            (P::FilterDecay, 180.0),
            (P::FilterSustain, 0.0),
            (P::Chorus, 0.0),
            (P::Volume, -3.0),
        ],
    },
    Preset {
        name: "NOISE SWEEP",
        values: &[
            (P::Osc1Level, 0.22),
            (P::Osc1Shape, 2.0),
            (P::NoiseLevel, 0.55),
            (P::Cutoff, 1_200.0),
            (P::Reso, 0.42),
            (P::FilterEnvAmt, -0.85),
            (P::FilterType, 2.0),
            (P::AmpAttack, 2_200.0),
            (P::AmpSustain, 0.85),
            (P::AmpRelease, 1_600.0),
            (P::FilterAttack, 2_400.0),
            (P::FilterSustain, 0.10),
            (P::FilterRelease, 1_800.0),
            (P::Lfo1Rate, 4.60),
            (P::Lfo1Depth, 0.18),
            (P::Lfo1Dest, 2.0),
            (P::ReverbMix, 0.45),
        ],
    },
    Preset {
        name: "WARM CHORDS",
        values: &[
            (P::Osc1Level, 0.50),
            (P::Osc1Shape, 7.0),
            (P::Osc2Level, 0.44),
            (P::Osc2Shape, 3.0),
            (P::Osc2Fine, 6.0),
            (P::Osc3Level, 0.26),
            (P::Osc3Shape, 0.0),
            (P::Osc3Tune, -12.0),
            (P::Cutoff, 2_600.0),
            (P::Reso, 0.14),
            (P::Keytrack, 0.35),
            (P::AmpAttack, 420.0),
            (P::AmpDecay, 1_400.0),
            (P::AmpSustain, 0.78),
            (P::AmpRelease, 1_100.0),
            (P::Chorus, 0.52),
            (P::ReverbSize, 0.68),
            (P::ReverbMix, 0.28),
            (P::Polyphony, 16.0),
        ],
    },
    Preset {
        name: "TAPE KEYS",
        values: &[
            (P::Osc1Level, 0.52),
            (P::Osc1Shape, 1.0),
            (P::Osc2Level, 0.40),
            (P::Osc2Shape, 2.0),
            (P::Osc2Fine, -5.0),
            (P::Cutoff, 3_200.0),
            (P::Keytrack, 0.50),
            (P::AmpAttack, 6.0),
            (P::AmpDecay, 900.0),
            (P::AmpSustain, 0.48),
            (P::AmpRelease, 520.0),
            (P::Drive, 0.24),
            (P::Chorus, 0.28),
            (P::ReverbMix, 0.20),
        ],
    },
    Preset {
        name: "HOLLOW FIFTHS",
        values: &[
            (P::Osc1Level, 0.52),
            (P::Osc1Shape, 5.0),
            (P::Osc2Level, 0.44),
            (P::Osc2Shape, 5.0),
            (P::Osc2Tune, 7.0),
            (P::Osc3Level, 0.30),
            (P::Osc3Shape, 2.0),
            (P::Osc3Tune, 12.0),
            (P::Cutoff, 2_100.0),
            (P::Reso, 0.26),
            (P::AmpAttack, 640.0),
            (P::AmpDecay, 1_800.0),
            (P::AmpSustain, 0.70),
            (P::AmpRelease, 1_500.0),
            (P::Lfo2Rate, 0.12),
            (P::Lfo2Depth, 0.20),
            (P::Lfo2Dest, 0.0),
            (P::ReverbSize, 0.74),
            (P::ReverbMix, 0.36),
        ],
    },
    Preset {
        name: "NEON SAW",
        values: &[
            (P::Osc1Level, 0.62),
            (P::Osc1Shape, 2.0),
            (P::Osc1ShapeAmt, 0.55),
            (P::Osc2Level, 0.58),
            (P::Osc2Shape, 2.0),
            (P::Osc2ShapeAmt, -0.35),
            (P::Osc2Fine, 11.0),
            (P::Osc3Level, 0.50),
            (P::Osc3Shape, 2.0),
            (P::Osc3Tune, -12.0),
            (P::Osc3Fine, -9.0),
            (P::Cutoff, 4_200.0),
            (P::Reso, 0.16),
            (P::Drive, 0.22),
            (P::Keytrack, 0.70),
            (P::Drift, 0.22),
            (P::Diverge, 0.18),
            (P::AmpAttack, 120.0),
            (P::AmpDecay, 1_100.0),
            (P::AmpSustain, 0.82),
            (P::AmpRelease, 900.0),
            (P::Lfo1Rate, 0.16),
            (P::Lfo1Depth, 0.22),
            (P::Lfo1Dest, 1.0),
            (P::Chorus, 0.30),
            (P::ReverbMix, 0.24),
        ],
    },
    Preset {
        name: "FM GLASS",
        values: &[
            (P::Osc1Level, 0.48),
            (P::Osc1Shape, 0.0),
            (P::Osc2Level, 0.18),
            (P::Osc2Shape, 0.0),
            (P::Osc2Tune, 7.0),
            (P::Fm12, 0.46),
            (P::Osc3Level, 0.10),
            (P::Osc3Shape, 0.0),
            (P::Osc3Tune, 19.0),
            (P::Fm23, 0.30),
            (P::Cutoff, 9_500.0),
            (P::FilterType, 0.0),
            (P::AmpAttack, 2.0),
            (P::AmpDecay, 1_800.0),
            (P::AmpSustain, 0.18),
            (P::AmpRelease, 1_400.0),
            (P::FilterEnvAmt, 0.42),
            (P::FilterDecay, 900.0),
            (P::FilterSustain, 0.08),
            (P::DelayMix, 0.30),
            (P::DelayFeedback, 0.42),
            (P::ReverbSize, 0.86),
            (P::ReverbMix, 0.38),
        ],
    },
    Preset {
        name: "PULSE WIDTH",
        values: &[
            (P::Osc1Level, 0.70),
            (P::Osc1Shape, 4.0),
            (P::Osc1ShapeAmt, 0.35),
            (P::Osc2Level, 0.42),
            (P::Osc2Shape, 4.0),
            (P::Osc2ShapeAmt, -0.30),
            (P::Osc2Fine, 6.0),
            (P::Cutoff, 3_800.0),
            (P::Reso, 0.20),
            (P::Keytrack, 0.55),
            (P::AmpAttack, 8.0),
            (P::AmpDecay, 700.0),
            (P::AmpSustain, 0.74),
            (P::AmpRelease, 420.0),
            (P::Lfo1Rate, 0.42),
            (P::Lfo1Shape, 1.0),
            (P::Lfo1Depth, 0.55),
            (P::Lfo1Dest, 2.0),
            (P::Chorus, 0.24),
            (P::ReverbMix, 0.14),
        ],
    },
    Preset {
        name: "BANDPASS SCREAM",
        values: &[
            (P::Osc1Level, 0.55),
            (P::Osc1Shape, 2.0),
            (P::Osc1ShapeAmt, 0.72),
            (P::Osc2Level, 0.40),
            (P::Osc2Shape, 2.0),
            (P::Osc2Fine, -13.0),
            (P::Osc3Level, 0.30),
            (P::Osc3Shape, 6.0),
            (P::Osc3Tune, -12.0),
            (P::Cutoff, 1_100.0),
            (P::Reso, 0.74),
            (P::Drive, 0.58),
            (P::FilterType, 4.0),
            (P::FilterEnvAmt, 0.62),
            (P::Osc3FilterMod, 0.28),
            (P::AmpAttack, 2.0),
            (P::AmpDecay, 500.0),
            (P::AmpSustain, 0.55),
            (P::AmpRelease, 260.0),
            (P::FilterAttack, 1.0),
            (P::FilterDecay, 320.0),
            (P::FilterSustain, 0.10),
            (P::Dist, 0.34),
            (P::DelayMix, 0.24),
            (P::ReverbMix, 0.18),
        ],
    },
    Preset {
        name: "S&H VOID",
        values: &[
            (P::Osc1Level, 0.44),
            (P::Osc1Shape, 6.0),
            (P::Osc1ShapeAmt, -0.45),
            (P::Osc2Level, 0.32),
            (P::Osc2Shape, 7.0),
            (P::Osc2Tune, 7.0),
            (P::Cutoff, 2_400.0),
            (P::Reso, 0.38),
            (P::FilterType, 0.0),
            (P::AmpAttack, 900.0),
            (P::AmpDecay, 2_600.0),
            (P::AmpSustain, 0.66),
            (P::AmpRelease, 2_400.0),
            (P::Lfo1Rate, 3.20),
            (P::Lfo1Shape, 4.0),
            (P::Lfo1Depth, 0.62),
            (P::Lfo1Dest, 1.0),
            (P::Lfo2Rate, 0.11),
            (P::Lfo2Depth, 0.20),
            (P::Lfo2Dest, 2.0),
            (P::Chorus, 0.36),
            (P::DelayMix, 0.28),
            (P::DelayFeedback, 0.48),
            (P::ReverbSize, 0.92),
            (P::ReverbMix, 0.46),
        ],
    },
    Preset {
        name: "HOLD ORGAN",
        values: &[
            (P::Osc1Level, 0.52),
            (P::Osc1Shape, 6.0),
            (P::Osc1ShapeAmt, 0.10),
            (P::Osc2Level, 0.38),
            (P::Osc2Shape, 0.0),
            (P::Osc2Tune, 12.0),
            (P::Osc3Level, 0.30),
            (P::Osc3Shape, 6.0),
            (P::Osc3Tune, 19.0),
            (P::Cutoff, 6_200.0),
            (P::Keytrack, 0.80),
            (P::AmpAttack, 30.0),
            (P::AmpHold, 500.0),
            (P::AmpDecay, 1_200.0),
            (P::AmpSustain, 0.62),
            (P::AmpRelease, 1_600.0),
            (P::FilterAttack, 20.0),
            (P::FilterHold, 350.0),
            (P::FilterDecay, 1_400.0),
            (P::FilterSustain, 0.40),
            (P::FilterRelease, 1_200.0),
            (P::Chorus, 0.34),
            (P::ReverbSize, 0.70),
            (P::ReverbMix, 0.26),
        ],
    },
    Preset {
        name: "DRIFT KEYS",
        values: &[
            (P::Osc1Level, 0.54),
            (P::Osc1Shape, 2.0),
            (P::Osc1ShapeAmt, -0.25),
            (P::Osc2Level, 0.46),
            (P::Osc2Shape, 2.0),
            (P::Osc2Fine, 8.0),
            (P::Osc3Level, 0.30),
            (P::Osc3Shape, 1.0),
            (P::Osc3Tune, -12.0),
            (P::Drift, 0.55),
            (P::Diverge, 0.42),
            (P::Cutoff, 3_600.0),
            (P::Reso, 0.18),
            (P::Keytrack, 0.65),
            (P::AmpAttack, 40.0),
            (P::AmpDecay, 1_600.0),
            (P::AmpSustain, 0.72),
            (P::AmpRelease, 1_200.0),
            (P::Chorus, 0.42),
            (P::ReverbSize, 0.64),
            (P::ReverbMix, 0.24),
        ],
    },
    Preset {
        name: "CS-80 BRASS V1.2",
        values: &[
            (P::Osc1Level, 0.82),
            (P::Osc1Shape, 2.0),
            (P::Osc1SawDensity, 0.55),
            (P::SawDensityDetune, 0.38),
            (P::Osc2Level, 0.78),
            (P::Osc2Shape, 2.0),
            (P::Osc2SawDensity, 0.45),
            (P::Osc2Fine, 11.0),
            (P::Osc3Level, 0.55),
            (P::Osc3Shape, 3.0),
            (P::Osc3ShapeAmt, 0.22),
            (P::Osc3Tune, -12.0),
            (P::Osc3Fine, -7.0),
            (P::FilterType, 1.0),
            (P::Cutoff, 520.0),
            (P::Reso, 0.28),
            (P::Drive, 0.26),
            (P::PostFilterDist, 0.18),
            (P::FilterEnvAmt, 0.56),
            (P::Keytrack, 0.65),
            (P::AmpAttack, 65.0),
            (P::AmpDecay, 1_200.0),
            (P::AmpSustain, 0.85),
            (P::AmpRelease, 850.0),
            (P::FilterAttack, 175.0),
            (P::FilterDecay, 1_400.0),
            (P::FilterSustain, 0.35),
            (P::FilterRelease, 950.0),
            (P::Lfo1Rate, 5.1),
            (P::Lfo1Depth, 0.035),
            (P::Lfo1Dest, 0.0),
            (P::Lfo1Fade, 420.0),
            (P::UnisonVoices, 2.0),
            (P::UnisonDetune, 0.18),
            (P::UnisonSpread, 0.55),
            (P::Drift, 0.42),
            (P::Diverge, 0.32),
            (P::Chorus, 0.42),
            (P::ChorusType, 2.0),
            (P::DelayMix, 0.30),
            (P::DelayTime, 380.0),
            (P::DelayFeedback, 0.46),
            (P::DelayRatio, 1.0),
            (P::ReverbMix, 0.50),
            (P::ReverbSize, 0.88),
            (P::ReverbType, 2.0),
            (P::ReverbDamp, 0.38),
            (P::ReverbMod, 0.52),
            (P::Volume, 0.0),
        ],
    },
    Preset {
        name: "OXFORD VSYNC LEAD",
        values: &[
            (P::Osc1Level, 0.85),
            (P::Osc1Shape, 2.0),
            (P::Osc1Vsync, 0.42),
            (P::Osc2Level, 0.62),
            (P::Osc2Shape, 25.0), // GLASSSAW
            (P::Osc2Tune, 12.0),
            (P::Osc2Fine, 8.0),
            (P::Fm12, 0.18),
            (P::FilterType, 1.0),
            (P::Cutoff, 1_250.0),
            (P::Reso, 0.38),
            (P::Drive, 0.42),
            (P::PostFilterDist, 0.35),
            (P::FilterEnvAmt, 0.52),
            (P::Keytrack, 0.70),
            (P::AmpAttack, 3.0),
            (P::AmpDecay, 480.0),
            (P::AmpSustain, 0.78),
            (P::AmpRelease, 320.0),
            (P::FilterAttack, 8.0),
            (P::FilterDecay, 420.0),
            (P::FilterSustain, 0.25),
            (P::VoiceMode, 3.0), // MONO LG
            (P::Glide, 45.0),
            (P::Dist, 0.22),
            (P::Chorus, 0.28),
            (P::DelayMix, 0.26),
            (P::DelayTime, 310.0),
            (P::DelayFeedback, 0.42),
            (P::DelayRatio, 3.0), // 1/2 ping-pong
            (P::ReverbMix, 0.28),
            (P::ReverbSize, 0.72),
            (P::Volume, -1.0),
        ],
    },
];

pub const TNT_MOD_KEE_NOISE_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnT ModKeeNoise.syx");
pub const TNT_DIST_CAREFULL_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnTDistCareFULL.syx");
pub const TNT_DISTIL_LEAD_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnTDistilLead.syx");
pub const TNT_DISTOPADKEY_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnTDistopadkey.syx");
pub const TNT_KEY_SYNTHT_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnTKeySyntht.syx");
pub const TNT_LEADER_X_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnTLeaderX.syx");
pub const TNT_SADTOUCH_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnTSadtouch.syx");
pub const TNT_SQRD_TOUCH_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnTSqrdTouch.syx");
pub const TNT_SQUARED_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnTSquared.syx");
pub const TNT_SYNC_PAD_KRUNCH_SYX: &[u8] =
    include_bytes!("../../../PeakDist03/TnTSyncPadKrunch.syx");
pub const TNT_SYNCD_PAD_SYX: &[u8] = include_bytes!("../../../PeakDist03/TnTSyncdPad.syx");

pub const PEAK_DIST_03_SYX_ALL: &[&[u8]] = &[
    TNT_MOD_KEE_NOISE_SYX,
    TNT_DIST_CAREFULL_SYX,
    TNT_DISTIL_LEAD_SYX,
    TNT_DISTOPADKEY_SYX,
    TNT_KEY_SYNTHT_SYX,
    TNT_LEADER_X_SYX,
    TNT_SADTOUCH_SYX,
    TNT_SQRD_TOUCH_SYX,
    TNT_SQUARED_SYX,
    TNT_SYNC_PAD_KRUNCH_SYX,
    TNT_SYNCD_PAD_SYX,
];

/// Parse a Novation Peak single patch SysEx dump (527 bytes) into a named [`Patch`].
///
/// Byte offsets follow the Novation Peak/Summit Single Patch SysEx layout
/// (starting at payload byte `0x00` = `data[16]` after the 16-byte SysEx header).
pub fn parse_syx_patch(data: &[u8]) -> Result<(String, Patch), String> {
    if data.len() < 527 {
        return Err(format!(
            "SysEx message too short: expected 527 bytes, got {}",
            data.len()
        ));
    }
    if data[0] != 0xF0 || data[526] != 0xF7 {
        return Err("Invalid SysEx frame: missing SOX (0xF0) or EOX (0xF7)".to_string());
    }
    if data[1] != 0x00 || data[2] != 0x20 || data[3] != 0x29 {
        return Err("Not a Novation SysEx dump (manufacturer id mismatch)".to_string());
    }
    if data[4] != 0x01 || data[5] != 0x10 {
        return Err(format!(
            "Unsupported SysEx payload: product 0x{:02X}, cmd 0x{:02X}",
            data[4], data[5]
        ));
    }

    const BASE: usize = 16;
    let raw_name = &data[BASE..BASE + 16];
    let name_str = String::from_utf8_lossy(raw_name).trim().to_string();
    let name = if name_str.is_empty() {
        "UNTITLED".to_string()
    } else {
        name_str
    };

    let mut patch = Patch::default();
    patch.name = name.clone();

    let u7 = |off: usize| -> u8 { data.get(BASE + off).copied().unwrap_or(0) & 0x7F };
    // Peak encodes 8-bit parameters across two 7-bit SysEx bytes:
    // high 7 bits in `off`, LSB in bit 6 (0x40) of `off + 1`.
    let u8_split = |off: usize| -> f32 {
        let hi = u7(off) as u16;
        let lo = ((u7(off + 1) >> 6) & 1) as u16;
        ((hi << 1) | lo) as f32
    };
    let norm7 = |off: usize| -> f32 { (u7(off) as f32 / 127.0).clamp(0.0, 1.0) };
    let norm8 = |off: usize| -> f32 { (u8_split(off) / 255.0).clamp(0.0, 1.0) };
    let bip7 = |off: usize| -> f32 { ((u7(off) as f32 - 64.0) / 64.0).clamp(-1.0, 1.0) };
    let bip8 = |off: usize| -> f32 { ((u8_split(off) - 128.0) / 128.0).clamp(-1.0, 1.0) };
    let log_u7 =
        |off: usize, min_v: f32, max_v: f32| -> f32 { min_v * (max_v / min_v).powf(norm7(off)) };
    let log_u8 =
        |off: usize, min_v: f32, max_v: f32| -> f32 { min_v * (max_v / min_v).powf(norm8(off)) };
    let env_ms = |off: usize, max_ms: f32| -> f32 { 1.0 + (max_ms - 1.0) * norm7(off).powf(3.8) };

    // Map Peak's Wave (0..=4) + Wave More (0x04..=0x49) onto our 64-table bank.
    let map_wave = |wave_off: usize, more_off: usize| -> f32 {
        match u7(wave_off) {
            0 => 0.0, // Sine
            1 => 1.0, // Triangle
            2 => 2.0, // Saw
            3 => 3.0, // Square / Pulse
            _ => {
                let more = u7(more_off) as usize;
                if more >= 0x40 {
                    // User wavetable 0x40..=0x49 -> USER A..D (60..=63)
                    (60 + (more - 0x40) % 4) as f32
                } else {
                    // Peak wavetables 0x04..=0x3F (60 tables) -> indices 4..=59
                    (4 + more.saturating_sub(4) % 56) as f32
                }
            }
        }
    };

    // Voice & common oscillator settings (0x20..0x2D)
    let voice_mode = match u7(0x20) {
        0 | 2 => 2.0, // Mono / Mono 2
        1 => 3.0,     // Mono LG
        4 => 1.0,     // Poly 2
        _ => 0.0,     // Poly
    };
    patch.set(P::VoiceMode, voice_mode);
    let unison_voices = match u7(0x21) {
        0 => 1.0,
        1 => 2.0,
        2 => 3.0,
        3 => 4.0,
        _ => 8.0,
    };
    patch.set(P::UnisonVoices, unison_voices);
    patch.set(P::UnisonDetune, norm7(0x22));
    patch.set(P::UnisonSpread, norm7(0x23));
    if u7(0x27) != 0 {
        patch.set(P::Glide, norm7(0x25).powf(2.2) * 1000.0);
    } else {
        patch.set(P::Glide, 0.0);
    }
    patch.set(P::Diverge, norm7(0x29));
    patch.set(P::Drift, norm7(0x2A));
    patch.set(P::NoiseTone, norm7(0x2B));

    // Oscillators 1..3 (base offsets 0x2E, 0x43, 0x58)
    let osc_offsets: [(usize, P, P, P, P, P, P); 3] = [
        (
            0x2E,
            P::Osc1Shape,
            P::Osc1ShapeAmt,
            P::Osc1Tune,
            P::Osc1Fine,
            P::Osc1Vsync,
            P::Osc1SawDensity,
        ),
        (
            0x43,
            P::Osc2Shape,
            P::Osc2ShapeAmt,
            P::Osc2Tune,
            P::Osc2Fine,
            P::Osc2Vsync,
            P::Osc2SawDensity,
        ),
        (
            0x58,
            P::Osc3Shape,
            P::Osc3ShapeAmt,
            P::Osc3Tune,
            P::Osc3Fine,
            P::Osc3Vsync,
            P::Osc3SawDensity,
        ),
    ];
    let mut saw_detune_acc = 0.0f32;
    for &(off, p_wave, p_shape, p_tune, p_fine, p_vsync, p_dens) in &osc_offsets {
        let range_oct = (u7(off) as f32 - 64.0) * 12.0;
        let coarse_st = ((u8_split(off + 1) - 128.0) * (12.0 / 128.0)).clamp(-12.0, 12.0);
        let fine_ct = (u8_split(off + 3) - 128.0).clamp(-100.0, 100.0);
        patch.set(p_tune, (range_oct + coarse_st).clamp(-24.0, 24.0));
        patch.set(p_fine, fine_ct);
        patch.set(p_wave, map_wave(off + 8, off + 9));
        patch.set(p_shape, bip7(off + 11));
        patch.set(p_vsync, norm7(off + 14));
        patch.set(p_dens, norm7(off + 15));
        saw_detune_acc = saw_detune_acc.max(norm7(off + 16));
    }
    if saw_detune_acc > 0.0 {
        patch.set(P::SawDensityDetune, saw_detune_acc);
    }
    // Osc 1 pitch bend range (0x40: 64 = 0, 76 = +12, default +2)
    let bend_raw = (u7(0x40) as f32 - 64.0).abs();
    if bend_raw > 0.0 {
        patch.set(P::BendRange, bend_raw.clamp(1.0, 24.0));
    }

    // Mixer (0x6D..0x76, 2-byte split 8-bit)
    patch.set(P::Osc1Level, norm8(0x6D));
    patch.set(P::Osc2Level, norm8(0x6F));
    patch.set(P::Osc3Level, norm8(0x71));
    patch.set(P::RingLevel, norm8(0x73));
    patch.set(P::NoiseLevel, norm8(0x75));

    // Filter (0x7B..0x89)
    patch.set(P::Drive, norm7(0x7B));
    patch.set(P::PostFilterDist, norm7(0x7C));
    let slope_24 = u7(0x7D) != 0;
    let ftype = match (u7(0x7E), slope_24) {
        (0, false) => 0.0, // LP 12
        (0, true) => 1.0,  // LP 24
        (1, false) => 2.0, // BP 12
        (1, true) => 4.0,  // BP 24
        (2, false) => 5.0, // HP 12
        _ => 3.0,          // HP 24
    };
    patch.set(P::FilterType, ftype);
    patch.set(P::Keytrack, norm7(0x7F));
    patch.set(P::Reso, norm7(0x80));
    // Peak's 8-bit filter frequency knob opens smoothly across the mid-bass range.
    patch.set(
        P::Cutoff,
        20.0 * (20_000.0 / 20.0f32).powf(norm8(0x81).powf(0.75)),
    );
    let lfo1_to_filt = bip8(0x83);
    if lfo1_to_filt.abs() > 0.01 {
        patch.set(P::Lfo1Dest, 1.0); // Filter
        patch.set(P::Lfo1Depth, lfo1_to_filt.abs());
    }
    patch.set(P::Osc3FilterMod, norm7(0x85));
    patch.set(P::FilterEnvAmt, bip7(0x88));

    // Envelopes: Amp (0x90), Mod 1 (0x99), Mod 2 (0xA1)
    patch.set(P::AmpAttack, env_ms(0x90, 18_000.0));
    patch.set(P::AmpDecay, env_ms(0x91, 22_000.0));
    patch.set(P::AmpSustain, norm7(0x92));
    patch.set(P::AmpRelease, env_ms(0x93, 24_000.0));
    patch.set(P::AmpVelSens, bip7(0x94));
    patch.set(P::AmpHold, norm7(0x96).powf(2.5) * 5_000.0);

    patch.set(P::FilterAttack, env_ms(0x99, 18_000.0));
    patch.set(P::FilterDecay, env_ms(0x9A, 22_000.0));
    patch.set(P::FilterSustain, norm7(0x9B));
    patch.set(P::FilterRelease, env_ms(0x9C, 24_000.0));
    patch.set(P::FilterVelSens, bip7(0x9D));
    patch.set(P::FilterHold, norm7(0x9F).powf(2.5) * 5_000.0);

    patch.set(P::ModEnv2Attack, env_ms(0xA1, 18_000.0));
    patch.set(P::ModEnv2Decay, env_ms(0xA2, 22_000.0));
    patch.set(P::ModEnv2Sustain, norm7(0xA3));
    patch.set(P::ModEnv2Release, env_ms(0xA4, 24_000.0));
    patch.set(P::ModEnv2Hold, norm7(0xA7).powf(2.5) * 5_000.0);

    // LFO 1 (0xA9) & LFO 2 (0xB7): Peak wave 0=Tri,1=Saw,2=Sq,3=S&H -> our 1..=4
    let map_lfo_wave = |code: u8| -> f32 { ((code % 4) + 1) as f32 };
    patch.set(P::Lfo1Rate, log_u8(0xAA, 0.02, 200.0));
    patch.set(P::Lfo1Shape, map_lfo_wave(u7(0xAD)));
    patch.set(P::Lfo1Fade, norm7(0xB0).powf(2.0) * 5_000.0);

    patch.set(P::Lfo2Rate, log_u8(0xB8, 0.02, 200.0));
    patch.set(P::Lfo2Shape, map_lfo_wave(u7(0xBB)));
    patch.set(P::Lfo2Fade, norm7(0xBE).powf(2.0) * 5_000.0);

    // Global LFO 3 (0x15A) & LFO 4 (0x15D)
    patch.set(P::Lfo3Shape, map_lfo_wave(u7(0x15A)));
    patch.set(P::Lfo3Rate, log_u7(0x15B, 0.02, 200.0));
    patch.set(P::Lfo4Shape, map_lfo_wave(u7(0x15D)));
    patch.set(P::Lfo4Rate, log_u7(0x15E, 0.02, 200.0));

    // FX (0xC5..0xEA)
    patch.set(P::Dist, norm7(0xC5));
    patch.set(P::DelayMix, norm7(0xCA));
    patch.set(P::DelayTime, log_u7(0xCB, 20.0, 1_400.0));
    let delay_ratio = match u7(0xCC) {
        0 => 0.0,     // 1/1
        1 | 2 => 1.0, // 4/3, 3/4
        4 => 2.0,     // 2/3
        5 | 6 => 3.0, // 2/1, 1/2
        _ => 4.0,     // 3/2 etc.
    };
    patch.set(P::DelayRatio, delay_ratio);
    patch.set(P::DelayFeedback, (norm7(0xD0) * 0.92).clamp(0.0, 0.95));

    patch.set(P::ReverbMix, norm7(0xD7));
    patch.set(P::ReverbType, (u7(0xD8) % 3) as f32);
    patch.set(
        P::ReverbSize,
        (0.5 * norm7(0xD9) + 0.5 * norm7(0xDC)).clamp(0.0, 1.0),
    );
    patch.set(P::ReverbDamp, norm7(0xDA));
    patch.set(P::ReverbMod, norm7(0xDD));

    patch.set(P::Chorus, norm7(0xE3));
    patch.set(P::ChorusType, (u7(0xE4) % 3) as f32);

    // Animate hold states (0xF7, 0xF8)
    patch.set(P::Animate1, if u7(0xF7) != 0 { 1.0 } else { 0.0 });
    patch.set(P::Animate2, if u7(0xF8) != 0 { 1.0 } else { 0.0 });

    // 16-slot Modulation Matrix (0xFA..0x139)
    for slot_idx in 0..MOD_SLOTS {
        let off = 0xFA + slot_idx * 4;
        let depth = bip7(off + 2);
        if depth.abs() > 1e-4 {
            if let Some(dest) = ModDest::from_syx(u7(off + 3)) {
                patch.set_mod_slot(
                    slot_idx,
                    ModSlot::new(
                        ModSource::from_syx(u7(off)),
                        ModSource::from_syx(u7(off + 1)),
                        depth,
                        dest,
                    ),
                );
            }
        }
    }

    // Manual FM triangle (0x167: 3>1, 0x16B: 1>2, 0x16F: 2>3)
    patch.set(P::Fm31, norm7(0x167));
    patch.set(P::Fm12, norm7(0x16B));
    patch.set(P::Fm23, norm7(0x16F));

    patch.set(P::Volume, 0.0);
    patch.sanitise();

    Ok((name, patch))
}

/// One entry in a [`Bank`]: either a factory preset or a user preset on disk.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub patch: Patch,
    pub factory: bool,
    /// Where the JSON lives, for user presets.
    pub path: Option<PathBuf>,
}

/// The preset list a host shows: the factory bank followed by user presets.
#[derive(Clone, Debug)]
pub struct Bank {
    entries: Vec<Entry>,
    dir: Option<PathBuf>,
}

impl Default for Bank {
    fn default() -> Self {
        Self::new()
    }
}

impl Bank {
    /// Factory presets only, with the default user preset directory.
    pub fn new() -> Self {
        Self::with_dir(preset_dir())
    }

    pub fn with_dir(dir: Option<PathBuf>) -> Self {
        let mut entries: Vec<Entry> = FACTORY
            .iter()
            .map(|preset| Entry {
                name: preset.name.to_string(),
                patch: preset.patch(),
                factory: true,
                path: None,
            })
            .collect();
        for syx in PEAK_DIST_03_SYX_ALL {
            if let Ok((name, patch)) = parse_syx_patch(syx) {
                entries.push(Entry {
                    name,
                    patch,
                    factory: true,
                    path: None,
                });
            }
        }
        if let Some(dir) = &dir {
            entries.extend(read_dir(dir));
        }
        Self { entries, dir }
    }

    /// Import a `.syx` patch message into the user preset bank.
    pub fn import_syx(&mut self, data: &[u8]) -> Result<usize, String> {
        let (name, patch) = parse_syx_patch(data)?;
        self.store(&name, &patch).map_err(|e| e.to_string())
    }

    pub fn names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Entry> {
        self.entries.get(index)
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Replace the user half of the bank with what is on disk now.
    pub fn reload(&mut self) {
        let factory = self
            .entries
            .iter()
            .filter(|e| e.factory)
            .cloned()
            .collect::<Vec<_>>();
        let user = self.dir.as_deref().map(read_dir).unwrap_or_default();
        self.entries = factory;
        self.entries.extend(user);
    }

    /// Write `patch` as a user preset and add it to the list. Returns the index
    /// of the new entry.
    ///
    /// The name is sanitised into a filename and de-duplicated against the
    /// existing entries so storing twice never overwrites a different patch.
    pub fn store(&mut self, name: &str, patch: &Patch) -> io::Result<usize> {
        let dir = self.dir.clone().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "no user preset directory for this platform",
            )
        })?;
        fs::create_dir_all(&dir)?;

        let mut name = name.trim().to_string();
        if name.is_empty() {
            name = "USER PATCH".to_string();
        }
        if name.chars().count() > 24 {
            name = name.chars().take(24).collect();
        }
        let mut candidate = name.clone();
        let mut n = 2;
        while self.entries.iter().any(|e| e.name == candidate) {
            candidate = format!("{name} {n}");
            n += 1;
        }

        let mut stored = patch.clone();
        stored.name = candidate.clone();
        stored.sanitise();

        let path = dir.join(format!("{}.json", file_stem(&candidate)));
        let entry = StoredPreset {
            name: candidate.clone(),
            patch: stored.clone(),
        };
        fs::write(&path, entry.to_json().as_bytes())?;

        self.entries.push(Entry {
            name: candidate,
            patch: stored,
            factory: false,
            path: Some(path),
        });
        Ok(self.entries.len() - 1)
    }
}

/// A user preset on disk.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoredPreset {
    pub name: String,
    pub patch: Patch,
}

impl StoredPreset {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let mut preset: Self = serde_json::from_str(text)?;
        preset.patch.sanitise();
        if preset.name.trim().is_empty() {
            preset.name = "USER PATCH".to_string();
        }
        Ok(preset)
    }
}

fn read_dir(dir: &Path) -> Vec<Entry> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();

    let mut entries = Vec::new();
    for path in files {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        // A corrupt preset must not take the whole bank down.
        let Ok(preset) = StoredPreset::from_json(&text) else {
            continue;
        };
        entries.push(Entry {
            name: preset.name,
            patch: preset.patch,
            factory: false,
            path: Some(path),
        });
    }
    entries
}

/// Where user presets live, following each platform's convention.
pub fn preset_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.map(|h| h.join(".local/share")))
    };
    base.map(|b| b.join("ReplicantPeak").join("presets"))
}

fn file_stem(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if matches!(ch, ' ' | '-' | '_' | '.') && !out.ends_with('_') {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "user_patch".to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_presets_are_valid_and_named() {
        assert!(FACTORY.len() >= 8, "expected a usable factory bank");
        let mut names = Vec::new();
        for preset in FACTORY {
            assert!(!preset.name.trim().is_empty());
            assert!(preset.name.len() <= 24, "{} is too long", preset.name);
            names.push(preset.name);
            let patch = preset.patch();
            assert_eq!(patch.name, preset.name);
            for p in P::ALL {
                let v = patch.get(p);
                assert!(v.is_finite(), "{}: {p:?} is not finite", preset.name);
            }
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), FACTORY.len(), "duplicate factory names");
    }

    #[test]
    fn factory_presets_differ_from_init() {
        // A preset that is byte-identical to the init patch would be a typo.
        let init = Patch::default();
        for preset in FACTORY.iter().filter(|p| p.name != "INIT PATCH") {
            let patch = preset.patch();
            let differs = P::ALL.iter().any(|p| patch.get(*p) != init.get(*p));
            assert!(differs, "{} does not change any parameter", preset.name);
        }
    }

    #[test]
    fn bank_starts_with_the_factory_presets() {
        let bank = Bank::with_dir(None);
        let expected_len = FACTORY.len() + PEAK_DIST_03_SYX_ALL.len();
        assert_eq!(bank.len(), expected_len);
        assert_eq!(bank.names()[0], "INIT PATCH");
        assert!(bank.get(0).is_some_and(|e| e.factory));
        assert!(bank.get(bank.len()).is_none());
    }

    #[test]
    fn syx_presets_parse_correctly() {
        assert_eq!(PEAK_DIST_03_SYX_ALL.len(), 11);
        for syx in PEAK_DIST_03_SYX_ALL {
            let res = parse_syx_patch(syx);
            assert!(res.is_ok(), "Failed to parse syx patch: {:?}", res.err());
            let (name, patch) = res.unwrap();
            assert!(!name.is_empty());
            for p in P::ALL {
                assert!(patch.get(p).is_finite(), "{}: {p:?} is not finite", name);
            }
        }
    }

    #[test]
    fn user_presets_round_trip_through_disk() {
        let dir = std::env::temp_dir().join(format!(
            "replicant-peak-bank-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);

        let base_len = FACTORY.len() + PEAK_DIST_03_SYX_ALL.len();
        let mut bank = Bank::with_dir(Some(dir.clone()));
        let mut patch = Patch::default();
        patch.set(P::Cutoff, 1234.0);
        patch.set(P::Osc2Level, 0.5);

        let index = bank.store("My Sound", &patch).expect("store");
        assert_eq!(bank.len(), base_len + 1);
        assert_eq!(bank.names()[index], "My Sound");
        assert!(!bank.get(index).unwrap().factory);

        // Storing the same name again must not clobber the first one.
        let second = bank.store("My Sound", &patch).expect("store again");
        assert_eq!(bank.names()[second], "My Sound 2");
        assert_eq!(bank.len(), base_len + 2);

        // A fresh bank reads both back with the values intact.
        let reloaded = Bank::with_dir(Some(dir.clone()));
        let entry = reloaded.get(base_len).expect("reloaded entry");
        assert_eq!(entry.name, "My Sound");
        assert!((entry.patch.get(P::Cutoff) - 1234.0).abs() < 1e-3);
        assert!((entry.patch.get(P::Osc2Level) - 0.5).abs() < 1e-6);

        // A corrupt file is skipped instead of failing the whole bank.
        fs::write(dir.join("zz-broken.json"), b"{ not json").unwrap();
        let with_broken = Bank::with_dir(Some(dir.clone()));
        assert_eq!(with_broken.len(), base_len + 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_stem("My Sound"), "my_sound");
        assert_eq!(file_stem("   "), "user_patch");
        // Nothing that could escape the preset directory survives.
        for hostile in ["../etc/passwd", "..\\..\\win.ini", "a/b", "C:\\x"] {
            let stem = file_stem(hostile);
            assert!(!stem.contains('/'), "{hostile} -> {stem}");
            assert!(!stem.contains('\\'), "{hostile} -> {stem}");
            assert!(!stem.contains(':'), "{hostile} -> {stem}");
        }
    }
}
