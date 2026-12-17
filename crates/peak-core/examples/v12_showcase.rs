//! ReplicantPeak v1.2.0 Photorealistic Audio-Visual Showcase synthesizer.
//!
//! Renders a ~50-second 48 kHz stereo piece 100% through `peak_core::dsp::Engine`,
//! highlighting every v1.2.0 fidelity upgrade:
//!   - 2x polyphase oversampled OTA 24 dB filter + pre/post/global distortion
//!   - Modulated Dattorro plate/hall reverb + 4-Tap / Ensemble BBD chorus + Ratio tape delay
//!   - Oxford Vsync, Saw Density, FM triangle (1>2>3>1), 64-table wavetable bank
//!   - Unison + stereo spread + 16-slot Mod Matrix + Mod Wheel / Aftertouch expression
//!   - Exact Novation Peak `.syx` import (`TnT Sadtouch` with all 6 mod matrix slots)

use peak_core::dsp::{Engine, Event};
use peak_core::params::{ModDest, ModSlot, ModSource, Patch, P};
use peak_core::preset::{parse_syx_patch, TNT_SADTOUCH_SYX};
use peak_core::wavetable::Bank;
use std::fs::File;
use std::io::Write;

const SR: usize = 48_000;
const DURATION_S: f32 = 50.0;
const TOTAL_SAMPLES: usize = (SR as f32 * DURATION_S) as usize;
const BLOCK: usize = 256;

fn sub_drone_patch() -> Patch {
    let mut p = Patch::default();
    p.set(P::Osc1Level, 0.90);
    p.set(P::Osc1Shape, 2.0); // SAW
    p.set(P::Osc1SawDensity, 0.45);
    p.set(P::SawDensityDetune, 0.30);
    p.set(P::Osc1Tune, -12.0);

    p.set(P::Osc2Level, 0.78);
    p.set(P::Osc2Shape, 3.0); // SQUARE SUB
    p.set(P::Osc2ShapeAmt, 0.18);
    p.set(P::Osc2Tune, -24.0);
    p.set(P::Osc2Fine, 6.0);

    p.set(P::Osc3Level, 0.38);
    p.set(P::Osc3Shape, 22.0); // DEEP wavetable
    p.set(P::Osc3Tune, -12.0);
    p.set(P::Osc3Fine, -7.0);

    p.set(P::FilterType, 1.0); // LP 24
    p.set(P::Cutoff, 260.0);
    p.set(P::Reso, 0.34);
    p.set(P::Drive, 0.48);
    p.set(P::PostFilterDist, 0.32);
    p.set(P::FilterEnvAmt, 0.25);
    p.set(P::Keytrack, 0.40);

    p.set(P::AmpAttack, 120.0);
    p.set(P::AmpDecay, 1_400.0);
    p.set(P::AmpSustain, 0.90);
    p.set(P::AmpRelease, 1_100.0);

    p.set(P::FilterAttack, 220.0);
    p.set(P::FilterDecay, 2_000.0);
    p.set(P::FilterSustain, 0.35);
    p.set(P::FilterRelease, 1_200.0);

    p.set(P::UnisonVoices, 2.0);
    p.set(P::UnisonDetune, 0.14);
    p.set(P::UnisonSpread, 0.35);
    p.set(P::Drift, 0.25);
    p.set(P::Diverge, 0.20);

    p.set(P::Dist, 0.24);
    p.set(P::Chorus, 0.18);
    p.set(P::ChorusType, 1.0); // 4-TAP
    p.set(P::ReverbMix, 0.16);
    p.set(P::ReverbSize, 0.72);
    p.set(P::ReverbType, 1.0);
    p.set(P::Volume, 0.5);
    p.sanitise();
    p
}

