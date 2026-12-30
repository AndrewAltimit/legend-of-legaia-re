# Cast-sequence oracle: item, Spirit and harvested-state films

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): films of items and Spirit turns,
and films of a monster's cast from any battle state.

## Item and Spirit films

```bash
scripts/ci/cast-sequence.py --item 0x7A --target 8 --party-hp 900 --caster 1 \
    --state battle_jou_party_vahn_power_punch_open
scripts/ci/cast-sequence.py --spirit --state party_basic_attack_vs_gobu_gobu --caster 0 --target 0
```

The set is [`film-sets/item.txt`](../../../scripts/ci/film-sets/item.txt). An item runs the band
`0x3C..0x40`, a Spirit turn `0x46..0x48`, and a flute (`0x98`, `0x99`) the summon band with its
own module. Set these before a run:

- **Target.** `--target` is retail's numbering. An item aimed at an empty party seat films the
  band with nobody in it. A Phoenix needs a fallen member: `battle_jou_puera_v3_strike` has Noa
  and Gala down.
- **Party HP.** A healing item needs a wounded party. `--party-hp` lowers the HP so that the
  readout has something to count up.
- **Random words.** A flute's sparks are drawn from `rand()`, so the Spikefish's anger marks and
  rays can land in different places on each side. On the jou state arm 8 scores low while camera,
  creature and cues all match, and scores near `1.0` under `--rand-track`.

The harness sets two values that the replay cannot derive, both in
`LEGAIA_DIAG_INFLIGHT_CATEGORY`:

- the party's live AGL `+0x154`, from the state. A Spirit turn in the round before leaves `288`
  over a base of `280`, and the AP bar's size depends on it.
- the camera variant that the action seed rolled, read off the recording's settled caster shot.

## Run films

`--run` films a run: the probe writes category `5` for the caster and the engine takes the same
command. A party run begins on `0x64`, a monster's (with `--monster-pick`) on `0x68`. The escape
roll is retail's own, so the state decides whether the film shows a refusal or an escape.

A party run is framed by its action seed `0x0C`, a pass ahead of the film's first frame. The
harness sets the camera pose, the step track and the random words on that pass.

Give the film a RAM image of its cast begin (`--cast-ram`, a second recording with
`LEGAIA_RAM_AT=0`). The backdrop angle and the tint blends still draining are read from it.

## A monster cast from any battle state

### Monster pick

A monster's turn runs its AI pick `FUN_801E9FD4` inside `FUN_801DABA4` (`jal 0x801E9FD4` at
`0x801DAF48`, `a0 = ctx[+0x274] - 3`) and calls `FUN_801DB124` straight after (`0x801DAF50`), in
the same pass as the category read. A vsync hook therefore cannot run between the pick and its
use. With `--monster-pick` the probe sets a breakpoint on `0x801DAF50`, where the seat is
`ctx[+0x274]` and the queue that the pick has just written is final and unread. It writes
`+0x1DE = 2`, `+0x1DF = spell` and `+0x1DD = target`, and refills the seat's MP. The first two
stores are the ones the AI's own cast arms make (`0x801EB7C0..0x801EB81C`). The rest of the turn
is retail's.

`--save-inject` then saves the state one vsync later, with the cast queued as the only
change, for the save library. These states are labelled `<fight>_pre_<spell>` in
`scripts/scenarios.toml` and replay on the fast core with a plain `--caster`:

| State | Cast |
|---|---|
| `koru_pre_blade_breath` / `koru_pre_thunder_needle` / `koru_pre_gigaton_press` | Koru's `0xA2` / `0xA3` / `0xA4` (PROT 0962), on `koru_strip_forced`'s synthetic formation |
| `gaza2_card_pre_neo_star_slash` | the Sim-Seru Gaza's `0xA6` (PROT 0960), party-wide target |
| `cort_evolved_card_pre_doomsday` | the evolved Cort's `0xB6` (PROT 0965), party-wide target |
| `gaza2_pre_neo_star_slash` / `cort_evolved_pre_doomsday` | the same two casts; patched resident executable |

The probe chooses the action in these states, so a capture from one shows the cast and says
nothing about when the monster would have chosen it. A `<scene>_<monster>_pre_<spell>` state from
the [harvest route](../capture-coverage.md#filling-the-worklist) is saved at the action's `0x0A`,
ahead of a pick that the AI makes itself.

### Caster and target

Pass the seat that the fight gave the caster (the formation row's order, which `--filter`'s report
prints as `seat=`). The probe writes the target that the cast began on to `done.txt`
(`cast_target`), and the engine child aims a single-target cast there (`,t<slot>` on
`LEGAIA_BATTLE_MONSTER_CAST`). The victim's voice cue and every victim shot follow it.

The slot is the engine's, so a monster target is renumbered as the caster is,
`party_count + seat - 3`. This applies to a self-cast such as Koru's Ultra Charge, whose pick
stores `+0x1DD = 3`. In a one-member party the retail number names no engine actor, and the cast
would fall back to the spell's own class (retail ghosts Vahn in front of Koru and shows Koru's
plate alone).

