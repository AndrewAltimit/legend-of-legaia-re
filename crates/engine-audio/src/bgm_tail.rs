//! The banks that borrow the BGM region's free tail, and when they stop
//! being resident - one model both play hosts drive.
//!
//! The port's SPU map ([`crate::spu_layout`]) has no room for two of
//! retail's variable banks, so both hosts park them behind the current
//! track, in the BGM region above its samples:
//!
//! - the battle-end **reward** bank (PROT 0889, cue `0x50`, VAB slot `11`),
//!   staged when the results frame queues its cue;
//! - the field **side-band** bank a script selects (op `0x36` sub `1`, VAB
//!   slot `3`), staged while the world is in a field-family mode;
//! - the battle's two **monster** banks (`monster.snd`, VAB slots `7` / `8`),
//!   staged while a battle is on screen - retail's battle scene loader
//!   `FUN_800520F0` streams them per battle (`FUN_8003E104`) at slot 7's and
//!   slot 8's own bases (`0x65010` / `0x6C810`);
//! - the **spill** of a shared slot-2 / slot-6 bank too large for its region
//!   (the dance's PROT 1231), whose overflow samples land here
//!   ([`crate::spu_layout::upload_shared_region_spilled`]) the way retail's
//!   load overruns slot 3's closed base.
//!
//! # The residency rule
//!
//! Retail gives both banks their own SPU base (`FUN_800265E8` seeds slot 3
//! at `0x60010` and slot 11 at `0x6F010`), and the BGM stream arm of
//! `FUN_800243F0` loads the next track into slot `1` (`jal 0x8001FC00` with
//! `a1 = 1` at `0x80024678`, then `FUN_8001E54C(1, ..)` at `0x80024780`)
//! without closing either: the resolver makes no call to the VAB closer
//! `FUN_8001FF58`. A track change therefore leaves a side-band or reward bank
//! open, and a bank stops sounding only when its own close runs (the battle
//! mode init closes `3`, the field init closes `11`) or when a larger track
//! overruns its base - retail's gaps are allocation, not enforcement.
//!
//! The port's version of "overruns its base" is a track whose samples end
//! past the borrower's base: [`BgmTail::observe_bgm_end`] drops exactly those
//! borrowers, and keeps every one the new track leaves intact. A host calls
//! it with the live track's sample end wherever it may have changed - after
//! its own upload (the native director) or before it reads the tail (the
//! browser page, whose upload site does not see the SFX channel). The call
//! is idempotent, so the two call timings reach the same state.
//!
//! # The retry memo
//!
//! A side-band bank that does not fit is not re-read every frame: the attempt
//! is remembered against the tail's [`BgmTail::generation`], which moves
//! exactly when the free tail can have changed - the track's sample end
//! moved, or a borrower was dropped. A scene change alone moves nothing
//! (retail's side-band request survives a door; it is the scripts' to
//! change), so it neither clears nor re-arms the memo.
//!
//! REF: FUN_800243F0, FUN_800265E8, FUN_8001FF58

use crate::spu::Spu;
use crate::spu::ram::SpuAllocator;
use crate::spu_layout::{SFX_REGION_BASE, SPU_RESERVED_BYTES, bank_used_end, vab_body_bytes};
use crate::vab_bind::VabBank;
use psx_vab::VabReport;

/// VAB slot the battle-end reward bank (PROT 0889, cue `0x50`) is opened in
/// (`FUN_8004E568`: `li a1,0xb` at `0x8004ED7C` for the loader,
/// `li a0,0xb` at `0x8004EDB8` for the open).
pub const REWARD_SLOT: u8 = 11;

/// A battle's monster-bank request: `(VAB slot, monster.snd bank index)`
/// pairs in the order retail loads them - the shape
/// `legaia_engine_core::world::World::battle_monster_sound_banks` returns.
pub type MonsterBankKey = Vec<(u8, u16)>;

