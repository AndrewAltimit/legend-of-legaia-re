//! Disc-gated: the disc-wide **op-0x49 flag-window census** over every scene
//! MAN's field-VM bytecode.
//!
//! The field-overlay picker widget `FUN_801EF014` (system-actor handler
//! `0x23` in the `PTR_FUN_801f33b4` table, dispatcher `FUN_801F159C`) reads a
//! flag-window descriptor through `_DAT_8007B450` - the pointer field-VM op
//! `0x49` arms at its inline operands: `+1` count, `+2` default index,
//! `+3` rows, `+4..5` u16 base flag. Its writes land on system flags
//! `base + offset`, so a window site can set a flag with **no literal
//! operand** anywhere in the corpus. This census decodes every op-`0x49`
//! site with the real field-VM disassembler ([`legaia_scene_formats::field_disasm`]
//! `LinearWalker` - framed instruction boundaries, not raw byte pairs) and
//! interprets every site's operand window under that descriptor layout, the
//! conservative superset (which sub-op arms handler `0x23` is runtime state).
//!
//! This is the LAST static probe for the spine flag writers after the
//! corpus-wide literal-operand negatives (all-programs Ghidra sweep + raw
//! byte scan of all PROT entries + `--system-flag-census` +
//! `--motion-flag-census`, all negative for `0x142`/`0x482`). The residual
//! hypothesis it closes: an op-0x49 window whose `base + offset` arithmetic
//! covers `0x142` (after the Caruban fight) or `0x482` (Drake mist walls) - plus the
//! same-orphan-family `0x1BE` and `0x225` (549, the town01 opening one-shot).
//!
//! Pinned corpus shape: only ONE genuine flag-window family exists on the
//! disc - the `kor` / `kor3` / `kor4` sub-`0x04` sites, all
//! `base=0x138 count=8` (window `0x138..=0x13F`, paired per record as
//! `default=0 rows=8` then `default=4 rows=4`). Sub-`0x04` is the exact
//! 6-operand-byte descriptor shape, so these are structural, not desync
//! noise. The window tops out **3 below `0x142`** - a near-miss, NOT a
//! writer. Every other site is a sub-`0x00`/`0x01`/... op whose superset
//! interpretation reads MES/operand bytes (ASCII bases like `0x746E` "nt"),
//! none within the near-miss margin of any target.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` / extracted assets are missing
//! (CLAUDE.md disc-gated convention).

use legaia_engine_field::man_field_scripts::Op49WindowSite;
use legaia_engine_scene::man_census::op49_window_census;
use legaia_engine_scene::scene::ProtIndex;
use std::path::PathBuf;

/// The still-orphaned spine / gate flags: after Caruban, Drake mist walls, and
/// the two same-family orphans swept alongside them in every census.
const SPINE_TARGETS: [u16; 4] = [0x142, 0x482, 0x1BE, 0x225];

/// Near-miss margin: a window covering within this many flag ids of a
/// target is reported (an off-by-small-constant encode would land here).
const NEAR_MISS_MARGIN: u32 = 8;

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

fn run_census() -> Option<Vec<Op49WindowSite>> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let extracted = extracted_dir().or_else(|| {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        None
    })?;
    let index = ProtIndex::open_extracted(&extracted).expect("open ProtIndex");
    let scenes = index.cdname_scene_names();
    eprintln!("[op49 census] scanning {} CDNAME scenes", scenes.len());
    Some(op49_window_census(&index, &scenes))
}

