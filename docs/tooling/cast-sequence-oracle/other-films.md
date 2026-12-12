# Cast-sequence oracle: item, Spirit and harvested-state films

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): item and Spirit films and a monster cast from any battle state.

## Item and Spirit films

```bash
scripts/ci/cast-sequence.py --item 0x7A --target 8 --party-hp 900 --caster 1 \
    --state battle_jou_party_vahn_power_punch_open
scripts/ci/cast-sequence.py --spirit --state party_basic_attack_vs_gobu_gobu --caster 0 --target 0
```

The set is [`film-sets/item.txt`](../../../scripts/ci/film-sets/item.txt). An item runs the band
`0x3C..0x40`, a Spirit turn `0x46..0x48`, and a flute (`0x98`, `0x99`) the summon band with
its own module. Three traps:

- **The target must be seated.** `--target` is retail's numbering; an item aimed
  at an empty party seat films the band with nobody in it. A Phoenix wants a fallen one:
  `battle_jou_puera_v3_strike` holds Noa and Gala down.
- **A healing item needs a wound.** `--party-hp` cuts the party so the readout has
  something to count up.
- **A flute's sparks are drawn from `rand()`.** The Spikefish's anger marks and rays can land
  elsewhere on each side: on the jou state arm 8 reads `.589` with camera, creature and
  cues all matching, and `.987` under `--rand-track`.

The harness seats two words the replay cannot know, both in `LEGAIA_DIAG_INFLIGHT_CATEGORY`:
the party's live AGL `+0x154` from the state (a Spirit turn the round before leaves `288` over a
base of `280`, and the AP bar is sized on it) and the camera variant the action seed rolled,
read off the recording's settled caster shot.

## A monster cast from any battle state

A monster's turn runs its AI pick `FUN_801E9FD4` inside `FUN_801DABA4`
(`jal 0x801E9FD4` at `0x801DAF48`, `a0 = ctx[+0x274] - 3`) and calls
`FUN_801DB124` straight after (`0x801DAF50`), in the same pass as the
category read, so no vsync hook can get between the pick and its use. With
`--monster-pick` the probe arms a breakpoint on `0x801DAF50`: the seat is
`ctx[+0x274]`, and the queue the pick has just written is final and unread
there. It writes `+0x1DE = 2`, `+0x1DF = spell`, `+0x1DD = target` - the same
two stores the AI's own cast arms make (`0x801EB7C0..0x801EB81C`), plus the
target - and tops the seat's MP up. The rest of the turn is retail's.

`--save-inject` then keeps the state one vsync later, the cast queued and
nothing else changed, for the save library. The states saved this way are
labelled `<fight>_pre_<spell>` in `scripts/scenarios.toml` and replay on
the fast core with a plain `--caster`:

| State | Cast |
|---|---|
| `koru_pre_blade_breath` / `koru_pre_thunder_needle` / `koru_pre_gigaton_press` | Koru's `0xA2` / `0xA3` / `0xA4` (PROT 0962), on `koru_strip_forced`'s synthetic formation |
| `gaza2_card_pre_neo_star_slash` | the Sim-Seru Gaza's `0xA6` (PROT 0960), party-wide target |
| `cort_evolved_card_pre_doomsday` | the evolved Cort's `0xB6` (PROT 0965), party-wide target |
| `gaza2_pre_neo_star_slash` / `cort_evolved_pre_doomsday` | the same two casts; **patched resident executable** |