fn cs80_brass_lead_patch() -> Patch {
    let mut p = Patch::default();
    p.set(P::Osc1Level, 0.85);
    p.set(P::Osc1Shape, 2.0);
    p.set(P::Osc1SawDensity, 0.62);
    p.set(P::SawDensityDetune, 0.42);

    p.set(P::Osc2Level, 0.82);
    p.set(P::Osc2Shape, 2.0);
    p.set(P::Osc2SawDensity, 0.50);
    p.set(P::Osc2Fine, 11.0);

    p.set(P::Osc3Level, 0.52);
    p.set(P::Osc3Shape, 55.0); // BRASS wavetable
    p.set(P::Osc3Tune, -12.0);
    p.set(P::Osc3Fine, -8.0);

    p.set(P::FilterType, 1.0); // LP 24
    p.set(P::Cutoff, 420.0);
    p.set(P::Reso, 0.32);
    p.set(P::Drive, 0.30);
    p.set(P::PostFilterDist, 0.24);
    p.set(P::FilterEnvAmt, 0.58);
    p.set(P::Keytrack, 0.68);

    p.set(P::AmpAttack, 55.0);
    p.set(P::AmpDecay, 1_300.0);
    p.set(P::AmpSustain, 0.86);
    p.set(P::AmpRelease, 1_100.0);

    p.set(P::FilterAttack, 145.0);
    p.set(P::FilterDecay, 1_500.0);
    p.set(P::FilterSustain, 0.38);
    p.set(P::FilterRelease, 1_200.0);

    p.set(P::Lfo1Rate, 5.2);
    p.set(P::Lfo1Shape, 0.0);
    p.set(P::Lfo1Depth, 0.012);
    p.set(P::Lfo1Dest, 0.0); // Pitch vibrato
    p.set(P::Lfo1Fade, 450.0);

    p.set(P::UnisonVoices, 2.0);
    p.set(P::UnisonDetune, 0.20);
    p.set(P::UnisonSpread, 0.62);
    p.set(P::VoiceMode, 3.0); // MONO LG for expressive phrasing
    p.set(P::Glide, 52.0);
    p.set(P::Drift, 0.42);
    p.set(P::Diverge, 0.30);

    // Mod Matrix: Aftertouch opens cutoff + drives vibrato; ModWheel adds post-filter grit
    p.set_mod_slot(
        0,
        ModSlot::new(
            ModSource::Aftertouch,
            ModSource::Direct,
            0.55,
            ModDest::FilterCutoff,
        ),
    );
    p.set_mod_slot(
        1,
        ModSlot::new(
            ModSource::Aftertouch,
            ModSource::Lfo1Bi,
            0.035,
            ModDest::Osc123Pitch,
        ),
    );
    p.set_mod_slot(
        2,
        ModSlot::new(
            ModSource::ModWheel,
            ModSource::Direct,
            0.45,
            ModDest::PostFilterDist,
        ),
    );

    p.set(P::Chorus, 0.46);
    p.set(P::ChorusType, 2.0); // 3-phase Ensemble
    p.set(P::DelayMix, 0.32);
    p.set(P::DelayTime, 489.0); // dotted 8th @ 92 BPM
    p.set(P::DelayFeedback, 0.48);
    p.set(P::DelayRatio, 1.0); // 3/4 stereo
    p.set(P::ReverbMix, 0.56);
    p.set(P::ReverbSize, 0.90);
    p.set(P::ReverbType, 2.0); // LARGE Dattorro Hall
    p.set(P::ReverbDamp, 0.34);
    p.set(P::ReverbMod, 0.55);
    p.set(P::Volume, 2.5);
    p.sanitise();
    p
}

