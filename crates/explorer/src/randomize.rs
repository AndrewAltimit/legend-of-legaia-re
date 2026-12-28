//! Making a randomized game: the choices, the presets and the run.
//!
//! The work is `legaia-patcher randomize`, the program that ships beside the
//! engine, started as a child process the way [`crate::launch`] starts the
//! game. So a seed made here is the seed the command line makes, a run can be
//! stopped, and Explorer links none of the patching code. The result is a
//! patch file (`.ppf`); the disc image is only read.
//!
//! The presets are the site's (`site/js/rom-patcher-presets.js`), and a test
//! holds the two tables together.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use legaia_app_theme::release_layout::TOOLS_DIR;
use legaia_app_theme::settings_file;
use serde::{Deserialize, Serialize};

use crate::Library;
use crate::library::Source;

/// How one part of the game is reassigned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mix {
    #[default]
    Off,
    /// The same set, in new places.
    Shuffle,
    /// Fresh draws from everything in the game.
    Random,
}

impl Mix {
    pub const ALL: [Mix; 3] = [Mix::Off, Mix::Shuffle, Mix::Random];

    pub fn name(self) -> &'static str {
        match self {
            Mix::Off => "Off",
            Mix::Shuffle => "Shuffle",
            Mix::Random => "Random",
        }
    }

    /// The patcher's spelling.
    fn flag(self) -> &'static str {
        match self {
            Mix::Off => "none",
            Mix::Shuffle => "shuffle",
            Mix::Random => "random",
        }
    }
}

/// Where a random fight's monsters come from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    #[default]
    Scene,
    Kingdom,
    World,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Scope::Scene, Scope::Kingdom, Scope::World];

    pub fn name(self) -> &'static str {
        match self {
            Scope::Scene => "The same place",
            Scope::Kingdom => "The same kingdom",
            Scope::World => "Anywhere",
        }
    }

    fn flag(self) -> &'static str {
        match self {
            Scope::Scene => "scene",
            Scope::Kingdom => "kingdom",
            Scope::World => "world",
        }
    }
}

/// The highest starting level the patcher can write.
pub const MAX_START_LEVEL: u8 = 14;
/// The most random items the starting bag holds.
pub const MAX_START_ITEMS: u8 = 7;

/// What a run changes. Everything off is the original game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choices {
    pub drops: Mix,
    pub chests: Mix,
    pub shops: Mix,
    pub casino: Mix,
    pub steals: Mix,
    pub encounters: Mix,
    pub scope: Scope,
    pub monster_stats: Mix,
    pub move_power: Mix,
    pub elements: Mix,
    pub arts: Mix,
    pub spell_cost: Mix,
    pub equip_bonus: Mix,
    pub doors: Mix,
    pub house_doors: bool,
    pub equipment_drops: bool,
    pub weapon_specialty: bool,
    pub flee_exp: bool,
    pub enemy_ally: bool,
    pub seru_trade: bool,
    pub delilas_challenge: bool,
    pub unused_content: bool,
    pub fixes: bool,
    /// Door of Wind, Incense and the three convenience accessories.
    pub travel_kit: bool,
    pub start_items: u8,
    /// `0` or `1` leaves the original start.
    pub start_level: u8,
}

/// A named set of [`Choices`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Items,
    Balanced,
    Chaos,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::Items, Preset::Balanced, Preset::Chaos];

    pub fn name(self) -> &'static str {
        match self {
            Preset::Items => "Item Mix-up",
            Preset::Balanced => "Balanced",
            Preset::Chaos => "Full Chaos",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Preset::Items => "The same items in new spots. Fights stay as they were.",
            Preset::Balanced => "A fresh but fair first run, with a stronger start.",
            Preset::Chaos => "Everything random, doors and monsters too.",
        }
    }

    pub fn choices(self) -> Choices {
        use Mix::{Random, Shuffle};
        match self {
            Preset::Items => Choices {
                drops: Shuffle,
                chests: Shuffle,
                shops: Shuffle,
                casino: Shuffle,
                steals: Shuffle,
                equipment_drops: true,
                ..Choices::default()
            },
            Preset::Balanced => Choices {
                drops: Shuffle,
                encounters: Shuffle,
                scope: Scope::Kingdom,
                flee_exp: true,
                chests: Shuffle,
                steals: Shuffle,
                arts: Shuffle,
                equip_bonus: Shuffle,
                equipment_drops: true,
                seru_trade: true,
                enemy_ally: true,
                fixes: true,
                delilas_challenge: true,
                travel_kit: true,
                start_items: 5,
                start_level: 5,
                ..Choices::default()
            },
            Preset::Chaos => Choices {
                drops: Random,
                encounters: Random,
                scope: Scope::World,
                flee_exp: true,
                chests: Random,
                shops: Random,
                casino: Random,
                steals: Random,
                arts: Random,
                doors: Random,
                house_doors: true,
                unused_content: true,
                monster_stats: Random,
                move_power: Random,
                elements: Random,
                spell_cost: Random,
                equip_bonus: Random,
                weapon_specialty: true,
                equipment_drops: true,
                seru_trade: true,
                enemy_ally: true,
                fixes: true,
                delilas_challenge: true,
                travel_kit: true,
                start_items: 5,
                start_level: 10,
            },
        }
    }

    /// The preset `c` is, unless something in it was changed.
    pub fn of(c: &Choices) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.choices() == *c)
    }
}