/// Corpus shape: total site count + the one genuine flag-window family
/// (`kor`-family sub-4, base `0x138`, count 8).
#[test]
fn op49_window_census_pins_the_corpus_shape() {
    let Some(sites) = run_census() else { return };

    let scenes: std::collections::BTreeSet<&str> =
        sites.iter().map(|s| s.scene_name.as_str()).collect();
    eprintln!(
        "[op49 census] {} sites across {} scenes",
        sites.len(),
        scenes.len(),
    );
    for s in &sites {
        eprintln!(
            "  scene={:<10} P{}[{:3}] @0x{:05X} sub=0x{:02X} base=0x{:04X} count={:3} default={:3} rows={:3} window={:?}{}",
            s.scene_name,
            s.partition,
            s.record,
            s.abs_pc,
            s.sub_op,
            s.base_flag,
            s.count,
            s.default_index,
            s.rows,
            s.window(),
            if s.in_footprint {
                ""
            } else {
                "  [past-footprint]"
            },
        );
    }

    // Disc invariant: 236 op-0x49 sites across 64 scenes (framed with the
    // corrected 0x4E sub-2/3/9 compare widths AND the full 0x4C
    // outer-nibble decoders - nibbles 7/9/A/C/D/F; the nibble-7 width fix
    // re-framed two P1[0] records whose desynced walks had exposed phantom
    // sub-0x00 alias sites: chitei2 @0x00E4D base=0x734C "sL" and geremi
    // @0x00A66 base=0xF8CD, both far outside every spine-target near-miss
    // margin) - the census walks every MAN carrier per scene in the
    // retail-frame windows, including the streaming variant MANs the
    // bundle-only sweep missed.
    //
    // Was 241 across 65 scenes while an entry's size was the superseded
    // declared-span expression. The five sites that went away were ALL
    // `gameover_data`, and none was real: that block's CDNAME window is a
    // subset of `town01`'s and it holds no asset-table bundle of its own,
    // so the MAN it appeared to carry was `town01`'s, reached by the
    // over-read. With the size corrected to the sector gap it resolves no
    // MAN at all - see `docs/subsystems/script-vm.md`
    // "A second script-byte carrier: the streaming variant MAN". Consistent
    // with that: all five read ASCII operand bases (`0x6C75` "ul", `0x2073`
    // " s", `0x746E` "nt"), the text-decoded-as-op-0x49 noise class. No
    // site was gained anywhere, and the kor sub-4 family below is untouched
    // at 24.
    // 238: `bubu1` / `edbubu` resolve their MANs since the scene-asset-table
    // detector admits `count = 5`, and each carries one op-0x49 site.
    //
    // 240 across 64 scenes since the disassembler frames the bare `0x1F` text
    // segment instead of ending each record's clean walk at its first line.
    // The total moved by two and the *composition* moved by more than fifty,
    // in two named directions, neither of which is a near miss for any spine
    // target:
    //
    //   - 55 sites went away, and every one of them read a printable-ASCII
    //     base pair (`0x746E` "nt", `0x2074` " t", `0x6C75` "ul", ...). They
    //     were dialog bytes decoded as an op-`0x49`, which is what a walk that
    //     ran into a text segment produced; five scenes (`jagaroom`, `juui2`,
    //     `station`, `urudre2`, `urudre3`) had nothing else and leave the
    //     census entirely. The class is not gone - 31 sites still read an
    //     ASCII base pair from inside an instruction's operands, and the
    //     `ascii_base` assertion below pins that - but it is a third of what
    //     it was.
    //   - 54 sites appeared, all of them real instructions the old walk could
    //     not reach because they sit BEHIND a record's first line. 48 are the
    //     `[49 03 N]` / `[26 delta]` picker-resume ladder (three arms, each
    //     jumping back to the picker) that follows a `0x1F` prompt in sixteen
    //     scenes, taking the sub-`0x03` total from 4 to 55 - the `sub3`
    //     assertion below; three of the sixteen ladders are carried by a scene
    //     that has both a bundle MAN and a streaming variant, so the census
    //     reports them twice - and the rest are the same
    //     shape one link further on (`49 09` after a `4C 8D` / `4C C7` pair in
    //     `bylon`, four sub-`0x00` resumes in `bylon` / `conc` / `conc3` /
    //     `koin4`). Four scenes (`bubu2`, `dream`, `koin3`, `tunnelc`) enter
    //     the census this way.
    //
    // The load-bearing negative below is untouched by either class: still no
    // covering window for any spine target, still the same 24 kor near-misses
    // at distance 3.
    //
    // Sizing op `0x49` sub-0's inline MES from the operand's third byte, as
    // retail's Done arm does (`lbu a0,0x2(s6)` at `0x801E08EC`), drops one
    // more site: a walk desynced inside `edbylon` no longer lands on a
    // `49 00` it read from the wrong length. Every clean site is unchanged.
    assert_eq!(sites.len(), 239, "op-0x49 site count changed");

    // The gained family, named rather than folded into the total: a change
    // that reframes text again moves this first.
    let sub3 = sites.iter().filter(|s| s.sub_op == 0x03).count();
    assert_eq!(
        sub3, 55,
        "the `49 03` picker-resume ladder count changed - a walk that stops at \
         a text segment again loses 48 of these",
    );

    // The noise class, pinned so the count above is not a bare number: a site
    // whose base pair is two printable ASCII bytes is reading text, and the
    // whole point of framing text is that there are fewer of them.
    let ascii_base = sites
        .iter()
        .filter(|s| {
            let (lo, hi) = (s.base_flag & 0xFF, s.base_flag >> 8);
            (0x20..0x7F).contains(&lo) && (0x20..0x7F).contains(&hi)
        })
        .count();
    assert_eq!(
        ascii_base, 31,
        "op-0x49 sites reading a printable-ASCII base pair changed - the walk \
         is framing text differently",
    );

    // The carrier that dissolved with the entry-size correction stays gone.
    // Its reappearance means a reader is over-reading into a neighbour
    // again - the failure this count alone cannot localise.
    assert!(
        !sites.iter().any(|s| s.scene_name == "gameover_data"),
        "gameover_data resolves no MAN of its own - sites here are a \
         neighbour's bytes read under its name",
    );

    // The one genuine flag-window family: every sub-0x04 site (the exact
    // 6-operand-byte descriptor shape) is a kor-family base=0x138 count=8
    // window - 24 sites, paired per record (default=0 rows=8 / default=4
    // rows=4), all inside the instruction footprint.
    let sub4: Vec<&Op49WindowSite> = sites.iter().filter(|s| s.sub_op == 0x04).collect();
    assert_eq!(sub4.len(), 24, "sub-0x04 flag-window site count changed");
    for s in &sub4 {
        assert!(
            matches!(s.scene_name.as_str(), "kor" | "kor3" | "kor4"),
            "sub-4 window outside the kor family: {s:?}",
        );
        assert_eq!(
            (s.base_flag, s.count, s.partition),
            (0x138, 8, 2),
            "kor-family window shape changed: {s:?}",
        );
        assert!(s.in_footprint, "kor-family site past footprint: {s:?}");
        assert!(
            matches!((s.default_index, s.rows), (0, 8) | (4, 4)),
            "kor-family default/rows pairing changed: {s:?}",
        );
    }

    // Anchor site, hand-verified: kor P2[17] @0x047A3.
    assert!(
        sub4.iter().any(|s| {
            s.scene_name == "kor" && s.partition == 2 && s.record == 17 && s.abs_pc == 0x047A3
        }),
        "kor P2[17] @0x047A3 anchor window missing",
    );
}