fn vsync_wavetable_arp_patch() -> Patch {
    let mut p = Patch::default();
    p.set(P::Osc1Level, 0.80);
    p.set(P::Osc1Shape, 2.0); // SAW
    p.set(P::Osc1Vsync, 0.38);

    p.set(P::Osc2Level, 0.68);
    p.set(P::Osc2Shape, 25.0); // GLASSSAW wavetable
    p.set(P::Osc2Tune, 12.0);
    p.set(P::Osc2Fine, 7.0);
    p.set(P::Fm12, 0.16);

    p.set(P::Osc3Level, 0.42);
    p.set(P::Osc3Shape, 43.0); // VOCALOID wavetable
    p.set(P::Osc3Tune, 0.0);
    p.set(P::Fm23, 0.12);
    p.set(P::Fm31, 0.08);

    p.set(P::FilterType, 1.0); // LP 24
    p.set(P::Cutoff, 680.0);
    p.set(P::Reso, 0.44);
    p.set(P::Drive, 0.36);
    p.set(P::PostFilterDist, 0.28);
    p.set(P::FilterEnvAmt, 0.66);
    p.set(P::Keytrack, 0.55);

    p.set(P::AmpAttack, 2.0);
    p.set(P::AmpDecay, 210.0);
    p.set(P::AmpSustain, 0.12);
    p.set(P::AmpRelease, 190.0);

    p.set(P::FilterAttack, 2.0);
    p.set(P::FilterDecay, 175.0);
    p.set(P::FilterSustain, 0.08);
    p.set(P::FilterRelease, 160.0);

    // Mod Matrix: LFO 3 morphs Vsync & wavetable shape continuously!
    p.set(P::Lfo3Rate, 0.22);
    p.set(P::Lfo3Shape, 0.0);
    p.set_mod_slot(
        0,
        ModSlot::new(
            ModSource::Lfo3Uni,
            ModSource::Direct,
            0.35,
            ModDest::Osc1Vsync,
        ),
    );
    p.set_mod_slot(
        1,
        ModSlot::new(
            ModSource::Lfo3Bi,
            ModSource::Direct,
            0.65,
            ModDest::Osc123Shape,
        ),
    );
    p.set_mod_slot(
        2,
        ModSlot::new(
            ModSource::ModWheel,
            ModSource::Direct,
            0.60,
            ModDest::FilterCutoff,
        ),
    );

    p.set(P::Chorus, 0.26);
    p.set(P::ChorusType, 1.0);
    p.set(P::DelayMix, 0.36);
    p.set(P::DelayTime, 326.0); // 8th @ 92 BPM
    p.set(P::DelayFeedback, 0.50);
    p.set(P::DelayRatio, 3.0); // 1/2 Ping-Pong
    p.set(P::ReverbMix, 0.30);
    p.set(P::ReverbSize, 0.78);
    p.set(P::ReverbType, 1.0);
    p.set(P::ReverbDamp, 0.42);
    p.set(P::Volume, 1.0);
    p.sanitise();
    p
}

fn shimmer_pad_patch() -> Patch {
    let mut p = Patch::default();
    p.set(P::Osc1Level, 0.60);
    p.set(P::Osc1Shape, 59.0); // SHIMMER wavetable
    p.set(P::Osc2Level, 0.55);
    p.set(P::Osc2Shape, 21.0); // CHORAL wavetable
    p.set(P::Osc2Tune, 12.0);
    p.set(P::Osc2Fine, 9.0);
    p.set(P::Osc3Level, 0.45);
    p.set(P::Osc3Shape, 38.0); // SWELL wavetable
    p.set(P::Osc3Tune, 7.0);
    p.set(P::Osc3Fine, -7.0);

    p.set(P::FilterType, 0.0); // LP 12 airy
    p.set(P::Cutoff, 2_800.0);
    p.set(P::Reso, 0.22);
    p.set(P::Drive, 0.14);
    p.set(P::Keytrack, 0.45);

    p.set(P::AmpAttack, 1_100.0);
    p.set(P::AmpDecay, 2_400.0);
    p.set(P::AmpSustain, 0.80);
    p.set(P::AmpRelease, 3_600.0);

    p.set(P::Lfo3Rate, 0.14);
    p.set_mod_slot(
        0,
        ModSlot::new(
            ModSource::Lfo3Bi,
            ModSource::Direct,
            0.85,
            ModDest::Osc123Shape,
        ),
    );
    p.set(P::Chorus, 0.55);
    p.set(P::ChorusType, 2.0); // Ensemble
    p.set(P::ReverbMix, 0.68);
    p.set(P::ReverbSize, 0.94);
    p.set(P::ReverbType, 2.0); // Large Hall
    p.set(P::ReverbDamp, 0.30);
    p.set(P::ReverbMod, 0.65);
    p.set(P::Volume, -1.5);
    p.sanitise();
    p
}

struct ScheduledEvent {
    sample: usize,
    event: Event,
}

