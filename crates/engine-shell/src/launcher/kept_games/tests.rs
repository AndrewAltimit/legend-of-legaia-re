use super::*;

/// A game played for `clock` seconds, standing in `scene`.
fn game(scene: &str, clock: u32) -> Vec<u8> {
    run_game(scene, clock, 0)
}

/// The same under ironman run `run_id` (`0`: no such rule).
fn run_game(scene: &str, clock: u32, run_id: u64) -> Vec<u8> {
    let mut sf = SaveFile::default();
    sf.ext_v2.play_time_seconds = clock;
    // What makes one test game differ from another besides its clock.
    sf.ext.money = clock as i32;
    if run_id != 0 {
        let run = legaia_engine_run_rules::save::RunSave {
            run_id,
            ..Default::default()
        };
        sf.ext_v2.run_rules = run.encode();
    }
    let resume = SaveResume {
        scene: scene.into(),
        ..Default::default()
    };
    sf.write_with_resume(&resume)
}

fn scene(p: &Path) -> String {
    inspect_session(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The scenes of the set-aside games, sorted.
fn kept(dir: &Path) -> Vec<String> {
    let mut v: Vec<_> = set_aside_files(dir).iter().map(|p| scene(p)).collect();
    v.sort();
    v
}

/// A desktop launcher's folder and the sessions started from it.
struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }
    fn dir(&self) -> &Path {
        self.0.path()
    }
    fn left_off(&self) -> PathBuf {
        self.dir().join(LEFT_OFF_SAVE)
    }
    fn stopped(&self) -> PathBuf {
        self.dir().join(INTERRUPTED_SAVE)
    }
    /// Start a game at the title or on `resume`: the play it begins.
    fn start(&self, resume: Option<&Path>) -> Lineage {
        match start_in(self.dir(), resume, true).unwrap() {
            Some(file) => Lineage::resuming(&std::fs::read(file).unwrap()),
            None => Lineage::fresh(),
        }
    }
    fn quit(&self, play: &mut Lineage, copy: &[u8]) {
        keep_left_off_in(self.dir(), &play.stamp(copy)).unwrap();
        let _ = std::fs::remove_file(self.stopped());
    }
    /// The running game's copy reaches the disk and the game dies.
    fn dies(&self, play: &mut Lineage, copy: &[u8]) {
        std::fs::write(self.stopped(), play.stamp(copy)).unwrap();
    }
}

#[test]
fn a_copy_with_a_lineage_reads_as_the_save_it_is() {
    let plain = game("town01", 5);
    let mut play = Lineage::fresh();
    let copy = play.stamp(&plain);
    assert_eq!(
        SaveFile::parse_with_resume(&copy).unwrap(),
        SaveFile::parse_with_resume(&plain).unwrap()
    );
    assert_eq!(without_lineage(&copy), plain);
    assert_eq!(Lineage::read(&copy), Some(play.clone()));
    // Stamping again replaces the lineage.
    assert_eq!(play.stamp(&copy).len(), copy.len());
    // Bytes that only end like one do not read as one, nor panic.
    for bad in [&b"LGKL"[..], b"\xff\xff\xff\xffLGKL", b"\0\0\0\0LGKL", b""] {
        assert_eq!(Lineage::read(bad), None);
        assert_eq!(without_lineage(bad), bad);
    }
    // However often a game is resumed, its copies stay small.
    for _ in 0..200 {
        play = play.resumed();
    }
    assert!(play.stamp(&plain).len() < plain.len() + 500);
}

#[test]
fn resuming_and_quitting_again_and_again_keeps_one_copy() {
    let f = Folder::new();
    let mut play = f.start(None);
    f.quit(&mut play, &game("town01", 100));
    for n in 0..50 {
        let mut play = f.start(Some(&f.left_off()));
        f.quit(&mut play, &game("map01", 200 + n));
    }
    assert_eq!(scene(&f.left_off()), "map01");
    assert!(kept(f.dir()).is_empty());
}

