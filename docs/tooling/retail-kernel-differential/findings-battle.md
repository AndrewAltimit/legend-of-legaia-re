# Kernel differential findings: battle rules

Part of [the retail kernel differential](../retail-kernel-differential.md): stats, rewards, the
round, hits, the action state machine, status, items in battle, the arts and the command menu.
Each entry states what retail's routine does and, where a run exposed one, the defect in the port.
The defects are fixed unless the entry says that the port differs on purpose. A name in
parentheses is the test under `crates/retail-exec/tests/`.

## Stats, level-ups and battle rewards

### Stat aggregator

`FUN_80042558` grants and revokes the spells that come with equipment, then rebuilds the record's
live stat window. The port had no grant or revoke scan, although a module heading listed them as
ported, so a Talisman's summon or a final-form Ra-Seru's summon never reached a spell list ([the
mechanism](../../reference/glitches/summons-and-jette.md)). It rebuilt only HP and MP, so an
accessory's percent boost did not show in the status screen's ATK.

### Battle seed

`FUN_80053CB8` clamps each stat before it adds the flat equipment bytes. The port clamped after.

### Level-up applier

`FUN_801E9504` draws eight `rand()` values a level to jitter the stats around the growth curve,
and caps the six battle stats on the way up. The port never enabled the jitter on any host, so
every level-up took the curve's exact mean, and it had no caps.

### Spoils

The spoils arm of `FUN_8004E568` pays EXP and gold for a seat that died and was not captured. A
Seru that the Ra-Seru absorbed pays nothing, and neither does a monster that ran; the port paid
for every seat in the formation.

- The level-ups draw `rand()` before the drop walk. The port drew them in the other order, so a
  level-up changed which item dropped.
- A Stoned member takes no EXP and is not counted in the split.
- A fallen member's Items Up counts, because the EXP loop has already raised that member to 1 HP
  when the scan runs.
- A level 99 member keeps earning EXP up to the record's cap.
- The Crimson Book's EXP Boost credits the member's share twice. The port had no such arm.

### Death arm and MP cost

The death arm of `FUN_8004AD80` and the MP-cost leaf `FUN_80035394` match. The death arm's table
test leaves out row `0xBF`, whose bytes are the neighbouring table's `[9, 0]`. Retail would add
item `0` there and the port refuses it; a second test confirms that no shipped monster reaches
such a row.

## Round and turn order

### Opening a round

The opening is the initiative seed `FUN_801DA780`, the formation setup `FUN_80051D84` and the
per-round status ticker `FUN_801E752C`. Four rules were missing from the port:

- A fallen actor still draws its initiative roll. Without the draw, every later roll shifts.
- Tetsu's spar and Cort's final form have a fixed turn order.
- The formation roll divides by a spread with no guard. When the two sides' levels are equal it
  divides by zero, and the CPU returns the raw draw as the spread. The port neither drew nor added
  it, so an evenly matched fight had no ambush and no pre-emptive strike.
- The status tick reads the status word. The port read its typed status list, so a poison from a
  cast never took HP. Poison also wore off on a timer that retail does not have, and Life Grail
  and Magic Grail restored nothing in battle.

### Monster flee roll

`FUN_801EC0DC` rolls a monster's escape. The port read the monster's INT from its record under the
scripted fight's profile even in a random encounter.

### Monster picker

`FUN_801E9FD4` walks a monster's cast entries and stores a category and a target. The differences:

- A walk that matches nothing leaves the seat without a physical target or a swing budget; the
  port drew both.
- A monster with a zero gauge and no base gauge still arms its swings.
- The interrupt arm of monsters `0x28..0x2A`, `0x7F` and `0x85` skips members who have already
  acted or are Stoned, and `0x29` has its own denominator.
- Monster `0xB6` stops casting after its five round cases.
- Tetsu's post-amble had no port.
- A pass that fails on its target keeps the cast it had stored. In the same way, a pass whose
  later cast entry fails its MP test keeps what an earlier entry of the walk stored (`0x801EA51C`
  runs before the `+0x1DE` store at `0x801EA528`). The port dropped it, so the retry's empty walk
  left the seat without the cast that retail plays.
- Monsters `0x97` / `0x98` under a `0x380` status clear a stored cast to `0` and keep the
  recent-target ring, or keep any other category and skip the ring (`0x801EAD58..0x801EAD80`).
- Koru's mode-3 cast names the first monster seat, where the port aimed at an engine seat.

