# Settled threads: Field - Story flags and scripted beats

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [field area's pages](../field.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

Story flags and their writers, the region gate families, entrance gating and the scripted beats that set or read them.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Region story-flag gate families](#region-story-flag-gate-families)
- [Spine flag `0x482` (Drake mist-wall) writer](#spine-flag-0x482-drake-mist-wall-writer)
- [Flag `0x63A` - the vell/vozz `P2[7]` gate with NO script writer](#flag-0x63a---the-vellvozz-p27-gate-with-no-script-writer)
- [cave01 P2[16] spawner - the slot-counted interact chain](#cave01-p216-spawner---the-slot-counted-interact-chain)
- [0x4C 0x51 byte +3 reconcile - facing wins; no motion-bytecode synthesis](#0x4c-0x51-byte-3-reconcile---facing-wins-no-motion-bytecode-synthesis)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| What starts the hunters' return in Rim Elm, and why does stepping out after the measuring not? | resolved (Tetsu's talk after the spar) | `disassembly` + `capture` | `town01` `P2[6]` runs only once `0x227` (the measuring, `P2[5]`) and `0x20B` (the spar) are up; its one spawner is Tetsu's talk (`P1[10]` `44 5F`), and only with `0x20C`, which the spar's return raises when `0x227` was already set. `v0_1_pre_battle_tetsu` stands outside the house with `0x227` set and `0x22E` clear. Page: [`cutscene.md`](../../../subsystems/cutscene/case-notes.md#rim-elms-day-before-the-hunt). |
| Does a Tetsu spar fought before the measuring stop the hunters' return in retail? | resolved (yes, for good) | `disassembly` + `capture` | The spar's return raises `0x20C` only with `0x227` up, `0x20C` has no other writer on the disc, and the return's one spawner waits on it. From `s5_tetsu_battle` (a human route, `0x227` clear) the fight's end leaves `0x20C` clear. Page: [`field-sequence-breaks.md`](../../glitches/field-sequence-breaks.md#sparring-with-tetsu-before-the-measuring). |
| Does a later keikoku variant MAN replace `P2[7]`'s pushback? | resolved (no - the inner doorway is a story wall on every visit) | `capture` (disc census) | The Ravine ships one MAN carrier, its bundle MAN (no streaming variant). `P2[7]` has no header gate and dispatches on its own flags: `0x142` (Mt. Rikuroa post-Caruban) splits it into before / after halves, each counting visits on a one-shot trio (`0x2BB..=0x2BD`, `0x2BE..=0x2C0`, set nowhere else on the disc). Every arm's dialogue names another goal and ends in the player's compass walk back, and the `map01` portals close on `0x193`, so no enterable flag state passes the band. Disc-derived: the test `keikoku_inner_doorway_record_has_no_variant_and_no_foreign_writer` decodes every carrier and runs green against the disc. |
| Why does `kor5`'s `0x619` read set on entry and clear after the chain? | resolved (a spawn-section write) | `disassembly` + `capture` | `P1[2]`'s `SET 0x619` sits between its leading `0x25` and first `0x21`, so `FUN_8003A1E4` runs it at every MAN-loading entry; `FUN_801D6704` passes `loader mask & 4` to `FUN_8003AEB0`, which skips the spawn loop (`0x8003B8A0`) on a same-scene reload, so the post-battle reloads never re-set it after `P2[4]` clears it ([`script-vm.md`](../../../subsystems/script-vm.md)). |
| Does P2[5] write `kor5`'s `0x436` organically? | resolved (yes) | `capture` (synthetic: two trigger-tile pokes, Gaza's HP held at `1`) | From `kor5_post_43a_checkpoint`, P1[0] spawns P2[5] on the battle's reload and it sets `0x436` at `+0xD0D` through `FUN_8003CE08` (`ra 0x801E3598`) 3,336 vsyncs after `0x464` clears; P2[8] then sets `0x6C4` on its first `(32, 86)` crossing (`kor5_post_436_organic`). Caveat: the capture ran without a staged disc copy, so it carries the [patched-disc caveat](../../../tooling/pcsx-redux-automation.md). |
| Which flags do the retock / doman / nilboa entries write? | resolved (per-scene entry families) | `capture` | Each from a pre-entry card-boot state, every write through the field VM's SET (`0x801E3598`) / CLEAR (`0x801E35C0`) arms: retock SETs `0x493`, `0x01F`, `0x52A` and clears `0x19B..0x1AA` and `0x527..0x52E`; doman SETs `0x49C`, `0x01F`, `0x6E7`; nilboa SETs `0x014`, `0x499`, `0x01F`, `0x52A`. retock's `0x502` is not an entry write - its one non-debug writer is spawned from Eliza's talk loop, which `0x33B` (set in `jagaroom`) unhides (`inference` from the card saves). |
| Which records write the `kor5` tail, `doman` and `son` flags? | resolved (with `kor5`'s `0x436` input poked) | `capture` | `kor5`: P2[3] `0x43A` -> P2[4] `0x464` and battle 165 -> reload, P1[0] clears `0x464` and spawns P2[5] -> P2[8] writes `0x6C4` at `+0x75` (tile `(32,86)`, `C1 {0x6C4}`, `C2 {0x436}`). `doman`: P2[4] on tiles `(67,108..110)` writes `0x3FB` at `+0x98D`, organically from `korb2` across the world map by tile poke. `son`: the arrival seat fires P2[5] (`0x60D`); P2[3] `(18,85)` sets `0x3A6`, P2[4] `(24,76)` sets `0x3A7`; the entry clears `0x3A6..0x3A8` on every visit, so they are per-visit latches. |
| Overworld / town entrance story-flag gating | resolved | `capture` | An entrance's unlock is its own partition-2 record's C1/C2 gate (`FUN_8003BDE0`; C1 = one-shot latch, C2 = requires-all) against the system-flag bank `_DAT_80085758`. Ops `0x50/0x60/0x70` (SET/CLEAR/TEST) carry `idx = ((opcode & 0x8F) << 8) \| operand` (raw flag number). Disc-pinned via `man-scripts --system-flag-census`: map01 keikoku portals `C1=[0x193]` (setter `vozz` P1[7], the only `0x193` SET disc-wide, byte-pinned by `chapter1_hub_depth_oracle.rs`), mist walls `P2[34..36] C1=[0x482]`, town01 dinner chain `P2[4]`→550→`P2[5]`→551; the dinner does not re-fire. See [world-map.md](../../../subsystems/world-map.md) + [field-locomotion.md](../../../subsystems/field-locomotion.md). |
| Retail-vs-engine NPC + story-flag state parity across the capture library | resolved (breadth oracle) | `capture` | The sweep oracle `crates/parity/tests/field_npc_state_parity_disc.rs` compares every catalogued field-mode library capture against a cold engine entry with the capture's `DAT_80085758` bank seeded byte-for-byte: park/place visibility, seat position within the patrol-locality bound, heading (diagnostic), post-entry flag neutrality. Divergences are classified in-test (`KNOWN_DIVERGENCES`); the dominant class is capture-mid-beat dynamics - a mid-visit choreography re-arranged NPCs after retail's own entry, while the engine reproduces the FRESH-entry arrangement (cross-pinned by sibling captures, e.g. rikuroa `pre_caruban`). |
| Writer of the Rim Elm opening flag (`549`) | resolved (a self-latching script SET) | `capture` | **town01 `P2[3]` itself**, one site: a plain `52 25` SET at body `+0x3` in the very record its C1 gates (the rikuroa-`P2[50]`/`0x142` self-latch shape). Runtime: a reader-watch from `s2_rimelm_town01` sees the SET at `ra 0x801E3598`, script-PC `+0xF`. Static: the walk reaches it only when the preceding `4C ED` op carries its width - without it the walk desyncs one byte short. Not a second site in a `gameover_data` "dev copy": that is town01's own MAN seen through a neighbouring block's window. See [script-vm.md](../../../subsystems/script-vm.md); anchor `flag_549_writer_is_the_rim_elm_p2_3_self_latch`. |
| Mid-visit NPC re-arrangement beats (dolk2 market crowd; garmel pre-Zeto staging) | resolved | `disassembly` + `capture` | dolk2: the swap is `P2[11]`, spawned by the `.MAP` fallback walk-on-trigger rows (C1=[`0x27C`], C2=[`0x142`]) - eight `CC <crowd> E3 <day>` seats (op `4C` nE sub-3, `0x801E3108`) put P1[53..60] on the day cohort's tiles and `A3` parks the day cohort at `(127,127)`. garmel: the Zeto stager `P2[12]` materializes P1[3]/P1[4] beside the player (n3 sub-7 player-coord copy `0x801E0FB0`); post-battle re-entries run `P1[0]`'s flag-consume arms. See [script-vm.md](../../../subsystems/script-vm/flag-actor-lists.md#mid-visit-npc-re-arrangement-beats-dolk2-market-swap--garmel-boss-staging); pinned by `engine-scene/tests/man_midvisit_rearrangement_disc.rs`. |
| Region story-flag gate families (record-header C1/C2 gates) | resolved (structure, play order by milestone brackets, the two undecided orders unobservable) | `capture` + `disassembly` | [details ↓](#region-story-flag-gate-families) |
| Who reads `0455_urudre1`'s descriptor 0? | resolved (nobody - it is a switched-off duplicate) | `disassembly` | The descriptor's type byte is `0x0A`, a pure-flag arm the walk never dereferences (`FUN_8001F05C`'s table `0x80010638` entry `0x0A` is `0x8001F574`: it ORs `0xA00` into the return word and leaves), and its payload is SHA-256-identical to the first 343,480 bytes of the live copy the scene actually loads. It is an authoring leftover holding a valid pack, not a slot with an unfound consumer. The three towns' reserved descriptor-0 payloads hash alike for the same reason. |
| Does retail's cold entry into `conc` clear flag `0x6DE`? | resolved (yes, twice - and the flag is a live **position predicate**) | `capture` | A single-flag write watch from the memory-card load screen sees the scene load clear it from `P1[1]`'s spawn prologue (`+0x10`) and the `P1[0]` entry script (`+0x18`) - `ra 0x801E35C0`, the field overlay's CLEAR site - and then `P1[0]`'s per-frame body SET it every other frame from `+0x10B` (`ra 0x801E3598`) behind `CD F8 0A 0E 33 48` at `+0x100`, for as long as the player stands outside tiles `10..=51` x `14..=72`. Poking the player inside stops it (60 SETs before, 0 in 280 ticks after). The card-boot save stands at `(17, 97)`. [Flag bank](../../../subsystems/script-vm/flag-bank.md#a-system-flag-can-be-a-live-position-test-not-progress) |
| Does any beat take op `0x34` sub-0's forked arm? | resolved (**no** writer of the gate bit executes) | `disassembly` + `capture` | The arm forks on `_DAT_1F800394 & 0x800000` (`lui v1, 0x80` at `0x801DFD1C` and `0x801DFEB0` in PROT 0897; set -> `FUN_80024E80`, clear -> `FUN_801DE2B0`). A writer census of bit 23 over SCUS, every mapped overlay and every scene carrier finds no store the disc executes (`scratch_global_bit_writers_real`, and the field-op census), so the forked arm is never taken on retail. A block copy into the scratchpad is not excluded by a store census. |
| Who places the pair `concnow` and `concend` hold on arrival? | resolved (the arrival record, not a spawn prologue) | `disassembly` | `concnow` `P2[13]` seats flats `0x32` / `0x33` with `CC 32 51 1E 1C 84 0A` / `CC 33 51 1E 1C 84 11` (`+0x7A`, `+0x81`) and walks them with `C7 32 1F 1D 33` / `C7 33 1D 1D 33` to tiles `(31, 29)` and `(29, 29)`; `concend`'s record does the same with `CC 07 51 2E 27` / `CC 08 51 2E 27` and `C7 07 2F 28 33` / `C7 08 2D 28 33`. A cold entry parks them because retail's own entry does. |
| Spine flag `0x482` (Drake mist-wall) writer | resolved (writer-less; "direct code path" presumption falsified) | `capture` | [details ↓](#spine-flag-0x482-drake-mist-wall-writer) |
| Flag `0x63A` - the vell/vozz `P2[7]` gate with NO script writer | resolved (script writers exist; the "no writer" premise was the CDNAME +2 skew) | `capture` | [details ↓](#flag-0x63a---the-vellvozz-p27-gate-with-no-script-writer) |
| cave01 `P2[16]` (the `0x15D` entry-key setter) - what spawns it | resolved (slot-counted spawn chain) | `capture` | [details ↓](#cave01-p216-spawner---the-slot-counted-interact-chain) |
| `0x4C 0x51` byte `+3` = `[bit7 special-model \| facing nibble]` vs the glide-speed interim `depth & 7` reading | resolved (facing wins; the two readings were two different ops) | `disassembly` | [details ↓](#0x4c-0x51-byte-3-reconcile---facing-wins-no-motion-bytecode-synthesis) |

### Region story-flag gate families

*Status:* resolved as structure across the chapter-2/3 regions. Play order is capture-confirmed for `retona`, `dohaty`, `taiku`, the Sebucus spine, `korb3`, the `kor5` chain head and the `map03` hub latch; in-bracket order is pinned by disassembly for `rayman`, `bubu2`, retock and deroa's `0x46D`; the two orders no gate decides are unobservable (see [the play-order residual](#the-play-order-residual)).

Every field scene's MAN carries one **partition-2 record** per cutscene or story beat. Each record's
*header* holds two flag lists the spawn evaluator `FUN_8003BDE0` checks before running it:

- **C1**, one-shot: the record is suppressed once any listed flag is set.
- **C2**, requires-all: the record spawns only when every listed flag is set.

Regional progression is expressed almost entirely through these header gates. They are not inline
`0x50` / `0x60` / `0x70` opcodes, so the inline flag census (`man-scripts --system-flag-census`) cannot
see them, and a flag read only by a header gate looks write-only there.
`legaia_engine_field::man_field_scripts::partition2_record_gates` decodes them; the anchor tests named
below pin each region's exact lists.

**Self-latches.** A record that both sets a flag and lists it as its own C1 gate.

- `0x1BE` (Jeremi's arrival): `geremi P2[0]` (anchor `geremi_p2_0_is_the_0x1be_self_latch`).
- `549` / `0x225` (the Rim Elm opening): the same shape across the Rim Elm variants, readable once the
  `4C 0xE_` op widths are decoded.

**Chapter 2 - Sebucus (`map02` and its dungeon spokes).** The spine needs no chapter-specific engine
code: each beat's script latches its flag through the ordinary field-VM `SysFlag.Set` path, so the
generic seeder drives the arc. Chain: `teien` (`0x1C8` -> `0x1C9` -> `0x332`) into `tower` (`0x1C7`,
gated on the teien arc) into a post-tower `geremi` beat, with `balden` self-latching `0x5B3` and
`map02 P2[9]` mirroring the teien arc onto the overworld. Proven by `chapter2_sebucus_spine_oracle`,
`chapter2_sebucus_gate_spine` and `chapter2_sebucus_hub_sweep_disc` (which drives the arc through real
`0x3F` scene transitions).

| Spoke | Family | Anchor |
|---|---|---|
| `taiku` / `doman` / `rayman` | Self-latch pairs plus the linear `rayman` chain `0x201` -> `0x1FB` -> `0x200` -> `0x1FC`. `rayman2` is the same MAN with a shared C1 on the low flag `0x7`, a variant discriminator. | `chapter2_dungeon_gate_families` |
| `balden` / `balden2` / `station` | `balden` is an arc around its reached-flag `0x1D5`; `balden2` is a sibling carrier with an identical gate family, selected by streaming slot rather than a flag. `balden` gates on the `ropeway2` switches; `station` / `station3` gate on `taiku`'s `0x38F`. | `chapter2_balden_station_gate_families` |
| `ropeway` / `ropeway2` / `jiji` | `ropeway2` hosts a four-bit switch puzzle (`0x3FF`-`0x402`); see below. | `chapter2_ropeway_jiji_gate_families` |
| `retona` | Five-step ladder `0x353` -> `0x354` / `0x355` -> `0x356` -> `0x357`; see below. | - |
| `dohaty` / `retock` / `retockin` / `stone` | `dohaty` opens with a six-record `0xF` first-visit group; `retock` depends cross-scene on `balden`'s `0x1D5` and gates on retona's `0x357` before its own `0x502`; `retockin` is the `0x7`-gated interior variant sharing `0x502` / `0x357`; `stone` is a single one-shot. | `chapter2_dohaty_retock_stone_gate_families` |
| `tunnelb` / `tunnelc` | Small internal one-shots, read back only by the tunnels themselves. | - |
| `map02` hub | A router: two gated records, both overworld mirrors of a dungeon-arc completion. | `chapter2_map02_hub_gate_family` |

Sebucus detail:

- **`rayman` streaming variant** adds a `P2[18..20]` tail latching `0x34D` / `0x34C` (`P2[18]` body
  `+0x2C2`, at a `JmpRel` branch arm after `0x1FE` / `0x1FF` tests).
- **`taiku` variant `P2[16]`** SETs the pair `0x380` + `0x382` at its head (body `+0x11` / `+0x21`,
  between `SceneFade` and the particle emitters). `0x382` is a **cross-chapter gate**: `son P1[14]`
  branches its NPC dialogue on it (body `+0x4A`), and the clean census reads span `doman(V)` /
  `retockin` / `ropeway` / `ropeway2` / `map03` / `koin2` / `korout`.
- **`ropeway2`** payoff records `P2[31..=34]` are C2-gated on all four switches plus the `0x359`
  commit - an internal consumer the inline census cannot see.
- **`jiji P2[8]`** latches `0x304` from three branch arms of one cutscene (each `4C CD` -> `Set` ->
  `JmpRel` to the shared tail; bodies `+0x912` / `+0xCD6` / ..).
- **`retona` records.** `P2[8..14]` gate on `0x353` / `0x354` / `0x356`; `P2[15]` chains
  C2=`0x354` / C1=`0x355`; `P2[17]` (C1=`0x357`, C2=`0x356`) is the pre-beat rendition; `P2[18]`
  (C2=`0x356`) is the beat that SETs `0x357` (body `+0x5EF`, after the `4C 73` tile run + BGM cue).
  `P2[10]` separately latches `0x354` (`+0x673`), read by `rugi`.
- **`retona` backstop.** The entry script `P1[0]` normalises: `Test 0x357` -> skip; `Test 0x3AD` ->
  `Set 0x357` at `+0xF4`. `0x3AD` is also the C2 of `map02 P2[10]`, the overworld mirror `0x357`
  retires.
- **`0x357` is the Jeremi-arc cross-scene gate** - clean reads in `retock` / `retockin` / `map02` /
  `geremi` / `edretoin` - so the `0x357` half of retock's `0x357 -> 0x502` chain is retona's output.
- **`stone`** partition-0 walk-on scripts latch a local band: `P0[2]` -> `0x32B`, `P0[3]` -> `0x32A`,
  `P0[4]` -> `0x32D`, `P0[5]` -> `0x32C` (`+0xB7F`, then `SpawnRecord 0x1E`).
- **`0x32C` is a write-only latch; no reader exists.** Every census read (about 50 scenes) is the
  ASCII `s,` bigram in dialogue, and no C1 / C2 list in the pinned regions carries it. A word-aligned
  scan of `SCUS_942.54` plus all 15 static overlay images (`crates/asset/data/static-overlays.toml`)
  finds no immediate `0x32C` load into any register, no access to the flag byte `0x800857BD` under any
  viable `lui` / `addiu` encoding, and no constant `0x32C` argument at any flag-helper call site
  (`FUN_8003CE08` set / `FUN_8003CE34` clear / `FUN_8003CE64` test). The only remaining reader is the
  0897 dev-menu flag browser, which reads any flag on demand.
- **`tunnelb P2[34]`** latches `0x322` / `0x326`. **`tunnelc P1[4]`** latches `0x360` + `0x362` from
  two branch arms (bodies `+0x107..+0x110` / `+0x2AB..+0x2B4`); **`tunnelc P2[6]`** latches `0x34A`.

**Rim Elm town variants.** `town01`, `town0b` and `town0c` share the opening chain (`549` -> `0x226`
-> `0x227`, plus sub-chains) byte-for-byte in `P2[3..=11]`: story-state renditions of one town.
`town0d` is the `0x7`-gated later variant. A `town0c` visit in the chapter-2 capture is a revisit (the
"scene" listed beside it in the poll is the capture CSV's column header, not a map).
Anchor `town0c_is_a_rim_elm_state_variant_not_a_ch2_spoke`.

**Rim Elm revisit chain (`town0b` band `0x228..0x233`).** A second flag band alongside the opening
chain.

| Record | C1 | C2 | Writes |
|---|---|---|---|
| `town0b P2[7]` | `0x22B`, `0x141` | `0x147` | self-latches `0x22B` at its head (`+0x26`, before the flash + waits); SETs `0x228` / `0x229` / `0x22A` from branch arms (`+0x377` / `+0x804` / `+0x8F9`, each at a `JmpRel` boundary inside camera / emitter choreography) |
| `town01` / `town0c P2[7]` | `0x22B` | `0x147` | the same gate shell; only `town0b`'s copy mints the band |
| `town0b P2[8]` | `0x231` | `0x22F` | sets `0x231` |
| `town0b P2[9]` | `0x232` | `0x141` | sets `0x232` |
| `town0b P2[10]` | `0x233` | `0x232` | sets `0x233` |
| `town0b P2[11]` | `0x141` | `0x231` | - |

- `P1[1]` is the state seeder: sets `0x22F` + `0x147`, clears `0x141` (same record in `town0c`).
- Readers: `town01 P0[1]` (the entry walk-on) branches on `0x22F` / `0x229` (`+0x69` / `+0x6D`); the
  NPC record `town0b P1[39]` selects dialogue over `0x22F` / `0x148` / `0x147` / `0x228` / `0x229` /
  `0x22A` in sequence.
- Late one-shots `town0b P2[30]` / `town0c P2[29]` latch `0x5C4` (`+0x3CD`, behind a `Test 0x35`
  battle-victory guard), read by the ending scene `edlast`.
- There are three renditions, not four. `gameover_data`'s CDNAME window is a subset of `town01`'s and
  holds no asset-table bundle; a MAN read out of it is `town01`'s own, reached by an entry-size
  over-read
  ([script-vm.md](../../../subsystems/script-vm/flag-bank.md#a-second-script-byte-carrier-the-streaming-variant-man)).

**Rim Elm final variant (`town0e`), per-NPC band `0x5DC..0x5F0` + `0x6DC`.** Every NPC interaction
record `P1[1..24]` opens with the same head: `Test <own flag>` -> skip, `Set <own flag>`, then `Test`
the neighbouring NPCs' flags (`P1[2]`: `Set 0x5DC` at `+0x20`, then tests `0x5D8..0x5DB`). It is a
talked-to-everyone tracker - scene-local flavour state, not progression; record indices map 1:1 onto
the band.

**Uru Mais (`uru` / `uru2`) beat band.** `uru`'s cutscene tail latches `0x3BE` (`P2[30]`), `0x3BF`
(`P2[34]`), `0x3C0` (`P2[32]`) and `0x3FC` (`P2[38]`, body `+0x8B7` after a BGM cue). `P2[30]` is the
party-recompose beat: `PartyAdd char 1` + `Set 0x11`, `PartyAdd char 2` + `Set 0x12`, then
`Set 0x3BE` (`+0x72`) under a camera reconfigure. All four flags read back only within `uru`.

**Nivora Ravine (`nilboa`).** An entry group sharing `0x456`, a `0x47x` puzzle cluster, and a
cross-scene successor gated on `0x370`; `nilboa2` is the `0xF`-gated variant carrier. Anchor
`nilboa_nivora_ravine_gate_family`.

- `0x456`: `nilboa P2[11]` both SETs and CLEARs it (`Set 0x455` + `Set 0x456` at `+0x37..+0x39`,
  inside a `CC .. C3` per-actor run).
- `0x370` writer: `doman` variant `P1[15]` at MAN offset `0x06397`, a `53 70` SET in a clean
  choreography run whose loop-back `JmpRel` re-enters the record's gate-test head; the head's own
  `Test 0x370 -> +0x301E` jump lands on the very next op (the Dr. Usha "Do you understand? The first
  TimeSpace..." briefing branch) - the self-latch shape. The record's other three `53 70` occurrences
  are "Time**Sp**ace Bomb" prose aliases.
- `0x370` readers: the `doman` `P1[3..=18]` clean head TESTs (arc-gate dispatch chain, alias-immune
  operands). Pinned by
  `man_variant_carrier_census_disc.rs::flag_0x370_writer_is_the_doman_p1_15_usha_latch`; a live
  organic SET (the poll auto-snapshots flag 880) confirms play order.

**Chapter 3 - Karisto (`map03` and its spokes).** Anchor `map03_karisto_region_gate_families`.

- `map03` is a router with no gated records. Ungated hub state exists as inline latches:
  `map03 P2[15]` SETs `0x378` (`+0x9E`, between a 180-frame camera hold and the particle emitters),
  read back by `doman` and `map03` itself.
- `bubu2`: a small requires-all chain. `bubu1` carries no field MAN.
- `son` and `deroa`: sparse one-shots; `deroa` leads to the underground `chitei2`. `son`'s NPC records
  use the per-NPC one-shot head (`P1[14]`: `Test 0x62E` -> skip / `Set 0x62E` at `+0x52`) and branch
  on taiku's `0x382`.
- `korb3`, the Karisto castle approach: a nine-record collection group `P2[5..=13]`, each record
  gated on a distinct flag under one shared `0x403` "all done" latch.

**Chapter 3 - Karisto castle depth (`kor` / `koin` cluster + `chitei2`).** Anchors
`chapter3_karisto_castle_gate_families` + `chapter3_koin_family_and_writer_pins`.

- `kor`: one-shot beats (`0x408` read by `korout`, self-latches `0x409` / `0x40A`) plus a **door
  group** C2-gated on `0x612`, an arm-then-consume mechanic - the partition-0 entry scripts SET
  `0x612` and each door record clears it. `kor3` / `kor4` gate their doors on the same flag.
- `kor5`: a three-step chain `0x43A -> 0x436 -> 0x6C4`.
- `koin1b` is `koin1`'s story-state sibling (same gate shape + a spliced `0x00B` toggle pair); it
  owns the `0x3DA` SET `koin1` gates on. `koin1`'s `P2[9..10]` are a `0x50A` set / clear toggle pair.
- `chitei2`: the `0x470` / `0x4F0` and `0x4C4` / `0x4C6` / `0x4C8` / `0x4C9` families; `0x4C8` is
  co-written by `map03 P2[19]`.
- `korb2` / `koin2` / `koin6` are gateless.
- `koin3 P2[8]` and its stale sibling copy `other7 P2[5]` co-latch `0x430` (`koin3` body `+0xA40`, a
  `JmpRel` branch-arm set inside `CC` camera choreography), read by the ending scene `edlast`.
- **`0x50A` is the Sol game-hall minigame result toggle, written natively by the mode-24 minigame
  overlays** - a space the MAN script census cannot see. The Muscle Dome module (PROT 0977) CLEARs it
  in the post-match settle (`0x801D0FF8`) and win-re-SETs it (`0x801D101C`, labelled by the overlay's
  own `WIn on` / `WIn off` debug strings). The dance trio (0978..0980) SETs it at session start
  (`0x801CF968`) and CLEARs it on a missed goal (`0x801CFF10`). `koin1` hosts the Muscle Dome + Baka
  doors (`3E 69` / `3E 68`), `koin3` the dance doors (`3E 6A`), and `koin1 P2[9]` (C2=[`0x50A`]) is the
  returned-victorious beat.
- **`0x5D6` is a script self-latch.** `koin4 P1[15]` sets the flag it gates on: behind the "If you
  have money" line sit `48` (a one-byte no-op) and `55 D6`, and its `P2[3]` twin carries the same
  block. The bytes to search for are `55 D6`, not `D6 05`, and a walk that stops at a record's first
  text segment misses the site. The native-space sweep
  (`scripts/asset-investigation/flag_helper_call_sweep.py`, the move-VM ext flag sub-ops, the
  motion-VM census) is a negative for **native** writers only. See
  [script-vm.md](../../../subsystems/script-vm.md) § native flag-bank writers; guard
  `koin_gates_0x50a_writer_less_0x5d6_self_latched`.
- Runtime oracle `chapter3_karisto_spine_oracle.rs`: the Conkram -> deroa -> chitei2 bridge, the
  `kor5` chain, the door arm-then-consume and the koin toggle all sequence through
  `p2_record_gates_pass` + `install_gated_p2_record` with no chapter-specific engine code.

**Chapter 3 - Conkram (`conc*`, the "past" arc).** Anchor `chapter3_conkram_gate_families`.

- Pivot pair `0x3E1` / `0x3E5`: `conc2 P2[12]` SETs `0x3E1`, the flag `deroa` C2-gates the `chitei2`
  descent on (the cross-region bridge). `conc3` self-latches `0x3E5` (`P2[10]`) and SETs `0x3F9`
  (ungated `P2[9]`); `conc P2[10]` chains on both.
- `conc` / `concnow` carry `r1..rN` **soldier rows**, all C1-gated on the low flag `0x007`, which is
  SET by `concnow P0[34]` + `conc2 P0[21]` (a "soldiers disperse" beat).
- `conc` has eleven doors on `0x6DE`, armed by the entry script's player-position BBoxTest run (the
  same mechanic as kor's `0x612`). All four carriers' entry scripts (`conc` / `conc2` / `conc3` /
  `concnow P1[0]`) SET `0x6DE`.
- `concend` is a single ungated epilogue record.
- `concnow` one-shot ladder, each C1 gate a self-latch in its own record: `P2[13]` -> `0x3ED`,
  `P2[14]` -> `0x3EE`, `P2[15]` -> `0x3D2` (at its tail `+0x1483`), `P2[16]` -> `0x3CE`, `P2[18]` ->
  `0x423`, plus `P2[20]` -> `0x3CF`.
- **`0x3EF` is the chapter-wide "Conkram revelation" gate.** `concnow P2[15]` SETs it from a branch
  arm (`+0xDDD`, after the emitter run + BGM cue, jumping straight to the record tail). Its operand
  byte is outside ASCII, so census reads are alias-immune: clean `Test` sites in fifteen scenes
  spanning Sebucus (`balden` / `balden2` / `bylon` / `dolk2` / `geremi` / `jiji` / `rayman` /
  `rayman2` / `retock` / `ropeway`) and Karisto (`koin1` / `koin2` / `son` / `doman`).
- **`0x423` is a cross-scene message, not a one-shot.** `conc2 P1[0]` consumes it on entry
  (`Test 0x423` -> `Clear 0x423`, `Set 0x664`, `SpawnRecord 0x69` at `+0xDB..+0xE8`): the `concnow`
  beat posts the flag and the next `conc2` visit converts it into `0x664` (read by `conc`) plus a
  spawned follow-up record.

**Cross-cutting patterns.**

- Two low-numbered flags are variant discriminators, gating nearly every record of an alternate or
  interior carrier: `0x7` (`rayman2`, `retockin`, `town0d`) and `0xF` (`dohaty`, `nilboa`, `nilboa2`).
- `0x7` latches inside the opening-commit beat (the `opdeene` -> `town01` handoff of a fresh new game,
  alongside `549` / `0x226`; `captures/state_poll/2026-07-29T20-20-05Z`), so the rendition selection
  is armed from the start of play.
- Region hubs hold little or no gate state; the progression logic lives in the spoke dungeons.
- The story-numbered band `0x522..0x531` is engine scratch: a one-hot exit selector + fade handshake
  repeated in nearly every scene's entry script ([script-vm.md](../../../subsystems/script-vm.md) § the
  `0x527..0x531` scene-transition scratch band).
- Clean-tagged census rows over flags whose operand byte is printable ASCII can be dialogue bigrams
  (`ta` / `s,` / `Sp`); the wide reader lists of `0x461` and `0x32C` dissolve entirely under that check
  ([script-vm.md](../../../subsystems/script-vm.md) § ASCII dialogue aliases).

**Play-order captures (poll tier).** Corpus `captures/state_poll/2026-07-29T20-20-05Z` /
`2026-07-29T22-21-04Z` / `2026-07-29T22-53-56Z`, mined via `analyze_state_poll.py --only flags`.
Screening rule: a save-state load emits a sub-bulk flag delta whose signature is a mode churn plus
`flagclr` rows plus a full inventory re-key at one tick, with the destination scene registering about
43 ticks later; every burst with that signature is excluded.

| Region | Live SET order (tile) |
|---|---|
| `retona` | `0x354` @(67,80) -> `0x355` @(69,78) -> `0x356` @(68,80) -> `0x3AD` @(66,79); `0x357` latches during the next scene entry (mode-2 transition frame after an overworld round trip - the `P1[0]` backstop converting `0x3AD`); then `0x367` @(67,78). `0x353` is already latched in the starting state. |
| `dohaty` | One corridor walk: `0x343` + `0x63D` @(23,42) -> `0x344` @(23,50) -> `0x345` @(23,53), leads `0x39F` / `0x65A` interleaved; the `P2[10]` `0x344` one-shot and the `0x63D` pair both fire. The last beat @(23,56) latches `0x1D4`, a flag in `balden P2[0]`'s C1 list (a cross-scene edge). |
| `taiku` | `0x517` @(54,17) -> `0x519` @(54,7) -> `0x38F` @(54,40) -> the `P2[16]` pair `0x380` + `0x382` @(16,28), one beat one tick. The other self-latch pair `0x390` does not fire (branch / optional content). |
| `kor5` | `0x43A` @(32,92) -> `0x436` @(32,40). `0x6C4` appears only inside a load delta. |
| `korb3` | `0x41D` @(36,21) (its C2 includes kor5's `0x436`, satisfied organically beforehand) -> `0x41E` @(36,23) -> `0x41F` @(37,24). |
| `map03` hub | `P2[15]` `0x378` @(93,69). |
| Sebucus spine | teien `0x1C8` @(41,45) -> `0x1C9` @(44,43) -> `0x332` @(44,47) -> tower `0x1C7` @(13,69) -> geremi `0x1BF` @(34,117). `tunnelc P2[6]` `0x34A` @(23,45); its `P1[4]` `0x360` / `0x362` do not fire (branch arms). balden's `0x1D5` latches at the `tunnelc` exit tile (60,16); its `0x5B3` self-latch does not fire. |
| Rim Elm opening | `549` at the opening commit, with `0x226` in the same beat. |

- **`korb3`'s collection group plays backwards from its gloss.** `0x403` latches on the `map03`
  overworld at the castle-approach node (72,41) *before* any collection flag, and all nine C2 flags
  (`0x43E..=0x444`, `0x459`, `0x45C`) mint together in a single `korb3` arrival burst (BGM stop -> nine
  sets -> new BGM, no load signature). The group's records are C1-retired before ever spawning.
- `ropeway` / `ropeway2` / `jiji` are walked organically in the capture corpus as well.
- Walked in this corpus **without** an organic family SET: `retock` / `retockin` (entered with `0x357`
  latched; `0x502` does not fire), `doman` (only the unpinned lead `0x379` fires; `0x3FB` does not),
  `nilboa` / `nilboa2` and `son` (entered mid-arc from loaded states; the only nilboa flag burst is a
  load frame).

**In-bracket write order (disassembly).** The playthrough cards place each remaining family between
two milestone saves; where a family writes more than once inside one bracket, the scripts fix the
order. Counting only story SET sites (clean, not a prose alias, not a developer flag-menu arm):

- **`rayman`: `0x201 -> 0x1FB -> 0x200 -> 0x1FC`, forced.** `0x201` is set by the talk record
  `P1[47]`; `0x1FB` by `P2[12]` (C2 `0x201`), `0x200` by `P2[18]` (C2 `0x1FB`), `0x1FC` by `P2[19]`
  (C2 `0x200`). Each link has one writer and each writer requires the link before.
- **`bubu2`: `0x609` then `0x3D3`, one beat.** Once `0x608` is set (the bracket before), the live
  writer is `P2[0]` (C1 `0x3D3`, C2 `0x608`), which SETs `0x609` and `0x3D3` on adjacent instructions
  (body `+0x1E` / `+0x20`). `P2[2]` carries `0x608` in its C1 and `P2[3]` is retired by `P2[0]`'s
  `0x609`.
- **retock: `0x502` before `0x33B`.** `0x502`'s writer is `retock P2[33]` (C1 `0x502`, C2 `0x357`),
  spawned only by Eliza's talk dispatch `P1[31]`, which tests `0x33B` first and diverts to her
  post-`0x33B` lines when it is set, then spawns `P2[33]` once `0x63C` (set by `P2[16]`, the first
  talk) is up. `0x33B`'s writer is `jagaroom P2[8]` (C2 `0x351`, which the `jagaroom P1[8]` actor sets
  when it spawns), and nothing there waits on `0x502`. A play that latches `0x33B` first can never
  write `0x502`; the Dohati save holds both. Full chain: `0x357 -> 0x63C -> 0x502 -> 0x33B -> 0x34F`
  (`jagaroom P2[9]`, C2 `0x33B`).
- **deroa: `0x3E1` before `0x46D`.** `P2[4]` (C1 `0x46D`, C2 `0x3E1`); `P2[5]` / `P2[6]` carry only
  their own latch.
- `retock P1[1]` / `retockin P1[1]` also write `0x33B`, `0x502` and `0x357`, but as developer
  flag-menu arms (flag-op runs ending in a `JmpRel` back to the picker), not story writers.

Pinned by `man_variant_carrier_census_disc.rs::region_gate_in_bracket_write_order`.

#### The play-order residual

What is not played organically, and why none of it leaves a question open. The generic C1 / C2
seeder drives every family.

**Arrival measured, family SETs unplayed:** `rayman`, `station`, `station3`, `bubu1` / `bubu2` and
`deroa`, each entered from a card-boot state
([`script-vm/flag-bank.md`](../../../subsystems/script-vm/flag-bank.md#what-arriving-in-a-spoke-writes)).

- No gate family fires on arrival. Each spoke writes only its own arrival latch in `0x491..0x49C` at
  entry-script `+0x18`, `map03` keeps a one-hot story-stage word in `0x56D..0x570`, and every entry
  clears the band `0x526..0x52E`.
- The chains fire only on walk-on and talk beats: `rayman`'s `0x201 -> 0x1FB -> 0x200 -> 0x1FC`,
  `bubu2`'s requires-all list, `station` / `station3` behind `taiku`'s `0x38F`, `deroa`'s
  `0x3E1`-gated descent. `rayman2` also needs flag `0x1D5`, which every ladder save from Mt. Letona on
  carries.

**Walked without an organic family SET:** `retock` / `retockin` - `0x357` is pre-latched and `0x502`
does not fire, its writer hanging off Eliza's talk loop. Captured outside the poll corpus: `doman`'s
`0x3FB` (`P2[4]`), `son`'s arrival family, and the `kor5` tail's `0x6C4` (`P2[8]`, with its `0x436`
input poked rather than played). The retock / doman / nilboa entry families are measured
([field / locomotion](../field.md)). `retock`, `doman`, `nilboa`, `son` and the `kor5` tail are walkable
from a catalogued card block; the remaining spokes are the ones no card reaches.

**Card brackets place every remaining family between two milestones.** The two playthrough cards hold
one retail save per story milestone, so a flag clear in one save and set in the next is written by
the play between them (`region_gate_card_brackets`, save-library gated).

| Flags | Between |
|---|---|
| `rayman`'s `0x201`, `0x1FB`, `0x200`, `0x1FC` | Sky Gardens and the Fire Path |
| `0x1D5` | the Fire Path and Mt. Letona |
| retock's `0x357` | Mt. Letona and Ratayu |
| `0x33B`, `0x502` | Ratayu and Dohati's Castle |
| `bubu2`'s `0x608` | Dohati and Sol Tower |
| `bubu2`'s `0x3D3` / `0x609`, doman's `0x3FB` | the Sol Tower B2 and Usha saves |
| the `kor5` tail | the two Sol Tower saves |
| `0x370` | Usha and Nivora |
| `0x378`, `0x3A6`, `0x60D` | Nivora and Zora |
| `0x38F`, `0x3A7` | Zora and Conkram |
| deroa's `0x3E1` / `0x46D..0x46F` | Rogue's Tower and Jette's Fortress |

**Two in-bracket orders are not script facts,** and neither is observable:

- **doman's `0x3FB` against bubu2's pair.** `doman P2[4]` carries only its own C1 latch, so the order
  is the route the player takes between the two scenes.
- **deroa's `0x46E` / `0x46F` against `0x46D`.** `P2[5]` and `P2[6]` carry only their own C1 latch and
  no op `0x44` in deroa spawns them, so a walk-on tile does and the order is where the player walks.
- Every reader of the three flags reads that one flag alone. `0x3FB` has no field-VM `TEST` anywhere;
  its only C1 holders are its writer `doman P2[4]` and the two ending epilogues `edbalden` / `eddoman`
  `P2[3]`, each listing `[0x3FB]` alone.
- `0x46E`'s one reader is `deroa P2[8]`, whose whole body is that test in front of `[4C 38]` (the
  camera-region query at the player's tile) and an idle loop.
- `0x46F`'s two readers are deroa's scene objects: `P0[0]` parks its object at `MoveTo 7F 7F` when the
  flag is set, and `P0[5]` takes `[4C 42]` target `-600` when it is set and `-1500` when it is clear.
- No record lists any of the three in a C2 gate, and the SCUS and overlay images carry no literal call
  of the flag helpers `FUN_8003CE08` / `_CE34` / `_CE64` with these ids. Each flag's value is pinned by
  the milestone saves on both sides of the bracket. Pinned by
  `region_gate_unordered_flags_have_no_joint_reader`.

**Measuring a spoke's arrival without a walk.** A walk-on door is an exact tile match in the `.MAP`
kind-1 trigger table, so writing the player object's position onto a door tile crosses it in about
ninety vsyncs
([`autorun_w5a_poke_walk.lua`](../../../../scripts/pcsx-redux/autorun_w5a_poke_walk.lua); door tiles come
from each `.MAP`'s `+0x10000` / `+0x12000` gate rows). A door that opens a Yes / No picker takes one
confirm press on top. Paired with the single-flag write watch
([`autorun_w5a_flag_watch.lua`](../../../../scripts/pcsx-redux/autorun_w5a_flag_watch.lua)) that is one
run per spoke from a card block that reaches its region; it measures arrival, never the walk. A flag
written every other frame from an entry script's per-frame body is a one-hot selector or a position
predicate, not a progress latch (`chitei2`, `conc`;
[`script-vm/flag-bank.md`](../../../subsystems/script-vm/flag-bank.md#a-system-flag-can-be-a-live-position-test-not-progress)).

### Spine flag `0x482` (Drake mist-wall) writer

*Status:* resolved - writer-less. Evidence: `capture`.

**No writer ever fires**: the `map01` P2[34..36] C1 spawn-block never latches, and wall despawn is not
flag-driven.

- Byte write-watch on `0x800857E8` (`autorun_flag_writer_watch.lua`) across the whole post-Zeto beat
  (battle exit, mist-clear FMV, `map01` arrival): the only write to the byte is the SET helper
  re-latching `0x484` (store `FUN_8003CE08+0x28`, `ra 0x801E3598`); `0x482` never flips.
- Every catalogued state through the Karisto era holds it clear (neighbours `0x484..0x487` at `0x0F`),
  and all 37 census sites stay `DESYNCED`.
- Only an engine-side C1-latch-on-fire (pad-walk into a wall) could give the flag a role.

### Flag `0x63A` - the vell/vozz `P2[7]` gate with NO script writer

*Status:* resolved - script writers exist. Evidence: `capture`.

- Under the retail-frame scene windows the census shows eight **clean** sites: Set / Clear pairs in
  the rikuroa post-Caruban variant MAN (PROT 0157 P2[29]/[30], op `0x56`/`0x66`), rikuroa2 (PROT 0122
  variant), retockin (PROT 0281 P2[7]/[8]) and edretoin (PROT 0800 P2[7]/[8]).
- These are late-game beats, so the vell/vozz `C1=[0x63A, 0x7]` spawn-block passes for the whole first
  visit.
- Retail states corroborate: `0x63A` reads clear through the Karisto era while its bank byte already
  holds `0x0C` (`0x63C`/`0x63D` set).
- The byte for `0x63A` is `0x80085758 + (0x63A >> 3) = 0x8008581F` (not `0x800858C7`).

### cave01 P2[16] spawner - the slot-counted interact chain

*Status:* resolved. Evidence: `capture`.

The ungated `0x15D` setter `P2[16]` is spawned by `P2[12]` once a slot counter reaches 8, and each
creature interaction bumps the counter. PROT cites are the extraction frame (cave01 = PROT extraction
38).

| Record | Role | Bytes / offsets |
|---|---|---|
| `P2[16]` (global `0x1E`) | sets `0x15D`, ungated | `51 5D` at body `+0x22`, MAN `0x3C10` |
| `P2[12]` (global `0x1A`) | bumps slot 0, gates and spawns `P2[16]` | opens `4C CB 00 01 00` (slot 0 += 1); gate `4E 00 50 08 00 06 00` at `+0x15`; `44 1E` at body `+0x1C`, MAN `0x35B9` |
| `P1[3..7]` | the five creature-interact scripts; each spawns `P2[12]` once per interaction | `44 1A` at the first-interact branch tail: `P1[3]` `+0x2CC` = MAN `0x1CE4`, siblings at `0x1FCC` / `0x22B6` / `0x259E` / `0x2888` |
| `P1[2]` | lead-NPC ladder record testing `0x15E`/`0x15D`/…/`0x157`; zeroes slot 0 | `4C CA 00 00 00` at `+0x0C` |

- **The gate** is an op-`0x4E` **sub-5 slot-table compare**: while slot `0x801C6460[0]` < 8 it skips
  forward past the spawn (to the `0x166`→`0x167`→`0x168` progressive counter at `+0x20`); at 8 it
  falls into the `44 1E`.
- **Why the count reaches 8.** The per-NPC talked latches `0x161..0x165` are re-cleared inside the
  interact scripts (`P1[3]` `+0x82..+0x8A`), so interactions repeat.
- Every op-`0x4E` sub-op `0..9` is a compare:
  [the 0x4E details](../../re-do-not-re-walk/battle.md#op-0x4e-sub-op-family---every-sub-op-09-is-a-compare).

### 0x4C 0x51 byte +3 reconcile - facing wins; no motion-bytecode synthesis

*Status:* resolved. Evidence: `disassembly`.

- **`4C 51` case-1** (dispatcher `overlay_0897_801de840.txt`, case 5 sub 1) consumes byte `+3`
  **only** as `[bit7 -> actor render flag 0x1000000 (special model) | low nibble -> +0x26 =
  heading LUT 0x80073F04[b & 0xF]]`. The op carries **no speed operand**: byte `+4` is the
  move-anim id written to `+0x5C` (consumed by the anim-stream stepper `FUN_800204F8`);
  non-player targets also get the `+0x8C/+0x8D` current-tile bookkeeping, and the trailing
  `FUN_801D81E0` is an active-list relink (the unlink/relink pair `FUN_800204A4` /
  `FUN_80020454`), not a bytecode builder.
- The `depth & 7` base-step selector belongs to the **walk-kernel op `0x47`'s own third
  operand**: `FUN_8003774C` case `0x47` computes `4 << (b & 7)` (per-frame step
  `0x80 * dt / that`) with the high nibble an approach-mode selector; ops `0x37`/`0x41` encode
  their base step as `(op0 >> 5 & 4) | (op1 >> 6)` of their own two operand bytes
  (`ghidra/scripts/funcs/8003774c.txt`).
- There is **no motion-bytecode synthesis step**: the field-VM yield-class ops
  `0x37`/`0x41`/`0x47` (and `0x38` with a nonzero duration) park the current instruction
  pointer at actor `+0x94`, zero the progress cursor `+0x54` and set actor flag `0x400`
  (dispatcher cases `0x37/0x41`, `0x38`, `0x47`), and `FUN_8003774C` interprets the record
  bytes **in place** - it even resolves the field VM's `0x80` extended-target convention
  (`0xF8` player / `0xFB` world-map entity / placement id vs actor `+0x50`).

Port: `placement_glide_speed` derives the base step from the real `0x37`/`0x41`/`0x47` yield operands
(`placement_yield_step`) and the tail-section-1 wander ops (`placement_wander_step`), with the
facing-nibble reading kept only as a documented last-resort heuristic; `4C 51` byte `+3` sets facing +
the special-model flag only (`placement_initial_facing`). Owning page:
[field-locomotion.md](../../../subsystems/field-locomotion.md) § NPC initial facing / § NPC glide speed.
