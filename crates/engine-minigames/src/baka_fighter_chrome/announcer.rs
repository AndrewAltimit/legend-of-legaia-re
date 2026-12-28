//! Announcer XA cues and the round-result banner sprites.

/// A CD-XA one-shot the chrome fires through `FUN_8003D53C(clip, chan, dur)`.
///
/// `clip` indexes the runtime clip table at `0x801C6ED8` (slot `i` = `XA<i+1>`),
/// so `0x20` = `XA33.XA` (the announcer bank) and `0x1F` = `XA32.XA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XaCue {
    pub clip: u8,
    pub chan: u8,
    pub dur: u16,
}

impl From<XaCue> for legaia_engine_system::sound_state::XaVoiceClip {
    fn from(c: XaCue) -> Self {
        Self {
            clip: u32::from(c.clip),
            channel: u32::from(c.chan),
            duration_sectors: u32::from(c.dur),
        }
    }
}

/// The intro title card's first announcer line (`XA33` channel `0x0E`),
/// started once as the logo fades in ([`IntroTitle::frame`]).
pub const INTRO_LOGO_XA: XaCue = XaCue {
    clip: 0x20,
    chan: 0x0E,
    dur: 0x3F,
};
/// The intro title card's second line (`XA33` channel `0x0F`), started once
/// as the subtitle holds.
pub const INTRO_SUBTITLE_XA: XaCue = XaCue {
    clip: 0x20,
    chan: 0x0F,
    dur: 0x76,
};
/// The all-clear announcer's state-`0` line (`XA33` channel `0x0A`,
/// [`countdown_frame`]). The announcer runs in the cabinet's all-clear beats
/// `0xFA..0xFE`, never beside a round banner.
pub const COUNTDOWN_ARM_XA: XaCue = XaCue {
    clip: 0x20,
    chan: 0x0A,
    dur: 0x46,
};
/// The all-clear announcer's state-`1` line, once the scene load has
/// cleared (`XA33` channel `0x0B`).
pub const COUNTDOWN_LOADED_XA: XaCue = XaCue {
    clip: 0x20,
    chan: 0x0B,
    dur: 0x4D,
};
/// The all-clear announcer's timer-expiry line on an ordinary stage (`XA33`
/// channel `0x0C`).
pub const COUNTDOWN_ROUND_XA: XaCue = XaCue {
    clip: 0x20,
    chan: 0x0C,
    dur: 0x5A,
};
/// The all-clear announcer's timer-expiry line on the final stage
/// ([`COUNTDOWN_FINAL_ROUND`], `XA33` channel `0x0D`).
pub const COUNTDOWN_FINAL_XA: XaCue = XaCue {
    clip: 0x20,
    chan: 0x0D,
    dur: 0x66,
};
/// The "FIGHT!" flash's line: cabinet state `0x38`'s first frame
/// (`DAT_801DC128 == 0`), `FUN_8003D53C(0x20, 1, 0x36)` at `0x801D04E4..0x801D04F0`
/// (`a1 = s4 = 1`). The cabinet starts it, not the chrome
/// ([`crate::baka_cabinet::CabinetFrame::xa`]).
pub const FIGHT_FLASH_XA: XaCue = XaCue {
    clip: 0x20,
    chan: 0x01,
    dur: 0x36,
};
/// NEXT GAME taken on the "NEXT GAME / PAY OUT" sheet: cabinet state `0x68`,
/// the frame its latch `DAT_801DBF88` reads `1` (set by the confirm on cursor
/// `0`), `FUN_8003D53C(0x20, 9, 0x4E)` at `0x801D0DEC..0x801D0DF8`.
pub const NEXT_GAME_XA: XaCue = XaCue {
    clip: 0x20,
    chan: 0x09,
    dur: 0x4E,
};
/// "GAME OVER": cabinet state `0x97`'s first frame (`DAT_801DBF88 == 0`),
/// `FUN_8003D53C(0x20, 8, 0x4A)` at `0x801D125C..0x801D1268`.
pub const GAME_OVER_XA: XaCue = XaCue {
    clip: 0x20,
    chan: 0x08,
    dur: 0x4A,
};
/// Clip slot of the round banner's line (`XA32.XA`).
pub const ROUND_BANNER_XA_CLIP: u8 = 0x1F;
/// Read span of the round banner's line.
pub const ROUND_BANNER_XA_DURATION: u16 = 0x48;

/// The round banner's announcer line for `round` (0-based): `XA32`, and the
/// channel is the round index itself ([`round_banner_frame`]):
/// `FUN_8003D53C(0x1F, DAT_801DBF8C, 0x48)` at `0x801D5CB8..0x801D5CC8`.
/// `DAT_801DBF8C` is zeroed at `0x801CFDB0` and stepped at the round setup
/// (`0x801D0640`, clamped to `9`), so round 1 reads channel `0`.
pub fn round_banner_xa(round: i32) -> XaCue {
    XaCue {
        clip: ROUND_BANNER_XA_CLIP,
        chan: (round & 0xFF) as u8,
        dur: ROUND_BANNER_XA_DURATION,
    }
}

