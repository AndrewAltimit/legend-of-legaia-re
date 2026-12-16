//! Parse the real arts-name table out of `extracted/SCUS_942.54` if present.
//! Skips and passes when the executable isn't on disk - same gating pattern as
//! the disc-dependent integration tests so CI doesn't need Sony bytes.

use legaia_art::arts_table::{self, ArtTableEntry};
use legaia_art::queue::{Character, Command};
use legaia_art::{ArtsOracle, parse_record};
use std::path::PathBuf;

fn scus_path() -> Option<PathBuf> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest.parent()?.parent()?;
    let p = workspace.join("extracted").join("SCUS_942.54");
    p.is_file().then_some(p)
}

fn find<'a>(arts: &'a [ArtTableEntry], ch: Character, name: &str) -> &'a ArtTableEntry {
    arts.iter()
        .find(|a| a.character == ch && a.name == name)
        .unwrap_or_else(|| panic!("art {name:?} not found for {ch:?}"))
}

#[test]
fn decodes_the_arts_name_table_or_skips() {
    let Some(path) = scus_path() else {
        eprintln!("extracted/SCUS_942.54 not present - skipping");
        return;
    };
    let bytes = std::fs::read(&path).expect("read SCUS");
    let arts = arts_table::parse_from_scus(&bytes).expect("parse arts table");

    // 15 arts per character (1 Miracle at index 0 + 14 regular) = 45.
    assert_eq!(arts.len(), 45, "art record count");
    for ch in Character::all() {
        assert_eq!(
            arts.iter().filter(|a| a.character == ch).count(),
            15,
            "{ch:?} art count"
        );
    }

    // Each character's index-0 entry is the Miracle Art.
    assert!(find(&arts, Character::Vahn, "Hyper Elbow").index == 14);
    assert!(
        arts.iter().filter(|a| a.is_miracle).all(|a| a.index == 0),
        "miracle arts are the index-0 rows"
    );
    assert_eq!(arts.iter().filter(|a| a.is_miracle).count(), 3);

    // Pinned commands + AP (byte-exact from SCUS; arrow glyphs -> directions).
    use Command::*;
    let burning_flare = find(&arts, Character::Vahn, "Burning Flare");
    assert_eq!(burning_flare.ap, 50);
    assert_eq!(
        burning_flare.commands,
        vec![Right, Down, Left, Down, Left],
        "Burning Flare command"
    );

    let hyper_elbow = find(&arts, Character::Vahn, "Hyper Elbow");
    assert_eq!(hyper_elbow.ap, 18);
    // On-disc command is L,R,L - note this differs from the curated gamedata
    // table (which lists the third input as High); the executable is the
    // ground truth.
    assert_eq!(hyper_elbow.commands, vec![Left, Right, Left]);

    let hurricane_kick = find(&arts, Character::Noa, "Hurricane Kick");
    assert_eq!(hurricane_kick.ap, 70);
    assert_eq!(
        hurricane_kick.commands,
        vec![Left, Up, Up, Up, Up, Down, Right]
    );

    // Every non-Miracle art has at least one decoded direction.
    for a in arts.iter().filter(|a| !a.is_miracle) {
        assert!(!a.commands.is_empty(), "{} has no decoded commands", a.name);
    }
}

/// Contract test between the best-effort PROT `0x05C4` art-record parser
/// (`parse_record`) and the SCUS arts-name table oracle.
///
/// `parse_record` decodes a raw record's leading command bytes
/// (`1..=4` until a `0` terminator). For every art the executable names, build
/// the canonical record-opening bytes from the ground-truth command sequence,
/// run it through `parse_record`, and assert the parser's decoded commands
/// resolve back through the oracle to *the same named art*. This pins the
/// parser's command-decode step against the executable: if the record's
/// command-byte encoding ever drifts from `1=L,2=R,3=D,4=U`, this fails.
#[test]
fn prot_record_parser_command_decode_agrees_with_scus_oracle_or_skips() {
    let Some(path) = scus_path() else {
        eprintln!("extracted/SCUS_942.54 not present - skipping");
        return;
    };
    let bytes = std::fs::read(&path).expect("read SCUS");
    let oracle = ArtsOracle::from_scus(&bytes).expect("build oracle");

    let mut checked = 0usize;
    for entry in oracle.entries() {
        // Miracle rows carry only the separator marker (no directional
        // command); the PROT record encodes them with an empty command list,
        // which the oracle deliberately won't resolve. Skip them here.
        if entry.commands.is_empty() {
            continue;
        }
        // Canonical PROT-record opening: command bytes (1..=4), 0 terminator,
        // an art action constant, an anim index.
        let mut raw: Vec<u8> = entry.commands.iter().map(|c| *c as u8).collect();
        raw.push(0x00); // command terminator
        raw.push(0x1B); // an art action constant (0x1B..=0x32)
        raw.push(0x00); // anim index

        let parsed = parse_record(&raw).expect("parse synthesised record");
        assert_eq!(
            parsed.record.commands, entry.commands,
            "parser decoded a different command for {}",
            entry.name
        );

        // The parser's output resolves through the oracle to this exact art.
        let resolved = oracle
            .by_command(entry.character, &parsed.record.commands)
            .unwrap_or_else(|| panic!("oracle could not resolve {}", entry.name));
        // Command sequences are not globally unique (a few arts share a
        // sequence per character is possible), so assert the resolved entry
        // matches on character + the decoded commands rather than identity.
        assert_eq!(resolved.character, entry.character);
        assert_eq!(resolved.commands, entry.commands);
        checked += 1;
    }
    assert!(
        checked >= 40,
        "expected to validate most arts, got {checked}"
    );
}