The generated spell ids stop at the table's end, and a second test checks that every shipped
record stays within it.

### Turn picker

`FUN_801DABA4` runs the monster picker, the redirect and the Counterattack roll:

- A Numbed monster does nothing on its turn. The port did not test for this, so the monster cast
  or struck.
- A walk that matches nothing leaves the stale category `0`, on which the redirect does not
  re-roll and the Counterattack coin is not flipped. The port stored `3`, and its roll never read
  the stored category.
- The side scans leave out a Stoned seat whichever way the Stone was written. The port missed a
  Stone that a cast wrote, so a monster on a petrified side still chose a turn.
- For the party, the re-aim runs in the pick itself, for every member. The test starts in the
  execution band (flow byte `0xFF`) with committed strikes on the party seats. It found that the
  port re-aimed at the dispatch, later by the frames of a Done band, and only for a member able to
  act.
- The monster roll's modulus is the formation's seated count `ctx[+1]`. The port used the actor
  table's preallocated rows, which changed the monster that a re-aimed strike lands on.

The last two also moved the battle's random stream. The sweep, the tie pick and the item refund
match.

### Retarget under Confuse

`FUN_801E7320` re-aims a confused actor. Its gate masks `0x380` of the status word, where the port
read the typed list. With a party of two, the port also took the first seat of the monster's own
band for a party seat. A confused group cast crosses to the other side one time in three and has
no effect the other two; the port always crossed.

Retail calls the routine once, at the seed (`0x801E2CA0`). The port ran it twice for a raw
Confuse, once when it armed the monster's turn and again at the seed.

### Round sweep and magic level

`FUN_801D88CC` stops at seven slots, so a fifth monster seat keeps its spent gauge and its stream.
The port reset it. The magic-level check `FUN_801E70BC` matches.

### Dead-target redirect

`FUN_801DB124` takes no seat argument. It reads `ctx[+0x274]`, so its roll applies whether or not
that seat is alive, and its draws and its rewrite affect the turn picker's last pick
(`target_redirect` also checks the draw count).

## Hits, the action state machine and battle animation

### Melee resolver

`FUN_801EC3E4` runs whole against `World::land_melee_hit`, in three sets of runs.

The first set covers the roll and the damage:

- A clip's `+0x7A` selector inflicts its ailment on a normal swing (Venom, Toxic, Rot, Curse). The
  port rolled them only on enemy specials.
- A Stoned defender takes no damage, including when its Stone is the raw status word a cast
  writes.
- The Mystic Shield stops a plain swing. The port halved the damage.
- The block breaker's quarter damage and the drain clip had no port. The port also applied the
  shared finisher's no-damage floor here, where retail has none.
- The Spirit percent wraps at a byte, only in this routine.
- When the roll grants a block, the approach terms are used up even if the block is then
  overturned.
- A blocked hit has its own copy of the look-ahead that decides when the total is applied. It is
  skipped in action states `0x6E..=0x77`, where the port applied the total early. To test this,
  the clip's power run, the strike cursor, the stream and its entry table have to be set up.

The second set stages the Seru absorb, the `0xB3` cell, the vibration row, Terra on seat 2 and
monsters striking each other:

- Both copies of the apply look-ahead skip an attacker past seat 2. The port computed it for a
  monster attacker.
- The grunt plays after the apply arm and reads the pick before the pose override. The port also
  played it on a hit that does not apply the total, and on a broken block's pose.
- The Mystic Shield's rumble is written for any attacker, not only a party member.

The third set compares what the hit leaves on the seats: the impact tint `+0x04`, its blend
`+0x0C` and selector `+0x21F`, the attacker's cue cursor `+0x1F6`, and the defender's facing, from
generated ground and body pairs, with the bearing `FUN_80019B28` live. Every arm continues to
`0x801EEB60`, which tests only the shield word and the attacker's clip, so a block breaker that
overturns the shield still turns the struck monster toward the attacker. The port turned it on the
blocked path only. The same tail stores a root speed of `-4` into the first entry of monster
record 0's clip table (`0x801EEBA4..0x801EEBB4`), the idle of the monster on seat 3, whichever
monster was struck.

### Damage finisher

`FUN_801DDB30`, called on its own with the two rolls (`finisher`), matches on the value, the Stone
nullify, the strip, the rumble and the summon XP. Its Spirit fill stores each addition as the
halfword `+0x170` and caps the halfword, so a percentage past `0xFFFF` (a large hit on a very
small maximum HP) wraps below the cap. The port saturated.

