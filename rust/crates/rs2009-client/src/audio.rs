//! The music engine: packed rev-530 MIDI tracks (cache indexes 6 and 11)
//! synthesized through a SoundFont (`rustysynth`) and streamed to the
//! default audio device via `cpal` — the same architecture as the 2009
//! Java client, which fed the unpacked MIDI to `javax.sound.midi`.
//!
//! Layers:
//! * area music — the track for the player's region (see [`crate::music_tracks`]),
//!   looping, swapped when the player crosses an area boundary
//! * jingles — short index-11 interludes (level up, quest complete) that
//!   play once, then the area track resumes automatically
//! * jukebox — a manually picked track (loops until the next area change)
//!
//! Failure modes are all soft: without a soundfont, without a cache or
//! without an audio device the engine becomes a no-op (the game stays
//! playable on headless CI machines). [`render_pcm`] renders tracks
//! offline for tests.
//!
//! Soundfont: GeneralUser GS (mrbumpy409/GeneralUser-GS, free license),
//! downloaded by `rs2009-launcher fetch-cache` into `<game>/data/soundfont.sf2`.

use crate::music_tracks::{self, jingle};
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

/// The cache index of music tracks.
pub const INDEX_MUSIC: u8 = 6;
/// The cache index of jingles (interludes).
pub const INDEX_JINGLES: u8 = 11;

fn title_track(cache: &DiskCache) -> u16 {
    cache
        .find_archive(INDEX_MUSIC, "scape main")
        .ok()
        .flatten()
        .unwrap_or(track::SCAPE_MAIN)
}

