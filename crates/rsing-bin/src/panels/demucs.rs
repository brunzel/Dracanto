//! Own the network task, benchmark and preview only while the dialog is open.
use super::{App, AudioPlayer, DemucsPanel, Panel};
use rsing_platform::config::demucs_model;
use rsing_stems::{
    model,
    trial::{self, Trial},
};
use rsing_ui::demucs_panel::{Outcome, Page};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};

enum Event {
    Installed(bool),
    Progress(u8),
    Tested(Trial),
    Failed(&'static str),
}

#[derive(Default)]
pub(super) struct Setup {
    index: usize,
    started: Option<std::time::Instant>,
    lifetime: std::sync::Arc<()>,
    task: Option<Receiver<Event>>,
    trial: Option<Trial>,
    player: Option<AudioPlayer>,
}

impl Setup {
    fn start(&mut self, job: impl FnOnce(&SyncSender<Event>) -> Event + Send + 'static) {
        let (tx, rx) = mpsc::sync_channel(2);
        self.task = Some(rx);
        let _ = std::thread::Builder::new()
            .name("rsing-model-setup".into())
            .spawn(move || {
                let answer = job(&tx);
                let _ = tx.send(answer);
            });
    }
}
fn address(saved: &str) -> String {
    if model::valid_url(saved) {
        saved
    } else {
        model::DEFAULT_URL
    }
    .to_owned()
}

impl App {
    pub(crate) fn open_demucs(&mut self) {
        self.accompaniment = Default::default();
        let selected = self
            .song_select
            .selected(&self.game.library)
            .unwrap_or_default();
        let mut panel = DemucsPanel {
            enabled: self.settings.demucs,
            url: address(&self.settings.demucs_url),
            ..Default::default()
        };
        if let Some(b) = self.settings.demucs_benchmark {
            panel.remember(b.speed, b.load_seconds);
        }
        self.open_panel(Panel::Demucs(panel));
        self.choose_trial_song(selected);
        self.panels
            .setup
            .start(|_| Event::Installed(model::installed(&demucs_model())));
    }
    fn choose_trial_song(&mut self, start: usize) {
        let Some(Panel::Demucs(panel)) = self.panels.open.last_mut() else {
            return;
        };
        let songs = &self.game.library;
        let setup = &mut self.panels.setup;
        setup.player = None;
        setup.trial = None;
        panel.playing = None;
        panel.has_sample = false;
        panel.notice = None;
        if let Some(i) = (0..songs.len())
            .map(|i| (start + i) % songs.len())
            .find(|&i| songs[i].audio.is_some())
        {
            setup.index = i;
            panel.song = format!("{} · {}", songs[i].artist, songs[i].title);
        } else {
            panel.song = super::tr("No songs found").into()
        }
    }
    pub(crate) fn demucs_listening(&self) -> bool {
        self.panels
            .setup
            .player
            .as_ref()
            .is_some_and(AudioPlayer::is_playing)
    }
    pub(crate) fn paste_demucs_url(&mut self) -> bool {
        let Some(Panel::Demucs(panel)) = self.panels.open.last_mut() else {
            return false;
        };
        let Page::Url(s) = &mut panel.page else {
            return false;
        };
        if let Ok(url) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            if model::valid_url(url.trim()) {
                *s = url.trim().to_owned();
                panel.notice = None
            } else {
                panel.notice = Some("Enter a valid HTTPS URL.")
            }
        }
        true
    }
    pub(super) fn demucs_outcome(&mut self, outcome: Outcome) {
        let Some(Panel::Demucs(panel)) = self.panels.open.last_mut() else {
            return;
        };
        let setup = &mut self.panels.setup;
        match outcome {
            Outcome::Stay => {}
            Outcome::Close => self.panels.close(),
            Outcome::Save(url) => {
                if !url.is_empty() && !model::valid_url(&url) {
                    panel.notice = Some("Enter a valid HTTPS URL.");
                    return;
                }
                panel.url = address(&url);
                self.settings.demucs_url = if url == model::DEFAULT_URL {
                    String::new()
                } else {
                    url
                };
                panel.show(Page::Menu);
                self.save_settings();
            }
            Outcome::Set(on) => {
                let enabled = on && panel.installed && !panel.too_slow;
                panel.enabled = enabled;
                if self.settings.demucs != enabled {
                    self.settings.demucs = enabled;
                    self.save_settings();
                }
            }
            Outcome::Download => {
                if panel.page != Page::Confirm {
                    return;
                }
                panel.show(Page::Download(0));
                let url = panel.url.clone();
                setup.start(move |tx| {
                    let last = std::cell::Cell::new(None);
                    let result = model::download(&url, &demucs_model(), |value| {
                        if last.get() == Some(value) {
                            return true;
                        }
                        last.set(Some(value));
                        tx.send(Event::Progress(value)).is_ok()
                    });
                    match result {
                        Ok(()) => Event::Installed(true),
                        Err(e) => {
                            eprintln!("[stems] {e}");
                            Event::Failed("Download failed. Check the URL and try again.")
                        }
                    }
                });
            }
            Outcome::Next => {
                let next = setup.index + 1;
                self.choose_trial_song(next)
            }
            Outcome::Run => {
                setup.player = None;
                setup.trial = None;
                panel.has_sample = false;
                panel.playing = None;
                let Some((path, start)) = self.game.library.get(setup.index).and_then(|s| {
                    Some((s.folder.join(s.audio.as_ref()?), s.metadata.preview_start))
                }) else {
                    panel.show(Page::Menu);
                    panel.notice = Some("No songs found");
                    return;
                };
                panel.show(Page::Benchmark {
                    percent: 0,
                    seconds: 0,
                });
                setup.started = Some(std::time::Instant::now());
                let live = std::sync::Arc::downgrade(&setup.lifetime);
                setup.start(move |tx| {
                    match trial::benchmark(
                        demucs_model(),
                        &path,
                        start,
                        || live.strong_count() != 0,
                        |p| {
                            let _ = tx.try_send(Event::Progress(p));
                        },
                    ) {
                        Ok(trial) => Event::Tested(trial),
                        Err(e) => {
                            eprintln!("[stems] {e}");
                            Event::Failed("Benchmark failed. Try another song.")
                        }
                    }
                });
            }
            Outcome::Play(instrumental) => {
                let Some(trial) = &setup.trial else { return };
                let player = setup.player.get_or_insert_with(|| {
                    let mut player = AudioPlayer::new(None);
                    player.load_trial(trial.mix.clone(), trial.backing.clone());
                    player
                });
                player.set_volume(self.settings.preview_volume as f32 / 100.);
                player.set_vocal_level(if instrumental { 0 } else { 100 });
                if !player.is_playing() || panel.playing == Some(instrumental) {
                    player.seek(0.)
                }
                player.start();
                panel.playing = Some(instrumental);
            }
            Outcome::Stop => {
                setup.player = None;
                panel.playing = None;
            }
        }
    }