/// One bank parked in the BGM region's tail: its VAB slot and the SPU span
/// its samples occupy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TailBorrow {
    pub slot: u8,
    /// First byte of the span (16-byte aligned).
    pub base: u32,
    /// One past the last sample byte; `base` for a bank with no samples.
    pub end: u32,
}

/// The tail's occupants, the track end they were last checked against, and
/// the side-band retry memo. `K` is the host's side-band request key (the
/// engine's `SideBandBank`).
#[derive(Debug, Clone)]
pub struct BgmTail<K> {
    bgm_end: u32,
    generation: u64,
    reward: Option<TailBorrow>,
    side_band: Option<(K, TailBorrow)>,
    side_band_attempt: Option<(K, u64)>,
    monsters: Option<(MonsterBankKey, Vec<TailBorrow>)>,
    monster_attempt: Option<(MonsterBankKey, u64)>,
    shared_spill: Option<TailBorrow>,
}

impl<K> Default for BgmTail<K> {
    fn default() -> Self {
        Self {
            bgm_end: SPU_RESERVED_BYTES,
            generation: 0,
            reward: None,
            side_band: None,
            side_band_attempt: None,
            monsters: None,
            monster_attempt: None,
            shared_spill: None,
        }
    }
}

/// The sample end a staged track bank reaches, the floor for an absent or
/// silent bank - the argument [`BgmTail::observe_bgm_end`] takes.
pub fn track_end(bank: Option<&VabBank>) -> u32 {
    bank.and_then(bank_used_end).unwrap_or(SPU_RESERVED_BYTES)
}

/// The bytes of a slot-`8` bank that fit below the reverb work area in
/// retail's sound RAM: the slot's base `0x6C810` (`FUN_800265E8`) to the work
/// area's `0x79020` (`mBASE` `0xF204`, Studio C).
pub const SLOT8_WORK_AREA_REACH: u32 = 0x7_9020 - 0x6_C810;

/// How far slot `8`'s SPU base stands past slot `7`'s in retail's sound RAM
/// (`0x65010` and `0x6C810`, `FUN_800265E8`). Twenty-nine `monster.snd` banks
/// hold more sample bytes than this, so of two resident banks the one loaded
/// last holds the bytes past it ([`BgmTail::place_monsters`]).
pub const SLOT8_PAST_SLOT7: u32 = 0x6_C810 - 0x6_5010;

/// Upload a tail bank at `base` (from [`BgmTail::place`]), bounded by the SFX
/// region.
pub fn upload_at(spu: &mut Spu, base: u32, report: &VabReport, bank_buf: &[u8]) -> VabBank {
    let mut alloc = SpuAllocator::new(base, SFX_REGION_BASE.saturating_sub(base));
    VabBank::upload(spu, &mut alloc, report, bank_buf)
}

impl<K: Copy + PartialEq> BgmTail<K> {
    /// Bumped whenever the free tail can have changed.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The track sample end the tail was last checked against.
    pub fn bgm_end(&self) -> u32 {
        self.bgm_end
    }

    /// The reward bank's span, while it is parked.
    pub fn reward(&self) -> Option<TailBorrow> {
        self.reward
    }

    /// The side-band bank's request key and span, while it is parked.
    pub fn side_band(&self) -> Option<(K, TailBorrow)> {
        self.side_band
    }

    /// The live track now ends at `bgm_end`. Drops every borrower whose base
    /// the track's samples reached and returns their slots (the host forgets
    /// the matching banks); keeps every other. Idempotent.
    pub fn observe_bgm_end(&mut self, bgm_end: u32) -> Vec<u8> {
        self.observe_bgm_end_spans(bgm_end)
            .into_iter()
            .map(|b| b.slot)
            .collect()
    }

