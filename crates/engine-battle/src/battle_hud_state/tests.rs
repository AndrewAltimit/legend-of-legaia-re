use super::*;
use legaia_engine_battle_vm::battle_gauge_rearm::POPUP_RING_SLOTS;

#[test]
fn slot_hud_default_has_no_active_state() {
    let s = BattleSlotHud::default();
    assert!(!s.active);
    assert!(!s.is_party);
    assert!(!s.alive);
    assert_eq!(s.hp, 0);
    assert_eq!(s.hp_max, 0);
    assert_eq!(s.hp_fraction(), 0.0);
}

#[test]
fn slot_hud_fractions_clamp_to_unit_interval() {
    let mut s = BattleSlotHud::new();
    s.hp = 200;
    s.hp_max = 100; // overflow case
    assert_eq!(s.hp_fraction(), 1.0);

    s.mp = 0;
    s.mp_max = 50;
    assert_eq!(s.mp_fraction(), 0.0);
}

#[test]
fn slot_hud_status_icons_sort_by_kind_order() {
    let mut s = BattleSlotHud::new();
    s.set_status_icons([StatusKind::Faint, StatusKind::Toxic, StatusKind::Confuse]);
    assert_eq!(
        s.status_icons,
        vec![StatusKind::Toxic, StatusKind::Confuse, StatusKind::Faint]
    );
}

#[test]
fn slot_hud_status_icons_dedup_repeated_kinds() {
    let mut s = BattleSlotHud::new();
    s.set_status_icons([StatusKind::Toxic, StatusKind::Toxic, StatusKind::Sleep]);
    assert_eq!(s.status_icons, vec![StatusKind::Toxic, StatusKind::Sleep]);
}

#[test]
fn damage_popup_starts_live_on_a_zeroed_timer_no_crit() {
    let p = DamagePopup::damage(2, 100);
    assert_eq!(p.slot, 2);
    assert_eq!(p.amount, 100);
    assert_eq!((p.timer, p.vsyncs), (0, 0));
    assert!(!p.is_heal);
    assert!(!p.is_crit);
    assert!(!p.retired());
    assert_eq!(p.alpha(), 1.0);
}

/// Retail's numeral quads are opaque (`0x2C808080`): no fade, then gone once
/// the stepped timer passed `0x240` (`slti v0,v0,0x241` at `0x801DFD94`).
#[test]
fn damage_popup_is_opaque_until_its_timer_passes_the_limit() {
    let mut p = DamagePopup::damage(0, 50);
    p.timer = 0x240;
    assert_eq!(p.alpha(), 1.0);
    assert!(!p.retired());
    p.timer = 0x241;
    assert!(p.retired());
    assert_eq!(p.alpha(), 0.0);
}

#[test]
fn damage_popup_with_status_carries_kind() {
    let p = DamagePopup::damage(0, 0).with_status(StatusKind::Sleep);
    assert_eq!(p.status, Some(StatusKind::Sleep));
}

#[test]
fn hud_push_damage_appends_popup_on_a_zeroed_timer() {
    let mut h = BattleHud::new();
    h.push_damage(3, 250);
    assert_eq!(h.popups.len(), 1);
    assert_eq!(h.popups[0].slot, 3);
    assert_eq!(h.popups[0].amount, 250);
    assert_eq!(h.popups[0].timer, 0);
}

/// `FUN_801DF6B8` steps the timer in the frame's draw, once a battle frame:
/// a numeral pushed on a step-4 frame is drawn at `0x40` on that frame and
/// holds there through the frame's other vsyncs (the `--popup-trace`
/// recording of Blazing Slash: `64`, then `128` a frame later).
#[test]
fn a_popup_timer_steps_once_a_battle_frame() {
    let mut h = BattleHud::new();
    h.push_damage(0, 27);
    assert_eq!(h.popups[0].drawn_age(), None, "no draw has reached it");
    h.tick_frame(Some(4));
    assert_eq!(
        (h.popups[0].timer, h.popups[0].drawn_age()),
        (0x40, Some((0, 4)))
    );
    for _ in 0..3 {
        h.tick_frame(None);
    }
    assert_eq!(h.popups[0].timer, 0x40, "held between draws");
    assert_eq!(h.popups[0].rise_step, 0, "the first draw climbed nothing");
    h.tick_frame(Some(3));
    assert_eq!(
        (h.popups[0].timer, h.popups[0].drawn_age()),
        (0x70, Some((4, 3)))
    );
    assert_eq!(
        h.popups[0].rise_step, 4,
        "the draw's age climbed the step before"
    );
    // A host that draws every vsync steps it by one each tick.
    h.tick();
    assert_eq!(h.popups[0].timer, 0x80);
}

#[test]
fn a_ninth_simultaneous_popup_overwrites_the_first_and_len_is_ring_bounded() {
    let mut h = BattleHud::new();
    for i in 0..9u16 {
        h.push_popup(DamagePopup::damage(0, 100 + i));
    }
    assert_eq!(
        h.popups.len(),
        POPUP_RING_SLOTS,
        "len never exceeds the 8-slot ring"
    );
    assert!(
        !h.popups.iter().any(|p| p.amount == 100),
        "the ninth push overwrites the first popup"
    );
    assert!(
        h.popups.iter().any(|p| p.amount == 108),
        "the ninth popup is present"
    );
    assert_eq!(h.popup_ring.pushed, 9, "ctx+0x273 counts every push");
    assert_eq!(h.popup_ring.cursor, 1, "ctx+0x262 wrapped past slot 0");
    for i in 0..20u16 {
        h.push_popup(DamagePopup::damage(1, 500 + i));
    }
    assert_eq!(h.popups.len(), POPUP_RING_SLOTS, "still bounded after 29");
}

