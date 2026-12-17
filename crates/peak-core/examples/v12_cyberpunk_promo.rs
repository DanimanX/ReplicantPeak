//! ReplicantPeak v1.2.0 — Driving 116 BPM Cyberpunk / Darksynth Promo Track.
//!
//! Renders a 48-second 48 kHz stereo cyberpunk track using `peak_core::dsp::Engine`
//! for all synthesizer voices (driving Reese/midtempo bass, Vsync/FM 16th-note arp,
//! Unison CS-80/darksynth lead, genuine `TnT Sadtouch` .syx pad, and shimmer air pad),
//! backed by punchy synthesized industrial cyberpunk drums and tight sidechain pumping.
//!
//! Emits rich 30 fps telemetry JSON (`cyberpunk_v12_telemetry.json`) capturing exact
//! per-frame parameter sweeps, active voices, kick pulse envelope, OLED display status,
//! and highlighted v1.2.0 feature sections so the video compositor animates the real
//! ReplicantPeak front panel in lockstep with the live DSP audio.

use peak_core::dsp::{Engine, Event};
use peak_core::params::{ModDest, ModSlot, ModSource, Patch, P};
use peak_core::preset::{parse_syx_patch, TNT_SADTOUCH_SYX};
use peak_core::wavetable::Bank;
use std::f32::consts::PI;
use std::fs::{self, File};
use std::io::Write;
use std::sync::Arc;

const SR: usize = 48_000;
const BPM: f32 = 116.0;
const BEAT_S: f32 = 60.0 / BPM;
const BAR_S: f32 = BEAT_S * 4.0;
const DURATION_S: f32 = 48.0;
const TOTAL_SAMPLES: usize = (SR as f32 * DURATION_S) as usize;
const BLOCK: usize = 256;