/// One unsaved hour in game B, then ten hours of game A off the card.
#[test]
fn a_longer_game_does_not_take_a_shorter_ones_place() {
    let f = Folder::new();
    let mut b = f.start(None);
    f.quit(&mut b, &game("town01", 3600));
    // Continue from a card, on the title screen or in the launcher.
    let card = f.dir().join("continue.lgsf");
    std::fs::write(&card, game("map02", 36000)).unwrap();
    for resume in [None, Some(card.as_path())] {
        let mut a = f.start(resume);
        f.quit(&mut a, &game("map02", 36100));
        assert_eq!(scene(&f.left_off()), "map02");
        assert!(kept(f.dir()).contains(&"town01".to_string()));
    }
}

#[test]
fn a_new_game_leaves_the_one_quit_before() {
    let f = Folder::new();
    let mut a = f.start(None);
    f.quit(&mut a, &game("map01", 100));
    let mut b = f.start(None);
    f.quit(&mut b, &game("town01", 200));
    assert_eq!(kept(f.dir()), ["map01"]);
    // Back to the first; the second is kept in its turn.
    let first = set_aside_files(f.dir()).remove(0);
    let mut a = f.start(Some(&first));
    assert_eq!(scene(&f.left_off()), "map01");
    assert_eq!(kept(f.dir()), ["town01"]);
    f.quit(&mut a, &game("map01", 150));
    assert_eq!(kept(f.dir()), ["town01"]);
}

/// A crash or a kill, then *Resume game*: the copy moves on, and the one
/// quit before it, which it goes back to, takes no row.
#[test]
fn a_stopped_game_goes_on_as_the_one_quit() {
    let f = Folder::new();
    let mut play = f.start(None);
    f.quit(&mut play, &game("town01", 100));
    let mut play = f.start(Some(&f.left_off()));
    f.dies(&mut play, &game("map01", 200));
    let mut play = f.start(Some(&f.stopped()));
    assert!(!f.stopped().exists());
    assert_eq!(scene(&f.left_off()), "map01");
    assert!(kept(f.dir()).is_empty());
    // Killed again before it took a copy, or quit while loading or on the
    // game-over screen: still there.
    assert_eq!(scene(&f.left_off()), "map01");
    f.quit(&mut play, &game("map02", 300));
    assert!(kept(f.dir()).is_empty());
}

#[test]
fn a_stopped_game_outlives_the_next_ones() {
    let f = Folder::new();
    let mut a = f.start(None);
    f.dies(&mut a, &game("town01", 10));
    let mut b = f.start(None);
    assert!(!f.stopped().exists());
    f.dies(&mut b, &game("map01", 20));
    let mut c = f.start(None);
    f.quit(&mut c, &game("map02", 30));
    assert_eq!(kept(f.dir()), ["map01", "town01"]);
    // What cannot be continued is dropped.
    std::fs::write(f.stopped(), b"junk").unwrap();
    f.start(None);
    assert!(!f.stopped().exists());
    assert_eq!(kept(f.dir()).len(), 2);
}

/// Both launchers resume the same copy: the second quit keeps the first's.
#[test]
fn two_games_resumed_from_one_copy_are_both_kept() {
    let f = Folder::new();
    let mut play = f.start(None);
    f.quit(&mut play, &game("town01", 100));
    let mut a = f.start(Some(&f.left_off()));
    let mut b = f.start(Some(&f.left_off()));
    f.quit(&mut a, &game("map01", 200));
    f.quit(&mut b, &game("map02", 300));
    assert_eq!(scene(&f.left_off()), "map02");
    assert_eq!(kept(f.dir()), ["map01"]);
}

/// While one game runs, a second launcher neither offers its copy nor moves
/// it.
#[test]
fn a_running_games_copy_is_left_alone() {
    let f = Folder::new();
    let lock = lock_running(f.dir()).unwrap();
    assert!(lock.is_some() && game_runs(f.dir()));
    assert!(lock_running(f.dir()).is_err());
    let mut a = f.start(None);
    f.dies(&mut a, &game("town01", 10));
    f.start(None);
    assert_eq!(scene(&f.stopped()), "town01");
    assert!(kept(f.dir()).is_empty());
    // The game ended without a word, and the lock with it. Unlocked and not
    // only closed: a child another test is starting holds the open file from
    // its fork to its exec, and the lock with it.
    lock.unwrap().unlock().unwrap();
    assert!(!game_runs(f.dir()));
    f.start(None);
    assert_eq!(kept(f.dir()), ["town01"]);
}

