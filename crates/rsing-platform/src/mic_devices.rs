//! The list of known microphones. Searching can take seconds or never end, so
//! it runs on a thread of its own and everybody reads the last known list.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::mic::DeviceSpec;
use crate::mic_remote::RemoteInput;

/// How long the first search may take before the devices found so far count.
const DEVICE_ENUM_TIMEOUT: Duration = Duration::from_secs(3);

/// The microphones of the last search.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputDevices {
    pub list: Vec<DeviceSpec>,
    /// `DeviceSpec::index` of the system default.
    pub default_index: Option<usize>,
    /// Microphones that are there but not wanted. Only the page that hides them needs
    /// to know, so nobody else can give them to a player by mistake.
    pub hidden: Vec<DeviceSpec>,
}

/// What a search has found so far.
#[derive(Default)]
struct Search {
    default_name: Option<String>,
    /// Unique names with their channel counts.
    found: Vec<(String, usize)>,
}

#[derive(Default)]
struct State {
    /// Every name ever seen; its position is the index of the device, which
    /// therefore survives plugging in and removing others.
    names: Vec<String>,
    known: Option<Arc<InputDevices>>,
    /// The devices of this computer in `known`, hidden or not, as the search found them.
    own: Vec<DeviceSpec>,
    /// Start of the search that is still running. A search that never ends
    /// stays here, so its blocked thread remains the only one.
    running: Option<(Instant, Search)>,
    /// Devices that this process records from. Some systems hide a device in
    /// use from a search.
    in_use: BTreeSet<String>,
    /// Names of the microphones that nobody wants to see.
    hidden: BTreeSet<String>,
    /// Microphones in the network, which no search finds.
    remote: Vec<Arc<RemoteInput>>,
}

impl State {
    fn index(&mut self, name: &str) -> usize {
        self.names
            .iter()
            .position(|known| known == name)
            .unwrap_or_else(|| {
                self.names.push(name.to_string());
                self.names.len() - 1
            })
    }

    fn accept(&mut self, search: &Search) {
        let mut list: Vec<DeviceSpec> = search
            .found
            .iter()
            .map(|(name, channels)| DeviceSpec {
                index: self.index(name),
                name: name.clone(),
                max_input_channels: *channels,
                remote: false,
            })
            .collect();
        for old in &self.own {
            if self.in_use.contains(&old.name) && !list.iter().any(|d| d.name == old.name) {
                list.push(old.clone());
            }
        }
        let default_index = list
            .iter()
            .find(|d| Some(&d.name) == search.default_name.as_ref())
            .map(|d| d.index);
        self.own = list;
        self.publish(default_index);
    }

    /// The devices of this computer, and behind them those in the network.
    fn publish(&mut self, default_index: Option<usize>) {
        let own = self.own.iter().cloned();
        let (hidden, mut list): (Vec<_>, Vec<_>) =
            own.partition(|device| self.hidden.contains(&device.name));
        for remote in self.remote.clone() {
            list.push(DeviceSpec {
                index: self.index(remote.name()),
                name: remote.name().to_string(),
                max_input_channels: 1,
                remote: true,
            });
        }
        let devices = InputDevices {
            list,
            default_index,
            hidden,
        };
        // An unchanged list keeps its identity: readers compare pointers.
        if self.known.as_deref() != Some(&devices) {
            self.known = Some(Arc::new(devices));
        }
    }

    /// The same devices for other phones or other wishes. The first search takes these
    /// over at its end.
    fn publish_again(&mut self) {
        if let Some(known) = self.known.clone() {
            self.publish(known.default_index);
        }
    }
}

/// The microphones of this process.
#[derive(Clone, Default)]
pub(crate) struct DeviceCache(Arc<Mutex<State>>);

impl DeviceCache {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The last known devices, or `None` while the first search is running.
    pub fn known(&self) -> Option<Arc<InputDevices>> {
        self.known_at(Instant::now())
    }

    fn known_at(&self, now: Instant) -> Option<Arc<InputDevices>> {
        let mut state = self.state();
        if state.known.is_none() {
            if let Some((started, partial)) = state.running.take() {
                if now.saturating_duration_since(started) >= DEVICE_ENUM_TIMEOUT {
                    state.accept(&partial);
                }
                state.running = Some((started, partial));
            }
        }
        state.known.clone()
    }

