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
//! * jukebox — a manually picked track (loops until Auto or Stop)
//!
//! Failure modes are all soft: without a soundfont, without a cache or
//! without an audio device the engine becomes a no-op (the game stays
//! playable on headless CI machines). [`render_pcm`] renders tracks
//! offline for tests.
//!
//! Soundfont: GeneralUser GS (mrbumpy409/GeneralUser-GS, free license),
//! downloaded by `rs2009-launcher fetch-cache` into `<game>/data/soundfont.sf2`.

pub(crate) mod effects;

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
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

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
    /// Play the area track (looping).
    SetArea(u16),
    /// Play a jingle (index 11) once, then resume the area track.
    Jingle(u16),
    /// Play a manual jukebox track (looping, until Auto or Stop).
    Jukebox(u16),
    /// Stop playback (silence).
    Stop,
}

const RENDER_FRAMES: usize = 1024;
const QUEUED_FRAMES: usize = 8192;

/// A bounded stereo queue with one producer and one consumer. Sample bits
/// are published with the write cursor, so the device callback never waits
/// for synthesis, cache reads, allocations, or a mutex.
struct PcmQueue {
    frames: Box<[[AtomicU32; 2]]>,
    read: AtomicUsize,
    write: AtomicUsize,
    discard_before: AtomicUsize,
}

impl PcmQueue {
    fn new(capacity: usize) -> Self {
        assert!(capacity > 0 && capacity.is_power_of_two());
        Self {
            frames: (0..capacity)
                .map(|_| [AtomicU32::new(0), AtomicU32::new(0)])
                .collect::<Vec<_>>()
                .into_boxed_slice(),
            read: AtomicUsize::new(0),
            write: AtomicUsize::new(0),
            discard_before: AtomicUsize::new(0),
        }
    }

    /// Called only by the producer.
    fn writable(&self) -> usize {
        self.frames.len()
            - self
                .write
                .load(Ordering::Relaxed)
                .wrapping_sub(self.read.load(Ordering::Acquire))
    }

    /// Called only by the producer. Unconsumed samples are never overwritten.
    fn push(&self, left: &[f32], right: &[f32]) -> usize {
        let count = left.len().min(right.len()).min(self.writable());
        let write = self.write.load(Ordering::Relaxed);
        for index in 0..count {
            let frame = &self.frames[write.wrapping_add(index) & (self.frames.len() - 1)];
            frame[0].store(left[index].to_bits(), Ordering::Relaxed);
            frame[1].store(right[index].to_bits(), Ordering::Relaxed);
        }
        self.write
            .store(write.wrapping_add(count), Ordering::Release);
        count
    }

    /// Called only by the producer. The consumer owns its read cursor,
    /// including when playback changes.
    fn clear(&self) {
        self.discard_before
            .store(self.write.load(Ordering::Relaxed), Ordering::Release);
    }

    /// Called only by the audio callback. Any missing frames become silence.
    fn output<T: cpal::SizedSample + cpal::FromSample<f32>>(
        &self,
        data: &mut [T],
        channels: usize,
        gain: f32,
    ) {
        data.fill(T::from_sample(0.0));
        if channels == 0 {
            return;
        }
        let mut read = self.read.load(Ordering::Relaxed);
        let write = self.write.load(Ordering::Acquire);
        let discard = self.discard_before.load(Ordering::Acquire);
        if discard.wrapping_sub(read) <= write.wrapping_sub(read) {
            read = discard;
        }
        let count = (data.len() / channels).min(write.wrapping_sub(read));
        for (index, output) in data.chunks_exact_mut(channels).take(count).enumerate() {
            let frame = &self.frames[read.wrapping_add(index) & (self.frames.len() - 1)];
            let left = f32::from_bits(frame[0].load(Ordering::Relaxed)) * gain;
            let right = f32::from_bits(frame[1].load(Ordering::Relaxed)) * gain;
            if channels == 1 {
                output[0] = T::from_sample(((left + right) * 0.5).clamp(-1.0, 1.0));
            } else {
                output[0] = T::from_sample(left.clamp(-1.0, 1.0));
                output[1] = T::from_sample(right.clamp(-1.0, 1.0));
            }
        }
        self.read.store(read.wrapping_add(count), Ordering::Release);
    }
}