impl Choices {
    /// Whether the run would leave the game as it is.
    pub fn is_original(&self) -> bool {
        // What only shapes another choice changes nothing alone.
        let c = Choices {
            scope: Scope::default(),
            unused_content: false,
            start_level: if self.start_level <= 1 {
                0
            } else {
                self.start_level
            },
            ..self.clone()
        };
        c == Choices::default()
    }

    /// The choices whose [`Self::flags`] are `flags`. A flag this version
    /// does not have is refused: leaving it out would make another game.
    pub fn from_flags<'a>(flags: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let given: std::collections::BTreeSet<&str> = flags.into_iter().collect();
        let mut c = Choices::default();
        for flag in &given {
            let (name, value) = flag.split_once('=').unwrap_or((flag, ""));
            let mix = Mix::ALL.into_iter().find(|m| m.flag() == value);
            let number = value.parse::<u8>().ok();
            match (name, mix, number) {
                ("--drops", Some(m), _) => c.drops = m,
                ("--chests", Some(m), _) => c.chests = m,
                ("--shops", Some(m), _) => c.shops = m,
                ("--casino", Some(m), _) => c.casino = m,
                ("--steals", Some(m), _) => c.steals = m,
                ("--encounters", Some(m), _) => c.encounters = m,
                ("--monster-stats", Some(m), _) => c.monster_stats = m,
                ("--move-power", Some(m), _) => c.move_power = m,
                ("--element-affinity", Some(m), _) => c.elements = m,
                ("--arts", Some(m), _) => c.arts = m,
                ("--spell-cost", Some(m), _) => c.spell_cost = m,
                ("--equip-bonus", Some(m), _) => c.equip_bonus = m,
                ("--doors", Some(m), _) => c.doors = m,
                ("--encounter-scope", ..) => {
                    let scope = Scope::ALL.into_iter().find(|s| s.flag() == value);
                    c.scope = scope.unwrap_or_default();
                }
                ("--starting-items", _, Some(n)) => c.start_items = n,
                ("--starting-level", _, Some(n)) => c.start_level = n,
                _ => {}
            }
        }
        c.house_doors = given.contains("--house-doors=shuffle");
        c.equipment_drops = given.contains("--equipment-drops");
        c.weapon_specialty = given.contains("--weapon-specialty");
        c.flee_exp = given.contains("--flee-exp");
        c.enemy_ally = given.contains("--enemy-ally");
        c.seru_trade = given.contains("--seru-trade");
        c.delilas_challenge = given.contains("--delilas-challenge");
        c.unused_content = given.contains("--unused-enemies");
        c.fixes = given.contains("--jewel-fix");
        c.travel_kit = given.contains("--door-of-wind=10");
        // Whatever these choices do not say back was not understood.
        let said = c.flags();
        match given.iter().find(|f| !said.iter().any(|s| s == *f)) {
            None if said.len() == given.len() => Ok(c),
            Some(odd) => Err(format!(
                "This seed uses {odd}, which this version of Legaia Explorer does not have. Use \
                 the same version as your friend, or ask for the patch file."
            )),
            None => Err("Part of the line is missing. Copy it again, all of it.".into()),
        }
    }

    /// The `legaia-patcher randomize` flags for these choices.
    pub fn flags(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (flag, mix) in [
            ("--drops", self.drops),
            ("--chests", self.chests),
            ("--shops", self.shops),
            ("--casino", self.casino),
            ("--steals", self.steals),
            ("--encounters", self.encounters),
            ("--monster-stats", self.monster_stats),
            ("--move-power", self.move_power),
            ("--element-affinity", self.elements),
            ("--arts", self.arts),
            ("--spell-cost", self.spell_cost),
            ("--equip-bonus", self.equip_bonus),
            ("--doors", self.doors),
        ] {
            if mix != Mix::Off {
                out.push(format!("{flag}={}", mix.flag()));
            }
        }
        if self.encounters != Mix::Off {
            out.push(format!("--encounter-scope={}", self.scope.flag()));
        }
        if self.house_doors {
            out.push("--house-doors=shuffle".into());
        }
        let mut on = |yes: bool, flags: &[&str]| {
            if yes {
                out.extend(flags.iter().map(|f| f.to_string()));
            }
        };
        on(self.equipment_drops, &["--equipment-drops"]);
        on(self.weapon_specialty, &["--weapon-specialty"]);
        on(self.flee_exp, &["--flee-exp"]);
        on(self.enemy_ally, &["--enemy-ally"]);
        on(self.seru_trade, &["--seru-trade"]);
        on(
            self.delilas_challenge,
            &["--delilas-challenge", "--custom-items"],
        );
        on(self.unused_content, &["--unused-enemies", "--unused-items"]);
        on(
            self.fixes,
            &[
                "--jewel-fix",
                "--approach-softlock-fix",
                "--fortress-encounter-fix",
                "--conkram-freeze-fix",
            ],
        );
        on(
            self.travel_kit,
            &[
                "--door-of-wind=10",
                "--incense=10",
                "--speed-chain=1",
                "--chicken-heart=1",
                "--good-luck-bell=1",
            ],
        );
        if self.start_items > 0 {
            out.push(format!(
                "--starting-items={}",
                self.start_items.min(MAX_START_ITEMS)
            ));
        }
        if self.start_level > 1 {
            out.push(format!(
                "--starting-level={}",
                self.start_level.min(MAX_START_LEVEL)
            ));
        }
        out
    }
}