### Limb rot from an enemy special

When an enemy special rots a limb, the impact arm of `FUN_801E09F8` clears both Auto strings, as
the melee arm does. The port did not clear them. The action overlay's pool scans and recentres
match.

### Range metric

`FUN_8004E2F0` matches `range_metric` over every seat pairing, reach and size class.

### Action state machine

`action_sm` runs the machine from its entry, one pass per state, against `battle_action::step`
over a host that logs the element calls, the cast-effect driver and the cues. The opening states,
the Spirit band, the Seru band, the strike return and the wipe scans with the victory re-pick
match. The differences:

| State | Retail |
|---|---|
| End-of-action sweep | Clears the ghost bits and every slot's impact selector and, on a living actor or a party seat, the render flag and the capture byte. The port cleared only the ghost bits. |
| Done band | Does not recompute the turn order when nobody is alive. |
| Strike loop | The terminator also runs on a pass on which a swing is still in progress. |
| Attack x2 refill | Does not demote starters past the sixteenth entry. |
| Cast band | For the byte two behind a cursor under 2, reads the category or the target. The port read the sentinel. |
| Summon route | Leaves after the stream cursor steps, and does not open for a monster caster. |
| State `0x40` | Waits for a reacting target, clears the category and handles the Fury Boost bar. The port did none of this and left a pass early. |
| State `0x3E` | Moves the spell plate off the screen. |
| War God Icon | Resets the pair counter at the walk's arrival. Without it only a battle's first pair replays. |
| Point Card | Reduces its camera frame to three quarters. The port left it at full size. |

### Spirit cost of an art

The Spirit block of the cleanup arm, `0x801E5D60..0x801E5E8C`, is run on its own against the Done
band. The accumulated cost is subtracted from the gauge (`0x801E5D74`) before the action's own
`+8` or `+0x20`, the two AP Boost passives and the cap. The gauge does not change until then.

### Setup states

`setup_yaw` runs the setup states from the prologue to their first call, and the wait arm whole.
The camera yaw turns as `setup_state_yaw_step` does. The orbit of states `0x00` / `0x0B` is
skipped when the Battle Camera option is Far; the port turned the camera regardless.

### Done band

- The audio-duck arm brings the battle theme back from a summon or capture duck at two units a
  vsync and stores the configured level when the band exits. The port added one unit and stored
  nothing.
- If the string total `_DAT_8007BD14` is set, the combo cluster is spawned again (`0x801E6360`) on
  the pass where a level-up banner's pad skip leaves the band. The port's HUD did not close it.

### Anim commit

`FUN_8004AD80` runs from its entry down the monster death arm. The defeat cue depends on the
formation's second cell, so it plays in a scripted fight whose formation has a second monster. The
port played nothing there. The cue-cursor seed, the tag ladder, the art install, the
SpecialStarter's voices and the shout call match.

The clip-tag arms, the Jette and Dohati hooks and the status CLUT uploads of the actor pass
`FUN_8004CE2C` also match, and so do the frame driver `FUN_80046A20`'s exit pass and rumble decay
and the scene ramps of the presentation tick `FUN_80050120`.

### Arms driven through the World

Some arms exist only as steps of the engine's `World` and run through `world::arm_drivers`. The
commit's reach snap, the Mystic Shield arm, the frame driver's backdrop spin and the fade's sink
match. Two differences: the Jette count, which clears the formation's second cell once Jette and
his clones are down, had no port, and the fade's lone-fight latch was skipped behind a staged Seru
absorb or a capture.

### Anim node tick

`FUN_80047430` advances a clip and runs its cue, hit and effect-script walks. Two arms had no
port:

- **Absorb puff.** When a downed seat's clip ends on idle while a Seru is staged, the arm spawns
  effect `0x14`, with cue `0x1B` once an action.
- **Walk gates.** Once the battle-end signal `DAT_8007BD71` is up, the hit and effect-script walks
  stop and the cue walk continues.

