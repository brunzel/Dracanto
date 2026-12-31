//! Bounded background database ownership. Writes are acknowledged in FIFO order;
//! obsolete queries are coalesced and results tagged with their request ID.
use super::ultrastar::{Import, Imported, Singers, SongNames};
use super::*;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
pub const CAPACITY: usize = 64;
#[derive(Clone, Debug)]
pub enum Write {
    Start(Box<Start>),
    Finish(Box<Finish>),
    /// A contest begins or goes on.
    Contest(Box<ContestStart>),
    /// People come, leave or take over a place.
    ContestPeople(ContestPeople),
    /// A round that leaves no scores: a medley. All others come with [`Write::Finish`].
    ContestRound(Box<ContestRound>),
    ContestState(ContestState),
    /// What the saved states of the program name. Paused contests without one are over, and
    /// [`Reply::DeletedProfiles`] tells which of the profiles do not exist any more.
    SavedStates {
        contests: Vec<String>,
        profiles: Vec<String>,
    },
    Profile(Person),
    DeleteProfile(String),
    /// The results follow an edited chart to its new key.
    MoveSong(SongMove),
    /// The same for all charts that another program has changed.
    MoveSongs(Vec<SongMove>),
    /// Results of UltraStar.
    Import(Arc<Import>),
    /// The library has these songs, and results may wait for one of them.
    ConnectImports(Arc<SongNames>),
    RemoveImports,
    /// Delete results. Answered by [`Reply::Erased`] and never tried again: nobody
    /// expects results to vanish later.
    Erase(Erase),
}
enum Command {
    Write(Box<Write>),
    Retry,
    Stop,
}
#[derive(Debug)]
pub enum Reply {
    Ready,
    Saved,
    /// The final state is on disk. A matching saved game can now be retired.
    ContestClosed(String),
    /// The oldest record is invalid and was dropped; later ones continue.
    Rejected(String),
    /// The scores of a song were saved, but its contest did not get the round.
    ContestRefused(String),
    DeletedProfiles(Vec<String>),
    Error(String),
    Page(u64, Result<Page>),
    /// None if there is no such contest.
    Contest(u64, Result<Option<Box<ContestPast>>>),
    KindsOf(u64, Result<Vec<KindPast>>),
    Profiles(u64, Result<Vec<Person>>),
    /// One per player of the attempt.
    Records(u64, Result<Vec<Option<i64>>>),
    /// One per question of [`Read::Holders`], in the same order.
    Holders(u64, Result<Vec<Option<(i64, String)>>>),
    Songs(u64, Result<SongHistory>),
    Top(u64, Result<Vec<TopList>>),
    /// One per profile of [`Read::Averages`], in the same order.
    Averages(u64, Result<Vec<Option<f64>>>),
    Leaders(u64, Result<Leaders>),
    Ranking(u64, Result<Box<Ranking>>),
    Imported(u64, Result<Imported>),
    Singers(u64, Result<Singers>),
    /// What can be deleted from a row.
    Erasable(u64, Result<Erasable>),
    /// How many results were deleted.
    Erased(std::result::Result<usize, EraseError>),
    /// The new file, and how many results are in it.
    Exported(u64, Result<(PathBuf, usize)>),
}
#[derive(Clone)]
pub enum Read {
    Page(Box<Query>),
    /// Everything about one contest, see [`Store::contest_past`].
    Contest(String),
    /// How a singer has done in each kind of contest, see [`Store::kinds_of`].
    KindsOf(String),
    Profiles(String, usize, bool, Vec<String>),
    /// Best earlier scores of the song of this attempt.
    Records(String),
    /// Best scores of a song and who sang them, each in one part (0 in a solo
    /// song) at one difficulty.
    Holders {
        song: String,
        of: Vec<(u8, String)>,
    },
    /// Plays and best results of all songs, and the best ones of one profile.
    Songs(Option<String>),
    /// The best results of the song of this attempt, see [`Store::top_lists`].
    Top(String),
    /// Average score of the latest `window` results of every profile, if there
    /// are at least `least`. A guest has none.
    Averages {
        players: Vec<Option<String>>,
        window: usize,
        least: usize,
    },
    /// The best results of one song, see [`Store::leaders`].
    Leaders {
        song: String,
        count: usize,
    },
    /// All singers of one song, see [`Store::ranking`].
    Ranking(String),
    /// What can be deleted from a row, see [`Store::erasable`].
    Erasable(Subject),
    /// How many results of UltraStar there are.
    Imported,
    /// All profiles, and which of them the names of UltraStar are.
    Singers,
    /// Write all results into a new file for UltraStar in this folder.
    Export(PathBuf),
}
/// The newest read of every kind. One kind must not drop another: the song
/// list and the results ask for different things after the same song.
type Latest = Arc<Mutex<Vec<(u64, Read)>>>;
pub struct Worker {
    sender: mpsc::SyncSender<Command>,
    replies: mpsc::Receiver<Reply>,
    latest: Latest,
    pending: VecDeque<Write>,
    inflight: bool,
    pub error: Option<String>,
    pub ready: bool,
    join: Option<thread::JoinHandle<()>>,
}
impl Worker {
    pub fn open(path: Option<PathBuf>) -> Self {
        Self::open_with_selections(path, Vec::new())
    }
    pub fn open_with_selections(path: Option<PathBuf>, selections: Vec<String>) -> Self {
        let (sender, receiver) = mpsc::sync_channel(2);
        let (reply_tx, replies) = mpsc::sync_channel(8);
        let latest = Latest::default();
        let reads = latest.clone();
        let join = thread::Builder::new()
            .name("rsing-statistics".into())
            .spawn(move || {
                let open = || {
                    let store = match &path {
                        Some(p) => Store::open(p),
                        None => Store::memory(),
                    }?;
                    let deleted = store.deleted_selections(&selections)?;
                    let _ = reply_tx.send(Reply::DeletedProfiles(deleted));
                    Ok::<_, String>(store)
                };
                let mut store = match open() {
                    Ok(db) => {
                        let _ = reply_tx.send(Reply::Ready);
                        Some(db)
                    }
                    Err(e) => {
                        let _ = reply_tx.send(Reply::Error(e));
                        None
                    }
                };
                loop {
                    match receiver.recv_timeout(Duration::from_millis(10)) {
                        Ok(Command::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Ok(Command::Retry) => {
                            if store.is_none() {
                                match open() {
                                    Ok(db) => {
                                        store = Some(db);
                                        let _ = reply_tx.send(Reply::Ready);
                                    }
                                    Err(e) => {
                                        let _ = reply_tx.send(Reply::Error(e));
                                    }
                                }
                            }
                        }
                        Ok(Command::Write(command)) => {
                            if let Write::Erase(what) = command.as_ref() {
                                let unavailable = || EraseError::Failed("no database".into());
                                let erased = store
                                    .as_mut()
                                    .ok_or_else(unavailable)
                                    .and_then(|db| db.erase(what));
                                let _ = reply_tx.send(Reply::Erased(erased));
                                if reply_tx.send(Reply::Saved).is_err() {
                                    break;
                                }
                                continue;
                            }
                            let result = store
                                .as_mut()
                                .ok_or_else(|| {
                                    WriteError::Database(
                                        "Statistics unavailable. Retry saving.".into(),
                                    )
                                })
                                .and_then(|db| match command.as_ref() {
                                    Write::Start(s) => db.start(s),
                                    Write::Finish(f) => db.finish(f),
                                    Write::Contest(contest) => db.contest(contest),
                                    Write::ContestPeople(change) => db.contest_people(change),
                                    Write::ContestRound(round) => db.contest_round(round),
                                    Write::ContestState(state) => db.contest_state(state),
                                    Write::SavedStates { contests, .. } => {
                                        db.keep_contests(contests)
                                    }
                                    Write::Profile(p) => db.profile(p),
                                    Write::DeleteProfile(id) => db.delete_profile(id),
                                    Write::MoveSong(song) => db.move_song(song),
                                    Write::MoveSongs(songs) => db.move_songs(songs),
                                    Write::Import(import) => db.import(import),
                                    Write::ConnectImports(names) => db.connect_imports(names),
                                    Write::RemoveImports => db.remove_imports(),
                                    Write::Erase(_) => Ok(()),
                                });
                            let db = store.as_mut().filter(|_| result.is_ok());
                            let news = db.and_then(|db| match command.as_ref() {
                                Write::DeleteProfile(id) => {
                                    Some(Reply::DeletedProfiles(vec![id.clone()]))
                                }
                                Write::SavedStates { profiles, .. } => {
                                    let deleted = db.deleted_selections(profiles);
                                    deleted.ok().map(Reply::DeletedProfiles)
                                }
                                Write::ContestState(state)
                                    if matches!(
                                        state.status,
                                        ContestStatus::Aborted | ContestStatus::Completed
                                    ) =>
                                {
                                    Some(Reply::ContestClosed(state.contest.clone()))
                                }
                                Write::Finish(_) => db.take_refused().map(Reply::ContestRefused),
                                _ => None,
                            });
                            if news.is_some_and(|news| reply_tx.send(news).is_err()) {
                                break;
                            }
                            if reply_tx
                                .send(match result {
                                    Ok(()) => Reply::Saved,
                                    Err(WriteError::Rejected(e)) => Reply::Rejected(e),
                                    Err(WriteError::Database(e)) => Reply::Error(e),
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                    let waiting = std::mem::take(&mut *reads.lock().unwrap());
                    for (id, read) in waiting {
                        let reply = match read {
                            Read::Page(q) => Reply::Page(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.query(&q)),
                            ),
                            Read::Contest(contest) => Reply::Contest(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.contest_past(&contest))
                                    .map(|contest| contest.map(Box::new)),
                            ),
                            Read::KindsOf(singer) => Reply::KindsOf(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.kinds_of(&singer)),
                            ),
                            Read::Profiles(s, p, include_deleted, phones) => Reply::Profiles(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| {
                                        db.profiles_with_phones(&s, p, include_deleted, &phones)
                                    }),
                            ),
                            Read::Records(attempt) => Reply::Records(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.records_before(&attempt)),
                            ),
                            Read::Holders { song, of } => Reply::Holders(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| {
                                        let holder = |(part, level): &(u8, String)| {
                                            db.record_holder(&song, *part, level)
                                        };
                                        of.iter().map(holder).collect()
                                    }),
                            ),
                            Read::Songs(profile) => Reply::Songs(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.song_history(profile.as_deref())),
                            ),
                            Read::Leaders { song, count } => Reply::Leaders(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.leaders(&song, count)),
                            ),
                            Read::Ranking(song) => Reply::Ranking(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.ranking(&song))
                                    .map(Box::new),
                            ),
                            Read::Erasable(about) => Reply::Erasable(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.erasable(&about)),
                            ),
                            Read::Averages {
                                players,
                                window,
                                least,
                            } => Reply::Averages(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| {
                                        let average = |player: &Option<String>| match player {
                                            Some(player) => db.average(player, window, least),
                                            None => Ok(None),
                                        };
                                        players.iter().map(average).collect()
                                    }),
                            ),
                            Read::Top(attempt) => Reply::Top(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.top_lists(&attempt)),
                            ),
                            Read::Imported => Reply::Imported(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.imported()),
                            ),
                            Read::Singers => Reply::Singers(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.singers()),
                            ),
                            Read::Export(folder) => Reply::Exported(
                                id,
                                store
                                    .as_ref()
                                    .ok_or_else(|| {
                                        "Statistics unavailable. Retry saving.".to_string()
                                    })
                                    .and_then(|db| db.export_into(&folder)),
                            ),
                        };
                        if reply_tx.send(reply).is_err() {
                            return;
                        }
                    }
                }
                if let Some(db) = store {
                    db.checkpoint();
                }
            })
            .expect("statistics worker thread");
        Self {
            sender,
            replies,
            latest,
            pending: VecDeque::new(),
            inflight: false,
            error: None,
            ready: false,
            join: Some(join),
        }
    }
    pub fn pending(&self) -> usize {
        self.pending.len()
    }
    /// Leave room for the start and the end of the song, for its contest and for the end
    /// of the contest.
    pub fn can_start(&self) -> bool {
        self.ready && self.error.is_none() && self.pending.len() <= CAPACITY - 4
    }
    pub fn enqueue(&mut self, w: Write) -> Result<()> {
        if self.pending.len() >= CAPACITY {
            return Err("Statistics save queue is full".into());
        }
        self.pending.push_back(w);
        self.pump();
        Ok(())
    }
    fn pump(&mut self) {
        if self.ready && self.error.is_none() && !self.inflight {
            if let Some(w) = self.pending.front() {
                if self
                    .sender
                    .try_send(Command::Write(Box::new(w.clone())))
                    .is_ok()
                {
                    self.inflight = true;
                }
            }
        }
    }
    pub fn read(&mut self, id: u64, read: Read) {
        let mut waiting = self.latest.lock().unwrap();
        waiting.retain(|(_, old)| std::mem::discriminant(old) != std::mem::discriminant(&read));
        waiting.push((id, read));
    }
    pub fn retry(&mut self) {
        self.error = None;
        let _ = self.sender.try_send(Command::Retry);
        self.pump();
    }
    pub fn poll(&mut self) -> Vec<Reply> {
        let mut out = Vec::new();
        while let Ok(reply) = self.replies.try_recv() {
            match &reply {
                Reply::Ready => {
                    self.ready = true;
                    self.error = None;
                }
                Reply::Saved | Reply::Rejected(_) => {
                    self.pending.pop_front();
                    self.inflight = false;
                }
                Reply::Error(e) => {
                    self.error = Some(e.clone());
                    self.inflight = false;
                    // What waits is written later. Results must not vanish then.
                    let waiting = self.pending.len();
                    self.pending.retain(|w| !matches!(w, Write::Erase(_)));
                    if self.pending.len() < waiting {
                        out.push(Reply::Erased(Err(EraseError::Failed(e.clone()))));
                    }
                }
                _ => {}
            }
            out.push(reply);
        }
        self.pump();
        out
    }
    pub fn saved(&self) -> bool {
        self.ready && self.error.is_none() && self.pending.is_empty()
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        // The application normally drains interactively before dropping. This
        // fallback is bounded even if a read or filesystem operation stalls.
        let deadline = Instant::now() + Duration::from_millis(300);
        while self.error.is_none() && !self.pending.is_empty() && Instant::now() < deadline {
            self.poll();
            thread::sleep(Duration::from_millis(5));
        }
        let _ = self.sender.try_send(Command::Stop);
        if self.join.as_ref().is_some_and(|j| j.is_finished()) {
            let _ = self.join.take().unwrap().join();
        }
    }
}