/// What starts a [`recipe`].
const RECIPE_HEAD: &str = "Legend of Legaia randomizer: seed ";
/// What stands before the flags in the recipe of a player's own mix.
const RECIPE_FLAGS: &str = "legaia-patcher randomize ";

/// What a seed and its choices are, as a line to send to a friend, who
/// pastes it ([`read_recipe`]).
pub fn recipe(seed: &str, c: &Choices) -> String {
    let seed = seed.trim();
    match Preset::of(c) {
        Some(p) => format!("{RECIPE_HEAD}{seed}, {}", p.name()),
        None => format!("{RECIPE_HEAD}{seed}, {RECIPE_FLAGS}{}", c.flags().join(" ")),
    }
}

/// Whether `text` is, or holds, a [`recipe`].
pub fn is_recipe(text: &str) -> bool {
    text.contains(RECIPE_HEAD)
}

/// The seed and the choices of a [`recipe`] somewhere in `text` (a chat
/// message may stand around it), or why it cannot be used.
pub fn read_recipe(text: &str) -> Result<(String, Choices), String> {
    const NOT_ONE: &str = "That is not a seed with its choices. Ask your friend to press \
                           \"Copy seed and choices\" and to send you the whole line.";
    let at = text.find(RECIPE_HEAD).ok_or(NOT_ONE)? + RECIPE_HEAD.len();
    let line = text[at..].lines().next().unwrap_or_default().trim();
    // The seed can be any text, so what follows it is looked for first.
    let (seed, choices) = if let Some(i) = line.rfind(&format!(", {RECIPE_FLAGS}")) {
        let flags = &line[i + 2 + RECIPE_FLAGS.len()..];
        (&line[..i], Choices::from_flags(flags.split_whitespace())?)
    } else {
        Preset::ALL
            .into_iter()
            .filter_map(|p| {
                let i = line.rfind(&format!(", {}", p.name()))?;
                Some((&line[..i], p.choices()))
            })
            .max_by_key(|(seed, _)| seed.len())
            .ok_or(NOT_ONE)?
    };
    if seed.trim().is_empty() {
        return Err(NOT_ONE.into());
    }
    Ok((seed.trim().to_string(), choices))
}