/// A save the session wrote, loaded again after a defeat, goes on from the
/// copy the session was resumed from; a point past the save does not.
#[test]
fn a_reloaded_save_goes_on_from_the_same_play() {
    let mut play = Lineage::fresh();
    let quit = play.stamp(&game("town01", 1));
    let mut play = Lineage::resuming(&quit);
    let at_save = play.clone();
    let after_save = play.stamp(&game("map01", 2));
    let reloaded = at_save.resumed().stamp(&game("map01", 3));
    assert!(supersedes(&reloaded, &quit, &[]));
    assert!(!supersedes(&reloaded, &after_save, &[]));
}

#[test]
fn a_copy_the_card_holds_is_not_set_aside() {
    let copy = Lineage::fresh().stamp(&game("town01", 7));
    let other = Lineage::fresh().stamp(&game("map01", 9));
    let mut saved = SaveFile::parse_with_resume(&copy).unwrap();
    // The party walked on for a minute after the save.
    saved.0.ext_v2.play_time_seconds -= 5;
    saved.0.ext_v2.field_position = Some((1, 2));
    assert!(supersedes(&other, &copy, &[saved.clone()]));
    saved.0.ext.money += 1;
    assert!(!supersedes(&other, &copy, &[saved]));
}

/// An ironman run has one save: a later point of it replaces an earlier one
/// even off its autosave, and a point further on is kept.
#[test]
fn an_ironman_run_leaves_no_earlier_point_behind() {
    let f = Folder::new();
    let mut play = f.start(None);
    f.quit(&mut play, &run_game("town01", 100, 7));
    let mut play = f.start(None);
    f.quit(&mut play, &run_game("map01", 200, 7));
    assert!(kept(f.dir()).is_empty());
    let mut play = f.start(None);
    f.quit(&mut play, &run_game("map02", 150, 7));
    assert_eq!(kept(f.dir()), ["map01"]);
    // Another run is another game.
    let mut play = f.start(None);
    f.quit(&mut play, &run_game("town0b", 900, 8));
    assert_eq!(kept(f.dir()), ["map01", "map02"]);
}

#[test]
fn copies_do_not_pile_up() {
    let f = Folder::new();
    let day = std::time::Duration::from_secs(86400);
    let start = std::time::SystemTime::now() - day * 100;
    for n in 0..KEPT_MAX as u32 + 5 {
        let mut play = f.start(None);
        f.quit(&mut play, &game(&format!("s{n:02}"), n));
        let file = std::fs::File::options().write(true).open(f.left_off());
        file.unwrap().set_modified(start + day * n).unwrap();
    }
    let names = kept(f.dir());
    assert_eq!(names.len(), KEPT_MAX);
    // The one quit last is not among them, and the oldest went.
    assert_eq!((&*names[0], &*names[KEPT_MAX - 1]), ("s04", "s23"));
    // Resuming the oldest with all places taken does not delete it.
    let oldest = set_aside_files(f.dir()).pop().unwrap();
    let mut a = Lineage::fresh();
    f.dies(&mut a, &game("town01", 1));
    f.start(Some(&oldest));
    assert_eq!(scene(&f.left_off()), "s04");
    let names = kept(f.dir());
    assert!(names.contains(&"town01".into()) && names.contains(&"s24".into()));
    assert!(names.len() <= KEPT_MAX);
}

/// A phone keeps its interrupted game under one name.
#[test]
fn a_phone_resumes_in_place() {
    let f = Folder::new();
    let phone = |resume: Option<&Path>| start_in(f.dir(), resume, false).unwrap();
    std::fs::write(f.stopped(), game("town01", 1)).unwrap();
    assert_eq!(phone(Some(&f.stopped())), Some(f.stopped()));
    assert_eq!(phone(None), None);
    std::fs::write(f.stopped(), game("map01", 2)).unwrap();
    let first = f.dir().join("interrupted-1.lgsf");
    let resumed = phone(Some(&first)).unwrap();
    assert_eq!(scene(&resumed), "town01");
    assert_eq!(resumed.file_name(), f.stopped().file_name());
    assert_eq!(kept(f.dir()), ["map01"]);
}