    /// Look for devices in the background, unless a search is running already.
    /// `search` reports with [`Self::found`] and [`Self::found_default`].
    pub fn refresh<F>(&self, search: F)
    where
        F: FnOnce(&DeviceCache) + Send + 'static,
    {
        {
            let mut state = self.state();
            if state.running.is_some() {
                return;
            }
            state.running = Some((Instant::now(), Search::default()));
        }
        let cache = self.clone();
        let thread = std::thread::Builder::new()
            .name("rsing-mic-enum".into())
            .spawn(move || {
                search(&cache);
                cache.finish();
            });
        if thread.is_err() {
            self.finish();
        }
    }

    fn finish(&self) {
        let mut state = self.state();
        if let Some((_, complete)) = state.running.take() {
            state.accept(&complete);
        }
    }

    pub fn found(&self, name: String, channels: usize) {
        if let Some((_, search)) = &mut self.state().running {
            search.found.push((name, channels));
        }
    }

    pub fn found_default(&self, name: String) {
        if let Some((_, search)) = &mut self.state().running {
            search.default_name = Some(name);
        }
    }

    /// These microphones are in the network now.
    pub fn set_remote(&self, remote: Vec<Arc<RemoteInput>>) {
        let mut state = self.state();
        state.remote = remote;
        state.publish_again();
    }

    /// Leave these microphones out from now on.
    pub fn set_hidden(&self, hidden: BTreeSet<String>) {
        let mut state = self.state();
        state.hidden = hidden;
        state.publish_again();
    }

    pub fn remote(&self, name: &str) -> Option<Arc<RemoteInput>> {
        let state = self.state();
        state.remote.iter().find(|r| r.name() == name).cloned()
    }

    pub fn hold(&self, name: &str) {
        self.state().in_use.insert(name.to_string());
    }