/// The load-bearing negative: no op-0x49 flag window anywhere on the disc
/// CONTAINS a spine flag (`0x142` / `0x482` / `0x1BE` / `0x225`). The only
/// near-miss within +/-8 of any target is the kor-family window
/// `[0x138..0x13F]`, whose top sits 3 below `0x142` - adjacent id space,
/// not a writer. With the literal-operand sweeps already corpus-negative,
/// this closes the last cheap static hypothesis: the spine writers are
/// runtime-computed, capture-only.
#[test]
fn op49_window_census_pins_the_spine_flag_negatives() {
    let Some(sites) = run_census() else { return };

    for target in SPINE_TARGETS {
        let contained: Vec<&Op49WindowSite> = sites.iter().filter(|s| s.covers(target)).collect();
        let near: Vec<&Op49WindowSite> = sites
            .iter()
            .filter(|s| !s.covers(target) && s.min_distance(target) <= NEAR_MISS_MARGIN)
            .collect();
        let nearest = sites.iter().map(|s| s.min_distance(target)).min();
        eprintln!(
            "[op49 census] target 0x{target:04X}: contained {} / near-miss {} / nearest {:?}",
            contained.len(),
            near.len(),
            nearest,
        );
        assert!(
            contained.is_empty(),
            "flag 0x{target:04X} is COVERED by op-0x49 window site(s) - do not \
             over-claim a writer; report for main-session verification: {contained:#?}",
        );
        if target == 0x142 {
            // The kor-family near-miss: all 24 sub-4 sites, distance 3
            // (window top 0x13F vs 0x142). Adjacent flag-id block, not a
            // covering window.
            assert_eq!(near.len(), 24, "0x142 near-miss family changed: {near:#?}",);
            assert!(
                near.iter().all(|s| s.sub_op == 0x04
                    && s.base_flag == 0x138
                    && s.min_distance(target) == 3),
                "0x142 near-miss family is no longer the kor base-0x138 windows: {near:#?}",
            );
        } else {
            assert!(
                near.is_empty(),
                "flag 0x{target:04X} gained op-0x49 near-miss window site(s) \
                 within +/-{NEAR_MISS_MARGIN}: {near:#?}",
            );
        }
    }
}