#[test]
fn the_overwrite_target_is_the_cursor_slot_not_the_oldest_live_popup() {
    // Retail's cursor is independent of expiry: with eight pushed and a
    // mid-ring slot expired, the ninth push still lands on slot 0 - the
    // FIRST popup - even though a dead slot exists elsewhere.
    let mut h = BattleHud::new();
    for i in 0..8u16 {
        h.push_popup(DamagePopup::damage(0, 100 + i));
    }
    // The fifth popup's last draw has stepped it past the limit; the next
    // frame's renderer retires it - slot 4 is now dead.
    h.popups[4].timer = 0x250;
    h.tick();
    assert_eq!(h.popups.len(), 7);
    h.push_popup(DamagePopup::damage(0, 999));
    assert_eq!(h.popups.len(), 7, "slot 0 is replaced, not appended");
    assert!(
        !h.popups.iter().any(|p| p.amount == 100),
        "the first popup (ring slot 0) is the one overwritten"
    );
    assert!(h.popups.iter().any(|p| p.amount == 999));
}

#[test]
fn clear_popups_resets_the_ring_cursor_with_the_display_list() {
    let mut h = BattleHud::new();
    for _ in 0..5 {
        h.push_damage(0, 10);
    }
    h.clear_popups();
    assert!(h.popups.is_empty());
    assert_eq!(h.popup_ring, DamagePopupRing::default());
    h.push_damage(1, 20);
    assert_eq!(h.popup_ring.cursor, 1, "a fresh encounter starts at slot 0");
}

/// A fight that ends with a cluster's opening still owed hands the next
/// fight none: both waits go with the cluster.
#[test]
fn clear_popups_drops_the_owed_cluster_openings() {
    let mut h = BattleHud::new();
    h.pending_cast_open = Some(Some(40));
    h.pending_land = Some((3, 40));
    h.clear_popups();
    assert_eq!(h.pending_cast_open, None);
    assert_eq!(h.pending_land, None);
}

/// A numeral's life is a count of battle frames, not of vsyncs: retail's
/// renderer steps the timer `0x10 * step` a frame and retires the entry after
/// the draw that passed `0x240` - thirteen draws at step `3`, thirty-seven at
/// step `1` (`battle_deene_lapis_strike`'s `--popup-trace` recording: timers
/// `48..=624` three vsyncs apart, every hit).
#[test]
fn a_popup_lives_a_count_of_battle_frames_set_by_the_step() {
    for (step, draws) in [(3u8, 13usize), (2, 19), (1, 37)] {
        let mut h = BattleHud::new();
        h.push_damage(0, 50);
        let mut drawn = 0;
        for _ in 0..100 {
            h.tick_frame(Some(step));
            if h.popups.is_empty() {
                break;
            }
            drawn += 1;
            for _ in 1..step {
                h.tick_frame(None);
            }
        }
        assert_eq!(drawn, draws, "step {step}");
    }
}

/// Between battle frames - and while the renderer does not run at all - the
/// timer holds and nothing retires, however many vsyncs go by.
#[test]
fn a_popup_holds_while_no_battle_frame_draws_it() {
    let mut h = BattleHud::new();
    h.push_damage(0, 50);
    h.tick_frame(Some(2));
    for _ in 0..200 {
        h.tick_frame(None);
    }
    assert_eq!(h.popups.len(), 1);
    assert_eq!(h.popups[0].timer, 0x20);
    assert_eq!(h.popups[0].vsyncs, 201);
}

#[test]
fn hud_log_drops_oldest_at_capacity() {
    let mut h = BattleHud::new();
    h.log_capacity = 3;
    h.push_log("a", LogAccent::Neutral);
    h.push_log("b", LogAccent::Neutral);
    h.push_log("c", LogAccent::Neutral);
    h.push_log("d", LogAccent::Neutral);
    assert_eq!(h.log.len(), 3);
    // Oldest "a" was dropped.
    let texts: Vec<&str> = h.log.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, vec!["b", "c", "d"]);
}

#[test]
fn hud_sync_slot_populates_panel() {
    let mut h = BattleHud::new();
    let mut ap = ApGauge::with_base(8);
    ap.try_spend(3);
    h.sync_slot(
        0,
        SlotSyncInfo {
            name: "Vahn",
            is_party: true,
            alive: true,
            hp: 250,
            hp_max: 300,
            mp: 12,
            mp_max: 30,
            ap: Some(&ap),
        },
    );
    let s = &h.slots[0];
    assert!(s.active);
    assert!(s.is_party);
    assert!(s.alive);
    assert_eq!(s.name, "Vahn");
    assert_eq!(s.hp, 250);
    assert_eq!(s.hp_max, 300);
    assert_eq!(s.ap_filled, 3);
    assert_eq!(s.ap_max, 8);
}