#[test]
fn captured_art_channels_are_members_of_the_real_pools_or_skips() {
    use legaia_art::arts_voice::{ArtsVoiceTable, CAPTURED_ART_CHANNELS};

    let Some(path) = scus_path() else {
        eprintln!("extracted/SCUS_942.54 not present - skipping");
        return;
    };
    let bytes = std::fs::read(&path).expect("read SCUS");
    let table = ArtsVoiceTable::parse_from_scus(&bytes).expect("arts-voice table parses");

    // Every capture-witnessed pick is a member of the art's decoded pool
    // (the pools are what retail rolls the pick from), and pick_channel
    // surfaces exactly the witnessed member.
    for cue in CAPTURED_ART_CHANNELS {
        let pool = table
            .channels(cue.cslot as usize, cue.action_constant)
            .unwrap_or_else(|| {
                panic!(
                    "captured art (char {}, ac 0x{:02X}) has no decoded pool",
                    cue.cslot, cue.action_constant
                )
            });
        assert!(
            pool.contains(&cue.channel),
            "captured channel {} not in pool {pool:?} for (char {}, ac 0x{:02X})",
            cue.channel,
            cue.cslot,
            cue.action_constant
        );
        assert_eq!(
            table.pick_channel(cue.cslot as usize, cue.action_constant),
            Some(cue.channel)
        );
    }

    // The second-half walk is bounded to the packed spans: the row past each
    // character's last art constant (which is the NEXT character's base
    // record) does not decode as a phantom pool.
    for (cslot, past_end) in [(0usize, 0x31u8), (1, 0x33)] {
        assert_eq!(
            table.channels(cslot, past_end),
            None,
            "char {cslot} ac 0x{past_end:02X} is past the packed second-half span"
        );
    }
}

/// The raw name and glyph entries the battle arts list renderer walks: the
/// `0xFF XX` ink marker stays where the string puts it, and a Miracle Art's
/// name keeps its `0xCF` ink and `0xC1` character-name escapes.
#[test]
fn keeps_the_raw_name_and_glyph_entries_or_skips() {
    let Some(path) = scus_path() else {
        eprintln!("extracted/SCUS_942.54 not present - skipping");
        return;
    };
    let bytes = std::fs::read(&path).expect("read SCUS");
    let arts = arts_table::parse_from_scus(&bytes).expect("parse arts table");
    let burning_flare = find(&arts, Character::Vahn, "Burning Flare");
    assert_eq!(burning_flare.glyphs.len(), 6);
    assert_eq!(burning_flare.glyphs[0], [0xFF, 0x06], "marker leads");
    let cyclone = find(&arts, Character::Vahn, "Cyclone");
    assert_eq!(cyclone.glyphs.len(), 5);
    assert_eq!(
        cyclone.glyphs[3],
        [0xFF, 0x06],
        "marker before the last arrow"
    );
    let noa_miracle = arts
        .iter()
        .find(|a| a.character == Character::Noa && a.index == 0)
        .expect("Noa's Miracle Art");
    assert_eq!(&noa_miracle.name_bytes[..4], &[0xCF, 0x09, 0xC1, 0x01]);
    assert_eq!(noa_miracle.glyphs[0], [0xFF, 0x09]);
    let vahn_miracle = arts
        .iter()
        .find(|a| a.character == Character::Vahn && a.index == 0)
        .expect("Vahn's Miracle Art");
    assert_eq!(
        &vahn_miracle.name_bytes[..4],
        &[0xCF, 0x09, 0xC1, 0x00],
        "a 0x00 operand is kept"
    );
}

/// The finisher-label law's two facts off the disc: which art bytes the
/// name table holds (`art_in_name_table`), and that record 17, whose name
/// pointer `0x80076024` the label arm measures first, is the string the port
/// measures.
#[test]
fn the_name_table_lists_the_arts_the_label_law_says_or_skips() {
    let Some(path) = scus_path() else {
        eprintln!("extracted/SCUS_942.54 not present - skipping");
        return;
    };
    let bytes = std::fs::read(&path).expect("read SCUS");
    let arts = arts_table::parse_from_scus(&bytes).expect("parse arts table");
    for ch in Character::all() {
        for b in 0x1Bu8..=0x32 {
            let action = legaia_art::ActionConstant::from_byte(b).expect("an art byte");
            assert_eq!(
                legaia_art::tables::art_in_name_table(ch, action),
                arts.iter()
                    .any(|a| a.character == ch && a.index == b - 0x1B),
                "{ch:?} {b:#04x}"
            );
        }
    }
    assert_eq!(
        arts[17].name,
        legaia_art::tables::UNLISTED_ART_LABEL_MEASURE
    );
}