/// Only PCM and inexpensive controls are shared with the device callback.
struct Shared {
    pcm: PcmQueue,
    gain: AtomicU32,
    stream_errors: AtomicUsize,
}

/// Reads and decodes one packed track from the cache.
fn load_track(cache: &DiskCache, index: u8, file: u16) -> Option<Arc<MidiFile>> {
    let data = cache.read_data(index, file).ok()?;
    let packed = decode_track(&data).ok()?;
    midi_bytes_to_midi_file(&packed.bytes).map(Arc::new)
}

/// Music track ids (cache index 6) used as defaults — the 2009-era ids.
pub mod track {
    /// The title-screen theme (login music).
    pub const SCAPE_MAIN: u16 = crate::music_tracks::SCAPE_MAIN;
}

/// The client's music player. No-ops when audio is unavailable.
pub struct MusicEngine {
    sender: Option<mpsc::Sender<Command>>,
    shared: Option<Arc<Shared>>,
    /// Only the synthesis worker acknowledges successfully loaded tracks.
    /// All u16 IDs, including zero, are valid. Silence uses u32::MAX.
    playing: Arc<AtomicU32>,
    /// The loaded soundfont path, when found.
    pub soundfont: Option<PathBuf>,
    /// Last requested track, independent of asynchronous loading.
    area: Mutex<Option<u16>>,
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
            pcm: PcmQueue::new(QUEUED_FRAMES),
            gain: AtomicU32::new(if mute { 0 } else { 70 }),
            stream_errors: AtomicUsize::new(0),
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
        let stream = match stream {
            Ok(stream) => stream,
            Err(err) => {
                tracing::warn!(%err, "music: could not start audio");
                return Self::disabled();
            }
        };
        // The worker owns every synthesizer operation and renders ahead of
        // the device. Commands remain responsive while a jingle is playing.
        let cmd_shared = Arc::clone(&shared);
        let playing = Arc::new(AtomicU32::new(u32::MAX));
        let worker_playing = Arc::clone(&playing);
        let worker = std::thread::Builder::new()
            .name("rs2009-music".into())
            .spawn(move || run_music(receiver, cache, font, settings, cmd_shared, worker_playing));
        if let Err(err) = worker {
            tracing::warn!(%err, "music: could not start synthesis worker");
            return Self::disabled();
        }
        if let Err(err) = stream.play() {
            tracing::warn!(%err, "music: could not start audio");
            return Self::disabled();
        }
        tracing::info!(soundfont = %sf2.display(), "music: audio output active");