fn render_track(
    bank: &std::sync::Arc<Bank>,
    patch: &Patch,
    mut events: Vec<ScheduledEvent>,
) -> (Vec<f32>, Vec<f32>, Vec<usize>) {
    events.sort_by_key(|e| e.sample);
    let mut engine = Engine::new(SR as f32);
    engine.set_bank(bank.clone());

    let mut out_l = vec![0.0f32; TOTAL_SAMPLES];
    let mut out_r = vec![0.0f32; TOTAL_SAMPLES];
    let mut voice_hist = Vec::with_capacity(TOTAL_SAMPLES / BLOCK + 1);

    let mut ev_idx = 0usize;
    let mut pos = 0usize;
    let mut block_events = Vec::with_capacity(16);

    while pos < TOTAL_SAMPLES {
        let end = (pos + BLOCK).min(TOTAL_SAMPLES);
        block_events.clear();
        while ev_idx < events.len() && events[ev_idx].sample < end {
            block_events.push(events[ev_idx].event);
            ev_idx += 1;
        }
        engine.process(
            patch,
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

fn main() {
    let out_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "assets".to_string());
    let wav_path = format!("{out_dir}/v12_showcase.wav");
    let tel_path = format!("{out_dir}/v12_telemetry.json");

    println!("Building 64-table band-limited Peak v1.2 wavetable bank...");
    let bank = Bank::generate(0xF9D5_0B42_68A5_C612);

    // 1) Genuine TnT Sadtouch .syx (decoded with exact Peak v1.2 offsets + 6 mod matrix slots!)
    let (_, mut sadtouch) = parse_syx_patch(TNT_SADTOUCH_SYX).expect("parse TnTSadtouch.syx");
    sadtouch.set(P::ReverbType, 2.0);
    sadtouch.set(P::ReverbSize, 0.88);
    sadtouch.set(P::ReverbMix, 0.52);
    sadtouch.set(P::ChorusType, 1.0);
    sadtouch.set(P::Volume, -2.5);
    sadtouch.sanitise();

    let t = |sec: f32| -> usize { ((sec * SR as f32) as usize).min(TOTAL_SAMPLES - 1) };

    // Chord progression in D minor (92 BPM, 1 bar = 2.6087s, 2 bars = 5.217s)
    // Dm9 -> Bbmaj7 -> Gm9 -> A7sus4 -> Dm9
    let chords: &[(f32, f32, &[u8])] = &[
        (0.2, 5.2, &[50, 57, 60, 64, 65]),   // Dm9
        (5.4, 10.2, &[46, 53, 57, 62, 65]),  // Bbmaj7
        (10.4, 15.2, &[43, 50, 53, 57, 62]), // Gm9
        (15.4, 20.2, &[45, 52, 55, 62, 64]), // A7sus4
        (20.4, 25.2, &[50, 57, 60, 64, 65]), // Dm9
        (25.4, 30.2, &[46, 53, 57, 62, 65]), // Bbmaj7
        (30.4, 35.2, &[43, 50, 53, 57, 62]), // Gm9
        (35.4, 40.4, &[45, 52, 55, 61, 64]), // A7
        (40.6, 46.2, &[50, 57, 62, 64, 69]), // Dm(add9) finale
    ];

    let mut pad_ev = Vec::new();
    for &(s, e, notes) in chords {
        for &n in notes {
            pad_ev.push(ScheduledEvent {
                sample: t(s),
                event: Event::NoteOn {
                    note: n,
                    velocity: 0.78,
                },
            });
            pad_ev.push(ScheduledEvent {
                sample: t(e),
                event: Event::NoteOff { note: n },
            });
        }
    }

    // 2) Sub Drone Bass (2x oversampled OTA 24dB + Pre/Post Dist)
    let bass_notes: &[(f32, f32, u8)] = &[
        (0.2, 5.2, 38),   // D2
        (5.4, 10.2, 34),  // Bb1
        (10.4, 15.2, 31), // G1
        (15.4, 20.2, 33), // A1
        (20.4, 25.2, 38), // D2
        (25.4, 30.2, 34), // Bb1
        (30.4, 35.2, 31), // G1
        (35.4, 40.4, 33), // A1
        (40.6, 46.0, 38), // D2
    ];
    let mut bass_ev = Vec::new();
    for &(s, e, n) in bass_notes {
        bass_ev.push(ScheduledEvent {
            sample: t(s),
            event: Event::NoteOn {
                note: n,
                velocity: 0.88,
            },
        });
        bass_ev.push(ScheduledEvent {
            sample: t(e),
            event: Event::NoteOff { note: n },
        });
    }

    // 3) Expressive CS-80 / Blade Runner Brass Lead (Unison + Aftertouch + Pitch Bend + ModWheel)
    let melody: &[(f32, f32, u8, f32)] = &[
        // Phrase 1 (10.5s - 20.2s): Iconic soulful minor brass lines
        (10.6, 12.6, 69, 0.88), // A4
        (12.6, 13.4, 67, 0.82), // G4
        (13.4, 15.2, 65, 0.90), // F4
        (15.6, 17.6, 64, 0.86), // E4
        (17.6, 18.4, 62, 0.84), // D4
        (18.4, 20.1, 69, 0.92), // A4
        // Phrase 2 (30.5s - 41.8s): High-octave soaring climax
        (30.6, 32.8, 74, 0.95), // D5
        (32.8, 33.6, 72, 0.88), // C5
        (33.6, 35.2, 74, 0.92), // D5
        (35.5, 37.6, 77, 0.98), // F5
        (37.6, 38.6, 76, 0.92), // E5
        (38.6, 40.3, 73, 0.94), // C#5
        (40.6, 44.2, 74, 0.90), // D5 resolution
    ];
    let mut lead_ev = Vec::new();
    for &(s, e, n, vel) in melody {
        lead_ev.push(ScheduledEvent {
            sample: t(s),
            event: Event::NoteOn {
                note: n,
                velocity: vel,
            },
        });
        // Expressive aftertouch swell on long notes
        let dur = e - s;
        for step in 0..16 {
            let frac = step as f32 / 15.0;
            let at = (frac * std::f32::consts::PI).sin().max(0.0).powf(1.3) * 0.92;
            let mw = if s > 30.0 { 0.65 * at } else { 0.25 * at };
            lead_ev.push(ScheduledEvent {
                sample: t(s + frac * dur),
                event: Event::Aftertouch { value: at },
            });
            lead_ev.push(ScheduledEvent {
                sample: t(s + frac * dur),
                event: Event::ModWheel { value: mw },
            });
        }
        lead_ev.push(ScheduledEvent {
            sample: t(e),
            event: Event::NoteOff { note: n },
        });
    }

    // 4) Oxford Vsync + 60-Wavetable + FM Triangle 16th-note Arpeggio (20.4s - 40.4s)
    let arp_bars: &[(f32, f32, &[u8])] = &[
        (20.4, 25.2, &[50, 57, 62, 64, 65, 64, 62, 57]),
        (25.4, 30.2, &[46, 53, 58, 62, 65, 62, 58, 53]),
        (30.4, 35.2, &[43, 50, 55, 58, 62, 58, 55, 50]),
        (35.4, 40.4, &[45, 52, 57, 61, 64, 61, 57, 52]),
    ];
    let step_s = 60.0 / 92.0 / 4.0; // 16th note at 92 BPM (~0.163s)
    let mut arp_ev = Vec::new();
    for &(start, end, pat) in arp_bars {
        let mut cur = start;
        let mut k = 0usize;
        while cur + step_s * 0.5 < end {
            let n = pat[k % pat.len()];
            let vel = if k % 4 == 0 { 0.92 } else { 0.68 };
            let mw = ((cur - 20.4) / 20.0).clamp(0.0, 1.0);
            arp_ev.push(ScheduledEvent {
                sample: t(cur),
                event: Event::ModWheel { value: mw },
            });
            arp_ev.push(ScheduledEvent {
                sample: t(cur),
                event: Event::NoteOn {
                    note: n,
                    velocity: vel,
                },
            });
            arp_ev.push(ScheduledEvent {
                sample: t((cur + step_s * 0.65).min(end)),
                event: Event::NoteOff { note: n },
            });
            cur += step_s;
            k += 1;
        }
    }

    // 5) Shimmer Wavetable Finale Pad (30.4s - 46.5s)
    let mut shim_ev = Vec::new();
    for &(s, e, notes) in &chords[6..] {
        for &n in notes {
            shim_ev.push(ScheduledEvent {
                sample: t(s),
                event: Event::NoteOn {
                    note: n + 12,
                    velocity: 0.65,
                },
            });
            shim_ev.push(ScheduledEvent {
                sample: t(e),
                event: Event::NoteOff { note: n + 12 },
            });
        }
    }

    println!("Rendering Track 1: TnT Sadtouch (.syx + 6-slot Mod Matrix)...");
    let (pad_l, pad_r, v_pad) = render_track(&bank, &sadtouch, pad_ev);
    println!("Rendering Track 2: 2x Oversampled OTA 24dB Sub Drone...");
    let (bass_l, bass_r, v_bass) = render_track(&bank, &sub_drone_patch(), bass_ev);
    println!("Rendering Track 3: CS-80 Brass Lead (Unison + Ensemble + Dattorro Hall)...");
    let (lead_l, lead_r, v_lead) = render_track(&bank, &cs80_brass_lead_patch(), lead_ev);
    println!("Rendering Track 4: Oxford Vsync + 60-Wavetable + FM Triangle Arp...");
    let (arp_l, arp_r, v_arp) = render_track(&bank, &vsync_wavetable_arp_patch(), arp_ev);
    println!("Rendering Track 5: Shimmer & Choral Wavetable Air Pad...");
    let (shim_l, shim_r, v_shim) = render_track(&bank, &shimmer_pad_patch(), shim_ev);

    // Master mix + gentle mastering limiter & fade-out
    let mut mix_l = vec![0.0f32; TOTAL_SAMPLES];
    let mut mix_r = vec![0.0f32; TOTAL_SAMPLES];
    let mut peak = 0.0f32;
    for i in 0..TOTAL_SAMPLES {
        let mut l = pad_l[i] * 0.72
            + bass_l[i] * 0.78
            + lead_l[i] * 0.92
            + arp_l[i] * 0.66
            + shim_l[i] * 0.52;
        let mut r = pad_r[i] * 0.72
            + bass_r[i] * 0.78
            + lead_r[i] * 0.92
            + arp_r[i] * 0.66
            + shim_r[i] * 0.52;

        // Smooth fade-out over the last 2.2s
        let sec = i as f32 / SR as f32;
        if sec > DURATION_S - 2.2 {
            let fade = ((DURATION_S - sec) / 2.2).clamp(0.0, 1.0);
            let env = fade * fade;
            l *= env;
            r *= env;
        }
        // Soft analog mastering saturation
        l = (l * 1.15).tanh() * 0.94;
        r = (r * 1.15).tanh() * 0.94;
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
    f.write_all(&1u16.to_le_bytes()).unwrap(); // PCM
    f.write_all(&2u16.to_le_bytes()).unwrap(); // stereo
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

    // Write per-frame (30 fps) telemetry JSON for hardware OLED/LED/VU synchronization
    let fps = 30usize;
    let total_frames = (DURATION_S * fps as f32) as usize;
    let mut tel = File::create(&tel_path).expect("create telemetry");
    writeln!(tel, "[").unwrap();
    for frame in 0..total_frames {
        let s0 = (frame * SR) / fps;
        let blk = (s0 / BLOCK).min(v_pad.len() - 1);
        let voices = (v_pad[blk] + v_bass[blk] + v_lead[blk] + v_arp[blk] + v_shim[blk]).min(8);
        let comma = if frame + 1 < total_frames { "," } else { "" };
        writeln!(tel, "  {{\"frame\":{frame},\"voices\":{voices}}}{comma}").unwrap();
    }
    writeln!(tel, "]").unwrap();

    println!("Rendered {wav_path} ({DURATION_S:.1}s, peak={peak:.3}, norm={norm:.3})");
}
