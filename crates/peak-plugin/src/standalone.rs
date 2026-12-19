//! Start-up arguments and live MIDI input selector for the standalone application.
//!
//! NIH-plug's standalone wrapper defaults to `--sample-rate 48000`. On Windows,
//! WASAPI in shared mode only accepts the rate the output device is currently
//! set to (Sound settings, or the audio interface's own control panel), so any
//! device not running at exactly 48 kHz failed with "The audio output device
//! does not support 2 audio channels at a sample rate of 48000 Hz ..." and the
//! standalone fell back to the silent dummy backend.
//!
//! When the user did not pass a sample rate, ask the output device for the rate
//! it is running at and pass that on. An explicit `-r`/`--sample-rate` always
//! wins.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crossbeam::channel::{bounded, Receiver, Sender};
use peak_core::Event;

static STANDALONE_ACTIVE: AtomicBool = AtomicBool::new(false);
static CLI_MIDI_SET: AtomicBool = AtomicBool::new(false);

/// True when the process was launched through the standalone entry point.
pub fn is_standalone() -> bool {
    STANDALONE_ACTIVE.load(Ordering::Relaxed)
}

/// The process arguments, with `--sample-rate <device rate>` appended when the
/// user gave no sample rate and the output device's rate can be determined.
pub fn args() -> Vec<String> {
    STANDALONE_ACTIVE.store(true, Ordering::Relaxed);
    let mut args: Vec<String> = std::env::args().collect();
    let options = args.get(1..).unwrap_or_default();
    if option_value(options, "", "--midi-input").is_some() {
        CLI_MIDI_SET.store(true, Ordering::Relaxed);
    }
    if let Some(rate) = device_sample_rate(&args) {
        eprintln!(
            "Using the output device's current sample rate of {rate} Hz \
             (override with --sample-rate)."
        );
        args.push("--sample-rate".to_string());
        args.push(rate.to_string());
    }
    args
}

/// Manages a live `midir` input connection in standalone mode, pushing parsed
/// MIDI events into a lock-free bounded channel drained by the audio thread.
pub struct StandaloneMidi {
    tx: Sender<Event>,
    conn: Mutex<Option<midir::MidiInputConnection<()>>>,
    current: Mutex<Option<String>>,
}

impl StandaloneMidi {
    /// Create a standalone MIDI manager and its lock-free audio-thread receiver.
    /// If no `--midi-input` CLI flag was passed, automatically connects to the
    /// first available OS MIDI input port (if any).
    pub fn new() -> (Self, Receiver<Event>) {
        let (tx, rx) = bounded(1024);
        let mgr = Self {
            tx,
            conn: Mutex::new(None),
            current: Mutex::new(None),
        };
        if !CLI_MIDI_SET.load(Ordering::Relaxed) {
            if let Some(first) = mgr.list_ports().into_iter().next() {
                let _ = mgr.select_port(Some(&first));
            }
        }
        (mgr, rx)
    }

    /// Currently connected MIDI input port name, or `None`.
    pub fn current_port(&self) -> Option<String> {
        self.current.lock().ok().and_then(|g| g.clone())
    }

    /// Enumerate currently available OS MIDI input ports.
    pub fn list_ports(&self) -> Vec<String> {
        let Ok(midi_in) = midir::MidiInput::new("ReplicantPeak-List") else {
            return Vec::new();
        };
        midi_in
            .ports()
            .iter()
            .filter_map(|p| midi_in.port_name(p).ok())
            .collect()
    }

    /// Switch the active MIDI input port on the GUI thread (`None` disconnects).
    pub fn select_port(&self, name: Option<&str>) -> Result<(), String> {
        // Drop any previous connection before opening the new one.
        if let Ok(mut guard) = self.conn.lock() {
            *guard = None;
        }
        if let Ok(mut cur) = self.current.lock() {
            *cur = None;
        }

        let Some(target) = name else {
            let _ = self.tx.try_send(Event::AllNotesOff);
            return Ok(());
        };

        let midi_in = midir::MidiInput::new("ReplicantPeak-MIDI")
            .map_err(|e| format!("MIDI init failed: {e}"))?;
        let port = midi_in
            .ports()
            .into_iter()
            .find(|p| midi_in.port_name(p).as_deref() == Ok(target))
            .ok_or_else(|| format!("MIDI port not found: {target}"))?;

        let tx = self.tx.clone();
        let conn = midi_in
            .connect(
                &port,
                "replicant-peak-in",
                move |_stamp, msg, _| {
                    if let Some(ev) = parse_midi_bytes(msg) {
                        let _ = tx.try_send(ev);
                    }
                },
                (),
            )
            .map_err(|e| format!("Failed to open '{target}': {e}"))?;

        if let Ok(mut guard) = self.conn.lock() {
            *guard = Some(conn);
        }
        if let Ok(mut cur) = self.current.lock() {
            *cur = Some(target.to_string());
        }
        Ok(())
    }
}

