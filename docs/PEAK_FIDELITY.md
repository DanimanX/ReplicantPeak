# Peak fidelity notes

This release is a deliberate architecture pass, not a claim that ReplicantPeak is
a bit-exact model of a Novation Peak. The Peak's oscillators run on an FPGA at a
24 MHz carrier, its filter and drive stages are analogue, and its wavetables and
factory patch bank are proprietary. None of that is present in the firmware
`.syx` the plugin links, so a literal 1:1 clone is not possible from the public
material. What *is* documented is the voice architecture, and that is what this
release follows.

## Sources used

- Novation, *Peak 1.2 Manual* (English), especially the oscillator, LFO,
  envelope, filter, FX and appendix chapters:
  <https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/Peak%201.2%20Manual%20-%20English.pdf>
- Novation, *Peak* product page and feature list:
  <https://novationmusic.com/en/synths/peak>
- Novation, *Peak appendix* / MIDI parameter list:
  <https://userguides.novationmusic.com/hc/en-gb/articles/25494651392146-Peak-appendix>
- Sound On Sound, *Novation Peak* review:
  <https://www.soundonsound.com/reviews/novation-peak>
- MIDI CC/NRPN reference: <https://midi.guide/d/novation/summit-and-peak/>

## What changed

### Oscillators

Peak has three “New Oxford” numerically controlled oscillators per voice. Each
one selects a waveform (sine, triangle, saw, pulse, or one of 60 wavetables) and
a bipolar SHAPE amount. The 60 wavetables are each a bank of five waveforms, and
SHAPE interpolates across those five columns.

ReplicantPeak now models that structure directly:

- Every table stores **five band-limited frames per mip level**.
- The existing `WAVE` parameter selects the table; the new `SHAPE` parameter is
  bipolar, with 0 at the middle column. The panel's scope drags SHAPE and the
  wave strip selects the table.
- The eight factory tables are original procedural approximations. They are not
  Novation's data and are not labelled as such.
- The four user tables are still derived from the firmware digest, now with
  five correlated frames each.
- `FINE` is ±100 cents, matching the hardware. `COARSE` keeps the existing ±24
  semitone range as a combined Range + Coarse control; adding a separate foot
  range switch would need another oscillator parameter and panel control.
- Free-running phase on note-on, slow **Drift**, and static per-oscillator
  **Diverge** reproduce the analogue character of the NCO bank.
- **FM O1>O2** and **FM O2>O3** are phase-modulation routes, matching Peak's
  documented FM destinations.

Not modelled: Vsync (the virtual-oscillator sync algorithm is not documented in
enough detail to reproduce honestly), the 60 factory wavetables, Saw Density /
Density Detune, fixed-note mode, and the alternative tuning tables.

### Filter

Peak's filter is a resonant multi-mode design with LP, BP and HP shapes and a
12/24 dB per octave slope switch, plus pre-filter overdrive, envelope amount,
LFO 1 depth, Osc 3 audio-rate modulation and key tracking.

ReplicantPeak now exposes six modes in the original preset order:

`LP 12`, `LP 24`, `BP 12`, `HP 24`, `BP 24`, `HP 12`

The 24 dB modes cascade two topology-preserving state-variable stages. The
filter section also exposes `OSC3 MOD` (audio-rate Osc 3 → cutoff) and
`NOISE LP` (the noise generator's own low-pass). Overdrive remains pre-filter,
and the global distortion remains post-VCA, as on the hardware.

The filter is still a digital SVF, not a component-level model of Peak's
analogue filter. The resonance curve and drive are tuned by ear, not measured
against a unit.

### Envelopes

Peak has an Amp envelope and two modulation envelopes, all AHDSR (attack, hold,
decay, sustain, release). This release adds **HOLD** to the amp and filter
envelopes and keeps the exponential decay/release shape. The two-mod-envelope
and 16-slot modulation matrix are not exposed by the current parameter set; the
filter envelope remains the dedicated filter modulator.

### LFOs

Peak's panel LFOs are per voice, free-running by default, with triangle, saw,
square and sample-and-hold shapes, a fade-in time, and optional key sync.

ReplicantPeak now gives every voice its own LFO 1 and LFO 2, starts them at a
free-running phase, adds **S&H**, adds **FADE** (0–5 s), and sums both LFOs when
they share a destination. The destination set remains Pitch, Filter, Shape and
Amp.

### Voice and FX

- 8 voices by default, up to 16 (the Peak is 8; the Summit is 16).
- Per-voice panning is now very narrow, so width comes from chorus/delay rather
  than from an artificial alternating pan.
- Ring modulation is still `Osc 1 × Osc 2`.
- The FX chain remains distortion → chorus → delay → reverb, with the same
  controls as before.

## v1.2.0 Fidelity Overhaul

In **v1.2.0**, ReplicantPeak closes most of the architectural and tonal gaps listed
in v1.0.x while remaining transparent about what cannot be cloned 1:1 from public
material:

- **2× Polyphase Half-Band Oversampling**: wraps the per-voice non-linear chain
  (NCOs, Vsync, FM triangle, pre-filter overdrive, OTA filter, post-filter distortion)
  and the global post-VCA distortion stage to suppress digital aliasing.
- **All 3 Analogue Distortion Stages & Upgraded OTA Filter**: adds per-voice
  **Post-Filter Distortion**, gentle per-stage OTA saturation in 24 dB mode,
  resonance bass-drop compensation, and per-voice DC blocking.
- **New Oxford Oscillators**: adds **Vsync** (virtual oscillator hard-sync),
  dedicated **Saw Density & Density Detune**, **FM 3→1**, a **64-table × 5-frame**
  band-limited wavetable bank (4 classic NCOs + 56 Peak-inspired procedural tables
  + 4 firmware-seeded user tables), and user `.wav` wavetable import.
- **Modulation, Unison & Expression**: adds a **16-slot Modulation Matrix**
  (`src1 × src2 × depth → dest`), **Mod Env 2 (AHDSR)**, global **LFO 3 & 4**,
  **Unison (1–8 voices)** with detune & stereo spread, **Voice Modes**
  (`POLY`, `POLY 2`, `MONO`, `MONO LG`), **Animate 1 & 2**, and MIDI
  **Velocity / Mod Wheel (CC1) / Aftertouch**.
- **Studio FX Overhaul**: **Modulated Jon Dattorro Figure-8 Plate/Hall Reverb**
  (`Small / Medium / Large`, pre-delay, HF/LF damping), **Multi-Tap BBD / 3-Phase
  Ensemble Chorus**, and **Stereo Ratio Tape Delay** with smooth time slewing.
- **Exact `.syx` Single Patch Importer**: updated to decode the verified 527-byte
  Novation Peak/Summit SysEx layout (including split 8-bit parameters, pre/post
  drive, envelopes, LFO 1–4, FX modes, and all 16 Mod Matrix slots; credit to
  community reverse-engineering documentation in issue #11).

## What “1:1” would still require

1. Novation's proprietary 60 factory wavetable ROM waveforms (never redistributed
   here; ReplicantPeak ships original procedural approximations + `.wav` import).
2. Component-level SPICE/measured circuit captures of the physical OTA filter,
   VCA, and diode stages from a calibrated hardware unit.
3. Hardware arpeggiator, alternative microtuning tables, and Summit dual-filter
   multitimbral mode.

The implementation stays intentionally honest about these boundaries: the signal
topology, SysEx mapping, modulation routing, and parameter scaling follow the
hardware closely, while the analogue transfer curves and factory wavetables are
original approximations.