        Self {
            sender: Some(sender),
            playing,
            shared: Some(shared),
            soundfont,
            area: Mutex::new(None),
            manual: Mutex::new(false),
            stream: Some(stream),
            title,
        }
    }

    fn disabled() -> Self {
        Self {
            sender: None,
            playing: Arc::new(AtomicU32::new(u32::MAX)),
            shared: None,
            soundfont: None,
            area: Mutex::new(None),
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
        self.area.lock().unwrap().unwrap_or_default()
    }

    /// Return the selected loop only after the worker has started it. Ignore
    /// a previous track while its replacement is still queued or loading.
    pub(crate) fn playing(&self) -> Option<u16> {
        let id = u16::try_from(self.playing.load(Ordering::Relaxed)).ok()?;
        (*self.area.lock().unwrap() == Some(id)).then_some(id)
    }

    /// Whether a manual jukebox selection overrides the area music.
    pub fn manual_override(&self) -> bool {
        *self.manual.lock().unwrap()
    }

    /// Area music: swaps to the track for the tile when it changed.
    /// The app only requests area music when Auto is selected.
    pub fn play_area(&self, x: u16, y: u16) -> bool {
        let track = music_tracks::area_track(x, y);
        *self.manual.lock().unwrap() = false;
        *self.area.lock().unwrap() = Some(track);
        match &self.sender {
            Some(sender) => sender.send(Command::SetArea(track)).is_ok(),
            None => false,
        }
    }

    /// Jukebox: a manual selection that loops until Auto or Stop.
    pub fn play_jukebox(&self, file: u16) -> bool {
        let file = if file == track::SCAPE_MAIN {
            self.title
        } else {
            file
        };
        *self.manual.lock().unwrap() = true;
        *self.area.lock().unwrap() = Some(file);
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

    /// Select a cue from the installed library for this particular level.
    pub fn play_level_up(&self, skill: u8, level: u8) -> bool {
        jingle::for_level(skill, level).is_some_and(|id| self.play_jingle(id))
    }

    pub fn stop(&self) {
        *self.manual.lock().unwrap() = false;
        *self.area.lock().unwrap() = None;
        if let Some(sender) = &self.sender {
            let _ = sender.send(Command::Stop);
        }
    }

    pub fn set_volume(&self, volume: u32) {
        if let Some(shared) = &self.shared {
            shared.gain.store(volume.min(100), Ordering::Relaxed);
        }
    }
}

fn start_sequence(
    cache: &DiskCache,
    font: &Arc<SoundFont>,
    settings: &SynthesizerSettings,
    index: u8,
    track: u16,
    play_loop: bool,
) -> Option<MidiFileSequencer> {
    let midi = load_track(cache, index, track)?;
    let synth = Synthesizer::new(font, settings).ok()?;
    let mut sequencer = MidiFileSequencer::new(synth);
    sequencer.play(&midi, play_loop);
    Some(sequencer)
}

/// A jingle pauses the selected loop without losing its position. Keeping
/// the two sequences separate also lets an area change during the jingle
/// select a new loop without cutting the jingle short.
struct Playback<S> {
    playing: Arc<AtomicU32>,
    track: Option<(u16, S)>,
    jingle: Option<S>,
}

impl<S> Playback<S> {
    fn apply(
        &mut self,
        command: Command,
        pcm: &PcmQueue,
        mut start: impl FnMut(u8, u16, bool) -> Option<S>,
    ) {
        match command {
            Command::SetArea(id) => {
                if self
                    .track
                    .as_ref()
                    .is_some_and(|(current, _)| *current == id)
                {
                    return;
                }
                self.track = start(INDEX_MUSIC, id, true).map(|seq| (id, seq));
                if self.jingle.is_none() {
                    pcm.clear();
                }
            }
            Command::Jukebox(id) => {
                self.jingle = None;
                self.track = start(INDEX_MUSIC, id, true).map(|seq| (id, seq));
                pcm.clear();
            }
            Command::Jingle(id) => {
                if self.track.is_some() {
                    if let Some(seq) = start(INDEX_JINGLES, id, false) {
                        self.jingle = Some(seq);
                        pcm.clear();
                    }
                }
            }
            Command::Stop => {
                self.track = None;
                self.jingle = None;
                pcm.clear();
            }
        }
        let id = self
            .track
            .as_ref()
            .map_or(u32::MAX, |(id, _)| u32::from(*id));
        self.playing.store(id, Ordering::Relaxed);
    }
}

fn run_music(
    receiver: mpsc::Receiver<Command>,
    cache: DiskCache,
    font: Arc<SoundFont>,
    settings: SynthesizerSettings,
    shared: Arc<Shared>,
    playing: Arc<AtomicU32>,
) {
    let mut playback = Playback {
        playing,
        track: None,
        jingle: None,
    };
    let mut left = [0.0; RENDER_FRAMES];
    let mut right = [0.0; RENDER_FRAMES];
    let mut last_error_report = Instant::now();
    loop {
        let timeout = if playback.track.is_none() && playback.jingle.is_none() {
            Duration::from_millis(20)
        } else if shared.pcm.writable() >= RENDER_FRAMES {
            Duration::ZERO
        } else {
            Duration::from_millis(2)
        };
        match receiver.recv_timeout(timeout) {
            Ok(command) => playback.apply(command, &shared.pcm, |index, id, looping| {
                start_sequence(&cache, &font, &settings, index, id, looping)
            }),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        if shared.pcm.writable() >= RENDER_FRAMES {
            if let Some(seq) = playback.jingle.as_mut() {
                seq.render(&mut left, &mut right);
                shared.pcm.push(&left, &right);
                if seq.end_of_sequence() {
                    playback.jingle = None;
                }
            } else if let Some((_, seq)) = playback.track.as_mut() {
                seq.render(&mut left, &mut right);
                shared.pcm.push(&left, &right);
            }
        }
        if last_error_report.elapsed() >= Duration::from_secs(5) {
            let count = shared.stream_errors.swap(0, Ordering::Relaxed);
            if count > 1 {
                tracing::warn!(count, "music: audio output errors in the last five seconds");
            }
            last_error_report = Instant::now();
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
    let errors = Arc::clone(&shared);
    let channels = usize::from(config.channels);
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let gain = shared.gain.load(Ordering::Relaxed) as f32 / 100.0;
                shared.pcm.output(data, channels, gain);
            },
            move |err| {
                if errors.stream_errors.fetch_add(1, Ordering::Relaxed) == 0 {
                    tracing::warn!(%err, "music: audio stream error (repeats limited to five seconds)");
                }
            },
            None,
        )
        .map_err(|err| err.to_string())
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
        let queue = super::PcmQueue::new(4);
        assert_eq!(queue.push(&[0.1, 0.3, 0.5], &[0.2, 0.4, 0.6]), 3);
        let mut stereo = [99.0f32; 6];
        queue.output(&mut stereo, 2, 1.0);
        assert_eq!(stereo, [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
        assert_eq!(queue.push(&[0.25, -0.25], &[0.25, -0.25]), 2);
        let mut mono = [0i16; 2];
        queue.output(&mut mono, 1, 1.0);
        assert!(mono[0] > 0 && mono[1] < 0);
    }

    use super::*;

    #[test]
    fn pcm_queue_preserves_unconsumed_frames_when_full_and_wraps() {
        let queue = PcmQueue::new(2);
        assert_eq!(queue.push(&[0.1, 0.2, 0.3], &[0.4, 0.5, 0.6]), 2);
        assert_eq!(queue.push(&[0.9], &[0.9]), 0);
        let mut first = [0.0f32; 2];
        queue.output(&mut first, 2, 1.0);
        assert_eq!(first, [0.1, 0.4]);
        assert_eq!(queue.push(&[0.3], &[0.6]), 1);
        let mut rest = [0.0f32; 4];
        queue.output(&mut rest, 2, 1.0);
        assert_eq!(rest, [0.2, 0.5, 0.3, 0.6]);
        assert_eq!(queue.writable(), 2);
    }

    #[test]
    fn pcm_queue_silences_underflow_and_unused_channels() {
        let queue = PcmQueue::new(2);
        queue.push(&[2.0], &[-2.0]);
        let mut data = [99.0f32; 13];
        queue.output(&mut data, 4, 1.0);
        assert_eq!(&data[..4], &[1.0, -1.0, 0.0, 0.0]);
        assert!(data[4..].iter().all(|sample| *sample == 0.0));
        let mut empty = [99.0f32; 4];
        queue.output(&mut empty, 2, 1.0);
        assert_eq!(empty, [0.0; 4]);
    }

    #[test]
    fn pcm_queue_discards_stopped_track_without_dropping_new_track() {
        let queue = PcmQueue::new(4);
        queue.push(&[0.1, 0.2], &[0.1, 0.2]);
        queue.clear();
        queue.push(&[0.3], &[0.4]);
        let mut data = [99.0f32; 6];
        queue.output(&mut data, 2, 1.0);
        assert_eq!(data, [0.3, 0.4, 0.0, 0.0, 0.0, 0.0]);
        queue.push(&[0.5], &[0.6]);
        queue.output(&mut data[..2], 2, 1.0);
        assert_eq!(&data[..2], &[0.5, 0.6]);
    }

    #[test]
    fn pcm_queue_handles_cursor_overflow() {
        let queue = PcmQueue::new(4);
        queue.read.store(usize::MAX - 1, Ordering::Relaxed);
        queue.write.store(usize::MAX - 1, Ordering::Relaxed);
        queue
            .discard_before
            .store(usize::MAX - 1, Ordering::Relaxed);
        assert_eq!(queue.push(&[0.1, 0.2, 0.3], &[0.4, 0.5, 0.6]), 3);
        let mut data = [0.0f32; 6];
        queue.output(&mut data, 2, 1.0);
        assert_eq!(data, [0.1, 0.4, 0.2, 0.5, 0.3, 0.6]);
        assert_eq!(queue.writable(), 4);
    }

    #[test]
    fn pcm_queue_publishes_complete_frames_between_threads() {
        let queue = Arc::new(PcmQueue::new(8));
        let producer_queue = Arc::clone(&queue);
        let producer = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(10);
            for index in 1..=4096 {
                let sample = index as f32 / 4096.0;
                while producer_queue.push(&[sample], &[-sample]) == 0 {
                    assert!(
                        Instant::now() < deadline,
                        "PCM consumer stopped making progress"
                    );
                    std::thread::yield_now();
                }
            }
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut next = 1;
        while next <= 4096 {
            assert!(
                Instant::now() < deadline,
                "PCM producer stopped making progress"
            );
            let mut data = [0.0f32; 14];
            queue.output(&mut data, 2, 1.0);
            for frame in data.chunks_exact(2) {
                if frame[0] != 0.0 {
                    let sample = next as f32 / 4096.0;
                    assert_eq!(frame, &[sample, -sample]);
                    next += 1;
                } else {
                    assert_eq!(frame[1], 0.0);
                }
            }
            std::thread::yield_now();
        }
        producer.join().unwrap();
    }

    #[test]
    fn volume_changes_apply_to_already_buffered_audio() {
        let shared = Arc::new(Shared {
            pcm: PcmQueue::new(4),
            gain: AtomicU32::new(70),
            stream_errors: AtomicUsize::new(0),
        });
        let mut engine = MusicEngine::disabled();
        engine.shared = Some(Arc::clone(&shared));
        shared.pcm.push(&[0.5, 0.5], &[0.5, 0.5]);
        engine.set_volume(0);
        let mut data = [99.0f32; 2];
        shared.pcm.output(
            &mut data,
            2,
            shared.gain.load(Ordering::Relaxed) as f32 / 100.0,
        );
        assert_eq!(data, [0.0; 2]);
        engine.set_volume(200);
        shared.pcm.output(
            &mut data,
            2,
            shared.gain.load(Ordering::Relaxed) as f32 / 100.0,
        );
        assert_eq!(data, [0.5; 2]);
    }

    #[test]
    fn jukebox_waits_for_worker_and_clears_failed_selections() {
        let pcm = PcmQueue::new(4);
        let (tx, rx) = mpsc::channel();
        let mut engine = MusicEngine::disabled();
        engine.sender = Some(tx);
        let mut player = Playback {
            playing: Arc::clone(&engine.playing),
            track: None,
            jingle: None,
        };
        let load = |index, id, looping| {
            assert_eq!(index == INDEX_MUSIC, looping);
            (id != 999).then_some(id)
        };
        assert!(engine.play_jukebox(0));
        assert_eq!(engine.playing(), None);
        player.apply(rx.try_recv().unwrap(), &pcm, load);
        assert_eq!(engine.playing(), Some(0));
        assert!(engine.manual_override());
        assert!(engine.play_level_up(14, 6));
        player.apply(rx.try_recv().unwrap(), &pcm, load);
        assert_eq!(player.jingle, Some(54));
        assert_eq!(player.track, Some((0, 0)));
        assert!(engine.play_jukebox(999));
        assert_eq!(engine.playing(), None);
        player.apply(rx.try_recv().unwrap(), &pcm, load);
        assert!(player.track.is_none() && player.jingle.is_none());
        assert_eq!(engine.playing(), None);

        assert!(engine.play_area(3222, 3218));
        player.apply(rx.try_recv().unwrap(), &pcm, load);
        assert_eq!(engine.playing(), Some(engine.area_track()));
        assert!(!engine.manual_override());
        player.apply(Command::SetArea(999), &pcm, load);
        assert!(player.track.is_none());
        assert_eq!(engine.playing(), None);
    }

    #[test]
    fn stop_clears_both_sequences_and_a_late_level_up_cannot_restart_them() {
        let pcm = PcmQueue::new(4);
        let mut player = Playback {
            playing: Arc::new(AtomicU32::new(0)),
            track: Some((0, ())),
            jingle: Some(()),
        };
        pcm.push(&[0.5], &[0.5]);
        for command in [Command::Stop, Command::Jingle(1)] {
            player.apply(command, &pcm, |_, _, _| panic!("unexpected audio load"));
            assert!(player.track.is_none() && player.jingle.is_none());
            assert_eq!(player.playing.load(Ordering::Relaxed), u32::MAX);
        }
        let mut rendered = [1.0f32; 2];
        pcm.output(&mut rendered, 2, 1.0);
        assert_eq!(rendered, [0.0; 2]);
    }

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