#[inline]
fn s_at(sec: f32) -> usize {
    ((sec * SR as f32) as usize).min(TOTAL_SAMPLES.saturating_sub(1))
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Exact automation curves shared between the live DSP engine and 30 fps telemetry.
struct AutoState {
    bass_cutoff: f32,    // Hz (120..4200)
    bass_reso: f32,      // 0..1
    bass_drive: f32,     // 0..1
    bass_post_dist: f32, // 0..1
    bass_fx_dist: f32,   // 0..1
    arp_vsync: f32,      // 0..1
    arp_fm: f32,         // 0..1
    arp_cutoff: f32,     // Hz (300..9000)
    density: f32,        // 0..1
    unison_norm: f32,    // 0..1 (for display)
    chorus: f32,         // 0..1
    delay: f32,          // 0..1
    reverb: f32,         // 0..1
}

fn eval_auto(sec: f32) -> AutoState {
    let bar = sec / BAR_S;

    // Bass filter: starts dark & menacing, rips open before drop, breathes on sections,
    // closes down smoothly in finale wash.
    let bass_cutoff = if bar < 4.0 {
        lerp(180.0, 1150.0, smoothstep(0.0, 3.8, bar))
    } else if bar < 6.0 {
        lerp(950.0, 2600.0, smoothstep(4.0, 5.9, bar))
    } else if bar < 12.0 {
        1350.0 + 680.0 * ((bar - 6.0) * PI * 0.5).sin().abs()
    } else if bar < 18.0 {
        1950.0 + 950.0 * ((bar - 12.0) * PI * 0.35).sin().abs()
    } else if bar < 21.0 {
        lerp(2750.0, 3400.0, smoothstep(18.0, 20.5, bar))
    } else {
        lerp(2900.0, 190.0, smoothstep(21.0, 23.1, bar))
    };

    let bass_reso = if bar < 6.0 {
        lerp(0.28, 0.54, smoothstep(1.0, 5.8, bar))
    } else if bar < 12.0 {
        0.42
    } else if bar < 21.0 {
        0.48
    } else {
        lerp(0.48, 0.22, smoothstep(21.0, 23.0, bar))
    };

    let bass_drive = lerp(0.36, 0.78, smoothstep(0.0, 5.5, bar));
    let bass_post_dist = if bar < 6.0 {
        lerp(0.22, 0.72, smoothstep(2.0, 5.8, bar))
    } else if bar < 18.0 {
        0.64
    } else {
        lerp(0.76, 0.30, smoothstep(20.8, 23.0, bar))
    };
    let bass_fx_dist = if bar < 4.0 {
        0.24
    } else if bar < 21.0 {
        lerp(0.38, 0.68, smoothstep(4.0, 18.0, bar))
    } else {
        lerp(0.62, 0.18, smoothstep(21.0, 23.0, bar))
    };

    // Arp Oxford Vsync & FM triangle sweeps (Section 1 & climax)
    let arp_vsync = if bar < 6.0 {
        0.18
    } else if bar < 12.0 {
        lerp(0.16, 0.88, smoothstep(6.0, 11.5, bar))
    } else if bar < 18.0 {
        0.58 + 0.26 * ((bar - 12.0) * PI * 0.5).sin()
    } else {
        lerp(0.84, 0.35, smoothstep(20.5, 23.0, bar))
    };

    let arp_fm = if bar < 6.0 {
        0.08
    } else if bar < 12.0 {
        lerp(0.08, 0.44, smoothstep(7.5, 11.8, bar))
    } else if bar < 20.5 {
        0.34
    } else {
        lerp(0.34, 0.12, smoothstep(20.5, 23.0, bar))
    };

    let arp_cutoff = if bar < 6.0 {
        650.0
    } else if bar < 12.0 {
        lerp(750.0, 6200.0, smoothstep(6.0, 11.8, bar))
    } else if bar < 20.8 {
        4800.0 + 1800.0 * ((bar - 12.0) * PI * 0.25).sin()
    } else {
        lerp(5400.0, 620.0, smoothstep(20.8, 23.1, bar))
    };

    let density = lerp(0.35, 0.82, smoothstep(1.0, 14.0, bar));
    let unison_norm = if bar < 12.0 {
        0.25
    } else if bar < 21.0 {
        0.65
    } else {
        0.50
    };

    let chorus = if bar < 12.0 {
        0.30
    } else if bar < 18.0 {
        0.58
    } else {
        lerp(0.58, 0.84, smoothstep(18.0, 22.0, bar))
    };

    let delay = if bar < 6.0 {
        0.22
    } else if bar < 18.0 {
        0.42
    } else {
        lerp(0.44, 0.72, smoothstep(18.5, 22.0, bar))
    };

    let reverb = if bar < 18.0 {
        lerp(0.28, 0.48, smoothstep(0.0, 18.0, bar))
    } else {
        lerp(0.50, 0.90, smoothstep(18.0, 22.2, bar))
    };

    AutoState {
        bass_cutoff,
        bass_reso,
        bass_drive,
        bass_post_dist,
        bass_fx_dist,
        arp_vsync,
        arp_fm,
        arp_cutoff,
        density,
        unison_norm,
        chorus,
        delay,
        reverb,
    }
}

fn midtempo_bass_patch() -> Patch {
    let mut p = Patch::default();
    p.set(P::Osc1Level, 0.95);
    p.set(P::Osc1Shape, 2.0); // SAW
    p.set(P::Osc1SawDensity, 0.52);
    p.set(P::SawDensityDetune, 0.34);
    p.set(P::Osc1Tune, -12.0);

    p.set(P::Osc2Level, 0.85);
    p.set(P::Osc2Shape, 3.0); // SQUARE SUB
    p.set(P::Osc2ShapeAmt, 0.22);
    p.set(P::Osc2Tune, -24.0);
    p.set(P::Osc2Fine, 8.0);

    p.set(P::Osc3Level, 0.48);
    p.set(P::Osc3Shape, 22.0); // DEEP wavetable
    p.set(P::Osc3Tune, -12.0);
    p.set(P::Osc3Fine, -9.0);
    p.set(P::Fm31, 0.08);

    p.set(P::FilterType, 1.0); // LP 24 OTA
    p.set(P::Cutoff, 260.0);
    p.set(P::Reso, 0.34);
    p.set(P::Drive, 0.52);
    p.set(P::PostFilterDist, 0.44);
    p.set(P::FilterEnvAmt, 0.42);
    p.set(P::Keytrack, 0.38);

    p.set(P::AmpAttack, 3.0);
    p.set(P::AmpDecay, 380.0);
    p.set(P::AmpSustain, 0.88);
    p.set(P::AmpRelease, 140.0);

    p.set(P::FilterAttack, 4.0);
    p.set(P::FilterDecay, 260.0);
    p.set(P::FilterSustain, 0.42);
    p.set(P::FilterRelease, 180.0);

    p.set(P::VoiceMode, 2.0); // MONO
    p.set(P::Glide, 18.0);
    p.set(P::UnisonVoices, 2.0);
    p.set(P::UnisonDetune, 0.16);
    p.set(P::UnisonSpread, 0.38);
    p.set(P::Drift, 0.18);
    p.set(P::Diverge, 0.15);

    p.set(P::Dist, 0.42);
    p.set(P::Chorus, 0.22);
    p.set(P::ChorusType, 1.0);
    p.set(P::ReverbMix, 0.10);
    p.set(P::ReverbSize, 0.55);
    p.set(P::Volume, 0.8);
    p.sanitise();
    p
}

fn cyberpunk_arp_patch() -> Patch {
    let mut p = Patch::default();
    p.set(P::Osc1Level, 0.88);
    p.set(P::Osc1Shape, 2.0); // SAW
    p.set(P::Osc1Vsync, 0.35);

    p.set(P::Osc2Level, 0.72);
    p.set(P::Osc2Shape, 25.0); // GLASSSAW
    p.set(P::Osc2Tune, 12.0);
    p.set(P::Osc2Fine, 6.0);
    p.set(P::Fm12, 0.18);

    p.set(P::Osc3Level, 0.45);
    p.set(P::Osc3Shape, 43.0); // VOCALOID
    p.set(P::Fm23, 0.14);
    p.set(P::Fm31, 0.12);

    p.set(P::FilterType, 1.0); // LP 24
    p.set(P::Cutoff, 950.0);
    p.set(P::Reso, 0.48);
    p.set(P::Drive, 0.44);
    p.set(P::PostFilterDist, 0.38);
    p.set(P::FilterEnvAmt, 0.68);
    p.set(P::Keytrack, 0.55);

    p.set(P::AmpAttack, 1.5);
    p.set(P::AmpDecay, 135.0);
    p.set(P::AmpSustain, 0.08);
    p.set(P::AmpRelease, 110.0);

    p.set(P::FilterAttack, 1.5);
    p.set(P::FilterDecay, 125.0);
    p.set(P::FilterSustain, 0.06);
    p.set(P::FilterRelease, 100.0);

    p.set(P::Lfo3Rate, 0.32);
    p.set_mod_slot(
        0,
        ModSlot::new(
            ModSource::Lfo3Bi,
            ModSource::Direct,
            0.55,
            ModDest::Osc123Shape,
        ),
    );
    p.set_mod_slot(
        1,
        ModSlot::new(
            ModSource::ModWheel,
            ModSource::Direct,
            0.50,
            ModDest::Osc1Vsync,
        ),
    );

    p.set(P::Chorus, 0.32);
    p.set(P::ChorusType, 1.0); // 4-TAP
    p.set(P::DelayMix, 0.40);
    p.set(P::DelayTime, 258.6); // 8th @ 116 BPM
    p.set(P::DelayFeedback, 0.50);
    p.set(P::DelayRatio, 3.0); // 1/2 Ping-Pong
    p.set(P::ReverbMix, 0.28);
    p.set(P::ReverbSize, 0.78);
    p.set(P::ReverbType, 1.0);
    p.set(P::Volume, 0.6);
    p.sanitise();
    p
}

fn replicant_lead_patch() -> Patch {
    let mut p = Patch::default();
    p.set(P::Osc1Level, 0.88);
    p.set(P::Osc1Shape, 2.0);
    p.set(P::Osc1SawDensity, 0.72);
    p.set(P::SawDensityDetune, 0.48);

    p.set(P::Osc2Level, 0.84);
    p.set(P::Osc2Shape, 2.0);
    p.set(P::Osc2SawDensity, 0.58);
    p.set(P::Osc2Fine, 12.0);

    p.set(P::Osc3Level, 0.56);
    p.set(P::Osc3Shape, 55.0); // BRASS wavetable
    p.set(P::Osc3Tune, -12.0);
    p.set(P::Osc3Fine, -9.0);

    p.set(P::FilterType, 1.0);
    p.set(P::Cutoff, 720.0);
    p.set(P::Reso, 0.36);
    p.set(P::Drive, 0.40);
    p.set(P::PostFilterDist, 0.34);
    p.set(P::FilterEnvAmt, 0.62);
    p.set(P::Keytrack, 0.70);

    p.set(P::AmpAttack, 24.0);
    p.set(P::AmpDecay, 950.0);
    p.set(P::AmpSustain, 0.86);
    p.set(P::AmpRelease, 850.0);

    p.set(P::FilterAttack, 70.0);
    p.set(P::FilterDecay, 1_100.0);
    p.set(P::FilterSustain, 0.44);
    p.set(P::FilterRelease, 950.0);

    p.set(P::Lfo1Rate, 5.6);
    p.set(P::Lfo1Shape, 0.0);
    p.set(P::Lfo1Depth, 0.015);
    p.set(P::Lfo1Dest, 0.0);
    p.set(P::Lfo1Fade, 280.0);

    p.set(P::UnisonVoices, 4.0);
    p.set(P::UnisonDetune, 0.24);
    p.set(P::UnisonSpread, 0.76);
    p.set(P::VoiceMode, 3.0); // MONO LG
    p.set(P::Glide, 48.0);
    p.set(P::Drift, 0.38);
    p.set(P::Diverge, 0.28);

    p.set_mod_slot(
        0,
        ModSlot::new(
            ModSource::Aftertouch,
            ModSource::Direct,
            0.60,
            ModDest::FilterCutoff,
        ),
    );
    p.set_mod_slot(
        1,
        ModSlot::new(
            ModSource::ModWheel,
            ModSource::Direct,
            0.48,
            ModDest::PostFilterDist,
        ),
    );

    p.set(P::Dist, 0.26);
    p.set(P::Chorus, 0.56);
    p.set(P::ChorusType, 2.0); // ENSEMBLE
    p.set(P::DelayMix, 0.34);
    p.set(P::DelayTime, 387.9); // dotted 8th @ 116 BPM
    p.set(P::DelayFeedback, 0.46);
    p.set(P::DelayRatio, 1.0); // 3/4
    p.set(P::ReverbMix, 0.52);
    p.set(P::ReverbSize, 0.90);
    p.set(P::ReverbType, 2.0); // LARGE Dattorro Hall
    p.set(P::ReverbDamp, 0.32);
    p.set(P::ReverbMod, 0.58);
    p.set(P::Volume, 1.8);
    p.sanitise();
    p
}

fn shimmer_pad_patch() -> Patch {
    let mut p = Patch::default();
    p.set(P::Osc1Level, 0.62);
    p.set(P::Osc1Shape, 59.0); // SHIMMER
    p.set(P::Osc2Level, 0.58);
    p.set(P::Osc2Shape, 21.0); // CHORAL
    p.set(P::Osc2Tune, 12.0);
    p.set(P::Osc2Fine, 10.0);
    p.set(P::Osc3Level, 0.44);
    p.set(P::Osc3Shape, 38.0); // SWELL
    p.set(P::Osc3Tune, 7.0);
    p.set(P::Osc3Fine, -8.0);

    p.set(P::FilterType, 0.0); // LP 12
    p.set(P::Cutoff, 3_200.0);
    p.set(P::Reso, 0.24);
    p.set(P::Drive, 0.14);
    p.set(P::Keytrack, 0.45);

    p.set(P::AmpAttack, 750.0);
    p.set(P::AmpDecay, 2_000.0);
    p.set(P::AmpSustain, 0.84);
    p.set(P::AmpRelease, 3_400.0);

    p.set(P::Lfo3Rate, 0.18);
    p.set_mod_slot(
        0,
        ModSlot::new(
            ModSource::Lfo3Bi,
            ModSource::Direct,
            0.85,
            ModDest::Osc123Shape,
        ),
    );
    p.set(P::Chorus, 0.62);
    p.set(P::ChorusType, 2.0);
    p.set(P::ReverbMix, 0.72);
    p.set(P::ReverbSize, 0.95);
    p.set(P::ReverbType, 2.0);
    p.set(P::ReverbDamp, 0.28);
    p.set(P::ReverbMod, 0.68);
    p.set(P::Volume, -1.8);
    p.sanitise();
    p
}

struct ScheduledEvent {
    sample: usize,
    event: Event,
}

fn render_track<F>(
    bank: &Arc<Bank>,
    base_patch: &Patch,
    mut events: Vec<ScheduledEvent>,
    mut automate: F,
) -> (Vec<f32>, Vec<f32>, Vec<usize>)
where
    F: FnMut(f32, &mut Patch),
{
    events.sort_by_key(|e| e.sample);
    let mut engine = Engine::new(SR as f32);
    engine.set_bank(bank.clone());
    let mut patch = base_patch.clone();

    let mut out_l = vec![0.0f32; TOTAL_SAMPLES];
    let mut out_r = vec![0.0f32; TOTAL_SAMPLES];
    let mut voice_hist = Vec::with_capacity(TOTAL_SAMPLES / BLOCK + 1);

    let mut ev_idx = 0usize;
    let mut pos = 0usize;
    let mut block_events = Vec::with_capacity(16);

    while pos < TOTAL_SAMPLES {
        let end = (pos + BLOCK).min(TOTAL_SAMPLES);
        let sec = pos as f32 / SR as f32;
        automate(sec, &mut patch);

        block_events.clear();
        while ev_idx < events.len() && events[ev_idx].sample < end {
            block_events.push(events[ev_idx].event);
            ev_idx += 1;
        }
        engine.process(
            &patch,
            &block_events,
            &mut out_l[pos..end],
            &mut out_r[pos..end],
        );
        voice_hist.push(engine.active_voices());
        pos = end;
    }
    assert!(
        out_l.iter().chain(out_r.iter()).all(|s| s.is_finite()),
        "engine produced non-finite audio sample"
    );
    (out_l, out_r, voice_hist)
}

/// Deterministic fast PRNG for crisp industrial snare/hat noise.
struct Rng(u32);
impl Rng {
    #[inline]
    fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Synthesize tight, punchy 48 kHz industrial cyberpunk drums + kick sidechain envelope.
fn render_drums() -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let mut dl = vec![0.0f32; TOTAL_SAMPLES];
    let mut dr = vec![0.0f32; TOTAL_SAMPLES];
    let mut kick_env = vec![0.0f32; TOTAL_SAMPLES];
    let mut rng = Rng(0xC0DE_2077);

    let total_beats = (DURATION_S / BEAT_S) as usize;
    for b in 0..total_beats {
        let bar = b / 4;
        let beat_in_bar = b % 4;
        let t0 = b as f32 * BEAT_S;

        // Kick: distant teaser on bars 2..3 (filtered), massive 4-on-the-floor bars 4..20
        let kick_active = (2..21).contains(&bar);
        if kick_active {
            let is_teaser = bar < 4;
            let amp = if is_teaser { 0.42 } else { 0.96 };
            let start = s_at(t0);
            let len = (SR as f32 * 0.36) as usize;
            let mut phase = 0.0f32;
            for i in 0..len {
                let idx = start + i;
                if idx >= TOTAL_SAMPLES {
                    break;
                }
                let dt = i as f32 / SR as f32;
                let pitch_env = (-dt * 42.0).exp();
                let sub_env = (-dt * 8.5).exp();
                let freq = if is_teaser {
                    44.0 + 75.0 * pitch_env
                } else {
                    44.0 + 150.0 * pitch_env
                };
                phase += 2.0 * PI * freq / SR as f32;
                let click = if !is_teaser && dt < 0.008 {
                    (1.0 - dt / 0.008) * 0.42 * (2.0 * PI * 1800.0 * dt).sin()
                } else {
                    0.0
                };
                let body = phase.sin() * sub_env;
                let sig = ((body + click) * if is_teaser { 1.1 } else { 1.9 }).tanh() * amp;
                dl[idx] += sig;
                dr[idx] += sig;
                let env_val = (-dt * 11.0).exp() * if is_teaser { 0.35 } else { 1.0 };
                if env_val > kick_env[idx] {
                    kick_env[idx] = env_val;
                }
            }
        }

        // Gated industrial snare / clap on beats 2 & 4 (bars 6..20, plus build at bar 5)
        if (6..21).contains(&bar) && (beat_in_bar == 1 || beat_in_bar == 3) {
            let start = s_at(t0);
            let len = (SR as f32 * 0.24) as usize;
            let mut phase = 0.0f32;
            let mut lp_l = 0.0f32;
            let mut lp_r = 0.0f32;
            for i in 0..len {
                let idx = start + i;
                if idx >= TOTAL_SAMPLES {
                    break;
                }
                let dt = i as f32 / SR as f32;
                // Hard gated tail
                let env = if dt < 0.14 {
                    (-dt * 10.0).exp()
                } else {
                    ((-dt * 10.0).exp()) * (1.0 - ((dt - 0.14) / 0.05).min(1.0))
                };
                let tone_f = 185.0 * (-dt * 28.0).exp() + 115.0;
                phase += 2.0 * PI * tone_f / SR as f32;
                let tone = phase.sin() * (-dt * 22.0).exp() * 0.55;
                let nl = rng.next_f32();
                let nr = rng.next_f32();
                lp_l = lp_l * 0.38 + nl * 0.62;
                lp_r = lp_r * 0.38 + nr * 0.62;
                let sl = ((tone + lp_l * 0.85) * env * 1.45).tanh() * 0.58;
                let sr_v = ((tone + lp_r * 0.85) * env * 1.45).tanh() * 0.58;
                dl[idx] += sl;
                dr[idx] += sr_v;
            }
        }

        // Crisp metallic 16th-note cyberpunk hi-hats (bars 4..20)
        if (4..21).contains(&bar) {
            let sixteenth = BEAT_S * 0.25;
            for sub in 0..4 {
                if bar < 6 && sub != 2 {
                    continue; // offbeat open hat only in intro drop
                }
                let open = sub == 2;
                let vel = if sub == 2 {
                    0.34
                } else if sub == 0 {
                    0.16
                } else {
                    0.20
                };
                let start = s_at(t0 + sub as f32 * sixteenth);
                let dur = if open { 0.11 } else { 0.04 };
                let len = (SR as f32 * dur) as usize;
                let mut prev = 0.0f32;
                for i in 0..len {
                    let idx = start + i;
                    if idx >= TOTAL_SAMPLES {
                        break;
                    }
                    let dt = i as f32 / SR as f32;
                    let n = rng.next_f32();
                    let hp = n - prev * 0.92;
                    prev = n;
                    let env = (-dt * if open { 26.0 } else { 78.0 }).exp();
                    let pan_l = if sub % 2 == 0 { 0.92 } else { 1.08 };
                    let pan_r = if sub % 2 == 0 { 1.08 } else { 0.92 };
                    let h = hp * env * vel;
                    dl[idx] += h * pan_l;
                    dr[idx] += h * pan_r;
                }
            }
        }
    }

    (dl, dr, kick_env)
}

fn section_info(bar: f32) -> (usize, &'static str, &'static str, &'static str) {
    if bar < 6.0 {
        (0, "NEON SUBWAY", "filter", "OTA 24dB + 3-STAGE DIST")
    } else if bar < 12.0 {
        (1, "VSYNC ARP 2077", "osc", "VSYNC + FM 3>1 + 64 WT")
    } else if bar < 18.0 {
        (2, "REPLICANT LEAD", "voice", "UNISON 4X + MOD MATRIX")
    } else {
        (3, "DATTORRO HALL", "fx", "ENSEMBLE + RATIO DLY + HALL")
    }
}

fn active_knob_info(sec: f32, a: &AutoState) -> (&'static str, String) {
    let bar = sec / BAR_S;
    if bar < 3.2 {
        let s = if a.bass_cutoff >= 1000.0 {
            format!("{:.2} kHz", a.bass_cutoff / 1000.0)
        } else {
            format!("{:.0} Hz", a.bass_cutoff)
        };
        ("FILTER CUTOFF", s)
    } else if bar < 6.0 {
        ("POST-FLT DIST", format!("{:.0}%", a.bass_post_dist * 100.0))
    } else if bar < 9.0 {
        ("OSC1 VSYNC", format!("{:.0}%", a.arp_vsync * 100.0))
    } else if bar < 12.0 {
        ("FM TRIANGLE", format!("{:.0}%", a.arp_fm * 100.0))
    } else if bar < 15.0 {
        ("UNISON + SPRD", "4 VOICES · 76%".to_string())
    } else if bar < 18.0 {
        ("ANIMATE 1 + AT", format!("DENS {:.0}%", a.density * 100.0))
    } else if bar < 20.5 {
        ("2X GLOBAL DIST", format!("{:.0}%", a.bass_fx_dist * 100.0))
    } else {
        ("DATTORRO HALL", format!("{:.0}%", a.reverb * 100.0))
    }
}

fn main() {
    let out_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/promo".to_string());
    fs::create_dir_all(&out_dir).expect("create out dir");
    let wav_path = format!("{out_dir}/cyberpunk_v12.wav");
    let tel_path = format!("{out_dir}/cyberpunk_v12_telemetry.json");

    println!("Building 64-table band-limited Peak v1.2 wavetable bank...");
    let bank = Bank::generate(0xF9D5_0B42_68A5_C612);

    // Chord progression in D minor (2 bars each, dark cyberpunk mood): Dm -> Bb -> F -> A7/Gm
    let roots_2bar: &[u8] = &[
        38, 38, 34, 41, 36, 33, // Bars 0..11
        38, 34, 31, 33, 38, 38, // Bars 12..23
    ];

    // 1) Driving 8th-note Midtempo Cyberpunk Bass (Bars 0..21)
    let mut bass_ev = Vec::new();
    let eighth = BEAT_S * 0.5;
    for bar in 0..21usize {
        let root = roots_2bar[bar / 2];
        for step in 0..8usize {
            let t0 = bar as f32 * BAR_S + step as f32 * eighth;
            let note = if step == 7 {
                root + 12
            } else if step == 3 && bar % 2 == 1 {
                root + 7
            } else {
                root
            };
            let vel = if step % 2 == 0 { 0.96 } else { 0.78 };
            bass_ev.push(ScheduledEvent {
                sample: s_at(t0),
                event: Event::NoteOn {
                    note,
                    velocity: vel,
                },
            });
            bass_ev.push(ScheduledEvent {
                sample: s_at(t0 + eighth * 0.78),
                event: Event::NoteOff { note },
            });
        }
    }
    // Sustained dark root on finale bar 21
    bass_ev.push(ScheduledEvent {
        sample: s_at(21.0 * BAR_S),
        event: Event::NoteOn {
            note: 38,
            velocity: 0.85,
        },
    });
    bass_ev.push(ScheduledEvent {
        sample: s_at(23.0 * BAR_S),
        event: Event::NoteOff { note: 38 },
    });

    // 2) Razor-sharp 16th-note Oxford Vsync + FM Arp (Bars 6..21)
    let mut arp_ev = Vec::new();
    let sixteenth = BEAT_S * 0.25;
    let arp_pat: &[&[u8]] = &[
        &[50, 57, 62, 65, 64, 62, 57, 53], // Dm
        &[46, 53, 58, 62, 65, 62, 58, 53], // Bb
        &[43, 50, 55, 58, 62, 58, 55, 50], // Gm
        &[45, 52, 57, 61, 64, 61, 57, 52], // A
    ];
    for bar in 6..21usize {
        let pat = arp_pat[(bar - 6) / 2 % arp_pat.len()];
        for step in 0..16usize {
            let t0 = bar as f32 * BAR_S + step as f32 * sixteenth;
            let n = pat[step % pat.len()];
            let vel = if step % 4 == 0 { 0.94 } else { 0.68 };
            let mw = smoothstep(6.0, 12.0, bar as f32) * 0.85;
            arp_ev.push(ScheduledEvent {
                sample: s_at(t0),
                event: Event::ModWheel { value: mw },
            });
            arp_ev.push(ScheduledEvent {
                sample: s_at(t0),
                event: Event::NoteOn {
                    note: n,
                    velocity: vel,
                },
            });
            arp_ev.push(ScheduledEvent {
                sample: s_at(t0 + sixteenth * 0.62),
                event: Event::NoteOff { note: n },
            });
        }
    }

    // 3) Soaring Unison Replicant Lead Hook (Bars 12..21.5)
    let lead_notes: &[(f32, f32, u8)] = &[
        (12.0, 12.75, 74), // D5
        (12.75, 13.5, 77), // F5
        (13.5, 14.0, 76),  // E5
        (14.0, 15.0, 70),  // Bb4
        (15.0, 15.5, 72),  // C5
        (15.5, 16.0, 74),  // D5
        (16.0, 17.0, 79),  // G5
        (17.0, 17.5, 77),  // F5
        (17.5, 18.0, 76),  // E5
        (18.0, 19.0, 81),  // A5
        (19.0, 19.5, 79),  // G5
        (19.5, 20.0, 77),  // F5
        (20.0, 20.5, 76),  // E5
        (20.5, 22.0, 74),  // D5 long
    ];
    let mut lead_ev = Vec::new();
    for &(b0, b1, n) in lead_notes {
        let t0 = b0 * BAR_S;
        let t1 = b1 * BAR_S;
        lead_ev.push(ScheduledEvent {
            sample: s_at(t0),
            event: Event::NoteOn {
                note: n,
                velocity: 0.92,
            },
        });
        for k in 0..12 {
            let f = k as f32 / 11.0;
            let at = (f * PI).sin().max(0.0) * 0.90;
            lead_ev.push(ScheduledEvent {
                sample: s_at(t0 + f * (t1 - t0)),
                event: Event::Aftertouch { value: at },
            });
            lead_ev.push(ScheduledEvent {
                sample: s_at(t0 + f * (t1 - t0)),
                event: Event::ModWheel { value: at * 0.55 },
            });
        }
        lead_ev.push(ScheduledEvent {
            sample: s_at(t1),
            event: Event::NoteOff { note: n },
        });
    }

    // 4) Genuine TnT Sadtouch (.syx import + 6-slot Mod Matrix) Dark Pad (Bars 0..23)
    let (_, mut sadtouch) = parse_syx_patch(TNT_SADTOUCH_SYX).expect("parse TnTSadtouch.syx");
    sadtouch.set(P::ReverbType, 2.0);
    sadtouch.set(P::ReverbSize, 0.92);
    sadtouch.set(P::ReverbMix, 0.62);
    sadtouch.set(P::ChorusType, 2.0);
    sadtouch.set(P::Volume, -3.5);
    sadtouch.sanitise();

    let pad_chords: &[(f32, f32, &[u8])] = &[
        (0.0, 4.0, &[50, 57, 65]),
        (4.0, 6.0, &[46, 53, 62]),
        (6.0, 8.0, &[50, 57, 65]),
        (8.0, 10.0, &[48, 55, 64]),
        (10.0, 12.0, &[45, 52, 61]),
        (12.0, 14.0, &[50, 57, 65]),
        (14.0, 16.0, &[46, 53, 62]),
        (16.0, 18.0, &[43, 50, 58]),
        (18.0, 22.8, &[50, 57, 62, 65]),
    ];
    let mut pad_ev = Vec::new();
    for &(b0, b1, notes) in pad_chords {
        for &n in notes {
            pad_ev.push(ScheduledEvent {
                sample: s_at(b0 * BAR_S),
                event: Event::NoteOn {
                    note: n,
                    velocity: 0.72,
                },
            });
            pad_ev.push(ScheduledEvent {
                sample: s_at(b1 * BAR_S),
                event: Event::NoteOff { note: n },
            });
        }
    }

    // 5) Shimmer & Choral Wavetable Air Pad (Bars 18..22.8)
    let mut shim_ev = Vec::new();
    for &n in &[62u8, 69, 74, 77] {
        shim_ev.push(ScheduledEvent {
            sample: s_at(18.0 * BAR_S),
            event: Event::NoteOn {
                note: n,
                velocity: 0.70,
            },
        });
        shim_ev.push(ScheduledEvent {
            sample: s_at(22.6 * BAR_S),
            event: Event::NoteOff { note: n },
        });
    }

    println!("Rendering Track 1: Driving Midtempo Cyberpunk Bass (3-stage dist + 2x OTA)...");
    let (bass_l, bass_r, v_bass) =
        render_track(&bank, &midtempo_bass_patch(), bass_ev, |sec, p| {
            let a = eval_auto(sec);
            p.set(P::Cutoff, a.bass_cutoff);
            p.set(P::Reso, a.bass_reso);
            p.set(P::Drive, a.bass_drive);
            p.set(P::PostFilterDist, a.bass_post_dist);
            p.set(P::Dist, a.bass_fx_dist);
            p.set(P::Osc1SawDensity, a.density);
        });

    println!("Rendering Track 2: Oxford Vsync + FM Triangle 16th-note Arp...");
    let (arp_l, arp_r, v_arp) = render_track(&bank, &cyberpunk_arp_patch(), arp_ev, |sec, p| {
        let a = eval_auto(sec);
        p.set(P::Osc1Vsync, a.arp_vsync);
        p.set(P::Fm12, a.arp_fm);
        p.set(P::Fm31, a.arp_fm * 0.75);
        p.set(P::Cutoff, a.arp_cutoff);
        p.set(P::DelayMix, a.delay);
        p.set(P::ReverbMix, a.reverb * 0.75);
    });

    println!("Rendering Track 3: Unison 4x Replicant Lead (Ensemble + Dattorro Hall)...");
    let (lead_l, lead_r, v_lead) =
        render_track(&bank, &replicant_lead_patch(), lead_ev, |sec, p| {
            let a = eval_auto(sec);
            p.set(P::Chorus, a.chorus);
            p.set(P::ReverbMix, a.reverb);
        });

    println!("Rendering Track 4: Genuine TnT Sadtouch (.syx) Dark Pad...");
    let (pad_l, pad_r, v_pad) = render_track(&bank, &sadtouch, pad_ev, |sec, p| {
        let a = eval_auto(sec);
        p.set(P::ReverbMix, a.reverb);
    });

    println!("Rendering Track 5: Shimmer & Choral Wavetable Air Pad...");
    let (shim_l, shim_r, v_shim) = render_track(&bank, &shimmer_pad_patch(), shim_ev, |sec, p| {
        let a = eval_auto(sec);
        p.set(P::ReverbMix, a.reverb);
    });

    println!("Synthesizing industrial cyberpunk drums + sidechain envelope...");
    let (drum_l, drum_r, kick_env) = render_drums();

    // Master mix with tight kick sidechain ducking on bass/pad + soft analog limiter
    let mut mix_l = vec![0.0f32; TOTAL_SAMPLES];
    let mut mix_r = vec![0.0f32; TOTAL_SAMPLES];
    let mut peak = 0.0f32;

    for i in 0..TOTAL_SAMPLES {
        let sec = i as f32 / SR as f32;
        let duck_bass = 1.0 - kick_env[i] * 0.58;
        let duck_pad = 1.0 - kick_env[i] * 0.42;

        let mut l = drum_l[i] * 0.88
            + bass_l[i] * 0.72 * duck_bass
            + arp_l[i] * 0.56
            + lead_l[i] * 0.82
            + pad_l[i] * 0.58 * duck_pad
            + shim_l[i] * 0.52 * duck_pad;
        let mut r = drum_r[i] * 0.88
            + bass_r[i] * 0.72 * duck_bass
            + arp_r[i] * 0.56
            + lead_r[i] * 0.82
            + pad_r[i] * 0.58 * duck_pad
            + shim_r[i] * 0.52 * duck_pad;

        // Smooth fade-out over the last 2.4s
        if sec > DURATION_S - 2.4 {
            let fade = ((DURATION_S - sec) / 2.4).clamp(0.0, 1.0);
            let env = fade * fade;
            l *= env;
            r *= env;
        }

        // Punchy soft-clipping bus saturation
        l = (l * 1.18).tanh() * 0.94;
        r = (r * 1.18).tanh() * 0.94;
        mix_l[i] = l;
        mix_r[i] = r;
        peak = peak.max(l.abs()).max(r.abs());
    }

    // Write 16-bit 48 kHz stereo WAV
    let data_bytes = (TOTAL_SAMPLES * 4) as u32;
    let mut f = File::create(&wav_path).expect("create wav");
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&(SR as u32).to_le_bytes()).unwrap();
    f.write_all(&((SR * 4) as u32).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_bytes.to_le_bytes()).unwrap();

    let norm = if peak > 0.01 { 0.94 / peak } else { 1.0 };
    let mut pcm = Vec::with_capacity(TOTAL_SAMPLES * 4);
    for i in 0..TOTAL_SAMPLES {
        let sl = (mix_l[i] * norm * 32767.0).clamp(-32768.0, 32767.0) as i16;
        let sr_v = (mix_r[i] * norm * 32767.0).clamp(-32768.0, 32767.0) as i16;
        pcm.extend_from_slice(&sl.to_le_bytes());
        pcm.extend_from_slice(&sr_v.to_le_bytes());
    }
    f.write_all(&pcm).unwrap();

    // Write rich 30 fps telemetry JSON for panel animation
    let fps = 30usize;
    let total_frames = (DURATION_S * fps as f32) as usize;
    let mut tel = File::create(&tel_path).expect("create telemetry");
    writeln!(tel, "[").unwrap();
    for frame in 0..total_frames {
        let sec = frame as f32 / fps as f32;
        let bar = sec / BAR_S;
        let beat = sec / BEAT_S;
        let s0 = ((frame * SR) / fps).min(TOTAL_SAMPLES - 1);
        let blk = (s0 / BLOCK).min(v_pad.len() - 1);
        let voices = (v_pad[blk] + v_bass[blk] + v_lead[blk] + v_arp[blk] + v_shim[blk]).min(8);

        // Peak kick envelope over frame window
        let win = (SR / fps).min(TOTAL_SAMPLES - s0);
        let mut k_max = 0.0f32;
        let mut sq_sum = 0.0f32;
        for i in 0..win {
            k_max = k_max.max(kick_env[s0 + i]);
            let m = 0.5 * (mix_l[s0 + i] + mix_r[s0 + i]);
            sq_sum += m * m;
        }
        let rms = (sq_sum / win.max(1) as f32).sqrt();
        let a = eval_auto(sec);
        let (sec_idx, patch_name, focus, badge) = section_info(bar);
        let (knob_lbl, knob_val) = active_knob_info(sec, &a);

        // Log-normalized cutoff (100..12000 Hz)
        let cut_hz = if (6.0..12.0).contains(&bar) {
            a.arp_cutoff
        } else {
            a.bass_cutoff
        };
        let cut_norm = ((cut_hz / 100.0).ln() / (12000.0f32 / 100.0).ln()).clamp(0.0, 1.0);
        let comma = if frame + 1 < total_frames { "," } else { "" };

        writeln!(
            tel,
            "  {{\"frame\":{frame},\"t\":{sec:.3},\"bar\":{bar:.3},\"beat\":{beat:.3},\"sec\":{sec_idx},\"voices\":{voices},\"kick\":{k_max:.3},\"rms\":{rms:.3},\"patch\":\"{patch_name}\",\"focus\":\"{focus}\",\"badge\":\"{badge}\",\"knob\":\"{knob_lbl}\",\"kval\":\"{knob_val}\",\"cutoff\":{cut_norm:.3},\"reso\":{:.3},\"drive\":{:.3},\"post\":{:.3},\"vsync\":{:.3},\"density\":{:.3},\"fm\":{:.3},\"unison\":{:.3},\"fx_dist\":{:.3},\"chorus\":{:.3},\"delay\":{:.3},\"reverb\":{:.3}}}{comma}",
            a.bass_reso,
            a.bass_drive,
            a.bass_post_dist,
            a.arp_vsync,
            a.density,
            a.arp_fm / 0.5,
            a.unison_norm,
            a.bass_fx_dist,
            a.chorus,
            a.delay,
            a.reverb
        )
        .unwrap();
    }
    writeln!(tel, "]").unwrap();

    println!(
        "Rendered {wav_path} ({DURATION_S:.1}s @ {BPM} BPM, peak={peak:.3}, norm={norm:.3}) + {tel_path}"
    );
}
