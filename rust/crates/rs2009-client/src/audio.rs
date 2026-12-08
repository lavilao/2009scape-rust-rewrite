//! The music engine: packed rev-530 MIDI tracks (cache index 6) synthesized
//! through a SoundFont (`rustysynth`) and streamed to the default audio
//! device via `cpal` — the same architecture as the 2009 Java client,
//! which fed the unpacked MIDI to `javax.sound.midi`.
//!
//! Failure modes are all soft: without a soundfont, without a cache or
//! without an audio device the engine becomes a no-op (the game stays
//! playable on headless CI machines). [`render_pcm`] renders tracks
//! offline for tests.
//!
//! Soundfont: GeneralUser GS (mrbumpy409/GeneralUser-GS, free license),
//! downloaded by `rs2009-launcher fetch-cache` into `<game>/data/soundfont.sf2`.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rs2009_protocol::cache::DiskCache;
use rs2009_protocol::music::{decode_track, MidiFile as PackedMidiFile};
use rustysynth::MidiFile;
use rustysynth::MidiFileSequencer;
use rustysynth::SoundFont;
use rustysynth::Synthesizer;
use rustysynth::SynthesizerSettings;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};

/// Commands for the audio thread.
enum Command {
    /// Play a decoded MIDI (loops).
    Play(Arc<MidiFile>),
    /// Stop playback (silence).
    Stop,
    /// Master gain, 0..=100.
    Volume(u32),
}

/// The shared render state the cpal callback pulls from.
struct Shared {
    sequencer: Mutex<Option<MidiFileSequencer>>,
    gain: AtomicU32,
}

impl Shared {
    fn render(&self, left: &mut [f32], right: &mut [f32]) {
        let mut seq = self.sequencer.lock().unwrap();
        let Some(seq) = seq.as_mut() else {
            left.fill(0.0);
            right.fill(0.0);
            return;
        };
        seq.render(left, right);
        let gain = self.gain.load(Ordering::Relaxed) as f32 / 100.0;
        if gain < 0.999 {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                *l *= gain;
                *r *= gain;
            }
        }
    }
}

/// Music track ids (cache index 6) used as defaults — the 2009-era ids.
pub mod track {
    /// The title-screen theme (login music).
    pub const SCAPE_MAIN: u16 = 0;
    /// The in-game default area track (Lumbridge).
    pub const NEWBIE_MELODY: u16 = 62;
}

/// The client's music player. `None`-like when audio is unavailable.
pub struct MusicEngine {
    sender: Option<mpsc::Sender<Command>>,
    /// The loaded soundfont path, when found.
    pub soundfont: Option<PathBuf>,
    _keep: Option<std::sync::Arc<Shared>>,
}

impl MusicEngine {
    /// Starts the engine: loads the soundfont, opens the audio device and
    /// spawns the audio thread. Soft-disables itself (no-op commands)
    /// when any piece is missing.
    pub fn start(cache_dir: Option<&Path>, mute: bool) -> Self {
        if mute {
            return Self::disabled();
        }
        let soundfont = find_soundfont(cache_dir);
        let Some(sf2) = soundfont.as_ref() else {
            tracing::info!("music: no soundfont found (run fetch-cache) — music disabled");
            return Self::disabled();
        };
        let Ok(font) = std::fs::File::open(sf2)
            .map_err(|err| err.to_string())
            .and_then(|mut f| SoundFont::new(&mut f).map_err(|err| err.to_string()))
        else {
            tracing::warn!("music: soundfont failed to load — music disabled");
            return Self::disabled();
        };
        let font = Arc::new(font);
        let (sender, receiver) = mpsc::channel::<Command>();
        // try the default output device
        let host = cpal::default_host();
        let device = host.default_output_device();
        let Some(device) = device else {
            tracing::info!("music: no audio device — music disabled");
            return Self {
                sender: Some(sender),
                soundfont: soundfont.clone(),
                _keep: None,
            };
        };
        let config = device
            .default_output_config()
            .expect("default output config");
        let sample_rate = config.sample_rate() as i32;
        let settings = SynthesizerSettings::new(sample_rate);
        let Ok(synth) = Synthesizer::new(&font, &settings) else {
            return Self::disabled();
        };
        let shared = Arc::new(Shared {
            sequencer: Mutex::new(None),
            gain: AtomicU32::new(70),
        });
        let stream_shared = Arc::clone(&shared);
        let channels = config.channels() as usize;
        let stream = device
            .build_output_stream(
                config.into(),
                move |data: &mut [f32], _| match channels {
                    2 => {
                        let n = data.len() / 2;
                        let (left, right) = data.split_at_mut(n);
                        let mut l = vec![0f32; n];
                        let mut r = vec![0f32; n];
                        stream_shared.render(&mut l, &mut r);
                        for (dst, (l, r)) in data.iter_mut().zip(l.iter().zip(r.iter())) {
                            *dst = (*l + *r) * 0.5;
                        }
                    }
                    1 => {
                        let mut l = vec![0f32; data.len()];
                        let mut r = vec![0f32; data.len()];
                        stream_shared.render(&mut l, &mut r);
                        for (dst, (l, r)) in data.iter_mut().zip(l.iter().zip(r.iter())) {
                            *dst = (*l + *r) * 0.5;
                        }
                    }
                    _ => data.fill(0.0),
                },
                |err| tracing::warn!(%err, "audio stream error"),
                None,
            )
            .expect("build audio stream");
        stream.play().expect("start audio stream");
        // keep the stream alive for the process lifetime
        std::mem::forget(stream);

        // command pump: applies Play/Stop/Volume to the shared sequencer
        let cmd_shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("rs2009-music".into())
            .spawn(move || {
                let shared = cmd_shared;
                while let Ok(cmd) = receiver.recv() {
                    match cmd {
                        Command::Play(midi) => {
                            let synth = Synthesizer::new(&font, &settings).expect("synth");
                            let seq = MidiFileSequencer::new(synth);
                            let mut guard = shared.sequencer.lock().unwrap();
                            *guard = Some(seq);
                            if let Some(seq) = guard.as_mut() {
                                seq.play(&midi, true);
                            }
                        }
                        Command::Stop => {
                            let mut guard = shared.sequencer.lock().unwrap();
                            *guard = None;
                        }
                        Command::Volume(v) => {
                            shared.gain.store(v.min(100), Ordering::Relaxed);
                        }
                    }
                }
            })
            .ok();

        Self {
            sender: Some(sender),
            soundfont,
            _keep: Some(Arc::clone(&shared)),
        }
    }

