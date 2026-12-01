//! Every step verb with the keys it takes: the positional keys in order,
//! then the keys written only as `key=value`. The event reference and the
//! compiler both read this table; a test holds it to the `Step` schema.

/// One verb: its `do` name, positional keys, named-only keys, and a
/// one-line summary for the reference.
pub struct Verb {
    pub name: &'static str,
    pub positional: &'static [&'static str],
    pub named: &'static [&'static str],
    pub summary: &'static str,
}

const fn v(
    name: &'static str,
    positional: &'static [&'static str],
    named: &'static [&'static str],
    summary: &'static str,
) -> Verb {
    Verb {
        name,
        positional,
        named,
        summary,
    }
}

/// The verbs, in reference order.
pub const VERBS: &[Verb] = &[
    v(
        "wait",
        &["frames"],
        &[],
        "Wait `frames` display frames (60 a second).",
    ),
    v(
        "say",
        &["line"],
        &["on_choice"],
        "Show a dialog.toml line, or inline text in quotes, and wait for it to close.",
    ),
    v(
        "move",
        &["actor"],
        &["to", "path", "speed", "run", "clip", "wait"],
        "Walk an actor to a tile or along tiles.",
    ),
    v(
        "face",
        &["actor"],
        &["facing", "toward"],
        "Turn an actor to a compass sector 0..8 or toward another actor.",
    ),
    v(
        "clip",
        &["actor", "clip"],
        &["frames"],
        "Play an animation clip on an actor.",
    ),
    v(
        "teleport",
        &["actor", "tile"],
        &["facing"],
        "Put an actor on a tile at once.",
    ),
    v("show", &["npc"], &["tile"], "Bring a hidden pack NPC on."),
    v("hide", &["npc"], &[], "Take a pack NPC off the map."),
    v(
        "camera",
        &[],
        &["focus", "yaw", "pitch", "zoom", "frames", "wait"],
        "Move the camera; `tile=[c, r]` or `actor=id` sets the focus.",
    ),
    v(
        "camera_reset",
        &["frames"],
        &["wait"],
        "Ease the camera back to the follow camera.",
    ),
    v("shake", &["amplitude", "frames"], &[], "Shake the camera."),
    v(
        "fade",
        &["to", "frames"],
        &["wait"],
        "Fade the screen to black, white or clear.",
    ),
    v(
        "flash",
        &["color", "frames"],
        &[],
        "A flash of colour that dies out.",
    ),
    v(
        "banner",
        &["line"],
        &[],
        "A title across the lower screen (a line id or inline text).",
    ),
    v(
        "tint",
        &["color", "frames"],
        &["mode"],
        "Hold a colour over the frame; [0, 0, 0] clears it.",
    ),
    v("set_flag", &["flag"], &[], "Raise a pack flag."),
    v("clear_flag", &["flag"], &[], "Clear a pack flag."),
    v(
        "counter",
        &["counter", "add"],
        &[],
        "Add to a pack counter.",
    ),
    v("label", &["name"], &[], "A place to jump to."),
    v("goto", &["label"], &[], "Jump to a label."),
    v(
        "branch",
        &[],
        &["requires", "counter", "at_least", "goto", "otherwise"],
        "Jump when a gate holds; `if ... goto` is the readable form.",
    ),
    v(
        "start_track",
        &["track"],
        &[],
        "Start a named track beside this one.",
    ),
    v("join", &["track"], &[], "Wait for a named track to finish."),
    v("lock", &[], &[], "Lock the player."),
    v(
        "unlock",
        &[],
        &[],
        "Unlock the player while the cutscene goes on.",
    ),
    v(
        "battle",
        &["formation"],
        &[],
        "End the cutscene and fight a battle.toml formation.",
    ),
    v(
        "boss",
        &["boss"],
        &[],
        "End the cutscene and fight a battle.toml boss.",
    ),
    v(
        "warp",
        &[],
        &["to", "then"],
        "End the cutscene and leave: `warp map <id> [spawn]` or `warp scene <name> [x z]`; `then=` plays a cutscene on arrival.",
    ),
    v(
        "give_item",
        &["item", "count"],
        &[],
        "Give an item: a retail id or a pack item key.",
    ),
    v(
        "take_item",
        &["item", "count"],
        &[],
        "Take an item: a retail id or a pack item key.",
    ),
    v("gold", &["amount"], &[], "Give (or, negative, take) gold."),
    v("give_card", &["card"], &[], "Give a cards.toml card."),
    v("start_quest", &["quest"], &[], "Start a quests.toml quest."),
    v("sfx", &["id"], &[], "Play a sound effect by its table id."),
    v(
        "bgm",
        &["bgm"],
        &[],
        "Switch the music to a sound-test track (`bgm 12`).",
    ),
    v(
        "sound",
        &["sound"],
        &[],
        "Play a retail cue or a pack sound.",
    ),
    v(
        "music",
        &["music"],
        &["fade"],
        "Cross-fade to a retail cue, a pack track or silence.",
    ),
    v("music_release", &[], &[], "Hand the music back to the map."),
    v("end", &[], &[], "End the cutscene here."),
];

/// The verb named `name`.
pub fn verb(name: &str) -> Option<&'static Verb> {
    VERBS.iter().find(|v| v.name == name)
}

/// Every key `verb` takes, positional first.
pub fn keys(verb: &Verb) -> impl Iterator<Item = &'static str> {
    verb.positional.iter().chain(verb.named).copied()
}