The puff's arm reads `+0x1D9`, which holds the reaction channel's entry while a reaction plays.
The puff therefore comes when the fallen monster's death entry ends. A test of the action channel
alone would give one clip earlier. A cast-sequence film of an absorbing kill in `rikuroa` shows
the puff sixty vsyncs after the knockdown's end ([the
film](../cast-sequence-oracle.md#the-seru-absorb-puff)). In the four hundred vsyncs after the end
signal, the same film shows no ring cue on either side, and the same win-pose camera once the
pose's `rand()` pick is copied. It has no hit or effect walk that the gates could stop, and no
other film shows one yet.

### Anim cursor

The cursor of `FUN_80047430` counts sixteenths of a keyframe, and the step drops the fraction
(`sra v1,t1,0x2` at `0x8004772C`). A Slowed idle at rate `2` on a rate-`1` clip therefore does not
advance, where the port kept the fraction. `anim_cursor` covers every rate, frame step,
Slowed-idle gate and loop window. These match too:

- the HP and MP readout ramps of the same pass
- the bystander sweep of `FUN_8004E13C` and the tint machine's arms (`tint_sm`)
- the blend, centroid and body pair of the pose decoder `FUN_8004998C` (`pose_decoder`)

### Separation

`FUN_80051078` pushes overlapping bodies apart; `separation` runs it over the actor table against
`World::tick_battle_separation`. It gates each seat on the colour word `+0x04`
(`0x800510B4..0x800510DC`), where the port read HP. A fallen member lying on the stage and a
monster still in its defeat fade push and are pushed, and a body that a cast has hidden is not.

It walks seven seats, party `0..=2` and monsters from `3`, so a fifth monster at seat `7` is never
separated. The port walked its own slots, which have no gaps, so with a smaller party it included
the fifth monster.

### Anim-rate restore

`FUN_801E93C8` restores the rates that an art's slow motion changed. `anim_rate_restore` runs it
over every party size and formation, with the acting seat on a plain or an art clip, or a monster
whose staged record's `+0x87` is set or clear. The gate and the `+0x21C` latch clear match.

It restores the same seven seats, so a fifth monster at seat `7` keeps its rate. The slow-motion
arms of `FUN_8004AD80` that it undoes walk the same seven (`0x8004B740`, `0x8004BB74`), where the
port slowed every actor. The monster arm's record table is `0x801C9348`, ten words ahead of the
actor table.

### Other battle state routines that match

| Routine | Test | Compared over |
|---|---|---|
| HP-bar settle check `FUN_801E7250` | `hp_bar_settle` | every formation, target code and stage |
| Capture takedown `FUN_801E7824` | `capture_takedown` | the same |
| Side-band transfer sequencer `FUN_801F17F8` | `stream_slot` | its libcd calls, against the steps that `StreamSlotSm` returns to its host |
| Side-band applier `FUN_801F12D0` | `sideband_applier` | pass by pass from a turn's seed to the pass that drops its stage byte |
| Side-band tick `FUN_80056208` | `battle_sideband` | first run |
| Action state machine `FUN_801E295C` entered on the Done band | `spirit_cleanup` | its own entry |
| Party attach swap `FUN_8004CCD4` | `attach_swap` | first run |
| Cast dispatchers `FUN_801F1ED4` / `FUN_801F2160` | `cast_dispatch` | |
| Party cast trigger `FUN_801DBF9C` | `spell_trigger` | |

## Status words, ailments and guards

### Two halves of the status word

Retail keeps every ailment in one word, `+0x16E`. The port keeps some kinds in a typed tracker and
the rest in a raw half, so a routine that reads only one half misses ailments. The tests set both
halves as they occur in a game (`common::seat_status`), and this showed which readers did. They
now read `World::raw_status_word` or the host's `status_word`.

| Reader | Effect of reading one half |
|---|---|
| Monster picker, `0x380` arms | A Confuse in the tracker was not seen |
| Counterattack roll | The same |
| Auto fill (`0x801F04FC`) | A Stone or Numb in the tracker did not prevent it |
| Seed's retarget gate (`0x801E2C8C`) | A Confuse in the tracker was not seen |
| Victory re-pick's `0x404` test and the win pose's status tier (`0x8004E828`) | A status in the tracker was not seen |
| Gauge loop `FUN_80046A20` (`0x80046A80..0x80046D28`) and status element `FUN_8002C2E4` | A Curse from a cast, an enemy special's Venom or a rotted limb greyed no gauge and drew no element |
| Action validator's battle host | A member poisoned by a hit had nothing a cure could target; the validator's kernel matches over every arm |
| Cast modules' seat view (Stone test, Vera's `+0x16E` mask) | A cure left a Venom that a hit had dealt |

An ailment whose bits a cast module clears now also leaves the tracker.