    fn disabled() -> Self {
        Self {
            sender: None,
            soundfont: None,
            _keep: None,
        }
    }

    /// Whether playback is active (device + soundfont present).
    pub fn active(&self) -> bool {
        self._keep.is_some()
    }

    /// Plays one packed music file from the cache.
    pub fn play(&self, cache: &DiskCache, file: u16) -> bool {
        let Some(sender) = &self.sender else {
            return false;
        };
        let data = match cache.read_data(6, file) {
            Ok(d) => d,
            Err(_) => return false,
        };
        let midi = match decode_track(&data) {
            Ok(m) => m,
            Err(err) => {
                tracing::warn!(file, err, "music decode failed");
                return false;
            }
        };
        match midi_bytes_to_midi_file(&midi.bytes) {
            Some(file) => sender.send(Command::Play(Arc::new(file))).is_ok(),
            None => false,
        }
    }

    pub fn stop(&self) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(Command::Stop);
        }
    }

    pub fn set_volume(&self, volume: u32) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(Command::Volume(volume));
        }
    }
}

/// Parses decoded packed-track bytes into a `rustysynth` MIDI file.
pub fn midi_bytes_to_midi_file(bytes: &[u8]) -> Option<MidiFile> {
    MidiFile::new(&mut Cursor::new(bytes.to_vec())).ok()
}

/// Candidate soundfont locations (the launcher downloads to
/// `<game>/data/soundfont.sf2`; the override env wins).
fn find_soundfont(cache_dir: Option<&Path>) -> Option<PathBuf> {
    if let Ok(path) = std::env::var("RS2009_SOUNDFONT") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let cache_dir = cache_dir?;
    // the launcher downloads to <game>/data/soundfont.sf2 while the cache
    // lives at <game>/<cache_path>/ — cover both relative positions
    let candidates = [
        cache_dir.join("soundfont.sf2"),
        cache_dir.join("..").join("soundfont.sf2"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

/// Renders one cache music file offline to mono f32 PCM (test path; no
/// audio device needed). Returns at most `max_seconds` of audio.
pub fn render_pcm(
    cache_dir: &Path,
    soundfont: &Path,
    file: u16,
    max_seconds: f64,
) -> Result<Vec<f32>, String> {
    let cache = DiskCache::open(cache_dir).map_err(|e| e.to_string())?;
    let data = cache.read_data(6, file).map_err(|e| e.to_string())?;
    let packed: PackedMidiFile = decode_track(&data)?;
    let midi = midi_bytes_to_midi_file(&packed.bytes).ok_or("midi parse")?;
    let mut font_file = std::fs::File::open(soundfont).map_err(|e| e.to_string())?;
    let font = Arc::new(SoundFont::new(&mut font_file).map_err(|e| e.to_string())?);
    let settings = SynthesizerSettings::new(22_050);
    let synth = Synthesizer::new(&font, &settings).map_err(|e| e.to_string())?;
    let seq = MidiFileSequencer::new(synth);
    let seq = Mutex::new(seq);
    let m = Arc::new(midi);
    seq.lock().unwrap().play(&m, true);
    let max_frames = (22_050.0 * max_seconds) as usize;
    let mut out = Vec::with_capacity(max_frames);
    let chunk = 4096;
    while out.len() < max_frames {
        let mut left = vec![0f32; chunk];
        let mut right = vec![0f32; chunk];
        {
            // the sequencer emits silence once the track ends
            seq.lock().unwrap().render(&mut left, &mut right);
        }
        for (l, r) in left.iter().zip(right.iter()) {
            out.push((l + r) * 0.5);
            if out.len() >= max_frames {
                break;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_engine_is_a_noop() {
        let engine = MusicEngine::start(None, true);
        assert!(!engine.active());
        engine.stop(); // must not panic
        engine.set_volume(50);
    }

    /// Cache-gated (ignored): renders the title theme offline and asserts
    /// the synth actually produces sound. Requires RS2009_CACHE and
    /// RS2009_SOUNDFONT.
    #[test]
    #[ignore]
    fn renders_a_real_track_offline() {
        let cache = std::env::var("RS2009_CACHE").expect("RS2009_CACHE");
        let sf2 = std::env::var("RS2009_SOUNDFONT").expect("RS2009_SOUNDFONT");
        let pcm = render_pcm(
            std::path::Path::new(&cache),
            std::path::Path::new(&sf2),
            track::SCAPE_MAIN,
            3.0,
        )
        .expect("render");
        assert!(pcm.len() > 22_050, "at least one second of audio");
        let peak = pcm.iter().fold(0f32, |a, v| a.max(v.abs()));
        assert!(peak > 0.003, "non-silence (peak {peak})");
        let rms = (pcm.iter().map(|v| v * v).sum::<f32>() / pcm.len() as f32).sqrt();
        assert!(rms > 0.001, "audible energy (rms {rms})");
    }
}