/// Commands for the audio thread (the pump owns the cache and decodes).
enum Command {
    /// Play the area track (looping; cached by id).
    SetArea(u16),
    /// Play a jingle (index 11) once, then resume the area track.
    Jingle(u16),
    /// Play a manual jukebox track (looping, until the next area change).
    Jukebox(u16),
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

/// Reads and decodes one packed track from the cache.
fn load_track(cache: &DiskCache, index: u8, file: u16) -> Option<Arc<MidiFile>> {
    let data = cache.read_data(index, file).ok()?;
    let packed = decode_track(&data).ok()?;
    midi_bytes_to_midi_file(&packed.bytes).map(Arc::new)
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
    pub const SCAPE_MAIN: u16 = crate::music_tracks::SCAPE_MAIN;
}

/// The client's music player. No-ops when audio is unavailable.
pub struct MusicEngine {
    sender: Option<mpsc::Sender<Command>>,
    /// The loaded soundfont path, when found.
    pub soundfont: Option<PathBuf>,
    /// The current area track (for jingle→resume and the HUD label).
    area: Mutex<u16>,
    /// Whether the manual (jukebox) override is active.
    manual: Mutex<bool>,
    stream: Option<cpal::Stream>,
    title: u16,
}

impl MusicEngine {
    /// Starts the engine: loads the soundfont, opens the audio device and
    /// spawns the audio thread. Soft-disables itself (no-op commands)
    /// when any piece is missing.
    pub fn start(cache_dir: Option<&Path>, mute: bool) -> Self {
        let Some(cache) = cache_dir.and_then(|dir| DiskCache::open(dir).ok()) else {
            tracing::info!("music: no cache found");
            return Self::disabled();
        };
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
        let title = title_track(&cache);
        let cache = Some(cache);
        let (sender, receiver) = mpsc::channel::<Command>();
        let Some(device) = cpal::default_host().default_output_device() else {
            tracing::warn!("music: no audio output device");
            return Self::disabled();
        };
        let config = match device.default_output_config() {
            Ok(config) => config,
            Err(err) => {
                tracing::warn!(%err, "music: no supported output configuration");
                return Self::disabled();
            }
        };
        let settings = SynthesizerSettings::new(config.sample_rate() as i32);
        let shared = Arc::new(Shared {
            sequencer: Mutex::new(None),
            gain: AtomicU32::new(if mute { 0 } else { 70 }),
        });
        use cpal::SampleFormat::*;
        let stream = match config.sample_format() {
            F32 => output_stream::<f32>(&device, config.config(), &shared),
            F64 => output_stream::<f64>(&device, config.config(), &shared),
            I16 => output_stream::<i16>(&device, config.config(), &shared),
            U16 => output_stream::<u16>(&device, config.config(), &shared),
            I32 => output_stream::<i32>(&device, config.config(), &shared),
            U32 => output_stream::<u32>(&device, config.config(), &shared),
            other => Err(format!("unsupported sample format {other:?}")),
        };
        let stream = match stream.and_then(|stream| {
            stream.play().map_err(|err| err.to_string())?;
            Ok(stream)
        }) {
            Ok(stream) => stream,
            Err(err) => {
                tracing::warn!(%err, "music: could not start audio");
                return Self::disabled();
            }
        };
        tracing::info!(soundfont = %sf2.display(), "music: audio output active");

        // command pump: decodes tracks, drives the sequencer; after a
        // jingle ends, the area music resumes automatically
        let cmd_shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("rs2009-music".into())
            .spawn(move || {
                let shared = cmd_shared;
                let area = Mutex::new(0u16);
                let start = |shared: &Shared,
                             font: &Arc<SoundFont>,
                             settings: &SynthesizerSettings,
                             midi: &Arc<MidiFile>,
                             play_loop: bool| {
                    let Ok(synth) = Synthesizer::new(font, settings) else {
                        return;
                    };
                    let seq = MidiFileSequencer::new(synth);
                    let mut guard = shared.sequencer.lock().unwrap();
                    *guard = Some(seq);
                    if let Some(seq) = guard.as_mut() {
                        seq.play(midi, play_loop);
                    }
                };
                while let Ok(cmd) = receiver.recv() {
                    match cmd {
                        Command::SetArea(track) => {
                            *area.lock().unwrap() = track;
                            if let Some(midi) = cache
                                .as_ref()
                                .and_then(|c| load_track(c, INDEX_MUSIC, track))
                            {
                                start(&shared, &font, &settings, &midi, true);
                            }
                        }
                        Command::Jukebox(track) => {
                            if let Some(midi) = cache
                                .as_ref()
                                .and_then(|c| load_track(c, INDEX_MUSIC, track))
                            {
                                start(&shared, &font, &settings, &midi, true);
                            }
                        }
                        Command::Jingle(j) => {
                            if let Some(midi) =
                                cache.as_ref().and_then(|c| load_track(c, INDEX_JINGLES, j))
                            {
                                start(&shared, &font, &settings, &midi, false);
                                // let the jingle finish; new commands queue in
                                // the channel meanwhile (like the Java client)
                                loop {
                                    std::thread::sleep(std::time::Duration::from_millis(150));
                                    let ended = shared
                                        .sequencer
                                        .lock()
                                        .unwrap()
                                        .as_ref()
                                        .map(|s| s.end_of_sequence())
                                        .unwrap_or(true);
                                    if ended {
                                        break;
                                    }
                                }
                                let track = *area.lock().unwrap();
                                if track > 0 {
                                    if let Some(midi) = cache
                                        .as_ref()
                                        .and_then(|c| load_track(c, INDEX_MUSIC, track))
                                    {
                                        start(&shared, &font, &settings, &midi, true);
                                    }
                                }
                            }
                        }
                        Command::Stop => {
                            *shared.sequencer.lock().unwrap() = None;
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
            area: Mutex::new(0),
            manual: Mutex::new(false),
            stream: Some(stream),
            title,
        }
    }

    fn disabled() -> Self {
        Self {
            sender: None,
            soundfont: None,
            area: Mutex::new(0),
            manual: Mutex::new(false),
            stream: None,
            title: track::SCAPE_MAIN,
        }
    }

    /// Whether playback is active (device + soundfont present).
    pub fn active(&self) -> bool {
        self.stream.is_some()
    }

    /// The id of the current area track (0 before the first area set).
    pub fn area_track(&self) -> u16 {
        *self.area.lock().unwrap()
    }

    /// Whether a manual jukebox selection overrides the area music.
    pub fn manual_override(&self) -> bool {
        *self.manual.lock().unwrap()
    }

    /// Area music: swaps to the track for the tile when it changed.
    /// A jukebox override is cleared by the next area change.
    pub fn play_area(&self, x: u16, y: u16) -> bool {
        let track = music_tracks::area_track(x, y);
        *self.manual.lock().unwrap() = false;
        let changed = *self.area.lock().unwrap() != track;
        if changed {
            *self.area.lock().unwrap() = track;
        }
        match &self.sender {
            Some(sender) => sender.send(Command::SetArea(track)).is_ok(),
            None => false,
        }
    }

    /// Jukebox: a manual selection that loops until the next area change.
    pub fn play_jukebox(&self, file: u16) -> bool {
        let file = if file == track::SCAPE_MAIN {
            self.title
        } else {
            file
        };
        *self.manual.lock().unwrap() = true;
        *self.area.lock().unwrap() = file;
        match &self.sender {
            Some(sender) => sender.send(Command::Jukebox(file)).is_ok(),
            None => false,
        }
    }

    /// Plays a jingle (index 11) once; the area track resumes after.
    pub fn play_jingle(&self, file: u16) -> bool {
        match &self.sender {
            Some(sender) => sender.send(Command::Jingle(file)).is_ok(),
            None => false,
        }
    }

    /// The level-up jingle (the verified Mining Level Up! id).
    pub fn play_level_up(&self) -> bool {
        self.play_jingle(jingle::LEVEL_UP)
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

fn output_stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let shared = Arc::clone(shared);
    let channels = usize::from(config.channels);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let frames = data.len() / channels;
                left.resize(frames, 0.0);
                right.resize(frames, 0.0);
                shared.render(&mut left, &mut right);
                interleave(data, channels, &left, &right);
            },
            |err| tracing::warn!(%err, "audio stream error"),
            None,
        )
        .map_err(|err| err.to_string())
}

fn interleave<T: cpal::SizedSample + cpal::FromSample<f32>>(
    data: &mut [T],
    channels: usize,
    left: &[f32],
    right: &[f32],
) {
    data.fill(T::from_sample(0.0));
    for ((frame, &l), &r) in data.chunks_exact_mut(channels).zip(left).zip(right) {
        if channels == 1 {
            frame[0] = T::from_sample(((l + r) * 0.5).clamp(-1.0, 1.0));
        } else {
            frame[0] = T::from_sample(l.clamp(-1.0, 1.0));
            frame[1] = T::from_sample(r.clamp(-1.0, 1.0));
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
    let local = cache_dir.and_then(|dir| {
        [
            dir.join("soundfont.sf2"),
            dir.join("..").join("soundfont.sf2"),
        ]
        .into_iter()
        .find(|p| p.is_file())
    });
    local.or_else(|| {
        [
            "/usr/share/sounds/sf2/default-GM.sf2",
            "/usr/share/sounds/sf2/FluidR3_GM.sf2",
            "/usr/share/soundfonts/default.sf2",
        ]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
    })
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
    let seq = Mutex::new(MidiFileSequencer::new(synth));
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
    #[test]
    fn interleaving_fills_every_stereo_frame() {
        let mut stereo = [99.0f32; 6];
        super::interleave(&mut stereo, 2, &[0.1, 0.3, 0.5], &[0.2, 0.4, 0.6]);
        assert_eq!(stereo, [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
        let mut mono = [0i16; 2];
        super::interleave(&mut mono, 1, &[0.25, -0.25], &[0.25, -0.25]);
        assert!(mono[0] > 0 && mono[1] < 0);
    }

    use super::*;

    #[test]
    fn disabled_engine_is_a_noop() {
        let engine = MusicEngine::start(None, true);
        assert!(!engine.active());
        engine.stop(); // must not panic
        engine.set_volume(50);
        assert_eq!(engine.area_track(), 0);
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
            title_track(&DiskCache::open(&cache).unwrap()),
            3.0,
        )
        .expect("render");
        assert!(pcm.len() > 22_050, "at least one second of audio");
        let peak = pcm.iter().fold(0f32, |a, v| a.max(v.abs()));
        assert!(peak > 0.003, "non-silence (peak {peak})");
        let rms = (pcm.iter().map(|v| v * v).sum::<f32>() / pcm.len() as f32).sqrt();
        assert!(rms > 0.001, "audible energy (rms {rms})");
    }

    /// Cache-gated (ignored): the level-up jingle decodes from index 11.
    #[test]
    #[ignore]
    fn level_up_jingle_decodes() {
        let cache = std::env::var("RS2009_CACHE").expect("RS2009_CACHE");
        let cache = DiskCache::open(&cache).unwrap();
        let data = cache.read_data(INDEX_JINGLES, jingle::LEVEL_UP).unwrap();
        let midi = decode_track(&data).expect("jingle decodes");
        assert!(midi_bytes_to_midi_file(&midi.bytes).is_some());
    }
}