#[test]
fn hud_sync_status_pulls_from_tracker() {
    let mut h = BattleHud::new();
    let mut tracker = StatusEffectTracker::new();
    tracker.apply(2, StatusKind::Toxic);
    tracker.apply(2, StatusKind::Venom);
    h.sync_status(2, &tracker);
    // Sorted order: Toxic (0) before Venom (2).
    assert_eq!(
        h.slots[2].status_icons,
        vec![StatusKind::Toxic, StatusKind::Venom]
    );
}

/// The status CLUT recolour reaches VRAM through the one per-slot call
/// every host already makes. Drop the `status_clut.arm(..)` line from
/// [`BattleHud::sync_status`] and this fails at the `armed()` assert -
/// the kernel is intact but nothing ever asks it to run.
#[test]
fn stone_reaches_the_party_clut_row_through_sync_status() {
    use crate::battle_status_clut::{PARTY_CLUT_ENTRIES, PARTY_CLUT_ROW_BASE};

    let mut vram = psx_tim::Vram::new();
    let row = PARTY_CLUT_ROW_BASE + 1;
    // A resident party palette: STP-set, deliberately not grey.
    let base: Vec<u16> = (0..PARTY_CLUT_ENTRIES)
        .map(|i| 0x8000 | ((i as u16 % 31) + 1) | (0x0A << 5) | (0x1F << 10))
        .collect();
    let bytes: Vec<u8> = base.iter().flat_map(|w| w.to_le_bytes()).collect();
    vram.write_clut_row(0, row, &bytes);

    let mut h = BattleHud::new();
    let mut tracker = StatusEffectTracker::new();

    // Baseline: an ordinary ailment must not touch the palette.
    tracker.apply(1, StatusKind::Venom);
    h.sync_status(1, &tracker);
    assert!(!h.status_clut.armed());
    assert!(!h.status_clut.step(&mut vram));

    tracker.apply(1, StatusKind::Stone);
    h.sync_status(1, &tracker);
    assert!(h.status_clut.armed(), "the Stone edge arms actor +0x220");
    assert!(h.status_clut.step(&mut vram), "the pass writes VRAM");

    for x in 0..PARTY_CLUT_ENTRIES {
        let w = vram.pixel(x, row as usize);
        let (r, g, b) = (w & 0x1F, (w >> 5) & 0x1F, (w >> 10) & 0x1F);
        assert_eq!((r, g, b), (r, r, r), "entry {x} is not grey");
    }
    assert_ne!(
        (0..PARTY_CLUT_ENTRIES)
            .map(|x| vram.pixel(x, row as usize))
            .collect::<Vec<_>>(),
        base,
        "the row actually changed"
    );

    // Held affliction: no re-run, so the row is stable frame to frame.
    h.sync_status(1, &tracker);
    assert!(!h.status_clut.armed());
}

#[test]
fn hud_clear_slot_returns_panel_to_default() {
    let mut h = BattleHud::new();
    h.sync_slot(
        0,
        SlotSyncInfo {
            name: "Vahn",
            is_party: true,
            alive: true,
            hp: 100,
            hp_max: 100,
            mp: 0,
            mp_max: 0,
            ap: None,
        },
    );
    h.clear_slot(0);
    assert!(!h.slots[0].active);
    assert_eq!(h.slots[0].name, "");
}

#[test]
fn hud_iter_active_skips_inactive_slots() {
    let mut h = BattleHud::new();
    h.sync_slot(
        0,
        SlotSyncInfo {
            name: "A",
            is_party: true,
            alive: true,
            hp: 10,
            hp_max: 10,
            mp: 0,
            mp_max: 0,
            ap: None,
        },
    );
    h.sync_slot(
        2,
        SlotSyncInfo {
            name: "C",
            is_party: false,
            alive: true,
            hp: 5,
            hp_max: 5,
            mp: 0,
            mp_max: 0,
            ap: None,
        },
    );
    let visible: Vec<u8> = h.iter_active().map(|(i, _)| i).collect();
    assert_eq!(visible, vec![0, 2]);
    assert_eq!(h.active_slots(), 2);
}

#[test]
fn hud_clear_popups_drains_queue() {
    let mut h = BattleHud::new();
    h.push_damage(0, 10);
    h.push_damage(1, 20);
    h.clear_popups();
    assert!(h.popups.is_empty());
}

#[test]
fn hud_push_status_emits_zero_amount_with_status_set() {
    let mut h = BattleHud::new();
    h.push_status(0, StatusKind::Sleep);
    assert_eq!(h.popups[0].amount, 0);
    assert_eq!(h.popups[0].status, Some(StatusKind::Sleep));
}

#[test]
fn log_accent_variants_distinct() {
    // Sanity: Eq lets us use accent in renderer comparisons.
    assert_eq!(LogAccent::Neutral, LogAccent::Neutral);
    assert_ne!(LogAccent::Party, LogAccent::Monster);
}

#[test]
fn slot_hud_ap_fraction_zero_when_max_zero() {
    let s = BattleSlotHud::new();
    assert_eq!(s.ap_fraction(), 0.0);
}

