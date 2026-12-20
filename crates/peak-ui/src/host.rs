//! The interface between the panel and whatever hosts it: the plugin wrapper or
//! the standalone panel renderer.
//!
//! The panel never touches the filesystem or the audio engine directly; it asks
//! the host for values and hands back edits.

use peak_core::firmware::FwKind;
use peak_core::P;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Osc,
    Filter,
    Env,
    Lfo,
    Fx,
    Voice,
}

/// What the plugin knows about the linked firmware. Serialised with the
/// session so reopening a project can relink without asking again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FirmwareStamp {
    pub version_label: String,
    pub sha_short: String,
    pub kind: FwKind,
    pub verified: bool,
    pub messages: usize,
    pub bytes: usize,
    /// Last known location, used to relink silently when it still resolves.
    pub path: Option<String>,
}

impl FirmwareStamp {
    pub fn from_image(image: &peak_core::FirmwareImage, path: Option<String>) -> Self {
        Self {
            version_label: image.version_label(),
            sha_short: image.sha_short(),
            kind: image.kind,
            verified: image.known.is_some(),
            messages: image.messages,
            bytes: image.bytes,
            path,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkStatus {
    Idle,
    Working,
    Failed(String),
}

/// A host-side panel model. Implemented by the plugin editor and by the
/// standalone preview.
pub trait PanelHost {
    fn value(&self, param: P) -> f32;
    fn set(&mut self, param: P, value: f32);
    /// Wrap a group of edits in host automation begin/end calls.
    fn begin_edit(&mut self, _param: P) {}
    fn end_edit(&mut self, _param: P) {}

    /// A copy of the stamp: the plugin keeps it behind a mutex, so a borrow
    /// cannot outlive the call.
    fn firmware(&self) -> Option<FirmwareStamp>;
    fn link_status(&self) -> LinkStatus;

    /// Start validating `path` and building the bank. Must not block.
    fn link_path(&mut self, path: &str);
    /// Same, for a file dropped onto the panel.
    fn link_bytes(&mut self, name: &str, bytes: &[u8]);

    /// One cycle of the current oscillator shape, for the scope.
    fn scope_wave(&self) -> Vec<f32>;
    /// The five wavetable columns for the per-oscillator viewer. Empty when no
    /// firmware bank is linked.
    fn wavetable(&self, _wave: usize, _samples: usize) -> Vec<Vec<f32>> {
        Vec::new()
    }
    fn active_voices(&self) -> usize;
    fn max_voices(&self) -> usize;
    /// Presets offered by the host, in display order. Empty when the host has
    /// no preset support, in which case the panel hides the browser.
    fn preset_names(&self) -> Vec<String> {
        Vec::new()
    }
    /// Index into `preset_names` of the preset that is currently loaded.
    fn preset_index(&self) -> usize {
        0
    }
    /// Load every parameter of preset `index`, as one host automation gesture.
    fn select_preset(&mut self, _index: usize) {}
    /// Store the current parameters as a user preset. Returns the name that was
    /// written, or an error to show in the display.
    fn store_preset(&mut self) -> Result<String, String> {
        Err("this host cannot store presets".to_string())
    }
    fn preset_name(&self) -> String;
    fn set_preset_name(&mut self, _name: String) {}

    /// True when the host has an engine that can actually make sound; the
    /// preview renders the same panel but reports silence.
    fn is_live(&self) -> bool {
        true
    }

    /// Returns 256x64 monochrome OLED display pixels (0..255 per pixel) if an emulator or display model is active.
    fn oled_pixels(&self) -> Option<Vec<u8>> {
        None
    }

    /// Bitmask of currently active voices (bits 0..7 for voices 1..8).
    fn voice_led_mask(&self) -> u8 {
        let active = self.active_voices().min(8);
        if active == 0 {
            0
        } else {
            (1u8 << active) - 1
        }
    }

    /// Returns (is_emulating, instruction_cycles).
    fn emulator_status(&self) -> (bool, u64) {
        (self.firmware().is_some(), 0)
    }

    /// Import a raw `.syx` patch file and activate it. Returns the patch name.
    fn import_syx(&mut self, _data: &[u8]) -> Result<String, String> {
        Err("this host cannot import .syx presets".to_string())
    }

    /// True when running in standalone mode where the user can pick a MIDI input device.
    fn midi_selector_supported(&self) -> bool {
        false
    }

    /// Currently connected standalone MIDI input port name, if any.
    fn current_midi_input(&self) -> Option<String> {
        None
    }

    /// Live list of available OS MIDI input port names.
    fn list_midi_inputs(&self) -> Vec<String> {
        Vec::new()
    }

    /// Switch the active standalone MIDI input port (`None` disconnects).
    fn select_midi_input(&mut self, _name: Option<&str>) -> Result<(), String> {
        Ok(())
    }
}

/// UI-only state: text field contents, which knob is being dragged, drag & drop
/// bookkeeping.
#[derive(Default)]
pub struct PanelState {
    pub path_input: String,
    pub engaged: Option<P>,
    pub drag_start: Option<(P, f32)>,
    pub hovered: Option<P>,
    pub gate_error: Option<String>,
    pub link_attempted: bool,
    pub show_help: bool,
    /// Result of the last store action, shown in the display until the next one.
    pub preset_msg: Option<String>,
    pub import_syx_open: bool,
    pub syx_path_input: String,
    /// Non-blocking result slot for the native OS `.syx` file dialog (Windows/Linux).
    /// `None` inside the mutex means the dialog is still open; `Some(picked)` means it finished.
    pub syx_picker_slot: Option<Arc<Mutex<Option<Option<PathBuf>>>>>,
    /// 0 = Filter / Mod Env 1, 1 = Mod Env 2.
    pub mod_env_tab: usize,
    pub midi_menu_open: bool,
    pub midi_ports: Vec<String>,
    pub midi_error: Option<String>,
}

impl PanelState {
    pub fn new() -> Self {
        Self::default()
    }
}
