//! The device (Audio Queue) pulls 48 kHz stereo samples from this mixer.
//! The player only reads the supplied game's own audio during playback.
use rodio::{
    Player, Source,
    mixer::{MixerSource, mixer},
    source::ChannelVolume,
};
use std::{cell::RefCell, collections::HashMap, sync::Arc};
use wolf_core::{AudioEngine, BgmTrack, SoundEffect, VideoAudio, VideoAudioState};
use wolf_host::{
    GameFiles,
    files::{data_path, join},
    native_audio::{
        PcmSource, SoundFiles, SoundLibrary, VideoVoices, channel_count, output::Mixing, pan_gains,
        sample_rate,
    },
};

struct Files(Arc<dyn GameFiles>);
impl SoundFiles for Files {
    fn candidates(&self, path: &str, group: &str) -> Vec<String> {
        let p = data_path(path);
        let alt = join(group, p.rsplit('/').next().unwrap_or(""));
        vec![p, alt]
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.0.read(path).ok_or_else(|| "sound unavailable".into())
    }
}
struct Voice(i32, String, Player);
struct Device {
    library: SoundLibrary<Files>,
    out: Mixing,
    music: RefCell<Option<Player>>,
    ambience: RefCell<HashMap<i32, Player>>,
    effects: RefCell<Vec<Voice>>,
    video: VideoVoices,
}
pub fn new(files: Arc<dyn GameFiles>) -> (Box<dyn AudioEngine>, MixerSource) {
    let (tx, rx) = mixer(channel_count(2), sample_rate(48000));
    (
        Box::new(Device {
            library: SoundLibrary::new(Files(files)),
            out: Mixing::Direct(tx),
            music: RefCell::default(),
            ambience: RefCell::default(),
            effects: RefCell::default(),
            video: VideoVoices::default(),
        }),
        rx,
    )
}
impl Device {
    fn stream(&self, track: &BgmTrack) -> Option<Player> {
        self.library
            .bgm_source(track)
            .map(|s| self.out.sink_with(s))
    }
}
impl AudioEngine for Device {
    fn active_sounds(&self) -> usize {
        self.effects
            .borrow()
            .iter()
            .filter(|v| !v.2.empty())
            .count()
    }
    fn play_sound(&self, se: &SoundEffect) {
        let Some(data) = self.library.decode(&se.file, "SE") else {
            return;
        };
        let (l, r) = pan_gains(se.pan);
        let source = ChannelVolume::new(
            PcmSource::new(&data).amplify(se.volume).speed(se.pitch),
            vec![l, r],
        );
        let mut voices = self.effects.borrow_mut();
        voices.retain(|v| {
            if se.channel == 0 && v.0 == 0 && v.1.eq_ignore_ascii_case(&se.file) {
                v.2.stop();
                false
            } else {
                !v.2.empty()
            }
        });
        voices.push(Voice(
            se.channel,
            se.file.clone(),
            self.out.sink_with(source),
        ));
    }
    fn stop_sounds(&self, channel: Option<i32>) {
        self.effects.borrow_mut().retain(|v| {
            if channel.is_none_or(|c| c == v.0) {
                v.2.stop();
                false
            } else {
                !v.2.empty()
            }
        });
    }
    fn play_bgm(&self, track: &BgmTrack) {
        self.stop_bgm();
        self.music.replace(self.stream(track));
    }
    fn set_bgm_level(&self, gain: f32) {
        if let Some(p) = self.music.borrow().as_ref() {
            p.set_volume(gain)
        }
    }
    fn stop_bgm(&self) {
        if let Some(p) = self.music.take() {
            p.stop()
        }
    }
    fn play_bgs(&self, ch: i32, t: &BgmTrack) {
        self.stop_bgs(ch);
        if let Some(p) = self.stream(t) {
            self.ambience.borrow_mut().insert(ch, p);
        }
    }
    fn set_bgs_level(&self, ch: i32, gain: f32) {
        if let Some(p) = self.ambience.borrow().get(&ch) {
            p.set_volume(gain)
        }
    }
    fn stop_bgs(&self, ch: i32) {
        if let Some(p) = self.ambience.borrow_mut().remove(&ch) {
            p.stop()
        }
    }
    fn play_video_audio(&self, v: &VideoAudio) {
        self.video.play(v, |s| self.out.sink_with(s))
    }
    fn set_video_audio_state(&self, file: &str, state: VideoAudioState) {
        self.video.set_state(file, state)
    }
    fn seek_video_audio(&self, file: &str, ms: u32) {
        self.video.seek(file, ms, |s| self.out.sink_with(s))
    }
    fn stop_video_audio(&self, file: &str) {
        self.video.stop(file)
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        self.stop_sounds(None);
        self.stop_bgm();
        self.video.stop_all();
        for (_, p) in self.ambience.get_mut().drain() {
            p.stop()
        }
    }
}