#[test]
fn status_kind_letter_uses_first_char_with_collisions_lowercased() {
    assert_eq!(status_kind_letter(StatusKind::Toxic), b'T');
    assert_eq!(status_kind_letter(StatusKind::Numb), b'N');
    assert_eq!(status_kind_letter(StatusKind::Sleep), b'S');
    assert_eq!(status_kind_letter(StatusKind::Confuse), b'C');
    // Collisions take the lowercase form.
    assert_eq!(status_kind_letter(StatusKind::Curse), b'c');
    assert_eq!(status_kind_letter(StatusKind::Stone), b's');
    assert_eq!(status_kind_letter(StatusKind::Faint), b'F');
}

#[test]
fn slot_hud_status_letters_returns_one_byte_per_icon() {
    let mut s = BattleSlotHud::new();
    s.set_status_icons([StatusKind::Toxic, StatusKind::Sleep]);
    let letters = s.status_letters();
    assert_eq!(letters, vec![b'T', b'S']);
}

#[test]
fn slot_views_filters_inactive_slots() {
    let mut hud = BattleHud::new();
    hud.sync_slot(
        0,
        SlotSyncInfo {
            name: "Vahn",
            is_party: true,
            alive: true,
            hp: 100,
            hp_max: 100,
            mp: 30,
            mp_max: 30,
            ap: None,
        },
    );
    // Slot 1 untouched - should not appear.
    let views = hud.slot_views();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].slot, 0);
    assert_eq!(views[0].name, "Vahn");
}

#[test]
fn slot_views_carries_the_single_retail_status_element() {
    let mut hud = BattleHud::new();
    hud.sync_slot(
        0,
        SlotSyncInfo {
            name: "Vahn",
            is_party: true,
            alive: true,
            hp: 100,
            hp_max: 100,
            mp: 30,
            mp_max: 30,
            ap: None,
        },
    );
    hud.sync_level(0, 12);
    hud.slots[0].set_status_icons([StatusKind::Toxic, StatusKind::Confuse]);
    let views = hud.slot_views();
    // Two kinds, ONE element: retail's ladder puts the delegation group
    // (`0x0380` -> sprite `0x1C`) above Toxic (`0x0002` -> `0x19`).
    assert_eq!(views[0].status_sprite, 0x1C);
    assert_eq!(views[0].level, 12);
}

/// `Faint` reads the record's copy of the HP, one pass behind the actor's.
#[test]
fn faint_waits_for_the_records_copy_of_the_hp() {
    let mut hud = BattleHud::new();
    hud.slots[0].alive = false;
    hud.sync_record_alive(0, true);
    assert_eq!(hud.slots[0].status_sprite(), 0);
    hud.sync_record_alive(0, false);
    assert_eq!(hud.slots[0].status_sprite(), 0x20);
}

#[test]
fn a_seated_status_word_drives_the_element_and_the_gauge() {
    // A Curse a cast wrote raw is in the word and not in the tracker: the
    // element and the gauge both read the word (`FUN_8002C2E4`,
    // `FUN_80046A20` at `0x80046AE0`).
    let mut hud = BattleHud::new();
    hud.slots[0].alive = true;
    hud.slots[0].hp = 50;
    hud.slots[0].hp_max = 60;
    hud.slots[0].mp = 9;
    hud.slots[0].mp_max = 40;
    assert_eq!(hud.slots[0].gauge_fill_indices(), (7, 9));
    hud.sync_status_word(0, 0x1000);
    assert!(hud.slots[0].status_icons.is_empty());
    assert_eq!(hud.slots[0].status_display_flags(), 0x1000);
    assert_eq!(hud.slots[0].gauge_fill_indices(), (3, 3));
    // A rotted limb alone greys the gauge too.
    hud.sync_status_word(0, 0x0010);
    assert_eq!(hud.slots[0].gauge_fill_indices(), (3, 3));
    hud.sync_status_word(0, 0);
    assert_eq!(hud.slots[0].gauge_fill_indices(), (7, 9));
}

#[test]
fn slot_status_element_is_the_packed_word_through_the_retail_ladder() {
    let mut s = BattleSlotHud {
        alive: true,
        level: 7,
        ..Default::default()
    };
    // No ailment: the base marker + the level count, not a sprite.
    assert_eq!(s.status_display_flags(), 0);
    assert_eq!(s.status_element(), StatusIcon::BaseWithCount);
    assert_eq!(s.status_sprite(), 0);

    // Venom alone packs bit 0 and selects sprite 0x18.
    s.set_status_icons([StatusKind::Venom]);
    assert_eq!(s.status_display_flags(), 0x0001);
    assert_eq!(s.status_sprite(), 0x18);

    // Adding Stone changes the *element* without changing the set order:
    // the ladder tests 0x0004 first.
    s.set_status_icons([StatusKind::Venom, StatusKind::Stone]);
    assert_eq!(s.status_display_flags(), 0x0005);
    assert_eq!(s.status_sprite(), 0x1A);

    // A KO'd slot takes the zero-HP arm whatever else is set - retail
    // tests `+0x6CE` before it inspects a bit.
    s.alive = false;
    assert_eq!(s.status_sprite(), 0x20);
}

#[test]
fn popup_views_emits_one_per_popup() {
    let mut hud = BattleHud::new();
    hud.push_damage(0, 50);
    hud.push_heal(1, 25);
    let views = hud.popup_views();
    assert_eq!(views.len(), 2);
    assert_eq!(views[0].slot, 0);
    assert_eq!(views[0].amount, 50);
    assert!(!views[0].is_heal);
    assert_eq!(views[1].slot, 1);
    assert!(views[1].is_heal);
}