/// How a round ended, as the resolution SM's banner tail reads it off the two
/// fighters' HP (`FUN_801D3468`, `0x801D3864..0x801D39F0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundResult {
    /// The player standing, the opponent down, the player hit this round.
    Win,
    /// The player standing, the opponent down, the player never hit - the
    /// untouched flag `DAT_801DBF24` (raised at the round's go, cleared by
    /// both arms that damage slot 0) still up.
    Perfect,
    /// The player down, the opponent standing.
    Lose,
    /// Both down on the same exchange.
    Draw,
}

/// Which result the banner tail raises off the two seats' HP (block `+0x08`)
/// and the untouched flag `DAT_801DBF24`, or `None` while both stand
/// (`0x801D3878..0x801D39B8`): the player down with the foe down too is the
/// draw, the player down alone the loss; the player standing with the foe
/// down is the win, PERFECT!! while the flag is still up. HP is tested
/// signed (`bgtz` / `blez`), so a seat below zero is down.
///
/// PORT: FUN_801d3468 (`0x801D3878..0x801D39B8`, the result the tail reads)
pub fn round_result(hp: [i32; 2], untouched: bool) -> Option<RoundResult> {
    match (hp[0] <= 0, hp[1] <= 0) {
        (true, true) => Some(RoundResult::Draw),
        (true, false) => Some(RoundResult::Lose),
        (false, true) if untouched => Some(RoundResult::Perfect),
        (false, true) => Some(RoundResult::Win),
        (false, false) => None,
    }
}

/// Widget ids the result banners spawn (`FUN_801D6E04`'s first argument):
/// the duel's own sheet cells "YOU" / "WIN!" / "LOSE..." / "DRAW" /
/// "PERFECT!!".
pub const RESULT_YOU_SPRITE: u16 = 0x07;
pub const RESULT_WIN_SPRITE: u16 = 0x08;
pub const RESULT_LOSE_SPRITE: u16 = 0x09;
pub const RESULT_DRAW_SPRITE: u16 = 0x0A;
pub const RESULT_PERFECT_SPRITE: u16 = 0x11;
/// The x the two-word banners shift their halves by off the spawn's screen
/// centre (`addiu v0,v0,0x30` / `-0x30` on the part's `+0x14`).
pub const RESULT_WORD_SHIFT: i16 = 0x30;
/// The "GAME OVER" word's widget (`li a0,0xb` at `0x801D126C`).
pub const GAME_OVER_SPRITE: u16 = 0x0B;

/// Which move script a banner actor runs, by its spawn template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerScript {
    /// `0x801DB9C4`: the round results and NEXT GAME's words.
    Word,
    /// `0x801DBAC0`: the same timing, drawing a glyph cell (draw mode `2`).
    Glyph,
    /// `0x801DBA18`: "GAME OVER".
    GameOver,
    /// `0x801DBB14`: a secret challenger's line, shrinking in from eight
    /// times its size.
    Phrase,
    /// `0x801DBA6C`: "PLAYER SELECT", climbing at half a word's rate and
    /// held until the match phase is set.
    Select,
}

impl BannerScript {
    /// The mode op `0x20` hands the sprite-actor hook `FUN_801D67F0`.
    pub fn draw_mode(self) -> i32 {
        match self {
            BannerScript::Glyph => 2,
            BannerScript::Select => 1,
            _ => 0,
        }
    }
}

/// A banner actor's clock, brightness and size over its life.
///
/// Each game tick the actor-pool walk adds the level's rate (op `0x0D`,
/// `+0x90 = v << 3`) and the size's (op `0x0F`, `+0x92 = v << 3`) over
/// `frame step x DAT_1F80037D / 64`, and the script then draws the widget. The
/// second factor is the fight's rate divisor, `8` and `4` under a special, so
/// a special's slow motion slows its own banner.
///
/// | Script | Climb | Hold | End |
/// |---|---|---|---|
/// | [`BannerScript::Word`] | rate `0x88`, 31 ticks | to tick 71 | falls 21 ticks, halts ahead of draw 93 |
/// | [`BannerScript::GameOver`] | rate `0x100`, 17 ticks | until retired | - |
/// | [`BannerScript::Select`] | rate `0x44`, 61 ticks | until the pick sets the match phase | - |
/// | [`BannerScript::Phrase`] | rate `0x200`, the size from `0x1000` to `0x200` over 8 ticks | 25 ticks at `0x200` | halts |
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BannerLife {
    ticks: u32,
    level: i32,
    shrunk: i32,
}

/// The level's ceiling: the depth-cue weight `+0x78` saturates here.
const BANNER_LEVEL_MAX: i32 = 0x1000;