### Duration of an ailment

Retail's round tick never clears Sleep (`0x800`), Numb or the `0x380` group. They last until a
hit's `0x0F80` strip, a cure, the round-end waker (for Numb) or the end of the battle. In a test
over six rounds, the port removed them after three. Its hit strip also left a tracked Confuse in
place; it now clears the whole family.

The round-end waker `FUN_801F45A4` reads and clears both halves of the word. The port read the raw
half only, so a Numb in the tracker drew no `rand()` and never woke. The roll is one in eight: bit
`0x400` clears if `rand() & 7 == 0`.

### Guard accessories

The party walk of the per-frame actor pass `FUN_8004CE2C` (`0x8004CE6C..0x8004D018`) clears every
status bit that the wearer's guards cover, whether or not the wearer has fallen. The battle
template's tick `FUN_8004DA00` tail-calls it on every battle frame. Retail's melee status arms, an
enemy special's Venom and Toxic and a cast's raw bits are written whatever the target wears, so a
guard only works because of this walk.

The port had no such walk. A Poison, Curse or Numb Guard had no effect on ailments that were
written in that way, and Master Guard stopped only Rot. Maximum AP, which the same walk uses to
hold a living wearer's gauge at 100, had no effect. `World::tick_battle_passive_sweep` runs the
walk at the start of each battle frame and matches it over every guard combination, with the word
split between the raw half and the tracker.

The port also tests guards when Glare and Rot are inflicted, as retail does: PROT 0940 tests Stone
and Master Guard before it writes the bit (`0x801F7054..0x801F7070`), and the Rot arms read both
guards before their draw.

### Stone and Curse casts

No cast module calls the applier `FUN_800402F4`.

- Stone Circle (PROT 0941) writes no status and is a damage cast. The port rolled Stone on every
  party seat and drew a `rand()` for each.
- Curse and Curse All write `ori 0x1000` with no roll and no guard test. The port rolled for them.
- Glare repeats the class-9 roll inline, guard test first, as the port does.

## Items in battle

### Item applier

The battle path of `FUN_800402F4` runs over every item that the battle menu offers.

| Item | Retail |
|---|---|
| Medicine, Antidote | Mask the status word. The port read the typed list. |
| MP items | Test HP, so a fallen member gets nothing. They also write the MP readout `+0x178`, which the port did not. |
| Phoenix | Restores `40% + rand % (max / 8)`, draws `rand()`, clears the status word and the gauge boost and restores the live gauge. The port restored a flat quarter. |
| Fury Boost | Has no effect on a fallen member. |
| Point Card | Is offered, and reaches its arm by id through state `0x3E`. A catalog note wrongly said that no item does. |

The action state machine calls the arm on the timer of state `0x3F` (`0x801E4134`). The port ran
the whole arm at the commit, so a heal showed on the bar before the user moved and its `rand()`
came before the band's. Selectors 9 and 10 match.

On the monster side, a class-1 group heal walks the four monster seats `3..7` and stops before the
summon seat, which the port's walk included. No arm of the routine pushes a damage number, so a
use that restores nothing shows no `0`.

## Arts, the queue builder and Auto

### Arts entry

`FUN_801D0748` state `0x50` is driven with a pad script. When the pool is too small for the first
command, retail stays in the entry. The port went to the review screen with an empty string.

### Queue builder

`FUN_801EED1C` runs with its learn check and the Super applier over the real art banks:

- The Spirit cost is tested during the walk. The port subtracted it afterwards, so an art that
  cost more than the gauge had still ran and emptied the gauge.
- A learn verdict of "not known" drops the art.
- The Miracle row applies on the walk's run. The port required a match of the whole string, so the
  later groups read arrows that belong to the Miracle row.
- A limb that rots after the entry loses its swings.

Running it after the Auto assembler showed three more:

- The seed turns Auto's arrows into tokens, as it does with an entered string. The port played the
  arrows unchanged.
- The learn check `FUN_801EFBFC` draws `rand() & 0x1FF` on each art for a seat on the Auto flag
  and learns only on a zero. The port taught on every use.
- The start of the builder runs the AI companion. The port drew twenty `rand()` values a turn for
  her, read the leader's status off the typed list only, and gave up on a row after sixteen target
  redraws, where retail's redraw has no bound. Her HP and MP are pinned at 200, and the spar's
  third round forces a string on the lead; neither had a port.

### Auto assembler