#[test]
fn popup_views_carries_status_letter_when_set() {
    let mut hud = BattleHud::new();
    hud.push_status(2, StatusKind::Faint);
    let views = hud.popup_views();
    assert_eq!(views[0].status_letter, Some(b'F'));
}

#[test]
fn log_accent_color_distinct_per_variant() {
    assert_ne!(
        log_accent_color(LogAccent::Neutral),
        log_accent_color(LogAccent::Party)
    );
    assert_ne!(
        log_accent_color(LogAccent::Highlight),
        log_accent_color(LogAccent::Heal)
    );
}

/// The drawn-bar fill index follows retail's whole-gauge precedence
/// (FUN_80046A20 via `engine-battle-vm::battle_gauge`): death first, then the
/// status override, then per-bar fill bands.
#[test]
fn gauge_fill_indices_follow_the_retail_precedence() {
    let mut s = BattleSlotHud::new();
    s.alive = true;
    s.hp = 80;
    s.hp_max = 100;
    s.mp = 5;
    s.mp_max = 40;
    // HP high band (7), MP low band (9), coloured independently.
    assert_eq!(s.gauge_fill_indices(), (7, 9));
    // Any active status forces the whole gauge to the override colour.
    s.set_status_icons([StatusKind::Toxic]);
    assert_eq!(s.gauge_fill_indices(), (3, 3));
    // Death (displayed HP zero) wins over everything.
    s.hp = 0;
    assert_eq!(s.gauge_fill_indices(), (2, 2));
    s.status_icons.clear();
    assert_eq!(s.gauge_fill_indices(), (2, 2));
}

#[test]
fn log_views_resolves_color_from_accent() {
    let mut hud = BattleHud::new();
    hud.push_log("hi", LogAccent::Heal);
    let views = hud.log_views();
    assert_eq!(views[0].text, "hi");
    assert_eq!(views[0].color_rgba, log_accent_color(LogAccent::Heal));
}

#[test]
fn the_combo_cluster_counts_landed_damage_of_one_action_and_drops_with_it() {
    let mut h = BattleHud::new();
    h.arm_combo(Some(ComboStyle::HitTotal), 0);
    h.push_damage(3, 15);
    h.push_damage(3, 14);
    h.push_heal(0, 20);
    let c = h.combo.expect("cluster armed by the first hit");
    assert_eq!((c.style, c.hits, c.total), (ComboStyle::HitTotal, 2, 29));
    // A melee hit is banked: counted, not on the screen until the hit that
    // lands the total (the kernel's only flag store, `0x801EEA68`).
    assert!(c.hidden);
    h.land_combo_total(1);
    assert!(
        h.combo.unwrap().hidden,
        "another actor's total opens nothing"
    );
    h.tick();
    h.land_combo_total(0);
    let c = h.combo.unwrap();
    assert!(!c.hidden);
    assert_eq!(c.age, 0);
    h.tick();
    assert_eq!(h.combo.unwrap().age, 1);
    for _ in 0..20 {
        h.tick();
    }
    assert!(h.combo.unwrap().settled());
    // A banked hit after the open counts without restarting the slide ...
    h.push_damage(3, 6);
    let c = h.combo.unwrap();
    assert_eq!((c.hits, c.total), (3, 35));
    assert!(c.settled() && !c.hidden);
    // ... and the next landed total starts it over from the off-screen seat
    // (`FUN_801E805C`'s `FUN_801D8DE8(0x50, 0)` on the flag).
    h.land_combo_total(0);
    let c = h.combo.unwrap();
    assert_eq!(c.age, 0);
    assert!(!c.settled());
    // The `0x51` teardown slides it back out over sixteen frames, then
    // drops it; `0x52` lies past the teardown.
    let mut closed = h.clone();
    closed.close_combo_on_fade_down(0x51, false);
    assert!(!closed.combo.unwrap().closing, "before the teardown latch");
    closed.close_combo_on_fade_down(0x51, true);
    assert_eq!(closed.combo.unwrap().slide(), 0);
    for _ in 0..8 {
        closed.tick();
    }
    assert_eq!(closed.combo.unwrap().slide(), 80);
    for _ in 0..8 {
        closed.tick();
    }
    assert!(closed.combo.is_none());
    let mut past = h.clone();
    past.close_combo_on_fade_down(0x52, false);
    assert!(past.combo.unwrap().closing);
    // A banner skip tears down on the pass that stores `0x5A`.
    let mut skipped = h.clone();
    skipped.close_combo_on_fade_down(0x5A, false);
    assert!(!skipped.combo.unwrap().closing, "no teardown, no close");
    skipped.close_combo_on_fade_down(0x5A, true);
    assert!(skipped.combo.unwrap().closing);
    // A closed cluster outlives its action: the end gate arms no style,
    // and the slide's last frames still draw until it lands or the next
    // action's seed wipes it.
    let mut leaving = h.clone();
    leaving.close_combo_on_fade_down(0x51, true);
    for _ in 0..12 {
        leaving.tick();
    }
    leaving.arm_combo(None, 0);
    assert_eq!(leaving.combo.unwrap().slide(), 120, "still on its way out");
    leaving.arm_combo(None, 0);
    for _ in 0..4 {
        leaving.tick();
    }
    assert!(leaving.combo.is_none(), "dropped where the slide lands");
    let mut wiped = h.clone();
    wiped.close_combo_on_fade_down(0x51, true);
    wiped.arm_combo(None, 0);
    wiped.arm_combo(Some(ComboStyle::HitTotal), 1);
    assert!(wiped.combo.is_none(), "the next action's seed wipes it");
    // An open cluster with no action behind it is still torn down.
    let mut open = h.clone();
    open.arm_combo(None, 0);
    assert!(open.combo.is_none());
    // Same actor, same style: the cluster keeps counting.
    h.arm_combo(Some(ComboStyle::HitTotal), 0);
    assert!(h.combo.is_some());
    // A new actor is a new cluster; no action at all tears it down.
    h.arm_combo(Some(ComboStyle::Damage), 3);
    assert!(h.combo.is_none());
    h.push_damage(0, 16);
    assert_eq!(
        h.combo.map(|c| (c.style, c.total)),
        Some((ComboStyle::Damage, 16))
    );
    h.arm_combo(None, 3);
    assert!(h.combo.is_none());
    // Without an action in flight a stray popup raises nothing.
    h.push_damage(0, 5);
    assert!(h.combo.is_none());
}