impl BannerLife {
    /// One game tick: the level and size it draws at, or `None` once the
    /// script has halted. `pool_delta` is `frame step x DAT_1F80037D`.
    pub fn step(&mut self, script: BannerScript, pool_delta: i32) -> Option<(u16, u16)> {
        self.ticks = self.ticks.saturating_add(1);
        let (level_rate, size) = match (script, self.ticks) {
            (BannerScript::Word | BannerScript::Glyph, t) => match t {
                0..=31 => (0x88, 0x1000),
                32..=71 => (0, 0x1000),
                72..=92 => (-0x88, 0x1000),
                _ => return None,
            },
            (BannerScript::GameOver, t) => (if t <= 17 { 0x100 } else { 0 }, 0x1000),
            (BannerScript::Select, t) => (if t <= 61 { 0x44 } else { 0 }, 0x1000),
            (BannerScript::Phrase, t) => match t {
                0..=8 => {
                    self.shrunk += 0x70 * pool_delta / 8;
                    (0x200, (0x1000 - self.shrunk).max(0))
                }
                9..=33 => (0x200, 0x200),
                _ => return None,
            },
        };
        self.level = (self.level + level_rate * pool_delta / 8).clamp(0, BANNER_LEVEL_MAX);
        Some((self.level as u16, size as u16))
    }
}

/// The announcer line each result starts (`FUN_8003D53C(0x20, chan, dur)`
/// right before its spawn).
pub fn result_xa(r: RoundResult) -> XaCue {
    let (chan, dur) = match r {
        RoundResult::Win => (2, 0x45),
        RoundResult::Lose => (3, 0x6D),
        RoundResult::Draw => (4, 0x35),
        RoundResult::Perfect => (5, 0x39),
    };
    XaCue {
        clip: 0x20,
        chan,
        dur,
    }
}

/// The banner sprites one result spawns, as `(widget, x, y)`.
///
/// Every spawn goes through the screen-centre wrapper (`FUN_801D6E04`,
/// `(0xA0, 0x78)`). The two-word banners spawn the second word first and
/// shift it right by [`RESULT_WORD_SHIFT`] (stored in the delay slot of the
/// next spawn's `jal`), then spawn "YOU" and shift it left by the same: WIN /
/// LOSE at `0xD0`, YOU at `0x70`. DRAW and PERFECT!! stand alone at the
/// centre. The German and Spanish overlays spawn WIN and LOSE alone too, since
/// those cells hold the whole phrase and the "YOU" one another word: `two_words`
/// is false there (`BakaSeats::result_two_words`).
///
/// PORT: FUN_801d3468 (`0x801D3864..0x801D39F0`, the round-result banner tail)
pub fn result_banner_spawns(r: RoundResult, two_words: bool) -> Vec<(u16, i16, i16)> {
    let c = crate::baka_fighter::center_effect_spawn(0);
    let (x, y) = (c.x, c.y);
    match r {
        RoundResult::Win if !two_words => vec![(RESULT_WIN_SPRITE, x, y)],
        RoundResult::Lose if !two_words => vec![(RESULT_LOSE_SPRITE, x, y)],
        RoundResult::Win => vec![
            (RESULT_WIN_SPRITE, x + RESULT_WORD_SHIFT, y),
            (RESULT_YOU_SPRITE, x - RESULT_WORD_SHIFT, y),
        ],
        RoundResult::Lose => vec![
            (RESULT_LOSE_SPRITE, x + RESULT_WORD_SHIFT, y),
            (RESULT_YOU_SPRITE, x - RESULT_WORD_SHIFT, y),
        ],
        RoundResult::Draw => vec![(RESULT_DRAW_SPRITE, x, y)],
        RoundResult::Perfect => vec![(RESULT_PERFECT_SPRITE, x, y)],
    }
}

/// Every announcer line the chrome can start from round `round`'s banner on,
/// for a host that stages a clip ahead of the request that plays it (the
/// browser page decodes a clip the bank lacks one request per frame, so a
/// line first asked for at its frame sounds late there): the intro card's
/// two lines, the all-clear announcer's four, and the banner lines for `round` and the
/// round after it, the four result lines and the cabinet's own three (the
/// FIGHT flash, NEXT GAME, GAME OVER). The round-advance edge lists the next
/// banner line again
/// ([`crate::baka_fighter::BakaFight::take_xa_prestage`]). Deduplicated,
/// in the order the chrome starts them.
pub fn announcer_xa_prestage(round: i32) -> Vec<XaCue> {
    vec![
        INTRO_LOGO_XA,
        INTRO_SUBTITLE_XA,
        round_banner_xa(round),
        COUNTDOWN_ARM_XA,
        COUNTDOWN_LOADED_XA,
        COUNTDOWN_ROUND_XA,
        COUNTDOWN_FINAL_XA,
        round_banner_xa(round + 1),
        result_xa(RoundResult::Win),
        result_xa(RoundResult::Lose),
        result_xa(RoundResult::Draw),
        result_xa(RoundResult::Perfect),
        FIGHT_FLASH_XA,
        NEXT_GAME_XA,
        GAME_OVER_XA,
    ]
}