    /// [`Self::observe_bgm_end`], returning the span each dropped borrower
    /// occupied - the SPU range the track's samples now hold, where a voice
    /// still sounding the borrower's sample would read the track's instead.
    pub fn observe_bgm_end_spans(&mut self, bgm_end: u32) -> Vec<TailBorrow> {
        let mut dropped = Vec::new();
        if bgm_end != self.bgm_end {
            self.bgm_end = bgm_end;
            self.generation = self.generation.wrapping_add(1);
        }
        if let Some(r) = self.reward
            && bgm_end > r.base
        {
            dropped.push(r);
            self.drop_reward();
        }
        if let Some((_, b)) = self.side_band
            && bgm_end > b.base
        {
            dropped.push(b);
            self.drop_side_band();
        }
        if self
            .monsters
            .as_ref()
            .is_some_and(|(_, bs)| bs.iter().any(|b| bgm_end > b.base))
        {
            dropped.extend(self.monsters.iter().flat_map(|(_, bs)| bs.iter().copied()));
            self.drop_monsters();
        }
        if let Some(b) = self.shared_spill
            && bgm_end > b.base
        {
            dropped.push(b);
            self.drop_shared_spill();
        }
        dropped
    }

    /// The monster banks' request key and spans, while they are parked.
    pub fn monsters(&self) -> Option<&(MonsterBankKey, Vec<TailBorrow>)> {
        self.monsters.as_ref()
    }

    /// Record one monster bank as parked under request `key` (appended to
    /// the set already parked under the same key, replacing any other).
    pub fn commit_monster(&mut self, key: &MonsterBankKey, borrow: TailBorrow) {
        match self.monsters.as_mut() {
            Some((k, bs)) if k == key => bs.push(borrow),
            _ => self.monsters = Some((key.clone(), vec![borrow])),
        }
    }

    /// Forget the monster banks; their slots.
    pub fn drop_monsters(&mut self) -> Vec<u8> {
        let Some((_, bs)) = self.monsters.take() else {
            return Vec::new();
        };
        self.generation = self.generation.wrapping_add(1);
        bs.iter().map(|b| b.slot).collect()
    }

    /// Whether to attempt staging monster request `key` now - the
    /// [`Self::begin_side_band_attempt`] memo for the battle banks.
    pub fn begin_monster_attempt(&mut self, key: &MonsterBankKey) -> bool {
        if self.monsters.as_ref().is_some_and(|(k, _)| k == key) {
            return false;
        }
        if self
            .monster_attempt
            .as_ref()
            .is_some_and(|(k, g)| k == key && *g == self.generation)
        {
            return false;
        }
        self.monster_attempt = Some((key.clone(), self.generation));
        true
    }

    /// Where a borrower of `body_bytes` for `slot` goes: above the track and
    /// every other borrower, 16-byte aligned. `None` when the rest of the BGM
    /// region cannot hold it.
    pub fn place(&self, slot: u8, body_bytes: u32) -> Option<u32> {
        let others = self
            .reward
            .iter()
            .chain(self.side_band.iter().map(|(_, b)| b))
            .chain(self.monsters.iter().flat_map(|(_, bs)| bs.iter()))
            .chain(self.shared_spill.iter())
            .filter(|b| b.slot != slot)
            .map(|b| b.end);
        let base = others.fold(self.bgm_end, u32::max).div_ceil(16) * 16;
        (base < SFX_REGION_BASE && body_bytes <= SFX_REGION_BASE - base).then_some(base)
    }