    pub(crate) fn poll_demucs(&mut self) {
        let Some(Panel::Demucs(panel)) = self.panels.open.last_mut() else {
            return;
        };
        let setup = &mut self.panels.setup;
        if setup.player.as_ref().is_some_and(|p| !p.is_playing()) {
            panel.playing = None;
        }
        let Some(rx) = &setup.task else { return };
        if let (Page::Benchmark { seconds, .. }, Some(start)) = (&mut panel.page, setup.started) {
            *seconds = start.elapsed().as_secs();
        }
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Event::Failed("Benchmark failed. Try another song."),
            Ok(Event::Progress(p)) => {
                match &mut panel.page {
                    Page::Download(percent) | Page::Benchmark { percent, .. } => *percent = p,
                    _ => {}
                }
                return;
            }
            Ok(e) => e,
        };
        setup.task = None;
        match result {
            Event::Installed(installed) => {
                let outcome = panel.installation_finished(installed);
                self.demucs_outcome(outcome);
            }
            Event::Tested(trial) => {
                self.settings.demucs_benchmark = Some(rsing_library::settings::DemucsBenchmark {
                    speed: trial.speed,
                    load_seconds: trial.load_seconds,
                });
                if panel.finished(trial.speed, trial.load_seconds) == Outcome::Set(false) {
                    panel.enabled = false;
                    self.settings.demucs = false;
                }
                setup.trial = Some(trial);
                self.save_settings();
            }
            Event::Failed(msg) => {
                panel.show(Page::Menu);
                panel.notice = Some(msg);
            }
            Event::Progress(_) => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_ui::{settings_page::Row, AppState};
    use winit::keyboard::KeyCode;

    #[test]
    fn demucs_settings_do_not_download_or_enable_on_open_or_url_edit() {
        let mut app = App::from_library(Vec::new(), Default::default(), crate::theme_catalog());
        app.game.state = AppState::Settings;
        assert!(!app.settings.demucs);
        app.settings_page.focus(Row::Demucs);
        app.press_setting();
        assert!(app.panel_open());
        let Some(Panel::Demucs(p)) = app.panels.open.last_mut() else {
            panic!()
        };
        assert_eq!(p.page, Page::Checking);
        app.panels.setup.task = None;
        p.show(Page::Menu);
        p.go(3);
        app.panel_key(KeyCode::Enter, None);
        app.panel_key(KeyCode::Delete, None);
        app.demucs_outcome(Outcome::Save("http://example.org".into()));
        assert!(app.settings.demucs_url.is_empty());
        app.demucs_outcome(Outcome::Save("https://example.org/weights".into()));
        assert_eq!(app.settings.demucs_url, "https://example.org/weights");
        app.panel_key(KeyCode::Enter, None);
        app.panel_key(KeyCode::Escape, None);
        assert!(app.panels.setup.task.is_none());
        assert!(!app.settings.demucs);
        app.panel_key(KeyCode::Escape, None);
        assert!(!app.panel_open());
    }
}
