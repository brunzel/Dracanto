//! Files that are kept, replaced, refused and left alone.

use super::*;
use serde::Deserialize;
use std::fs;

const FILE: &str = "contests/single.json";
/// Long enough for every disk; the tests never wait for it to pass.
const LONG: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    step: u64,
    /// New in version 2.
    #[serde(default)]
    words: Vec<String>,
}

impl Keep for State {
    const VERSION: u64 = 2;

    fn check(&self) -> Result<(), String> {
        match self.step {
            13 => Err("nobody can go on from here".into()),
            _ => Ok(()),
        }
    }
}

fn state(step: u64) -> State {
    State {
        step,
        words: vec!["Ä \"b\"".into()],
    }
}

fn keeper() -> (tempfile::TempDir, Keeper) {
    let folder = tempfile::tempdir().unwrap();
    let keeper = Keeper::new(folder.path().to_path_buf());
    (folder, keeper)
}

fn found(keeper: &Keeper) -> Found<State> {
    keeper.load(FILE)
}

#[test]
fn the_last_word_for_a_file_counts() {
    let (folder, keeper) = keeper();
    assert_eq!(found(&keeper), Found::Nothing);
    for step in 100..200 {
        keeper.save(FILE, &state(step));
        // It is known at once, whether the disk has it or not.
        assert_eq!(found(&keeper), Found::State(state(step)));
    }
    keeper.save("other.json", &state(1));
    assert!(keeper.wait(LONG));
    assert_eq!(found(&keeper), Found::State(state(199)));
    let again = Keeper::new(folder.path().to_path_buf());
    assert_eq!(found(&again), Found::State(state(199)));
    assert_eq!(again.load("other.json"), Found::State(state(1)));

    // A deleted one never comes back because of a step before.
    for step in 100..150 {
        keeper.save(FILE, &state(step));
        keeper.delete::<State>(FILE);
        assert_eq!(found(&keeper), Found::Nothing);
    }
    assert!(keeper.wait(LONG));
    assert!(!folder.path().join(FILE).exists());
    keeper.delete::<State>(FILE);
    keeper.save(FILE, &state(7));
    assert!(keeper.wait(LONG));
    assert_eq!(found(&again), Found::State(state(7)));
    assert_eq!(keeper.take_problem(), None);
    // Nothing is left beside the two files.
    let beside = fs::read_dir(folder.path().join("contests")).unwrap();
    assert_eq!(beside.count(), 1);
}

#[test]
fn a_file_with_an_older_version_is_understood() {
    let (folder, keeper) = keeper();
    let path = folder.path().join("old.json");
    fs::write(&path, r#"{"version":1,"step":4,"gone":true}"#).unwrap();
    let old = State {
        step: 4,
        words: Vec::new(),
    };
    assert_eq!(keeper.load("old.json"), Found::State(old));
    // It makes room without a copy: nothing is lost.
    keeper.save("old.json", &state(5));
    assert!(keeper.wait(LONG));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(r#""version":2"#), "{text}");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_file_that_cannot_be_used_is_kept_once_when_something_new_begins() {
    let newer = r#"{"version":3,"step":"far"}"#;
    for (content, name, newer) in [
        (newer, "single.newer.json", true),
        ("{ half a fil", "single.broken.json", false),
        ("[1, 2]", "single.broken.json", false),
        (r#"{"step":4}"#, "single.broken.json", false),
        (r#"{"version":2}"#, "single.broken.json", false),
        (r#"{"version":2,"step":13}"#, "single.broken.json", false),
    ] {
        let (folder, keeper) = keeper();
        let path = folder.path().join(FILE);
        let kept = path.with_file_name(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        let unusable = |found: Found<State>| match found {
            Found::Newer => newer,
            Found::Broken(why) => !newer && !why.is_empty(),
            _ => false,
        };
        assert!(unusable(found(&keeper)), "{content}");
        // Looking at it moves nothing, and nobody can delete it by mistake.
        keeper.delete::<State>(FILE);
        assert!(keeper.wait(LONG));
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
        assert!(!kept.exists());

        keeper.save(FILE, &state(1));
        assert!(keeper.wait(LONG));
        assert_eq!(fs::read_to_string(&kept).unwrap(), content);
        assert_eq!(found(&keeper), Found::State(state(1)));
        // Only this once.
        fs::write(&kept, "mine").unwrap();
        keeper.save(FILE, &state(2));
        keeper.delete::<State>(FILE);
        assert!(keeper.wait(LONG));
        assert_eq!(fs::read_to_string(&kept).unwrap(), "mine");
        assert!(!path.exists());
        assert_eq!(keeper.take_problem(), None);
    }
}

#[test]
fn a_state_that_nobody_can_go_on_with_does_not_replace_the_last_one() {
    let (_folder, keeper) = keeper();
    assert!(keeper.save(FILE, &state(12)));
    assert!(!keeper.save(FILE, &state(13)));
    assert!(keeper.wait(LONG));
    assert_eq!(found(&keeper), Found::State(state(12)));
    assert!(keeper.take_problem().unwrap().contains("go on"));
}

#[test]
fn whoever_does_not_own_the_files_leaves_them_alone() {
    let nowhere = Keeper::default();
    assert!(!nowhere.save(FILE, &state(1)));
    nowhere.delete::<State>(FILE);
    assert_eq!(found(&nowhere), Found::Nothing);
    assert!(nowhere.wait(Duration::ZERO), "nothing to wait for");
    assert_eq!(nowhere.take_problem(), None);
}

#[test]
fn what_the_disk_refuses_is_tried_again() {
    let (folder, keeper) = keeper();
    // A file where the folder has to be.
    let obstacle = folder.path().join("contests");
    fs::write(&obstacle, "in the way").unwrap();
    keeper.save(FILE, &state(1));
    assert!(!keeper.wait(Duration::from_millis(100)));
    assert_eq!(keeper.progress(FILE), Progress::Refused);
    assert_eq!(found(&keeper), Found::State(state(1)), "not forgotten");
    let problem = keeper.take_problem().unwrap();
    assert!(problem.starts_with(FILE), "{problem}");
    // Another one does not wait for it.
    keeper.save("other.json", &state(3));
    let started = Instant::now();
    while !folder.path().join("other.json").exists() {
        assert!(started.elapsed() < LONG);
        std::thread::yield_now();
    }
    assert_eq!(keeper.take_problem(), None, "it is said once");
    fs::remove_file(&obstacle).unwrap();
    assert!(keeper.wait(LONG));
    assert_eq!(keeper.progress(FILE), Progress::Idle);
    assert_eq!(found(&keeper), Found::State(state(1)));
    assert!(folder.path().join(FILE).exists());
}