A party cast's inject is at the same `0x0A`, ahead of the turn picker, so a `--target` naming a
monster that died before the turn is redirected on both sides. The picker calls `FUN_801DB124` at
`0x801DAF14`, whose Magic arm rolls again until it finds a living seat
(`rand() % monster_count + 3`). The engine's film seed runs the same kernel
(`World::dispatch_inflight_seed`, gated on `seed_mp_unpaid` so that the seed of a mid-cast still
keeps its byte). Barra on `battle_tower_swordie_strike` is an example (`--target 3`, seat 3 dead
from the strike): retail's `cast_target` is `4`, and the cues are seat 4's death clip (`0x2DB`,
three `0x14`, `0x0D` over arms `0xE` and `0xF`).

The cast queue that `--cast-queue` writes is the monster's own: `clip, shot, 0xFF`, then the clip
again in the eighth byte. The clip is the entry index of the cast in that monster's record, so the
same spell needs other bytes from another monster. The shot is the byte at `0x801F66D8 + id - 0x25`
of PROT 0898. A state saved in the middle of a cast can hold a shot byte that the cast has already
rewritten, so take the shot from the table. With a wrong clip the state machine parks on `0x2A`.

A cast some turns after the state needs a RAM image of its begin (`LEGAIA_RAM_AT=0`). The HP, the
targets and the ailments of every seat have moved by then, and the engine's child reads them from
the image.

A cast that waits for the pad needs `LEGAIA_PARK` set longer than its wait. Fatal Decision's arm 6
waits about `1200` vsyncs on an undecided party victim, and the default bound treats that as a
stalled run.

### States from patched discs

A saved state keeps the executable that its source state held. The first Gaza 2 and evolved-Cort
states were made on patched discs (`battle_gaza2_prompt`, `cort_evolved_battle_first_menu`), so
the two casts saved from them carry the same `resident_patch`. The driver refuses a
`resident_patch` state unless given `--allow-patched`.

The `*_card_*` states replace them with retail ones. Each starts from a cold boot of a staged
image and a memory-card CONTINUE (`playthrough-ladder-pro00-14` block 11 for Sol Tower,
`playthrough-endgame-7saves` block 6 for Bio Castle). The player is placed beside the fight's
walk-on band and walked onto it, and the fight starts through its own scripted entry (`korb3`
P2[2]'s `3E FF 0F`, `jouine`'s arrival record). `gaza2_card_first_menu` and
`cort_evolved_card_first_menu` are saved at the first command input. The evolved Cort's arrival
holds the flow on `0x0C` for about 3200 vsyncs
([battle-command-flow.md](../../subsystems/battle-command-flow.md#flow-0x0c-is-the-boss-stage-modules-baton)),
so a probe run from the fight's opening needs a longer `LEGAIA_PRESS_UNTIL`.

<a id="what-a-harvested-state-needs-passed"></a>

### Options for a harvested state

A `<scene>_<monster>_pre_<spell>` state replays the AI's pick, but the cast begins on the probe's
`--target` store into `+0x1DD`, whatever seat the pick chose (`cast_target` in `done.txt` follows
it).

- **Target.** Pass the seat that the corpus's `*_mid_cast` state of the same cast holds, and
  `--target 8` for a group spell. The [spell table](../../formats/spell-table.md#target-shape-2)
  reads `0x64` for all opponents and `0x44` for one. A `--target 0` on Multi Cutter records retail
  hitting Vahn alone against the engine's sweep; a `--target 8` on Astral Wave (`0x44`) records
  retail sweeping the party against the engine's single hit.
- **Guard stance.** The harvester plays Spirit, so a state saved in those rounds holds every party
  seat at `+0x1DE == 4`. Both per-move wrappers double the defender roll on it and the finisher
  halves the hit, so without the stance the engine takes about twice retail's damage (the Rogue
  casts' `751` on Vahn). The driver sets the stance on the probe's `guard=` seats. For an older
  recording it reads the state's stance with `pcsxr-state`, which its build step builds, and it
  warns if the state cannot be read. `--guard` overrides it. A `--monster-pick` run several rounds
  on from a `*_strike` state has tapped Attack since, so its `guard=` gives the stance at the
  cast, and a recording without the field sets no seat.
- **Run length.** A monster-pick run from a `*_strike` state needs `LEGAIA_PRESS_UNTIL=7000` and
  `--frames 12000`, because the default window ends at the next round's command input. Some still
  inject nothing in that span (`inject=-1`). For those, record the cast from its own moment with
  `--physical --retail-only` from the corpus's `*_mid_cast` state, then run the engine side with
  `--spell .. --engine-only`, which pairs by arm.

A `--physical` recording continues past the cast into the next action, and its `done.txt` names
that action's caster and target, which the engine half then reads. Before scoring, set the
recording's `caster=` and `cast_target=` to the state's own seat and cut its `sfx.csv` and
`meta.csv` at the cast's Done band. Otherwise the engine dispatches another cast.

<a id="the-target-has-to-be-the-engines"></a>

### Target of the cast

The engine half dispatches the monster's cast with the target class its spell table gives
(`World::pick_monster_action`): a party-wide spell aims at `+0x1DD = 8`. The battle HUD keys on
that byte: a party-wide action keeps the three party panels up through the cast
([battle-hud.md](../../subsystems/battle-hud.md)), a single target shows one plate. Inject the
target that the monster's own pick would write. A capture injected with `--target 0` for a
party-wide spell records retail's one-plate HUD against the engine's three panels in every frame
(Neo Star Slash, Doomsday).