The action in each is the probe's, not the AI's: a capture is a statement
about the cast, not about when the monster would have chosen it. A
`<scene>_<monster>_pre_<spell>` state from the
[harvest route](../capture-coverage.md#filling-the-worklist) is the opposite: saved
at the action's `0x0A`, ahead of a pick the AI makes itself. Pass the seat the
fight gave the caster (the formation row's order, which `--filter`'s report names as
`seat=`). The probe writes the target the cast began on to `done.txt`
(`cast_target`), and the engine child lands a single-target cast there
(`,t<slot>` on `LEGAIA_BATTLE_MONSTER_CAST`): the victim's voice cue and every
victim shot follow it. The slot is the engine's, so a monster target (a self-cast:
Koru's Ultra Charge, whose pick stores `+0x1DD = 3`) is re-keyed as the caster is,
`party_count + seat - 3`. Left on the retail number it named no engine actor in
a one-member party, the cast fell back to the spell's own class, and the near-camera
ghost pass and the HUD read a party target: Vahn drew solid in front of Koru, with
his plate up, where retail ghosts him and shows Koru's alone.

A party cast's inject lands at the same `0x0A`, ahead of the turn picker, so a
`--target` naming a monster that died before the turn is redirected on both sides:
the picker calls `FUN_801DB124` at `0x801DAF14`, whose Magic arm re-rolls a living
seat (`rand() % monster_count + 3` until one lives), and the engine's film seed runs
the same kernel (`World::dispatch_inflight_seed`, gated on `seed_mp_unpaid` so a
mid-cast still's seed keeps its byte). Barra on `battle_tower_swordie_strike`
(`--target 3`, seat 3 dead from the strike) shows it: retail's `cast_target` is `4`,
and the cues are seat 4's death clip (`0x2DB`, three `0x14`, `0x0D` over arms `0xE`
and `0xF`). Left on the corpse, the engine's creature dropped nobody and the film read
cue `.286` and image `.789`; redirected, cue `1.000` and image `.860`. The full party in
frame has nothing to do with it: the same cast on `battle_kor_spoon_strike`, whose
target lives, always read `1.000`.

A cast with a pad-driven hold needs `LEGAIA_PARK` past it: Fatal Decision's arm 6
holds about `1200` vsyncs on an undecided party victim, which the default bound
reads as a park.

A saved state keeps the executable its source state held. The first Gaza 2
and evolved-Cort states were made on patched discs (`battle_gaza2_prompt`,
`cort_evolved_battle_first_menu`), so the two casts saved from them carry
the same `resident_patch`; the driver refuses a `resident_patch` state
unless given `--allow-patched`. The `*_card_*` states are their retail
replacements: a cold boot of a staged image, a memory-card CONTINUE
(`playthrough-ladder-pro00-14` block 11 for Sol Tower, `playthrough-endgame-7saves`
block 6 for Bio Castle), the player set beside each fight's walk-on band
and walked onto it, and the fight's own scripted entry (`korb3` P2[2]'s
`3E FF 0F`, `jouine`'s arrival record). `gaza2_card_first_menu` and
`cort_evolved_card_first_menu` stand at the first command input; the
evolved Cort's arrival holds the flow on `0x0C` for about 3200 vsyncs
([battle-command-flow.md](../../subsystems/battle-command-flow.md#flow-0x0c-is-the-boss-stage-modules-baton)),
so a probe run from the fight's opening needs `LEGAIA_PRESS_UNTIL` past it.

### What a harvested state needs passed

A `<scene>_<monster>_pre_<spell>` state replays the AI's pick, but the probe's
`--target` store into `+0x1DD` is the one the cast begins on (`cast_target` in
`done.txt` follows it, whatever seat the pick chose). So:

- Pass the seat the corpus's `*_mid_cast` state of the same cast holds, and for a
  group spell `--target 8`: the [spell table](../../formats/spell-table.md#target-shape-2)
  reads `0x64` for all opponents, `0x44` for one. A `--target 0` on Multi Cutter
  records retail hitting Vahn alone against the engine's sweep and reads `.533` for
  `.813`; a `--target 8` on Astral Wave (`0x44`) records retail sweeping the party
  against the engine's single hit.
- The harvester plays Spirit, so a state saved in those rounds holds every party seat
  at `+0x1DE == 4`. Both per-move wrappers double the defender roll on it and the
  finisher halves the hit, so an engine child standing the party out of the stance
  takes about twice retail's damage: the Rogue casts read `1591` against `751` on Vahn.
  The driver stands the probe's `guard=` seats (the state's stance for an older
  recording, read with `pcsxr-state`, which the driver's build step builds; it warns when
  the state cannot be read rather than standing no seat); `--guard` overrides it. A `--monster-pick` run several rounds on from a
  `*_strike` state has tapped Attack since: its `guard=` reads the stance at the cast,
  and a recording without the field stands no seat.
- A monster-pick run from a `*_strike` state wants `LEGAIA_PRESS_UNTIL=7000` and
  `--frames 12000`: the default window ends at the next round's command input. Some
  still inject nothing in that span (`inject=-1`). `--physical --retail-only` from the
  corpus's `*_mid_cast` state then records the cast from its instant, and
  `--spell .. --engine-only` runs the engine side, which pairs by arm.

A `--physical` recording runs on past the cast into the next action, and its `done.txt`
names that action's caster and target, which the engine half then reads. Patch the
recording's `caster=` and `cast_target=` to the state's own seat and cut its `sfx.csv` and
`meta.csv` at the cast's Done band before scoring, or the engine dispatches another cast.

### The target has to be the engine's

The engine half dispatches the monster's cast with the target class its
spell table gives (`World::pick_monster_action`): a party-wide spell aims
at `+0x1DD = 8`. The battle HUD keys on that byte: a party-wide action
keeps the three party panels up through the cast
([battle-hud.md](../../subsystems/battle-hud.md)), a single target shows one
plate. A capture injected with `--target 0` for a party-wide spell records
retail's one-plate HUD against the engine's three panels in every frame:
Neo Star Slash scores `0.566` that way and `0.789` with `--target 8`,
Doomsday `0.567` and `0.770`, with the same engine. Inject the target the
monster's own pick would write.