/// A new seed: eight digits, short enough to read out to a friend.
pub fn new_seed() -> String {
    use std::hash::{BuildHasher, Hasher};
    // Seeded by the system for every process and every call.
    let n = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    format!("{}", 10_000_000 + n % 90_000_000)
}

/// The patch's file name for `seed`, which can be any text.
pub fn patch_name(seed: &str) -> String {
    let safe: String = seed
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .take(40)
        .collect();
    format!("Legaia seed {safe}.ppf")
}

/// `legaia-patcher` as it ships with this program: beside the engine.
pub fn find_patcher(engine: Option<&Path>) -> Option<PathBuf> {
    let name = format!("legaia-patcher{}", std::env::consts::EXE_SUFFIX);
    let beside_engine = engine.and_then(Path::parent).map(|d| d.join(&name));
    let exe = std::env::current_exe().ok();
    let around = exe.iter().flat_map(|e| {
        e.ancestors()
            .skip(1)
            .take(4)
            .flat_map(|d| [d.join(&name), d.join(TOOLS_DIR).join(&name)])
            .collect::<Vec<_>>()
    });
    beside_engine
        .into_iter()
        .chain(around)
        .find(|p| p.is_file())
}

/// The disc a run reads, or why the open one will not do.
pub fn randomizable_disc(
    lib: Option<&Library>,
    patched_dir: Option<&Path>,
) -> Result<PathBuf, String> {
    let Some(lib) = lib else {
        return Err("Open your Legend of Legaia disc image first.".into());
    };
    let Source::Disc(bin) = &lib.source else {
        return Err(
            "This needs a disc image, not an extracted folder. Open the .bin or .cue.".into(),
        );
    };
    if patched_dir.is_some_and(|d| bin.starts_with(d)) {
        return Err(
            "This disc is a patched copy already. Open your own disc image to start from.".into(),
        );
    }
    match lib
        .exe
        .as_deref()
        .and_then(legaia_prot::DiscVersion::from_executable)
    {
        Some(legaia_prot::DiscVersion::Usa) => Ok(bin.clone()),
        Some(v) => Err(format!(
            "Only the USA disc can be randomized; this one is the release for {}.",
            v.name()
        )),
        None => Err("Only the USA disc can be randomized.".into()),
    }
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Made {
    /// The patch is at this path.
    Done(PathBuf),
    Stopped,
    Failed(String),
}

/// One `legaia-patcher randomize` run.
pub struct Job {
    child: Child,
    /// What the run printed as errors, read as it comes so a full pipe never
    /// holds it up.
    errors: Option<std::thread::JoinHandle<String>>,
    /// Written here, then renamed: a stopped run leaves no half patch.
    part: PathBuf,
    out: PathBuf,
    pub seed: String,
    started: Instant,
    stopped: bool,
}

impl Job {
    /// Start `patcher` on `disc`; the patch lands in `dir`, never over an
    /// earlier file.
    pub fn start(
        patcher: &Path,
        disc: &Path,
        seed: &str,
        choices: &Choices,
        dir: &Path,
    ) -> Result<Self, String> {
        std::fs::create_dir_all(dir)
            .and_then(|()| settings_file::can_write(dir, 1))
            .map_err(|e| {
                format!(
                    "{}. Choose another folder.",
                    settings_file::write_problem(dir, &e).0
                )
            })?;
        let out = crate::app::unused_name(dir, &patch_name(seed));
        let part = out.with_extension("ppf.part");
        let mut cmd = Command::new(patcher);
        cmd.arg("randomize")
            .arg("--input")
            .arg(disc)
            .arg("--patch")
            .arg(&part)
            .arg(format!("--seed={}", seed.trim()))
            .args(choices.flags())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            // A console program: without this it opens a console window.
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("The randomizer could not start: {e}."))?;
        let errors = child.stderr.take().map(|mut pipe| {
            std::thread::spawn(move || {
                let mut text = Vec::new();
                let _ = pipe.read_to_end(&mut text);
                String::from_utf8_lossy(&text).into_owned()
            })
        });
        Ok(Self {
            child,
            errors,
            part,
            out,
            seed: seed.trim().to_string(),
            started: Instant::now(),
            stopped: false,
        })
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn stop(&mut self) {
        self.stopped = true;
        let _ = self.child.kill();
    }

    /// `None` while the run goes on.
    pub fn poll(&mut self) -> Option<Made> {
        let status = match self.child.try_wait() {
            Ok(None) => return None,
            Ok(Some(s)) => s,
            Err(e) => return Some(self.failed(e.to_string())),
        };
        let errors = self
            .errors
            .take()
            .and_then(|t| t.join().ok())
            .unwrap_or_default();
        if self.stopped {
            let _ = std::fs::remove_file(&self.part);
            return Some(Made::Stopped);
        }
        if !status.success() {
            return Some(self.failed(reason(&errors)));
        }
        match std::fs::rename(&self.part, &self.out) {
            Ok(()) => Some(Made::Done(self.out.clone())),
            Err(e) => Some(self.failed(e.to_string())),
        }
    }

    fn failed(&self, why: String) -> Made {
        let _ = std::fs::remove_file(&self.part);
        Made::Failed(format!("The randomized game was not made: {why}"))
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            self.stop();
            let _ = self.child.wait();
        }
        let _ = std::fs::remove_file(&self.part);
    }
}