#[test]
fn a_held_cast_counts_its_hits_and_opens_as_hit_total() {
    let mut h = BattleHud::default();
    h.arm_combo(Some(ComboStyle::Damage), 3);
    h.hold_combo(true);
    for amount in [67, 71, 26] {
        h.push_damage(0, amount);
    }
    let c = h.combo.expect("counted under the hold");
    assert!(c.hidden);
    assert_eq!((c.style, c.hits, c.total), (ComboStyle::HitTotal, 3, 164));
    // The release opens it, sliding in from the start.
    h.hold_combo(false);
    let c = h.combo.unwrap();
    assert!(!c.hidden);
    assert_eq!(c.age, 0);
    // One hit stays a `DAMAGE` readout.
    let mut one = BattleHud::default();
    one.arm_combo(Some(ComboStyle::Damage), 3);
    one.push_damage(0, 16);
    assert_eq!(one.combo.unwrap().style, ComboStyle::Damage);
}

/// The cluster's word follows the push count `ctx[+0x273]`
/// (`0x801E8AB0..0x801E8AB8`), not the action: a one-swing strike closes on
/// `DAMAGE`, its second hit turns it to `HIT` / `TOTAL`.
#[test]
fn a_one_hit_melee_reads_damage_and_a_second_hit_reads_hit_total() {
    let mut h = BattleHud::default();
    h.arm_combo(Some(ComboStyle::HitTotal), 3);
    h.push_damage(1, 39);
    h.land_combo_total(3);
    let c = h.combo.expect("counted");
    assert_eq!((c.style, c.hits, c.total), (ComboStyle::Damage, 1, 39));
    h.push_damage(1, 12);
    assert_eq!(h.combo.unwrap().style, ComboStyle::HitTotal);
}

/// A total landed on one battle frame opens the cluster on the next: the
/// SM's readout pass (`FUN_801E805C`) runs ahead of the anim tick that raised
/// the flag.
#[test]
fn a_landed_total_opens_the_cluster_on_the_next_frame() {
    let mut h = BattleHud::default();
    h.arm_combo(Some(ComboStyle::HitTotal), 3);
    h.push_damage(1, 39);
    h.defer_combo_total(3, 10);
    h.release_combo_total(10);
    assert!(h.combo.unwrap().hidden, "same frame: still shut");
    h.release_combo_total(11);
    let c = h.combo.unwrap();
    assert!(!c.hidden);
    assert_eq!(c.age, 0);
}

#[test]
fn subdraw_decoder_reads_a_synthetic_table() {
    let base = 0x801F_0000u32;
    let mut image = vec![0u8; 0x6000];
    // Step 1 -> record at base + 0x5000: [3][1][4] (9,0) (6,1) (7,0).
    let slot = (SUBDRAW_PTR_TABLE_VA - base) as usize + 4;
    image[slot..slot + 4].copy_from_slice(&(base + 0x5000).to_le_bytes());
    image[0x5000..0x5009].copy_from_slice(&[3, 1, 4, 9, 0, 6, 1, 7, 0]);
    let s = subdraw_step(&image, base, 1).expect("decodes");
    assert_eq!((s.anim, s.panel), (1, 4));
    assert_eq!(s.pairs, vec![(9, 0), (6, 1), (7, 0)]);
    assert!(s.shows(7) && s.shows(9));
    assert!(!s.shows(6));
    assert_eq!(s.mode_of(6), Some(1));
    assert_eq!(s.mode_of(0x52), None);
    // A null pointer / out-of-range step decodes to nothing.
    assert_eq!(subdraw_step(&image, base, 0), None);
    assert_eq!(subdraw_step(&image, base, SUBDRAW_STEP_COUNT), None);
}