/// A copy from a release that wrote no lineage is resumed and replaced like
/// any other.
#[test]
fn an_older_copy_gets_a_lineage() {
    let f = Folder::new();
    std::fs::write(f.stopped(), game("town01", 1)).unwrap();
    let mut play = f.start(Some(&f.stopped()));
    f.quit(&mut play, &game("map01", 2));
    assert!(kept(f.dir()).is_empty());
}

const CHILD: &str = "LEGAIA_KEPT_GAMES_CHILD";

/// Run `test` of this file in a process and a folder of its own: the crash
/// copy is one per process and goes to the working directory.
fn child(test: &str, dir: &Path) -> std::process::Command {
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", &format!("launcher::kept_games::tests::{test}")])
        .env(CHILD, "1")
        .current_dir(dir);
    cmd
}

fn run_child(test: &str) {
    let dir = tempfile::tempdir().unwrap();
    let out = child(test, dir.path()).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(dir.path().join("done").exists(), "the child ran nothing");
}

#[test]
fn fallen_run_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let game = |run_id| run_game("town01", 1, run_id);
    let there = |name: &str| Path::new(name).exists();
    // The party of run 7 falls while the launcher's folder also holds
    // another run and a game without the rule.
    std::fs::write("interrupted-1.lgsf", Lineage::fresh().stamp(&game(7))).unwrap();
    std::fs::write("interrupted-2.lgsf", game(8)).unwrap();
    std::fs::write("interrupted-3.lgsf", game(0)).unwrap();
    std::fs::write(LEFT_OFF_SAVE, game(7)).unwrap();
    publish_crash_copy(Some(game(7)));
    assert!(there(INTERRUPTED_SAVE));
    erase_set_aside_run(7);
    // The process may be killed from here on, or panic.
    assert!(!there(INTERRUPTED_SAVE), "the fallen run is offered again");
    write_crash_copy();
    assert!(!there(INTERRUPTED_SAVE), "a panic wrote the fallen run");
    assert!(!there("interrupted-1.lgsf") && !there(LEFT_OFF_SAVE));
    assert!(there("interrupted-2.lgsf") && there("interrupted-3.lgsf"));
    // Another run's copies stay, held and on disk; so do those of a
    // game without the rule, whatever is asked.
    for (kept, fell) in [(8, 7), (0, 7), (0, 0)] {
        std::fs::write(LEFT_OFF_SAVE, game(kept)).unwrap();
        publish_crash_copy(Some(game(kept)));
        erase_set_aside_run(fell);
        assert!(there(INTERRUPTED_SAVE) && there(LEFT_OFF_SAVE));
        std::fs::remove_file(INTERRUPTED_SAVE).unwrap();
        write_crash_copy();
        assert_eq!(std::fs::read(INTERRUPTED_SAVE).unwrap(), game(kept));
    }
    std::fs::write("done", "").unwrap();
}

/// Once an ironman run's party fell nothing of it is left to resume,
/// even if the game is killed before the title comes back.
#[test]
fn a_fallen_run_leaves_no_copy() {
    run_child("fallen_run_child");
}

#[test]
fn second_game_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    // The other game, which this process stands in for, holds the lock.
    let other = lock_running(Path::new("")).unwrap();
    std::fs::write(INTERRUPTED_SAVE, game("town01", 1)).unwrap();
    assert_eq!(stopped_game(), None);
    publish_crash_copy(Some(game("map01", 2)));
    assert_eq!(scene(Path::new(INTERRUPTED_SAVE)), "town01");
    assert_eq!(kept(Path::new("")), ["map01"]);
    forget_crash_copy();
    assert_eq!(scene(Path::new(INTERRUPTED_SAVE)), "town01");
    assert!(kept(Path::new("")).is_empty());
    drop(other);
    assert!(stopped_game().is_some());
    std::fs::write("done", "").unwrap();
}

/// A second game at the same time keeps its copy beside the first's, and
/// quitting it takes only its own away.
#[test]
fn a_second_game_keeps_its_own_copy() {
    run_child("second_game_child");
}