    /// Where a battle's monster banks go, `banks` their `(slot, body bytes)`:
    /// slot `7` above the track and every other borrower, slot `8`
    /// [`SLOT8_PAST_SLOT7`] bytes on, as in retail's sound RAM. A slot-`7`
    /// bank longer than that runs into slot `8`'s span, so the host uploads
    /// the two in retail's load order and the later one keeps the shared
    /// bytes. A pair with no room for retail's gap closes it, where slot `7`
    /// is short enough to leave one. `None` for a bank the rest of the BGM
    /// region cannot hold.
    ///
    /// REF: FUN_800265E8 (the slot bases), FUN_800520F0 (the loads)
    pub fn place_monsters(&self, banks: &[(u8, u32)]) -> Vec<Option<u32>> {
        let base = self
            .reward
            .iter()
            .chain(self.side_band.iter().map(|(_, b)| b))
            .chain(self.shared_spill.iter())
            .map(|b| b.end)
            .fold(self.bgm_end, u32::max)
            .div_ceil(16)
            * 16;
        let fits = |at: u32, bytes: u32| {
            (at < SFX_REGION_BASE && bytes <= SFX_REGION_BASE - at).then_some(at)
        };
        let slot7 = banks
            .iter()
            .find(|(slot, _)| *slot == 7)
            .filter(|&&(_, bytes)| fits(base, bytes).is_some())
            .map(|&(_, bytes)| bytes.div_ceil(16) * 16);
        banks
            .iter()
            .map(|&(slot, bytes)| match slot7 {
                Some(below) if slot != 7 => fits(base + SLOT8_PAST_SLOT7, bytes)
                    .or_else(|| fits(base + below.min(SLOT8_PAST_SLOT7), bytes)),
                _ => fits(base, bytes),
            })
            .collect()
    }

    /// [`Self::place`] for a parsed bank.
    pub fn place_report(&self, slot: u8, report: &VabReport) -> Option<u32> {
        self.place(slot, vab_body_bytes(report))
    }

    /// Record the reward bank as parked in `borrow`.
    pub fn commit_reward(&mut self, borrow: TailBorrow) {
        self.reward = Some(borrow);
    }

    /// Record the side-band bank `key` as parked in `borrow`.
    pub fn commit_side_band(&mut self, key: K, borrow: TailBorrow) {
        self.side_band = Some((key, borrow));
    }

    /// Forget the reward bank; its slot when one was parked.
    pub fn drop_reward(&mut self) -> Option<u8> {
        let b = self.reward.take()?;
        self.generation = self.generation.wrapping_add(1);
        Some(b.slot)
    }

    /// Forget the side-band bank; its slot when one was parked.
    pub fn drop_side_band(&mut self) -> Option<u8> {
        let (_, b) = self.side_band.take()?;
        self.generation = self.generation.wrapping_add(1);
        Some(b.slot)
    }

    /// The shared-region bank's spill span, while one is parked.
    pub fn shared_spill(&self) -> Option<TailBorrow> {
        self.shared_spill
    }

    /// Where a shared-region spill may start: above the track and every
    /// other borrower, 16-byte aligned. `None` when no tail is left.
    pub fn spill_base(&self) -> Option<u32> {
        let base = self
            .reward
            .iter()
            .chain(self.side_band.iter().map(|(_, b)| b))
            .chain(self.monsters.iter().flat_map(|(_, bs)| bs.iter()))
            .map(|b| b.end)
            .fold(self.bgm_end, u32::max)
            .div_ceil(16)
            * 16;
        (base < SFX_REGION_BASE).then_some(base)
    }

    /// Record a shared-region bank's overflow as parked in `borrow`.
    pub fn commit_shared_spill(&mut self, borrow: TailBorrow) {
        self.shared_spill = Some(borrow);
    }

    /// Forget the shared-region spill; its slot when one was parked. The
    /// bank is only whole with its spill, so the host forgets the bank too.
    pub fn drop_shared_spill(&mut self) -> Option<u8> {
        let b = self.shared_spill.take()?;
        self.generation = self.generation.wrapping_add(1);
        Some(b.slot)
    }

    /// Forget every borrower (a track laid across the SFX region overwrote
    /// them all); their slots.
    pub fn clear(&mut self) -> Vec<u8> {
        self.drop_reward()
            .into_iter()
            .chain(self.drop_side_band())
            .chain(self.drop_monsters())
            .chain(self.drop_shared_spill())
            .collect()
    }