/// The patcher's own error in what it printed, on one line.
fn reason(errors: &str) -> String {
    let text = errors
        .rfind("Error: ")
        .map_or(errors, |at| &errors[at + "Error: ".len()..]);
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        "the randomizer stopped without saying why.".into()
    } else {
        line
    }
}

/// The folder the launcher keeps patched copies in, beside its saves.
pub fn patched_dir() -> Option<PathBuf> {
    crate::launch::engine_data_dir().map(|d| d.join("patched"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasted_recipe_gives_the_same_game() {
        let mine = Choices {
            shops: Mix::Random,
            encounters: Mix::Off,
            scope: Scope::Scene,
            start_level: 3,
            house_doors: true,
            ..Preset::Balanced.choices()
        };
        let all = Preset::ALL.map(Preset::choices);
        for c in all.iter().chain([&mine]) {
            assert_eq!(
                Choices::from_flags(c.flags().iter().map(String::as_str)).as_ref(),
                Ok(c)
            );
            for seed in ["12345678", "two, words, Balanced"] {
                let sent = format!("try this!\n{}\nsee you", recipe(seed, c));
                assert!(is_recipe(&sent));
                assert_eq!(read_recipe(&sent), Ok((seed.to_string(), c.clone())));
            }
        }
    }

    #[test]
    fn a_recipe_that_cannot_be_read_whole_is_refused() {
        assert!(read_recipe("12345678").unwrap_err().contains("whole line"));
        let from = |flags: &str| {
            read_recipe(&format!("{RECIPE_HEAD}1, {RECIPE_FLAGS}{flags}")).unwrap_err()
        };
        assert!(from("--drops=shuffle --new-thing").contains("--new-thing"));
        assert!(from("--drops=sideways").contains("--drops=sideways"));
        // `--delilas-challenge` always comes with its items.
        assert!(from("--delilas-challenge").contains("missing"));
        assert!(!is_recipe("12345678"));
    }

    /// The value of `key` in `body`, a JS object literal's text.
    fn js<'a>(body: &'a str, key: &str) -> Option<&'a str> {
        body.split([',', '{', '\n']).find_map(|part| {
            let (k, v) = part.split_once(':')?;
            (k.trim() == key).then(|| v.trim().trim_matches('\''))
        })
    }

    #[test]
    fn presets_are_the_sites() {
        let src = include_str!("../../../site/js/rom-patcher-presets.js");
        let table = &src[src.find("const PRESETS = {").unwrap()..];
        let bundle = src
            .split_once("const STARTING_BUNDLE = {")
            .unwrap()
            .1
            .split_once("};")
            .unwrap()
            .0;
        for (key, preset) in [
            ("items", Preset::Items),
            ("balanced", Preset::Balanced),
            ("chaos", Preset::Chaos),
        ] {
            let body = table
                .split_once(&format!("\n  {key}: {{"))
                .unwrap()
                .1
                .split_once("\n  },")
                .unwrap()
                .0;
            let bundled = body.contains("...STARTING_BUNDLE");
            let get = |k: &str| js(body, k).or_else(|| js(bundle, k).filter(|_| bundled));
            let mix = |k: &str| match get(k) {
                None | Some("none") => Mix::Off,
                Some("shuffle") => Mix::Shuffle,
                Some("random") => Mix::Random,
                Some(other) => panic!("{key}.{k} = {other}"),
            };
            let on = |k: &str| get(k) == Some("true");
            let n = |k: &str| get(k).map_or(0, |v| v.parse::<u8>().unwrap());
            let site = Choices {
                drops: mix("drops"),
                chests: mix("chests"),
                shops: mix("shops"),
                casino: mix("casino"),
                steals: mix("steals"),
                encounters: mix("encounters"),
                scope: match get("encounter_scope") {
                    Some("kingdom") => Scope::Kingdom,
                    Some("world") => Scope::World,
                    _ => Scope::Scene,
                },
                monster_stats: mix("monster_stats"),
                move_power: mix("move_power"),
                elements: mix("element_affinity"),
                arts: mix("arts"),
                spell_cost: mix("spell_cost"),
                equip_bonus: mix("equip_bonus"),
                doors: mix("doors"),
                house_doors: on("houseDoors"),
                equipment_drops: on("equipmentDrops"),
                weapon_specialty: on("weaponSpecialty"),
                flee_exp: on("fleeExp"),
                enemy_ally: on("enemyAlly"),
                seru_trade: on("seruTrade"),
                delilas_challenge: on("delilasChallenge") && on("customItems"),
                unused_content: on("unusedEnemies") && on("unusedItems"),
                fixes: ["jewelFix", "approachFix", "fortressFix", "conkramFix"]
                    .into_iter()
                    .all(on),
                travel_kit: [
                    "doorOfWind",
                    "incense",
                    "speedChain",
                    "chickenHeart",
                    "goodLuckBell",
                ]
                .into_iter()
                .all(on),
                start_items: n("startingItems"),
                start_level: n("startingLevel"),
            };
            assert_eq!(site, preset.choices(), "{key}");
            assert_eq!(Preset::of(&site), Some(preset));
        }
    }

    #[test]
    fn nothing_chosen_is_the_original_game() {
        assert!(Choices::default().is_original());
        assert!(Choices::default().flags().is_empty());
        // Each of these only shapes another choice.
        let idle = Choices {
            scope: Scope::World,
            unused_content: true,
            start_level: 1,
            ..Choices::default()
        };
        assert!(idle.is_original());
        for p in Preset::ALL {
            assert!(!p.choices().is_original());
        }
        let level = Choices {
            start_level: 99,
            ..Choices::default()
        };
        assert_eq!(level.flags(), ["--starting-level=14"], "held to the most");
    }

    #[test]
    fn a_seed_of_any_text_names_a_file() {
        assert_eq!(patch_name(" 1234 "), "Legaia seed 1234.ppf");
        assert_eq!(patch_name("a/b\\c:d"), "Legaia seed a-b-c-d.ppf");
        let s = new_seed();
        assert!(s.len() == 8 && s.chars().all(|c| c.is_ascii_digit()), "{s}");
    }

    #[test]
    fn a_failure_reads_as_one_line() {
        assert_eq!(reason("[note] x\nError: no\n  room\n"), "no room");
        assert!(!reason("").is_empty());
    }

    /// A stand-in patcher, a shell script: `$5` is the `--patch` path.
    #[cfg(unix)]
    fn run(script: &str, stop: bool) -> (Made, Vec<String>) {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("patcher");
        std::fs::write(&bin, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = dir.path().join("out");
        let mut job = Job::start(
            &bin,
            Path::new("disc.bin"),
            "7",
            &Preset::Items.choices(),
            &out,
        )
        .unwrap();
        if stop {
            job.stop();
        }
        let made = loop {
            if let Some(m) = job.poll() {
                break m;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        drop(job);
        let left = std::fs::read_dir(&out)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        (made, left)
    }

    #[cfg(unix)]
    #[test]
    fn a_run_leaves_a_whole_patch_or_none() {
        let (made, left) = run("echo patch > \"$5\"", false);
        assert!(matches!(made, Made::Done(_)), "{made:?}");
        assert_eq!(left, ["Legaia seed 7.ppf"]);

        let (made, left) = run(
            "echo half > \"$5\"; echo 'Error: bad disc' >&2; exit 1",
            false,
        );
        assert_eq!(
            made,
            Made::Failed("The randomized game was not made: bad disc".into())
        );
        assert!(left.is_empty(), "{left:?}");

        let (made, left) = run("echo half > \"$5\"; exec sleep 30", true);
        assert_eq!(made, Made::Stopped);
        assert!(left.is_empty(), "{left:?}");
    }
}