    pub fn release(&self, name: &str) {
        self.state().in_use.remove(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};

    fn names(cache: &DeviceCache) -> Vec<String> {
        let known = cache.known().unwrap_or_default();
        known.list.iter().map(|d| d.name.clone()).collect()
    }

    /// A finished search with these devices; the first one is the default.
    fn search_now(cache: &DeviceCache, devices: &[&str]) {
        let devices: Vec<String> = devices.iter().map(|d| d.to_string()).collect();
        cache.refresh(move |cache| {
            cache.found_default(devices[0].clone());
            devices.into_iter().for_each(|name| cache.found(name, 1));
        });
        settle(cache);
    }

    fn settle(cache: &DeviceCache) {
        while cache.state().running.is_some() {
            std::thread::yield_now();
        }
    }

    /// A search that finds `name` and then waits for `end`.
    fn search_until(cache: &DeviceCache, name: &'static str, end: Receiver<()>) {
        let (found_tx, found) = channel();
        cache.refresh(move |cache| {
            cache.found(name.to_string(), 1);
            found_tx.send(()).unwrap();
            let _ = end.recv();
        });
        found.recv().unwrap();
    }

    #[test]
    fn a_microphone_plugged_in_later_is_found_and_keeps_the_others_apart() {
        let cache = DeviceCache::default();
        assert_eq!(cache.known(), None);
        search_now(&cache, &["Built-in", "USB"]);
        let before = cache.known().unwrap();
        assert_eq!(before.default_index, Some(0));
        search_now(&cache, &["Headset", "Built-in", "USB"]);
        let after = cache.known().unwrap();
        assert_eq!(names(&cache), ["Headset", "Built-in", "USB"]);
        for old in &before.list {
            assert!(after.list.contains(old), "the index still means {old:?}");
        }
        assert_eq!(after.default_index, Some(2));
        search_now(&cache, &["Headset", "Built-in", "USB"]);
        assert!(Arc::ptr_eq(&after, &cache.known().unwrap()), "no news");
        search_now(&cache, &["USB"]);
        assert_eq!(names(&cache), ["USB"]);
        assert_eq!(cache.known().unwrap().list[0].index, 1);
    }

    #[test]
    fn a_stuck_search_keeps_the_old_list_and_stays_the_only_one() {
        let cache = DeviceCache::default();
        search_now(&cache, &["Built-in"]);
        let (end, stuck) = channel();
        search_until(&cache, "USB", stuck);
        let late = Instant::now() + DEVICE_ENUM_TIMEOUT * 10;
        assert_eq!(cache.known_at(late).unwrap().list[0].name, "Built-in");
        cache.refresh(|_| panic!("a second search beside the stuck one"));
        assert_eq!(names(&cache), ["Built-in"]);
        // It does come back after all.
        end.send(()).unwrap();
        settle(&cache);
        assert_eq!(names(&cache), ["USB"]);
    }

    #[test]
    fn a_first_search_that_hangs_reports_what_it_found_after_the_deadline() {
        let cache = DeviceCache::default();
        let (_end, stuck) = channel();
        search_until(&cache, "Built-in", stuck);
        assert_eq!(cache.known(), None);
        let known = cache.known_at(Instant::now() + DEVICE_ENUM_TIMEOUT);
        assert_eq!(known.unwrap().list[0].name, "Built-in");
    }

    #[test]
    fn microphones_in_the_network_stand_behind_the_others_and_survive_a_search() {
        let phone = |name: &str| Arc::new(RemoteInput::new(name.into(), String::new()));
        let cache = DeviceCache::default();
        cache.set_remote(vec![phone("Ada")]);
        assert_eq!(cache.known(), None, "nothing is known before a search");
        search_now(&cache, &["Built-in"]);
        assert_eq!(names(&cache), ["Built-in", "Ada"]);
        assert_eq!(cache.known().unwrap().default_index, Some(0));
        cache.set_remote(vec![phone("Ada"), phone("Bob")]);
        let before = cache.known().unwrap();
        search_now(&cache, &["Built-in"]);
        assert!(Arc::ptr_eq(&before, &cache.known().unwrap()), "no news");
        assert!(cache.remote("Bob").is_some() && cache.remote("Built-in").is_none());
        cache.set_remote(Vec::new());
        assert_eq!(names(&cache), ["Built-in"]);
    }

    #[test]
    fn a_hidden_microphone_is_nowhere_but_in_its_own_list() {
        let hide = |cache: &DeviceCache, names: &[&str]| {
            cache.set_hidden(names.iter().map(|name| name.to_string()).collect());
        };
        let hidden = |cache: &DeviceCache| {
            let known = cache.known().unwrap();
            known
                .hidden
                .iter()
                .map(|d| d.name.clone())
                .collect::<Vec<_>>()
        };
        let cache = DeviceCache::default();
        hide(&cache, &["Remote Desktop", "Gone"]);
        assert_eq!(cache.known(), None, "nothing is known before a search");
        search_now(&cache, &["Built-in", "Remote Desktop", "USB"]);
        assert_eq!(names(&cache), ["Built-in", "USB"]);
        assert_eq!(hidden(&cache), ["Remote Desktop"]);
        // At once, without a search, and with a phone behind the others.
        let phone = RemoteInput::new("Ada".into(), String::new());
        cache.set_remote(vec![Arc::new(phone)]);
        hide(&cache, &["Built-in"]);
        assert_eq!(names(&cache), ["Remote Desktop", "USB", "Ada"]);
        assert_eq!(hidden(&cache), ["Built-in"]);
        // The default device of the system keeps its number, but serves nobody.
        let known = cache.known().unwrap();
        assert_eq!(known.default_index, Some(0));
        let inputs = crate::mic::assign_inputs(1, &Default::default(), &known.list, Some(0));
        assert_eq!(inputs, [Some((1, 0))]);
        // One that still records does not get lost.
        cache.hold("Built-in");
        search_now(&cache, &["USB"]);
        assert_eq!(hidden(&cache), ["Built-in"]);
        hide(&cache, &[]);
        assert_eq!(names(&cache), ["USB", "Built-in", "Ada"]);
    }

    #[test]
    fn a_device_in_use_stays_listed_until_it_is_closed() {
        let cache = DeviceCache::default();
        search_now(&cache, &["Built-in", "USB"]);
        cache.hold("USB");
        search_now(&cache, &["Built-in"]);
        assert_eq!(names(&cache), ["Built-in", "USB"]);
        cache.release("USB");
        search_now(&cache, &["Built-in"]);
        assert_eq!(names(&cache), ["Built-in"]);
    }
}
