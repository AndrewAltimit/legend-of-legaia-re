# Battle action: the inner dispatch

Part of [the battle action state machine](../battle-action.md): the per-category arms, the camera-angle variant and which half of a cast the state machine owns.

The category byte `actor[+0x1DE]` decides which band of states an action runs. State `0x0C` reads it once and seeds `ctx[7]` from it. The actor pointer is `(&DAT_801C9370)[ctx[+0x13]]`, the active battle actor.

| `actor[+0x1DE]` | Action category | Initial `ctx[7]` | Notes |
|---|---|---|---|
| `0` | **Martial Arts (Tactical Arts)** | `0x50` (skip - UI inputs handle the chain) | Sets `ctx[+0x6D0/+0x6D1] = (0, 8)` (UI cursor anchor), `ctx[+0xD] = 0`. The tactical-arts directional input is run by a separate flow before this state machine; by the time `ctx[7]` reaches `0x0C`, the chain is recorded and the action is "done" for this driver. |
| `1` | **Item** | `0x3C` (default), overridden to `0x28` for item id `0x98` / `0x99` | The override is `(actor[+0x1DF] + 0x68) & 0xFF < 2` and is **not** RNG-conditional - the arm's `rand()` draw feeds `ctx[+0xD]`, not the branch. See [the Item arm's summon override](#the-item-arms-summon-override). |
| `2` | **Magic** | `0x28` (default), overridden to `0x3C` for a low-class, low-id record | The arm stores `0x28` first and overrides only when **both** class byte `< 0x14` **and** spell id `< 0x65` hold - see [the class-byte discriminator](#the-magic-arms-class-byte-discriminator). |
| `3` | **Attack** | `0x14` | Sets `ctx[+0x6DA/+0x6DB] = (0, 2)` (combo timer). For party_id < 3, sets `actor[+0x20] = +0x1DE` and fires `FUN_801D8DE8(7, 0)` + `actor[+0x18] = 7` (UI weapon-slash element). |
| `4` | **Spirit (Originals)** | `0x46` | Sets `_DAT_80076D7E = actor[+0x154] - 6` (or `((actor[+0x156] * 7) / 5) + 8` capped at 0x120 if `actor[+0x1F9] != 0`). Fires `FUN_801D8DE8(0xF, 0)` + `0x52` (damage popup), bumps `actor[+0x19]++`. |
| `5` | **Run / Defend** | `0x64` (party) or `0x68` (monster) | Party run: rotates screen `_DAT_8007B792 += DAT_1F800393 * -2`, fires `FUN_801D5854(0, 9)` (case 9, the group framing - a camera program that stores to no actor field, `0x801D6EF4..0x801D7134`). Monster run hits the capture path at `0x68`. Either path clears `_DAT_801F69D0` (`0x801E2E08`) - the turns-begun counter the seed arm increments at `0x801E2C38`, not a counter-attack flag. |

## The Magic arm's class-byte discriminator

A Magic action normally takes the cast band `0x28`; a low-id spell whose record class is below `0x14` takes the item-style band `0x3C` instead. The category-`2` arm (`0x801E2EB0..0x801E2F08`) writes `ctx[7] = 0x28` first, then reads the spell's class byte off the static table (`DAT_800754C8 + actor[+0x1DF]*0xC`, `+0`) and overrides the store only when two tests both pass:

```text
801e2ebc  sb    v0,0x7(v1)         ; ctx[7] = 0x28   (the default store)
801e2ee4  lbu   v0,0x0(v0)         ; class = DAT_800754C8[id].+0
801e2eec  sltiu v0,v0,0x14         ; class < 0x14 ?
801e2ef0  beq   v0,zero,801e2f24   ;   no  -> keep 0x28
801e2ef4  sltiu v0,a0,0x65         ; id < 0x65 ?
801e2ef8  beq   v0,zero,801e2f24   ;   no  -> keep 0x28
801e2efc  li    v0,0x3c
801e2f08  sb    v0,0x7(v1)         ; both  -> ctx[7] = 0x3C
```

The override is `class < 0x14 && id < 0x65`, and `LAB_801E2F24` is the fall-through that keeps `0x28`, the same label the Attack arm uses. Reading the two `beq`-to-zero senses the other way round gives the opposite routing (`class > 0x13` or `id > 100` to `0x3C`), which is wrong.

The player Seru block `0x81..=0x8b` fails the `id < 0x65` test, so player summon magic always takes `0x28`. The low elemental tiers `0x00..=0x24` are the ids that can take `0x3C`. The cast is charged either way, because `0x3C` runs the same ability-bit MP fold for a non-Item category. The test selects only the animation and timing band.

**Port.** `magic_seed_band` in `legaia_engine_battle_vm::battle_action::dispatch`,
over `BattleActionHost::spell_class_byte`. A host with no spell table reports
`None` and keeps `0x28`, as retail does when it does not override the value.

## The Item arm's summon override

Two items summon a creature and enter the cast band already staged as a summon. The category-`1` arm (`0x801E2E30..0x801E2EAC`) makes a default store and then a single override:

```text
801e2e3c  jal   0x80056798        ; rand()
801e2e40  sb    v0,0x7(v1)        ; ctx[7] = 0x3C   (delay slot: the default)
801e2e60  sb    v0,0xd(v1)        ; ctx[+0xD] = (rand % 2) * 2
801e2e6c  addiu v0,v0,0x68        ; item id + 0x68
801e2e74  sltiu v0,v0,0x2         ; ... < 2  ->  id == 0x98 or 0x99
801e2e78  beq   v0,zero,801e3028  ;   no  -> keep 0x3C
801e2e88  sb    v0,0x7(v1)        ;   yes -> ctx[7] = 0x28
801e2ea0  sb    v1,0x1e0(s3)      ;          actor[+0x1E0] = 9 (summon sub-route)
801e2eac  sb    v0,0x1df(s3)      ;          actor[+0x1DF] = id - 2
```

Items `0x98` / `0x99` are the two summoning items. State `0x29`'s sub-route test sends them to `0x32`, and the arm also stores `ctx[+0xD] = 0` (`sb zero,0xd(v0)` at `0x801E2E94`). The `rand()` draw is unconditional and its result reaches `ctx[+0xD]` only; the branch tests the item id.

**Port.** `item_seed_band` in `legaia_engine_battle_vm::battle_action::dispatch`,
including the draw and both stores.

## `ctx[+0xD]` - the per-action camera-angle variant

The byte `ctx[+0xD]` makes two runs of the same action frame from different sides, at two heights. It is two independent bits. Bit `0` (variants `1` and `3`) adds `0x800`, a half-turn, to the staged yaw. Bit `1` (variants `2` and `3`) raises the staged pitch by `0x80` and lowers the staged `sp+0x1A` by `0x100`.

Three sites read it as a four-way switch (`0x801D6510`, `0x801D6698`, `0x801D689C`), all inside the battle camera `FUN_801D5854`, whose prologue is the only one in `0x801D5854..0x801D6A00`. They reach the same values by different code. `0x801D6510` falls out of the `== 3` arm into the `== 2` arm and stores `0x1A` as the literal `0x400` (its seed was `0x500`). `0x801D6698` does the same. `0x801D689C` gives variant `3` its own arm and subtracts `0x100`.

`sp+0x1A` is the middle component of the translation vector, not a roll angle. It is the second halfword of the `a1 = sp + 0x18` triple that `FUN_801D7130` takes alongside `a0 = sp + 0x10` (pitch / yaw) and `a2 = sp + 0x20` (the negated focus position), and its neighbour `sp+0x1C` carries the depth `ctx[+0x6D0]`.

### Writers of the variant

`ActionSeed` rolls it `rand() % 4` before the category dispatch
(`jal 0x80056798` / `sb v0,0xd(a0)` at `0x801E2D04..0x801E2D30`), and each
category arm then narrows it:

| category arm | store | site |
|---|---|---|
| `0` Tactical Arts | `0` | `0x801E2E1C` |
| `1` Item | `(rand % 2) * 2`, then `0` on the summon route | `0x801E2E60` / `0x801E2E94` |
| `2` Magic | `0`, ahead of both of its routes | `0x801E2EC8` |
| `4` Spirit | `(rand % 2) * 2` | `0x801E3024` |

Attack (`3`) and Run (`5`) make no store of their own, so they keep the seed roll. (The arm addresses come from the seed's own category jump table at `0x801CF144`, six words indexed by `+0x1DE`, guard `sltiu v0,v1,0x6` at `0x801E2D68`.)

The seed's own framing reads the roll, before the category arm changes it. The `FUN_801D5854(ctx[+0x13], 6)` call at `0x801E2D50` sits between the roll's store (`0x801E2D30`) and the category dispatch (`0x801E2D88`). A Magic action's seed pass therefore frames on `rand() % 4`, and only the `0x28` pass after it frames on the `0` the Magic arm stores. Port: `BattleActionCtx::seed_camera_variant`, which `battle_action_framing` reads while the camera frames the seed pass.

`dohaty_nova_v2_pre_scythe_wind`'s recording shows this. The seed pass starts the tween toward yaw `2048`, which is `ctx[+0x6DA]` (`0x800`) less Nova's unturned facing `0x800` plus the half turn of an odd roll. The `0x28` pass then starts it toward `3980`, on style `0` and the turned facing.

Two later bands change the byte again:

- State `0x14` masks it to bit 0 on its in-range shortcut into the strike loop (`lbu` / `andi 1` / `sb` at `0x801E321C..0x801E322C`). The outer `switch`'s entry for `0x14` is `0x801E305C`, so that block is `0x14`'s own body. Of the dispatcher's three `ctx[7] = 0x1E` stores it is the only one that carries the write; the `0x18` and `0x19` stores at `0x801E3550` / `0x801E35AC` do not.
- The capture band's `0x70` sets it to `1` (`0x801E50CC`).

**Port.** `BattleActionCtx::camera_variant` carries every writer above: the seed roll, the Item arm's draw and its two stores, the Tactical-Arts / Magic zeroes, the Spirit arm's draw at `0x801E2FFC` (`battle_action::dispatch`'s `spirit_seed_band`), state `0x14`'s bit-0 mask at `0x801E3224` (`attack_face`'s in-range arm) and the capture band's `= 1` at `0x801E50CC` (`magic_capture_phase2`). The consumer is `legaia_engine_battle_vm::battle_cam_script`, where `action_framing`, `recover_framing` and `action_end_framing` each carry the two-bit fork of their own site. Both hosts feed it the live byte, so the four variants produce four framings.

### Reset from a clip commit

`FUN_8004E13C` zeroes the byte from a clip commit (`sb zero,0xd(v1)` at `0x8004E2B4`). The commit `FUN_8004AD80` passes it the new entry's `+0x87` byte when that is non-zero (`0x8004BE18..0x8004BE2C`). Its value-2 arm (byte `2`, the previous `ctx[+0x243]` not `2`, a party seat in `ctx[+0x13]`) also seeds the yaw counter `ctx[+0x6DA] = (rand() % 2) * 0x800 + 0x280`.

The reset is not tied to a state change: `player_steal_skeleton_pre` reads style `2` and the Attack base `0x218` eight frames into the strike loop `0x1E`. The engine runs it at its commit (`World`'s staged-anim commit, over the clip's `entry_solo_flag`), writing the live byte and passing the coin to the camera (`BattleCamera::observe_swing_reseed`).

## Magic in the port

<a id="magic-in-the-port-which-half-of-the-cast-the-sm-owns"></a>

In retail the state machine paces a cast but does not decide its outcome. States `0x28`–`0x2E` contain no damage application; the only `jal func_0x800402F4` (the applicator) in `FUN_801E295C` is at `0x801E4134`, in the attack band. The magic band faces the caster, starts the `0x14`-frame pre-cast timer, raises the (monster-only) `0x4C` spell-name label, debits MP and drives the animation chain.

The outcome comes from the per-spell streamed module, whose anim stream `FUN_801DBF9C` (`0x801E45E4`, state `0x29`) stages and which `FUN_8003EC70` pages in. For a Seru id that is the per-summon stager the summon band ticks. On the capture side it is the effect-class dispatcher `func_0x801F2160`.

The port routes every cast through the band. The Magic submenu's confirm and the monster AI's pick both start the SM (`World::arm_player_cast` / `arm_monster_cast`: category `2`, the spell id at `params[0]`, the target byte, a monster's cast clip at `params[1]`) and store the resolved targets in `World::casting.pending_cast`. The band charges the ability-bit-folded MP at `MagicCastBegin`. The outcome then folds once, through `cast_spell_on_slots_prepaid` (no second debit), at the point where retail applies it:

| Cast | When it folds |
|---|---|
| Seru cast | In the engine's stager at its strike ([below](#the-engines-summon-stager)) |
| Monster cast whose clip seeds a homing flight | From that flight ([below](#a-monsters-cast-lands-from-its-homing-flight)) |
| Any other cast | On the frame the SM leaves `0x29` for the anim chain (`World::settle_cast_band`) |
| A cast that leaves the bands another way (the capture branch, a dead caster) | At the band's end, so no turn spends MP without an outcome |

An escape spell that folds this way ends the encounter from the live loop on the same frame, as the item path's fold does.

### Monster casts and homing flight

<a id="a-monsters-cast-lands-from-its-homing-flight"></a>

A monster's non-capture cast deals its damage when its effect reaches the victim. Retail's one damage site for such a cast is the effect-child hit arm of the per-frame cast tick `FUN_801E09F8` (`0x801E1844..0x801E1A68`). It plays the move's sound cue (`record[+0x0D]` through `FUN_8004FCC8`), makes the roll (`jal 0x801DD0AC` at `0x801E188C`), pushes the number ring, stores the clamped HP and the victim's reaction clip, then zeroes the slot's phase and child bytes.

The arm is reached per slot, on the pass a slot in phase `3` finds its counter `ctx[+0x6C6 + i*2]` run out (`beq v0,zero,0x801e1844` at `0x801E17A0`). The slots are the four that the cast clip's effect-script terminator seeds ([the per-action effect script](effect-script.md)). The time of the hit therefore depends on the clip's terminator record, its streak, its flight and its landing counter.

`battle_gimard_tail_fire_b` shows the result for Tail Fire. Its record has no streak and no landing counter (`+0x04 = +0x06 = 0`), and its launch point `(181, -300, -674)` is already inside the arrival radius of its victim. The state is `0x2B`, slot `0` is freed on the victim's old position, and the number ring's timer is at `352`: 22 vsyncs after the hit, 24 after the clip's commit.

The port folds at the same point. `World::settle_cast_band` leaves a monster's cast pending at the `0x29` exit when its staged clip carries a terminator and the move-power table resolves the move (`PendingCast::on_flight`). `HomingSlots::step` reports the child of every slot it frees after a landing (`HomingSlots::hits`), and `World::tick_homing_slots` folds the cast onto that one victim (`World::fold_pending_cast_target`). A target the flight never reached is folded at the band's end with the rest.

The census reads the same slots (`World::homing_child_slots`), so the recovery state `0x2D` holds while a child is still in flight, as retail's `ctx[+0x24D]` gate does. Disc-gated oracle: `monster_special_anim_sweep_disc::tail_fire_lands_from_its_homing_flight`.

A record whose lists hold `0xFF` bytes draws one streak ribbon for each such byte on every pass, from the flight list while the slot flies and from the landing list while its counter runs. A slot that lands draws both on that pass. Thunder Burst has four in each list, so a pass on which two slots land beside one that is already down draws twenty (`RIBBON_CALLS` bounds the port's ring at the four slots' `32`).

The hit arm also turns its victim to face the caster. Unless the victim is Stoned (`+0x16E & 4`, `0x801E19FC..0x801E1A08`), it ORs `1` into `+0x1DC` and stores `FUN_80019B28(victim[+0x38], victim[+0x34], caster[+0x38], caster[+0x34])` to the victim's `+0x46` (`0x801E1A10..0x801E1A54`), the caster being `ctx[+0x13]` (`0x801E1850`). The bearing uses both live pairs, where the melee strike's turn reads the defender's body pair. Both Tail Fire captures hold Vahn at `4068`, turned toward Gimard. The port turns the victim after its fold (`World::fold_pending_cast_target`).

### Monster casts and the spell catalog

<a id="the-monsters-cast-is-only-as-real-as-the-catalog"></a>

The engine resolves a monster's cast through a spell catalog, where retail reads the spell table directly. `pick_monster_action` rolls the record's `+0x21..=+0x23` magic ids (retail's generic core of `FUN_801E9FD4`). `take_monster_turn` keeps the pick only when `World::tables.spell_catalog` resolves the id at an affordable cost; otherwise the turn becomes a physical strike with no message.

Every retail cast reads its record by id off the SCUS table (`DAT_800754C8`; state `0x28` takes the `+3` MP byte at `0x801E4500`, capture route included). A record without a name casts like a named one, because the name only feeds the label. The boot catalog (`retail_magic::seru_magic_catalog_from_scus`) therefore contains that table and nothing more: the player Seru band, and every non-capture record outside it, named or not, under the disc's name and cost. For example, Gimard's `+0x21` is `0x27` = Tail Fire, 16 MP, one enemy, and Koru's `+0x21` is the unnamed class-1 `0x10`.

Capture-class records stay out of the catalog; `World::monster_cast_def` builds them off the disc for the module route. `SpellCatalog::vanilla` is a disc-free test fixture and no boot catalog carries it, since its fabricated ids collide with real monster ids (`0x26` Thunderbolt, `0x40` Curse, `0xA2..=0xA5` Koru's phase casts). A capture roll still downs only a monster seat (`World::resolve_capture`). The magnitude and impact status of the fold are the move-power record's (`World::enemy_move_power`, installed at scene entry). Disc-gated oracle: `spell_model_single_source_disc::the_boot_catalog_resolves_every_monster_special_the_archive_casts`.

### Party cast trigger `FUN_801DBF9C`

<a id="the-party-cast-trigger-fun_801dbf9c"></a>

The trigger only prepares the cast's animation parameters; the outcome is produced elsewhere. Its disassembly (`overlay_battle_action_801dbf9c.txt`) has two arms:

- `spell_id >= 0x25` (`sltiu v0,a1,0x25; beq v0,zero,0x801dc064`), every
  player Seru id: `actor[+0x1E0] = 9` (the summon sub-route `0x29` tests),
  `+0x1E1 = 0x12`, `+0x1E2 = 0xFF` (`0x801DC064..0x801DC09C`). Retail therefore
  treats every player cast, healing included, as a summon.
- `spell_id < 0x25`: the byte at `0x801F4E64 + id - 1` indexes an 8-byte
  anim-pair list at `0x801F4EDC`, copied pairwise into `+0x1E0..` until its
  `0xFF` terminator (`0x801DBFAC..0x801DC060`). The engine parses that table
  (`legaia_game_tables::spell_anim_pairs`, held on `World::battle.spell_anim_pairs`)
  and its `spell_anim_trigger` copies the pairs into the stream the same way.
  Without a disc read the list is empty and the cast folds at once.

`FUN_801DC0A0`'s second argument is the byte this trigger staged (`0x12` for a summon, the monster's own byte otherwise). The summon band keeps calling it with `0x12` while the caster's `+0x1D9` stays `9` (capture `gimard_summon_start`). It is the cast-effect driver and does not stage the clip; the state machine's own `+0x1DA` store at `0x29` / `0x2A` does that.

### Summon stager in the port

<a id="the-engines-summon-stager"></a>

In retail, `FUN_801F1ED4` dispatches into the streamed per-summon stager (extraction PROT `903..=934` at slot B), overlay code the engine cannot run. The engine's `World::summon_stager_tick` (`world/battle/cast_band/summon_stager.rs`) takes its place with its own choreography, and reports busy where retail reads the stager's return. The choreography is capture-pinned on the player Gimard cast (`gimard_summon_start` / `_visible` / `_burning_attack`, RAM of the PCSX-Redux states):

| State / phase | Caster (slot 0) | Summon seat (slot 7) | Everyone else |
|---|---|---|---|
| `0x33` | clip `9`, `+0x1F5 = 0` | empty | drawn |
| `0x36`, `ctx[+0x279] = 6` | hidden (`+0x21C = 0xFF`, prim word `0`) | `x=185, z=-2272` (the caster sits at `82, -542`), facing `0xFD9` = the caster's, idle clip, `+0x21D = 2` | party + living monsters hidden |
| `0x36`, `ctx[+0x279] = 11` | hidden | `x=143, z=-1606`, clip `1` (the walk), `+0x21D = 4` | hidden; the flame parts live, the victim still at full HP (`+0x10 = 0`) |

In retail the creature appears about `1730` units behind the party, facing the enemy, and walks in toward the target while its effect parts play. The walk arm holds on the range poll `FUN_8004E2F0(7, victim)` (`bne v0,zero` at `0x801F7418`) and lands the hit on the pass the poll reads `0`, so the outcome lands when the creature reaches the victim. The phase-11 capture is the walk in flight, not its end.

The engine stager requests the creature's spawn at that point (`pending_summon_spawn`; the hosts place it and return the seat through `World::seat_summon_actor`, and a headless session places it unrendered). It idles the creature, stages clip `1` and walks it toward the victim until the same range metric reads in range (`World::creature_range_metric`, the creature's live pair against the victim's seat). It then folds the outcome, waits briefly and despawns the creature. A module with no directed walk arm keeps a fixed goal `1064` behind the caster.

Some parts are the engine's own. The walk speed and the frame counts are not retail's; the counts are chosen to land the strike inside the band's `0x78`-frame sustain. The per-summon effect parts (the `0x180C` move-VM records) are not staged. The two flashes use `World::presentation.fade` (`FadeState`, which honours the templates' start delay and `-1` hold), and both hosts composite it through `fade_prim`. The band's hide is honoured by both hosts' draw gates (`World::battle_body_hidden`: `+0x21C = 0xFF` over a zero `+0x04`).

### HUD during a player summon

A player summon shows no spell-name label, consistent with the `0x4C` block being monster-only at `0x28`. The party readout is hidden with the party, and the target plaque at the bottom right (`Vera Lv3 A` in `aluru`, `Gilium Lv3 A` in `nighto`) stays up through the band. The captures show:

- `0x33` / `0x34` (`theeder` / `gizam` / `nighto` / `aluru` `_summon_mid_cast`): the acting-actor plaque, the caster close-up or the full white of the flash, and no readout;
- `0x35`, stager phase 2 (`gola_gola`), every seat hidden: the plaque over white;
- `0x35`, stager phase 3 (`vera`): the stager's un-hidden caster (`+0x21C = 0`, prim word live, the other seats still `0xFF`) with the pill readout back under it.