/// Convert raw MIDI 1.0 channel message bytes into a `peak_core::Event`.
pub fn parse_midi_bytes(msg: &[u8]) -> Option<Event> {
    let status = *msg.first()? & 0xF0;
    match status {
        0x80 if msg.len() >= 3 => Some(Event::NoteOff {
            note: msg[1] & 0x7F,
        }),
        0x90 if msg.len() >= 3 => {
            let note = msg[1] & 0x7F;
            let vel = msg[2] & 0x7F;
            if vel == 0 {
                Some(Event::NoteOff { note })
            } else {
                Some(Event::NoteOn {
                    note,
                    velocity: vel as f32 / 127.0,
                })
            }
        }
        0xB0 if msg.len() >= 3 => {
            let cc = msg[1] & 0x7F;
            let val = msg[2] & 0x7F;
            match cc {
                1 => Some(Event::ModWheel {
                    value: val as f32 / 127.0,
                }),
                120 | 123 => Some(Event::AllNotesOff),
                _ => None,
            }
        }
        0xD0 if msg.len() >= 2 => Some(Event::Aftertouch {
            value: (msg[1] & 0x7F) as f32 / 127.0,
        }),
        0xE0 if msg.len() >= 3 => {
            let lsb = (msg[1] & 0x7F) as u16;
            let msb = (msg[2] & 0x7F) as u16;
            let raw = ((msb << 7) | lsb) as f32;
            let bipolar = (raw / 8192.0) - 1.0;
            Some(Event::PitchBend {
                normalized: bipolar.clamp(-1.0, 1.0),
            })
        }
        _ => None,
    }
}

#[cfg(target_os = "windows")]
fn device_sample_rate(args: &[String]) -> Option<u32> {
    use cpal::traits::{DeviceTrait, HostTrait};

    let options = args.get(1..).unwrap_or_default();
    if option_value(options, "-r", "--sample-rate").is_some()
        || options
            .iter()
            .any(|a| matches!(a.as_str(), "-h" | "--help" | "-V" | "--version"))
    {
        return None;
    }
    // Only WASAPI (`auto` falls through to it when JACK is not running) opens a
    // cpal output device; JACK uses the server's rate and dummy has no device.
    if let Some(backend) = option_value(options, "-b", "--backend") {
        if backend != "auto" && backend != "wasapi" {
            return None;
        }
    }

    let host = cpal::host_from_id(cpal::HostId::Wasapi).ok()?;
    let device = match option_value(options, "", "--output-device") {
        Some(name) => host
            .output_devices()
            .ok()?
            .find(|d| d.name().map(|n| n == name).unwrap_or(false))?,
        None => host.default_output_device()?,
    };
    Some(device.default_output_config().ok()?.sample_rate().0)
}

#[cfg(not(target_os = "windows"))]
fn device_sample_rate(_args: &[String]) -> Option<u32> {
    None
}

/// The value of `--long <value>`, `--long=<value>`, `-s <value>` or `-s<value>`.
/// Pass an empty `short` for options without a short form.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn option_value(options: &[String], short: &str, long: &str) -> Option<String> {
    let mut iter = options.iter();
    while let Some(arg) = iter.next() {
        if arg == long || (!short.is_empty() && arg == short) {
            return iter.next().cloned();
        }
        if let Some(value) = arg.strip_prefix(long).and_then(|r| r.strip_prefix('=')) {
            return Some(value.to_string());
        }
        if !short.is_empty() && !arg.starts_with("--") {
            if let Some(value) = arg.strip_prefix(short).filter(|v| !v.is_empty()) {
                return Some(value.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{option_value, parse_midi_bytes};
    use peak_core::Event;

    #[test]
    fn parses_core_midi_messages() {
        assert!(matches!(
            parse_midi_bytes(&[0x90, 60, 127]),
            Some(Event::NoteOn { note: 60, velocity }) if (velocity - 1.0).abs() < 1e-4
        ));
        assert!(matches!(
            parse_midi_bytes(&[0x90, 60, 0]),
            Some(Event::NoteOff { note: 60 })
        ));
        assert!(matches!(
            parse_midi_bytes(&[0x80, 64, 0]),
            Some(Event::NoteOff { note: 64 })
        ));
        assert!(matches!(
            parse_midi_bytes(&[0xB0, 1, 127]),
            Some(Event::ModWheel { value }) if (value - 1.0).abs() < 1e-4
        ));
        assert!(matches!(
            parse_midi_bytes(&[0xB0, 123, 0]),
            Some(Event::AllNotesOff)
        ));
        assert!(matches!(
            parse_midi_bytes(&[0xE0, 0x00, 0x40]),
            Some(Event::PitchBend { normalized }) if normalized.abs() < 1e-4
        ));
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn finds_every_option_spelling() {
        for list in [
            &["--sample-rate", "44100"][..],
            &["--sample-rate=44100"],
            &["-r", "44100"],
            &["-r44100"],
            &["-b", "wasapi", "-r", "44100"],
        ] {
            assert_eq!(
                option_value(&args(list), "-r", "--sample-rate").as_deref(),
                Some("44100"),
                "{list:?}"
            );
        }
    }

    #[test]
    fn ignores_other_options() {
        let list = args(&[
            "-b",
            "dummy",
            "--period-size",
            "1024",
            "--output-device",
            "X",
        ]);
        assert_eq!(option_value(&list, "-r", "--sample-rate"), None);
        assert_eq!(
            option_value(&list, "", "--output-device").as_deref(),
            Some("X")
        );
        assert_eq!(
            option_value(&list, "-b", "--backend").as_deref(),
            Some("dummy")
        );
    }
}