`FUN_801F0450` runs whole over the real art banks. The tail's Spirit gate draws `% 14`, where the
port drew `% 7`, and the scratch pool has room for all thirty-two entries, where the port dropped
every command past the sixteenth. The spend loop can run for ever in retail. In that case the test
requires the port to end it.

Noa's tier floor (`0x801F1184`) prevents a pick only on gauges past `140`, because her low arts
take too many arrows for a second one to fit before that. Those rounds run on one command cost:
mixed costs hang the spend loop on some rounds, and a mutant's run counts each hang as an abnormal
stop.

### Arts list panel

The Triangle arts-list driver `FUN_801D3444` (`arts_list_driver`) keeps a caption latch
`0x801F4E08`. The closed list's `View Hyper Arts list` caption is remembered in the entry. If a
list closes just before the entry ends, the caption stays visible while the list slides out. The
port had no latch.

### Arts routines that match

The Super tail replace `FUN_801EF9E4` over every character's resident rows and the learned-art
check `FUN_801EFBFC` with its gate and draw (`super_learn`); the arts-entry build `FUN_801D388C`
case `9` with its four chip records (`arts_entry_build`); the arts list pager `FUN_801D3748`
(`arts_pager`); and the auto-command preseed `FUN_801DA34C` with its write-back `FUN_801DA59C`,
over every seat, roster order and gauge pair (`auto_command`).

## Command menu

### Command flow

`FUN_801D0748` runs a pass at a time over generated pad words for each prompt, the attack and
magic target cursors, the armed round and the glide gate. The port tested the arms of a screen in
its own order, which gave these differences:

- If a ring arm is refused, the test ends. The port continued with a diagonal's second arm, so a
  cursed member's Right-and-Down committed Spirit.
- With the cross-button entry, a direction on the highlighted arm moves on to the next one, and
  Cross works on the flee confirm. The port did neither.
- Cancelling the attack target cursor returns to the `Auto | Command` prompt. The port returned to
  the ring.
- With the directional entry, every target cursor accepts Up or Down as the confirm.
- The magic window's party cursor stops on every seat. The port skipped downed members.

### Entering the target cursor

On step `0xC`, run with the HUD element spawner live and the text-actor register and glide leaf
logged, the four direction chips glide from their resting positions to their seat A and the AP
plate leaves past the right edge, over sixteen frames. The port removed the chips on the confirm
frame and kept the plate visible during the target cursor.

### Panels and readouts

- The battle-result build `FUN_801D84C0` (`party_panel_build`) writes the context's `+0x1F9`
  buffer into two placement records, `0x59` and `0x65`. The port's list named one.
- The Final Heal sweep `FUN_801E6968` (`final_heal`) keeps the ability bit on a member whose bit
  is set with no Lost Grail equipped, where the port cleared it. The engine still sweeps the whole
  party after every step, where retail sweeps the acting actor's target at the action's cleanup.
- The multi-cast readout `FUN_801E805C` (`value_readout`) draws a five-digit row's narrow cells
  fourteen rows tall, not twelve. If the string total is set, the start of its teardown closes
  element `0x50` and clears the flag. The port did not do this.
- The per-hit numeral `FUN_801DF6B8` (`popup_numeral`) matches. Under an ordering-table depth of
  `0x80` the projection's square is reseated `32` px from its near corner (`popup_near_square`),
  and the test covers depths on both sides.
- The name line of the monster install `FUN_80054CB0` (`monster_install`, `ctx + 0x292`) matches
  `battle_name_line` over generated names. The value window's row plates print that line; the port
  printed the plaque's name with its twin letter and badge.
- The plate runs `FUN_8002C69C`, the blue and gold skins that every chip, plaque and commit-log
  element is tiled in, match the port's tiles sprite for sprite.

### Command menu routines that match

| Routine | Test |
|---|---|
| Cursor step `FUN_801D32BC` and placement copies `FUN_801D57E8` / `FUN_801D5718` / `FUN_801D5778` | `cursor_leaves` |
| Command ring's four chip marks `FUN_801DBC30` / `FUN_801DBD04` / `FUN_801DBDDC` / `FUN_801DBEC4` | `chip_marks` |
| Target banner `FUN_801E6D84` | `target_banner` |
| HUD glide stepper `FUN_801D9BBC` | `sprite_glide` |
| Art-name banner placement `FUN_8004C650` | `art_banner` |
| Popup ring push `FUN_801F44A0` | |