    /// Whether to attempt staging side-band `key` now: `false` while it is
    /// already parked, or while the last attempt at it met the same free
    /// tail. A `true` answer records the attempt.
    pub fn begin_side_band_attempt(&mut self, key: K) -> bool {
        if self.side_band.is_some_and(|(k, _)| k == key) {
            return false;
        }
        if self.side_band_attempt == Some((key, self.generation)) {
            return false;
        }
        self.side_band_attempt = Some((key, self.generation));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A borrower goes above the highest staged VAG; an empty or absent
    /// track puts it at the region floor.
    #[test]
    fn track_end_is_the_highest_vag_end() {
        use crate::{UploadedVag, VabBank};
        let vag = |addr, size| Some(UploadedVag { addr, size });
        let bank = VabBank {
            master_vol: 127,
            samples: vec![vag(0x1000, 0x200), None, vag(0x4000, 0x10)],
            programs: Vec::new(),
        };
        assert_eq!(track_end(Some(&bank)), 0x4010);
        let empty = VabBank {
            master_vol: 127,
            samples: Vec::new(),
            programs: Vec::new(),
        };
        let floor = crate::spu_layout::SPU_RESERVED_BYTES;
        assert_eq!(track_end(Some(&empty)), floor);
        assert_eq!(track_end(None), floor);
    }

    #[test]
    fn monster_banks_stack_and_drop_with_the_track() {
        let mut t = BgmTail::<i32>::default();
        t.observe_bgm_end(0x30000);
        let key: MonsterBankKey = vec![(7, 11), (8, 40)];
        assert!(t.begin_monster_attempt(&key));
        let a = t.place(7, 0x1000).unwrap();
        t.commit_monster(&key, b(7, a, a + 0x1000));
        let c = t.place(8, 0x800).unwrap();
        assert_eq!(c, a + 0x1000, "the second bank stacks above the first");
        t.commit_monster(&key, b(8, c, c + 0x800));
        assert!(!t.begin_monster_attempt(&key), "already parked");
        // A track reaching the first bank overwrites both.
        assert_eq!(t.observe_bgm_end(a + 0x10), vec![7, 8]);
        assert!(t.monsters().is_none());
    }

    /// Slot `8` stands `0x7800` past slot `7` whatever slot `7` holds and
    /// whichever loads first, the pair closes up only where the region has no
    /// room for that gap, and a bank with no room at all stays out.
    #[test]
    fn monster_banks_stand_at_retails_distance() {
        let mut t = BgmTail::<i32>::default();
        t.observe_bgm_end(0x20000);
        let apart = Some(0x20000 + SLOT8_PAST_SLOT7);
        for long in [0x1000, 0xCAF0] {
            assert_eq!(
                t.place_monsters(&[(7, long), (8, 0x64A0)]),
                vec![Some(0x20000), apart]
            );
        }
        assert_eq!(
            t.place_monsters(&[(8, 0x64A0), (7, 0x9700)]),
            vec![apart, Some(0x20000)],
            "a victory voice loads after slot 8, at slot 7's base"
        );
        t.observe_bgm_end(SFX_REGION_BASE - 0x7800);
        let base = SFX_REGION_BASE - 0x7800;
        assert_eq!(
            t.place_monsters(&[(7, 0x1000), (8, 0x6000)]),
            vec![Some(base), Some(base + 0x1000)]
        );
        assert_eq!(
            t.place_monsters(&[(7, 0x1000), (8, 0x7000)]),
            vec![Some(base), None]
        );
    }

    fn b(slot: u8, base: u32, end: u32) -> TailBorrow {
        TailBorrow { slot, base, end }
    }

    /// The span form of the drop names what each dropped borrower held, so a
    /// host can find the voices still sounding from it.
    #[test]
    fn a_drop_reports_the_span_the_borrower_held() {
        let mut t = BgmTail::<i32>::default();
        t.observe_bgm_end(0x20000);
        t.commit_side_band(7, b(3, 0x20000, 0x28000));
        assert!(t.observe_bgm_end_spans(0x20000).is_empty());
        assert_eq!(
            t.observe_bgm_end_spans(0x20010),
            vec![b(3, 0x20000, 0x28000)]
        );
        assert!(t.side_band().is_none());
    }

    /// A shared-region spill is a tail borrower like any other: others stack
    /// above it, a track that reaches it drops it (and moves the generation
    /// the director's shared-region retry keys on), and one that stops short
    /// keeps it.
    #[test]
    fn a_shared_spill_drops_with_the_track_that_reaches_it() {
        let mut t = BgmTail::<i32>::default();
        t.observe_bgm_end(0x20000);
        assert_eq!(t.spill_base(), Some(0x20000));
        t.commit_shared_spill(b(2, 0x38000, 0x3C000));
        assert_eq!(t.place(REWARD_SLOT, 0x10), Some(0x3C000));
        assert!(t.observe_bgm_end(0x30000).is_empty());
        let g = t.generation();
        assert_eq!(t.observe_bgm_end(0x38010), vec![2]);
        assert!(t.shared_spill().is_none());
        assert_ne!(t.generation(), g);
        assert!(t.spill_base().is_some());
    }

    #[test]
    fn a_track_change_keeps_a_borrower_it_leaves_intact() {
        let mut t = BgmTail::<i32>::default();
        t.observe_bgm_end(0x30000);
        let base = t.place(REWARD_SLOT, 0x4000).unwrap();
        assert_eq!(base, 0x30000);
        t.commit_reward(b(REWARD_SLOT, base, base + 0x4000));
        // A smaller track: retail's resolver closes nothing, and the port's
        // samples above the new end are untouched.
        assert!(t.observe_bgm_end(0x20000).is_empty());
        assert!(t.reward().is_some());
        // A track reaching past the base overwrote it.
        assert_eq!(t.observe_bgm_end(0x30010), vec![REWARD_SLOT]);
        assert!(t.reward().is_none());
    }

    #[test]
    fn borrowers_stack_above_each_other() {
        let mut t = BgmTail::<i32>::default();
        t.observe_bgm_end(0x20001);
        let r = t.place(REWARD_SLOT, 0x100).unwrap();
        assert_eq!(r, 0x20010);
        t.commit_reward(b(REWARD_SLOT, r, r + 0x105));
        let s = t.place(3, 0x100).unwrap();
        assert_eq!(s, (r + 0x105).div_ceil(16) * 16);
        t.commit_side_band(7, b(3, s, s + 0x100));
        // Re-placing the reward skips its own old span but not the other.
        assert_eq!(t.place(REWARD_SLOT, 0x10).unwrap(), s + 0x100);
        // A borrower that does not fit is refused.
        assert!(t.place(3, SFX_REGION_BASE).is_none());
    }

    #[test]
    fn the_memo_rearms_only_when_the_free_tail_moves() {
        let mut t = BgmTail::<i32>::default();
        t.observe_bgm_end(0x40000);
        assert!(t.begin_side_band_attempt(2002));
        assert!(!t.begin_side_band_attempt(2002), "same tail, same request");
        // Re-observing the same track (a scene change with no restage).
        t.observe_bgm_end(0x40000);
        assert!(!t.begin_side_band_attempt(2002));
        // A different request is its own attempt.
        assert!(t.begin_side_band_attempt(2003));
        // The track moved: worth trying again.
        t.observe_bgm_end(0x38000);
        assert!(t.begin_side_band_attempt(2003));
        // A parked bank is never re-attempted.
        t.commit_side_band(2003, b(3, 0x38000, 0x39000));
        t.observe_bgm_end(0x30000);
        assert!(!t.begin_side_band_attempt(2003));
    }

    #[test]
    fn dropping_a_borrower_rearms_the_memo() {
        let mut t = BgmTail::<i32>::default();
        t.observe_bgm_end(0x40000);
        t.commit_reward(b(REWARD_SLOT, 0x40000, 0x44000));
        assert!(t.begin_side_band_attempt(2002));
        assert_eq!(t.drop_reward(), Some(REWARD_SLOT));
        assert!(t.begin_side_band_attempt(2002));
        assert_eq!(t.clear(), Vec::<u8>::new());
    }
}