/// A row-aimed cast counts into its rows and leaves the cluster shut: a held
/// hit opens nothing, and the release opens the rows on what they counted.
#[test]
fn a_row_cast_counts_into_the_value_window() {
    let mut hud = BattleHud::new();
    hud.arm_combo(Some(ComboStyle::Damage), 0);
    hud.arm_multi_readout(0, Some(vec![1]));
    hud.hold_combo(true);
    hud.push_popup(DamagePopup::damage(1, 75));
    let m = hud.multi_readout.clone().unwrap();
    assert_eq!(m.rows, vec![(1, 75)]);
    assert!(!m.open);
    assert!(hud.combo.is_none());
    hud.hold_combo(false);
    assert!(hud.multi_readout.as_ref().unwrap().open);
    hud.push_popup(DamagePopup::damage(1, 25));
    assert_eq!(hud.multi_readout.as_ref().unwrap().rows, vec![(1, 100)]);
    hud.arm_multi_readout(0, None);
    assert!(hud.multi_readout.is_none());
}

/// A row hit opens the value window on the battle frame after the one it
/// landed on, at the start of its glide (`0x801E80B4..0x801E818C`).
#[test]
fn a_row_hit_opens_the_value_window_a_pass_on() {
    let mut hud = BattleHud::new();
    hud.arm_multi_readout(0, Some(vec![3, 4]));
    hud.push_popup(DamagePopup::damage(3, 40));
    hud.release_cast_open(7);
    assert!(!hud.multi_readout.as_ref().unwrap().open);
    hud.step_slides(Some(3));
    hud.release_cast_open(8);
    let m = hud.multi_readout.as_ref().unwrap();
    assert!(m.open);
    assert_eq!(m.age, 0);
}

/// The target-select pair: a new key spawns the incoming plaque at elapsed
/// `0` with the old one going out; the same key keeps the glide running;
/// the outgoing plaque is dropped once the sixteen-frame glide lands.
#[test]
fn target_select_slide_restarts_on_a_new_target_only() {
    let plate = |key: u8, name: &str| TargetSelectPlate {
        key,
        name: name.to_string(),
        badge: None,
    };
    let mut hud = BattleHud::new();
    hud.sync_target_select(Some(plate(3, "Pump Bat")));
    for _ in 0..5 {
        hud.tick();
        hud.sync_target_select(Some(plate(3, "Pump Bat")));
    }
    assert_eq!(hud.target_select.as_ref().unwrap().elapsed, 5);
    hud.sync_target_select(Some(plate(4, "Vera")));
    let s = hud.target_select.as_ref().unwrap();
    assert_eq!(s.elapsed, 0);
    assert_eq!(s.incoming.name, "Vera");
    assert_eq!(
        s.outgoing.as_ref().map(|p| p.name.as_str()),
        Some("Pump Bat")
    );
    // Linear `FUN_801D9BBC` seat: halfway at elapsed 8 of 16.
    for _ in 0..8 {
        hud.tick();
    }
    assert_eq!(hud.target_select.as_ref().unwrap().seat(328, 200), 264);
    for _ in 0..8 {
        hud.tick();
    }
    let s = hud.target_select.as_ref().unwrap();
    assert!(s.settled());
    assert!(s.outgoing.is_none(), "the left name is off the screen");
    assert_eq!(s.seat(328, 200), 200);
    hud.sync_target_select(None);
    assert!(hud.target_select.is_none());
}

/// `FUN_801DF6B8` visits every ring slot from the write cursor on, so four
/// hits on one actor are four numerals, oldest first; a ninth push overwrites
/// the oldest and the walk starts after it.
#[test]
fn popups_in_ring_order_walk_every_entry_from_the_cursor() {
    let mut hud = BattleHud::new();
    for amount in [13, 16, 17, 21] {
        hud.push_damage(2, amount);
    }
    let order: Vec<u16> = hud
        .popups_in_ring_order()
        .iter()
        .map(|p| p.amount)
        .collect();
    assert_eq!(order, vec![13, 16, 17, 21]);
    for amount in 1..=5 {
        hud.push_damage(3, amount);
    }
    let order: Vec<u16> = hud
        .popups_in_ring_order()
        .iter()
        .map(|p| p.amount)
        .collect();
    assert_eq!(order, vec![16, 17, 21, 1, 2, 3, 4, 5]);
}

