//! Only the singing stage requests separation. Preview and jukebox keep the master.
use rsing_audio::AudioPlayer;
use rsing_library::SongIndexEntry;
use rsing_platform::config;

use std::sync::{Arc, OnceLock};

#[derive(Default)]
pub(super) struct Accompaniment {
    worker: OnceLock<Option<rsing_stems::Worker>>,
}

impl Accompaniment {
    pub fn attach(&self, audio: &AudioPlayer, entry: &SongIndexEntry, medley: bool, enabled: bool) {
        let Some(mix) = audio.decoded() else { return };
        let files = &entry.metadata;
        if !enabled && files.instrumental.is_none() && files.vocals.is_none() {
            return;
        }
        let tracks = if files.instrumental.is_some() && files.vocals.is_some() {
            3
        } else {
            2
        };
        if !(1..=2).contains(&mix.channels)
            || mix.samples.is_empty()
            || mix.samples.len() * 4 > 256 * 1024 * 1024 / if medley { tracks } else { 1 }
        {
            return;
        }
        let Some(worker) = self
            .worker
            .get_or_init(|| rsing_stems::Worker::spawn().ok())
        else {
            return;
        };
        let Some(output) = audio.attach_backing() else {
            return;
        };
        let gain = entry.audio.as_ref().map_or(1., |name| {
            rsing_audio::loudness::song_gain(&entry.folder.join(name))
        });
        worker.submit(rsing_stems::Request {
            mix,
            output: Arc::downgrade(&output),
            instrumental: files
                .instrumental
                .as_ref()
                .map(|name| entry.folder.join(name)),
            vocals: files.vocals.as_ref().map(|name| entry.folder.join(name)),
            gain,
            model: enabled.then(config::demucs_model),
            cache: config::user_config_dir().join(config::BACKING_CACHE),
        });
    }
}
