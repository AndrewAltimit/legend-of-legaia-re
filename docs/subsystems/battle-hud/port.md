# Battle HUD: the engine port

Part of [the battle HUD and screen chrome](../battle-hud.md): the port's battle HUD model and the surface it draws.

[`engine-battle-hud`](../../../crates/engine-battle-hud/src/lib.rs) is the
renderer-agnostic UI state for the in-battle screen: per-slot HP / MP / AP and
status state plus a queue of damage popups and battle-event log lines.
`engine-ui::battle_hud::battle_hud_draws_for` turns one `BattleHudFrame` into
draw lists. The native window folds the live actor table into the model each
tick in `engine-shell`'s `window/battle.rs::sync_battle_hud_rows`; the browser
play page runs the same fold in `web-play`'s `play_battle.rs`.

The HUD is fed by `World` events:

- `BattleEvent::ApplyArtStrike` → `push_damage` / `push_heal` (per-strike popup
  with a fade timer). Retail shows no numeral for a restore: an item heal, MP
  restore or revive, the HP After / MP After ticks, the Lost Grail's Final
  Heal, the companion's heal and the healing modules (PROT 0905, 0911, 0919)
  push nothing, as retail's applier `FUN_800402F4` and those modules push
  nothing onto the ring, and the HP figure rolls up on the readout word alone
  ([battle round loop](../battle-round-loop.md)). The port shows the `push_heal` numeral for every one of them under the heal numerals enhancement (`WorldToggles::heal_numerals`, off by default and turned on
  by `--heal-numerals`; always off under `pin_retail`, `--retail` and the page's No enhancements), through `World::push_heal_numeral`, which the spell-catalog fold (`World::fold_spell_outcome`) uses too. The figure is the damage sheet's
  own digits under a green modulation word
  (`engine-ui::battle_numerals::HEAL_READOUT_COLOUR`; the font fallback's
  `HEAL_READOUT_FALLBACK_COLOR`), so it does not read as a hit: the layout
  flags a run as a heal only while the enhancement is on
  (`engine-screens::battle_value_readout::ValueRun`), so with it off every
  numeral keeps the sheet's colours. The fatal-decision full heal is
  retail's own push (`FUN_801F44A0` at `0x801F8084`) and shows its numeral either way.
  The module's four damage pushes (`0x801F7DEC`, `0x801F7E48`, `0x801F7E94`, `0x801F813C`) and the Point Card's (`0x800420D4` in the item applier `FUN_800402F4`) are bare calls with no damage wrapper and no readout-flag store beside them, so their numerals rise without a combo cluster (`BattleHitFx::numeral_only`).
- the round-open Venom / Toxic tick → its damage numeral over the poisoned
  body, as retail's ticker pushes it.
- `StatusEvent::TickDamage` / `Cleared` → `sync_status` (replaces the slot's
  status set from the `StatusEffectTracker`).
- the round boundary → `sync_slot` (refreshes HP / MP / AP per round).

Damage popups carry a 60-frame default lifetime and an `alpha()` helper for
fade-out. The log column rings the most recent N entries (default 6).

Slot indices are absolute actor-table indices (party ordinals below `party_count`, monsters above) and stay absolute through the draw list. The
builder derives monster-row Y and popup anchors from the slice position, so a
host must not hand it a compacted "active slots only" list. Inactive slots are
passed through as empty-name rows, which the builder skips while still
consuming their Y.

MP has no ceiling on the battle actor: `World::tables.character_max_mp`, keyed
by battle ordinal, is the only source, so monster rows carry `mp_max = 0` and
the builder draws them no MP field.

The model also carries an "ENCOUNTER!" head line (`encounter_banner_label`). Retail's field-to-battle transition draws no banner, so it is off by default: `encounter_banner_enabled`
answers through the same `LEGAIA_DIAG_HUD` switch as the diagnostic HUD rows,
which keeps both hosts on one answer.

## The drawn surface

`battle_hud_draws_for` returns two lists (`BattleHudDraws`): `text` samples the
dialog-font atlas (glyphs plus the solid-texel rects) and `sprites` samples the
resident system-UI atlas. Both hosts composite `sprites` under `text` in the
slot they already use for dialog and menu chrome.

### Seats

Seats, sub-palettes and the 3-slice plate law are pinned in
`engine-ui::battle_chrome`. Name-pen anchors read the kernels directly
(`engine-vm`'s `battle_party_panel::panel_anchors`, falling back to
`battle_chrome::panel_seats` plus the pinned text inset for the seats retail
writes no anchor for); the panel backgrounds carry a local seat mirror, and
`engine-shell`'s HUD tests hold the drawn output to the packet-pinned seats.
`battle_hud::battle_active_actor` picks the plaque's actor.

<a id="the-surface-samples-the-discs-own-cells"></a>

### Art

The HUD is drawn with the game's own art, cut from the disc. The 102x48 marbled panel plate,
the blue plate 3-slice, the 8x16 `/` separator and the 8x12 numerals are baked
into the shared sprite atlas and drawn 1:1 - the first three off the system-UI
sheet (sub-palettes 0 / 4 / 5), the numerals off the menu-glyph atlas once per
ink-staging id, through sub-palettes 6..15 (`save_menu_atlas::atlas_rect_hud_digits_ink`;
13 is the normal tier). Source rects live in
[`title_pak`](../../../crates/ui-formats/src/title_pak.rs) as
`OVERLAY_SYSTEM_UI_BATTLE_*`; atlas seats in
[`save_menu_atlas`](../../../crates/engine-menus/src/save_menu_atlas.rs) as
`ATLAS_RECT_BATTLE_*`, all at their natural sheet coordinates except the
numeral strip, whose own row the filigree tile holds.

**Without an atlas.** Plates degrade to a solid interior with a 1-px
rim, the labels and the `/` to tinted text, and the numerals to font glyphs
centred on the same 8-px cells, so the layout does not change. Filled rects need no dedicated pipeline: `font_solid_src` locates a
solid-white texel in the dialog-font atlas and every rect is a `TextDraw`
stretching that 1x1 source under a colour tint.

**Parked panels.** The port emits no panel draws while retail parks
the cluster. The engine stage is 240 lines against retail's 228-line display
window, so retail's park row would still be visible.

<a id="colour-laws"></a>

## Readout colours

The figures and bars change colour with the displayed HP and with status. Displayed HP is the ramping value `BattleActor::hp_display` (retail actor `+0x172`), moved by the quarter-step ramp `FUN_80047430` so damage drains over frames.

- **Numerals** take the same tiers as the bar fills below. `FUN_80046A20` stores the tier
  into the digit widgets `0x801C8FA0` names (`0x80046C10..0x80046CB0`), so a
  status (`+0x16E != 0`) turns both a member's HP and MP to tier `3`, CLUT
  `(144, 510)`, at any fill (`battle_teien_berserker_strike`'s Rotted Noa). The death arm reads the displayed HP too: a member a hit downs keeps its per-bar tiers while the readout
  drains. A retail RAM image of Neo Star Slash's arm 6 holds Noa at live HP `0`,
  displayed `1`, `+0x16E = 0`, and the frame draws her HP in the low tier and her
  full MP in the normal ink; both take the dead tier with the readout's last step.
  The readout pair `FUN_800349EC` / `FUN_80035EA8` (`hp_bar_color_index` /
  `mp_bar_color_index`) has no battle caller; it tints the menus and the field
  party HUD, where a status folds into the caution tier instead.
- **Hidden readouts** keep the ink they were created with. The widgets the re-ink reaches are
  the four number records the readout spawner `FUN_801D8DE8` stores into a
  row of `0x801C8FA0`: row `seat + 1` for a panel (`0x801D95BC..0x801D9660`),
  row `0` for the bar (`0x801D9854..0x801D98CC`, which follows the seat in
  `gp+0xA49`). Terra's readout (character id `4`)
  registers its kind-`5` `?` records in ink `7` and stores no cell pointer
  (`0x801D9664..0x801D9714`, `0x801D98D0..0x801D9974`), so her `?` cells stay
  in the normal ink whatever her gauge reads. Port:
  `battle_chrome::readout_records_inked`, which both hosts ink the figures from
  every frame.
- **Restores** count up from the figure shown before them. The applier's seed is an
  assignment of `-delta` to `+0x10` with `+0x172` untouched, and `+0x172` is
  seeded at battle load, so the ramp climbs from the pre-restore figure: a
  retail capture of a Healing Leaf on Gala at `300` reads `350`, `388`,
  `416`, `437`, `453`, `465`, `474`, `481` .. `500`. The port's readout is an
  `Option` armed by the first hit, so `BattleActor::assign_hp_bar` arms an
  unarmed one at live HP less the restore before seeding it.
- **Timing.** The tier is chosen from the value the frame opens on. The frame driver stores it before the
  actor walk's ramp step moves `+0x172`, so a heal's digits count up a frame in the old
  tier: the `0x83` film's retail frame shows `138 / 221` in the caution tier, the first
  step up from `110` (`BattleHud::latch_gauge_tiers`).
- **The `/` separator** does not change colour. Retail draws it off the system-UI
  sheet through its fixed sub-palette 5 (CLUT `(80, 511)`, colour word
  `0x808080`) whatever the numerals either side read; the numerals' tier is
  a CLUT switch to `(16 * (tier + 6), 510)`. Pinned off the display lists of
  unpatched retail states with tinted readouts, on every tier: the dead
  tier's `(128, 510)` and the danger tier's `(240, 510)` beside each other in
  `cort_mystic_circle_mid_cast`, the caution tier's `(192, 510)` in the
  `super_queue_replace_*` captures, `(144, 510)` in `zora_glare_petrify_post`,
  and danger digits on the `arts_bar_*` captures. Every separator `SPRT` in
  them reads `(80, 511)` at `0x808080`.
- **Bar fills** follow the gauge rule (`engine-battle-vm::battle_gauge::gauge_colors`,
  port of `FUN_80046A20`): death greys the whole track, an active status forces
  both fills to the override colour, otherwise each bar bands independently on
  its floored half / quarter thresholds. Only the diagnostic rows draw bars.

`gauge_fill_color` maps a tier index to RGB. Retail resolves a tier by
selecting a whole font CLUT - palette byte `tier + 6`, at VRAM
`(16 * (tier + 6), 510)` - and the port's colours are that CLUT's entry 15,
read out of a retail battle frame's VRAM.

## Diagnostic rows

With `LEGAIA_DIAG_HUD` set to anything but `0` / empty the port adds rows that retail does not draw: monster rows with HP numerals and thin
gauge bars, the K.O. tag, the per-slot LV / AP tail, and the "ENCOUNTER!" transition banner. They are off by default on both hosts. The toggle is read from the
environment, and on wasm the variable never exists.