/// A hit of `0` takes its ring slot and draws nothing (`0x801DF730`).
#[test]
fn a_zero_hit_takes_a_ring_slot_and_draws_no_numeral() {
    let mut hud = BattleHud::new();
    for amount in 1..=8 {
        hud.push_damage(3, amount);
    }
    hud.push_damage(3, 0);
    let order: Vec<u16> = hud
        .popups_in_ring_order()
        .iter()
        .map(|p| p.amount)
        .collect();
    assert_eq!(order, vec![2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn a_let_go_cluster_opens_the_battle_frame_after_the_release() {
    let mut h = BattleHud::default();
    h.arm_combo(Some(ComboStyle::Damage), 3);
    h.hold_combo_at(true, 10);
    h.push_damage(4, 99);
    h.hold_combo_at(false, 11);
    assert!(
        h.combo.unwrap().hidden,
        "the readout pass answers next pass"
    );
    h.hold_combo_at(false, 12);
    assert!(!h.combo.unwrap().hidden, "seated on the next pass");
}

#[test]
fn a_cast_hit_opens_the_cluster_on_the_next_battle_frame() {
    let mut h = BattleHud::default();
    h.arm_combo(Some(ComboStyle::Damage), 3);
    h.push_damage(4, 35);
    h.release_cast_open(20);
    assert!(h.combo.unwrap().hidden, "the hit's own frame");
    h.release_cast_open(21);
    let c = h.combo.unwrap();
    assert!(!c.hidden, "the readout pass answers next pass");
    assert_eq!((c.age, c.total), (0, 35));
    // A second hit leaves the cluster up where it stands until its own open
    // restarts the slide.
    h.combo.as_mut().unwrap().age = 5;
    h.push_damage(4, 20);
    h.release_cast_open(23);
    let c = h.combo.unwrap();
    assert!(!c.hidden);
    assert_eq!((c.age, c.total), (5, 55));
    h.release_cast_open(24);
    assert_eq!(h.combo.unwrap().age, 0);
}

#[test]
fn the_gauge_tier_reads_the_value_the_frame_opened_on() {
    let mut h = BattleHud::default();
    let sync = |h: &mut BattleHud, hp: u16| {
        h.sync_slot(
            0,
            SlotSyncInfo {
                name: "Vahn",
                is_party: true,
                alive: true,
                hp,
                hp_max: 221,
                mp: 27,
                mp_max: 27,
                ap: None,
            },
        )
    };
    h.latch_gauge_tiers(1);
    sync(&mut h, 110);
    assert_eq!(
        h.slots[0].gauge_fill_indices().0,
        6,
        "110 of 221 is caution"
    );
    // The heal's first ramp step lands on frame 2: the digits read 138 and
    // the tier still 110's.
    h.latch_gauge_tiers(2);
    sync(&mut h, 138);
    assert_eq!(h.slots[0].gauge_fill_indices().0, 6);
    h.latch_gauge_tiers(2);
    sync(&mut h, 138);
    assert_eq!(h.slots[0].gauge_fill_indices().0, 6, "one latch a frame");
    h.latch_gauge_tiers(3);
    sync(&mut h, 166);
    assert_eq!(h.slots[0].gauge_fill_indices().0, 7);
    // A status written during frame 4 recolours the digits on frame 5.
    h.latch_gauge_tiers(4);
    h.sync_status_word(0, 0x1000);
    assert_eq!(h.slots[0].gauge_fill_indices(), (7, 7));
    h.latch_gauge_tiers(5);
    assert_eq!(h.slots[0].gauge_fill_indices(), (3, 3));
}

/// The glide stepper `FUN_801D9BBC` walks a record by the frame step once a
/// battle pass (`0x801D9C18..0x801D9C28`): at step `3` the cluster stands at
/// `0, 3, 6, ..` on its passes and holds between them, and the pass that
/// would carry it past its sixteen vsyncs lands it.
#[test]
fn the_combo_cluster_slides_by_the_frame_step_once_a_pass() {
    let mut h = BattleHud::new();
    h.arm_combo(Some(ComboStyle::Damage), 0);
    h.push_damage(3, 15);
    h.land_combo_total(0);
    assert_eq!(h.combo.unwrap().age, 0);
    let mut ages = Vec::new();
    for vsync in 0..18u32 {
        // The vsync that opens a step-3 frame carries the step; the two
        // inside it carry none.
        h.step_slides((vsync % 3 == 0).then_some(3));
        h.tick_frame(None);
        ages.push(h.combo.unwrap().age);
    }
    assert_eq!(
        ages,
        [
            3, 3, 3, 6, 6, 6, 9, 9, 9, 12, 12, 12, 15, 15, 15, 18, 18, 18
        ]
    );
    assert!(h.combo.unwrap().settled());
}

/// A film's gate stands the numerals on the captured ring: oldest first, each
/// on its own timer, with the replay's own gone.
#[test]
fn a_seated_popup_ring_replaces_the_replays_numerals() {
    let mut hud = BattleHud::new();
    hud.push_damage(0, 9);
    hud.seat_popup_ring(&[(3, 346, 608 - 48), (3, 464, 144)], 3, 77);
    let drawn: Vec<_> = hud
        .popups
        .iter()
        .map(|p| (p.slot, p.amount, p.timer))
        .collect();
    assert_eq!(drawn, [(3, 346, 560), (3, 464, 144)]);
    assert_eq!(hud.popups_seated_on, Some(77));
    assert_eq!(hud.popups[1].drawn_age(), Some((6, 3)));
    hud.tick_frame(Some(3));
    assert_eq!(hud.popups[1].timer, 192);
    hud.tick_frame(Some(3));
    assert_eq!(hud.popups.len(), 1, "the older one's draw retired it");
}

/// The row's plates finish their way out past the band's end.
#[test]
fn a_closing_value_row_outlives_its_actions_band() {
    use legaia_engine_battle_vm::battle_action::ActionState as S;
    let mut hud = BattleHud::new();
    hud.arm_multi_readout(0, Some(vec![3, 4]));
    hud.multi_readout.as_mut().unwrap().open = true;
    let end = S::EndOfAction.as_byte();
    assert!(!hud.multi_readout_leaving(end, false));
    assert!(hud.multi_readout_leaving(end, true));
    hud.close_combo_on_fade_down(S::DoneFadeDown.as_byte(), true);
    hud.step_slides(Some(12));
    assert!(hud.multi_readout_leaving(end, true));
    assert!(hud.multi_readout_leaving(S::Begin.as_byte(), false));
    hud.step_slides(Some(4));
    assert!(!hud.multi_readout_leaving(end, true));
}
