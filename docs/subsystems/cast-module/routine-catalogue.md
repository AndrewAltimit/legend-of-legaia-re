# Cast modules: routine catalogue

Part of [cast modules](../cast-module.md). This page lists every routine in the 64 module images: the stagers first, then the tick bodies by family. The bodies reached through a trampoline continue on [their own page](routine-catalogue-bodies.md).

<a id="the-band-as-a-port-worklist"></a>

Every routine in the band is one of three things:

- the **tick** or the **stager**, the two routines PROT 0898's tables name for each module;
- a body that one of those reaches;
- an artefact: a null stager, an unreferenced routine, or residue inherited from another image.

Every image loads at the same base, so an address names a routine only together with its image. The "Owner" column gives the image whose 0898 table row or own trampoline names the address, established from the bytes.

## Stagers

A stager is the routine a move script calls through opcode `0x20` to spawn a cast's effect records, and `a1` selects one of its arms. The table lists the rows of the stager table `0x801F6734` and the bodies beside them. The last column says how the port treats the routine:

| Verdict | Meaning | Where it is recorded |
|---|---|---|
| **DATA** | an arm switch on `a1` whose arms only call `FUN_80021B04` / `FUN_80050ED4` / `FUN_801DFDF0` / `FUN_80024E80` with a module-resident record pointer and a scale literal. The spawn pool produces its whole output, so nothing needs porting | a scope row under `[slot_b_spawn_stagers]` in `scripts/ci/port-catalog-ignore.toml` |
| **PORT (spawn-only)** | the same shape, ported by hand. The engine runs the arms one by one and seats each spawn call on the arm and pass that makes it, not the whole record set at once. The routine writes no simulation state | `cast_module_ticks`' `*_stager_spawns` modules, each with a `// PORT:` tag and none on the ignore list |
| **PORT** | reads or writes simulation state: a damage roll with the HP clamp, the staged-clip bytes, `ctx+0x279`, `ctx+0x278`, the victim's fields | `cast_module_ticks` |
| **SCOPE-IGNORE** | no code to port: six null stagers and PROT 0909's three unreferenced routines (the table lists the one beside the stager) | scope rows under `[slot_b_cast_module]` |

`crates/overlay-images/tests/cast_module_data_rows_real.rs` checks the spawn-only shape against the disc for every DATA and PORT (spawn-only) row, and for PROT 0912's stager `0x801F835C`. Each routine must frame-match in its owning image, have the spawn count given below and call no damage wrapper.

| VA | Owner | Routine | Verdict |
|---|---|---|---|
| `801F6A14` | 957 (`summon_effect_table`) | cast tick body via the trampoline; damage roll (resist); writes HP `+0x14C`, staged `+0x1DA`, restage `+0x1DC`, `ctx+0x278`, phase `ctx+0x279` | PORT |
| `801F74E4` | 960 (`cast_plasma_strike`) | cast tick body via the trampoline; damage roll (bypass); writes `+0x0C`, HP `+0x14C`, `+0x1DA`, `+0x1DC`, `ctx+0x278`, `ctx+0x279` | PORT |
| `801F798C` | 957 (`summon_effect_table`) | cast tick body via the trampoline; writes HP `+0x14C`, `+0x10`, `+0x1DA`, `+0x1DC`, `+0x225`, `ctx+0x279` | PORT |
| `801F81DC` | 951 (`cast_chaos_flare`) | spawn stager, 4 spawn calls | DATA |
| `801F81DC` | 910 (`summon_swordie`) | per-slash damage applier, three `jal`s from the tick; rolls `FUN_801DD0AC(0x12, 7)`, run-time cap, writes HP `+0x14C`, `+0x1DA`, `+0x1DC` | PORT |
| `801F8EAC` | 904 (`summon_theeder`) | spawn stager, 1 spawn call (residue in 908, 910) | DATA |
| `801F6A0C` | 952 (`cast_bloody_horns`) | cast tick body (`0xB8`, Astral Slash), 5 phase arms; arms 2..4 arm the module camera and hold both pairs; writes `+0x1DA`, `+0x1DC`, anim rate `+0x21D`, `ctx+0x279`, strike cursor `ctx+0x15`; no damage site ([astral Slash rolls no wrapper](damage.md#astral-slash-rolls-no-wrapper)) | PORT |
| `801F6DD8` | 958 (`cast_blazing_slash`) | cast tick body via the trampoline; damage roll (bypass); writes HP `+0x14C`, `+0x1DA`, `+0x1DC`, `ctx+0x278` | PORT |
| `801F6EDC` | 945 (`cast_water_column`) | cast tick body via the trampoline; damage roll (resist); writes HP `+0x14C`, status `+0x16E`, `+0x1DA`, `+0x1DC` | PORT |
| `801F7F2C` | 944 (`cast_guilty_cross`) | spawn stager, 3 spawn calls (residue in 945) | PORT (spawn-only) |
| `801F8118` | 942 (`cast_power_up`) | spawn stager, 2 spawn calls (residue in 943) | DATA |
| `801F8504` | 948 (`cast_cross_beam`) | spawn stager, 1 spawn call (residue in 949) | DATA |
| `801F8578` | 919 (`summon_spoon`) | spawn stager, 4 spawn calls (residue in 920) | DATA |
| `801F86B0` | 960 (`cast_plasma_strike`) | spawn stager, 2 spawn calls (residue in 961) | DATA |
| `801F74B4` | 939 (`cast_spore_gas`) | null stager | SCOPE-IGNORE |
| `801F75BC` | 949 (`cast_water_crystals`) | frameless stager, `sltiu a1, 8`, 0 spawn calls; writes the **victim**'s `+0x0C` and anim rate `+0x21D` | PORT |
| `801F769C` | 943 (`cast_curse`) | spawn stager, 3 spawn calls | DATA |
| `801F76C4` | 946 (`cast_call_wave`) | spawn stager, 5 spawn calls | PORT (spawn-only) |
| `801F7740` | 906 (`summon_gizam`) | spawn stager, `sltiu a1, 7`, 4 spawn arms; writes `+0x0C`, `ctx+0x279` | PORT |
| `801F776C` | 945 (`cast_water_column`) | spawn stager, 2 spawn calls | DATA |
| `801F7820` | 924 (`stager_ultimate_rave`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F7850` | 937 (`cast_hyper_lightning`) | spawn stager, 5 spawn calls; each ray's spin, roll and height on `rand()` draws | PORT |
| `801F78A4` | 961 (`cast_dead_end_crisis`) | spawn stager, 6 spawn calls | PORT (spawn-only) |
| `801F78F8` | 947 (`cast_v_windhash`) | null stager | SCOPE-IGNORE |
| `801F7948` | 909 (`summon_viguro`) | framed routine no table names and nothing references | SCOPE-IGNORE |
| `801F7A80` | 914 (`summon_gola_gola`) | spawn stager, `sltiu a1, 6`, 2 spawn calls | PORT (spawn-only) |
| `801F7AB8` | 938 (`cast_chaos_breath`) | spawn stager, 3 spawn calls | PORT (spawn-only) |
| `801F7AE8` | 925 (`summon_spikefish`) | spawn stager, 3 spawn calls | PORT (spawn-only) |
| `801F7AF4` | 909 (`summon_viguro`) | spawn stager, `sltiu a1, 7`, 2 spawn calls; writes `+0x0C`, `+0x1DA`, target `+0x1DD`, `ctx+0x279` | PORT |
| `801F7B74` | 965 (`cast_doomsday`) | spawn stager, 2 spawn calls | PORT (spawn-only) |
| `801F7BA0` | 952 (`cast_bloody_horns`) | null stager | SCOPE-IGNORE |
| `801F7BD0` | 936 (`cast_hyper_crush`) | spawn stager, 4 spawn calls; each ray's spin and roll on `rand()` draws | PORT |
| `801F7DB0` | 941 (`cast_steal`) | spawn stager, `sltiu a1, 5`, 2 spawn calls | DATA |
| `801F7EA4` | 930 (`summon_horn`) | spawn stager, `sltiu a1, 7`, 8 spawn calls | PORT (spawn-only) |
| `801F7EC4` | 956 (`cast_water_hazard`) | spawn stager, 5 spawn calls | DATA |
| `801F7FA8` | 907 (`summon_nighto`) | spawn stager, 2 spawn calls, called by its own parts; writes into the parts it seats and into a record's bytes | PORT |
| `801F7FE8` | 911 (`summon_orb`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F800C` | 921 (`summon_iota`) | spawn stager, 2 spawn calls | PORT (spawn-only) |
| `801F8078` | 905 (`summon_stager_x83`) | spawn stager, 2 spawn calls | PORT (spawn-only) |
| `801F813C` | 962 (`cast_blade_breath`) | spawn stager, 3 spawn calls | PORT (spawn-only) |
| `801F81A0` | 963 (`cast_genocidal_cannon`) | spawn stager, 4 spawn calls; arm 2 a fade | PORT (spawn-only) |
| `801F81E8` | 920 (`summon_slippery`) | null stager | SCOPE-IGNORE |
| `801F8208` | 950 (`cast_rolling_flare`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F8250` | 959 (`cast_megaton_press`) | spawn stager, `sltiu a1, 6`, 11 spawn calls | DATA |
| `801F82CC` | 940 (`cast_glare_divide`) | null stager | SCOPE-IGNORE |
| `801F82D8` | 917 (`summon_barra`) | spawn stager, `sltiu a1, 5`, 3 spawn calls | PORT (spawn-only) |
| `801F8310` | 908 (`summon_zenoir`) | spawn stager, 5 spawn calls, called by its own parts; writes into the parts it seats | PORT |
| `801F835C` | 912 (`summon_freed`) | spawn stager, 3 spawn arms and a fade, called by its own parts; writes into the parts it seats | PORT |
| `801F84A4` | 932 (`summon_meta`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F85A8` | 927 (`summon_juggernaut`) | spawn stager, `sltiu a1, 9`, 7 spawn calls; damage roll (shared); writes HP `+0x14C` | PORT |
| `801F85D4` | 954 (`cast_fatal_decision`) | null stager | SCOPE-IGNORE |
| `801F864C` | 913 (`summon_nova`) | spawn stager, `sltiu a1, 6`, 3 spawn calls | PORT (spawn-only) |
| `801F8748` | 933 (`summon_terra`) | spawn stager, 2 spawn calls | PORT (spawn-only) |
| `801F88F8` | 916 (`summon_aluru`) | spawn stager, `sltiu a1, 8`, 7 spawn calls | DATA |
| `801F89D4` | 910 (`summon_swordie`) | spawn stager, `sltiu a1, 5`, 1 spawn call | PORT (spawn-only) |
| `801F8AB0` | 918 (`summon_kemaro`) | spawn stager, `a1` arms 0..2, 3 spawn calls (the last a 16-iteration loop); keeps arm 0's handle in `0x801F92C4` | PORT (spawn-only) |
| `801F8ADC` | 931 (`summon_jedo`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F8B90` | 923 (`summon_gilium`) | spawn stager, 3 spawn calls; writes `ctx+0x278` | PORT |
| `801F8BF8` | 964 (`cast_element_change`) | spawn stager, 2 spawn calls | DATA |
| `801F8C30` | 929 (`summon_mule`) | spawn stager, `sltiu a1, 9`, 10 spawn calls | PORT (spawn-only) |
| `801F8D30` | 958 (`cast_blazing_slash`) | spawn stager, 7 spawn calls | PORT (spawn-only) |
| `801F8D64` | 966 (`cast_evil_seru_magic`) | spawn stager, `sltiu a1, 9`, 7 spawn calls; damage roll (resist); writes HP `+0x14C`, `+0x1DA`, `+0x1DC` | PORT |
| `801F8E68` | 928 (`summon_palma`) | spawn stager, `sltiu a1, 7`, 12 spawn calls | PORT (spawn-only) |
| `801F90E4` | 922 (`summon_puera`) | spawn stager, 0 spawn calls; writes `ctx+0x278` | PORT |
| `801F92AC` | 934 (`summon_ozma`) | spawn stager, 11 spawn calls | PORT (spawn-only) |
| `801F7F34` | 915 (`summon_mushura`) | spawn stager, two arms sharing one `jal` and two record pointers | PORT (spawn-only) |
| `801F7FF0` | 935 (`cast_earthquake`) | spawn stager, arm 0 only, 1 spawn call | DATA |
| `801F9370` | 955 (`cast_white_shield`) | spawn stager, 1 spawn call | DATA |
| `801F99F4` | 957 (`summon_effect_table`) | spawn stager, `sltiu a1, 5`, 3 spawn calls | DATA |

A null stager is only `jr ra` + `nop`. Four of the PORT rows have an arm map recovered from the bytes, because their head is a word table: the stagers of PROT 0906, 0909 and 0949, and the Astral Slash tick of PROT 0952.

## Tick bodies

<a id="tick-bodies"></a>

Every body in this section is ported unless its row says otherwise, and `World::run_cast_module_code` runs them. Sizes are the frame-matched extent in the owning image. "Wrapper calls" counts the `jal`s to the damage-roll wrappers `FUN_801DD0AC`, `FUN_801DD4B0` and `FUN_801DD6B4`.

### Player Seru magic (PROT 0903..0913)

<a id="the-player-seru-bands-tick-bodies-are-code-not-data"></a>

Each of the eleven `0x801CF4EC` arms for ids `0x81..=0x8B` calls a full tick body. (A DATA verdict in the table above covers a module's stager only, not its tick.)

| Id | PROT (spell) | Tick | Size | Wrapper calls | HP `+0x14C` stores | Stage `+0x1DA` stores | Phase stores (literal + register) |
|---|---|---|---|---|---|---|---|
| `0x81` | 903 `summon_gimard` (Gimard) | `0x801F69D8` | 3396 B | 1 | 1 | 3 | 4 (2 + 2) |
| `0x82` | 904 `summon_theeder` (Theeder) | `0x801F69D8` | 6020 B | 1 | 1 | 3 | 6 (4 + 2) |
| `0x83` | 905 `summon_stager_x83` (Vera) | `0x801F69D8` | 5792 B | 0 | 1 | 3 | 4 (3 + 1) |
| `0x84` | 906 `summon_gizam` (Gizam) | `0x801F69F4` | 3404 B | 1 | 1 | 4 | 8 (5 + 3) |
| `0x85` | 907 `summon_nighto` (Nighto) | `0x801F69E8` | 5568 B | 0 | 1 | 2 | 10 (9 + 1) |
| `0x86` | 908 `summon_zenoir` (Zenoir) | `0x801F69D8` | 6456 B | 3 | 3 | 10 | 6 (0 + 6) |
| `0x87` | 909 `summon_viguro` (Viguro) | `0x801F69F4` | 3924 B | 1 | 1 | 4 | 6 (3 + 3) |
| `0x88` | 910 `summon_swordie` (Swordie) | `0x801F69EC` | 4652 B | 0 (+1) | 0 (+1) | 3 (+2) | 5 (3 + 2) |
| `0x89` | 911 `summon_orb` (Orb) | `0x801F69D8` | 5648 B | 0 | 1 | 1 | 3 (3 + 0) |
| `0x8A` | 912 `summon_freed` (Freed) | `0x801F69D8` | 6532 B | 1 | 1 | 3 | 6 (4 + 2) |
| `0x8B` | 913 `summon_nova` (Nova) | `0x801F69F0` | 7260 B | 1 | 1 | 4 | 5 (1 + 4) |

`(+n)` on 0910's row is what its callee `0x801F81DC` adds
([the three clamp shapes](damage.md#the-three-clamp-shapes)). The image labels are those of `static-overlays.toml`, kept so that filenames stay stable. `summon_stager_x83` is Vera ([spell table](../../formats/spell-table.md)), whose tick restores HP and cures status and so calls no wrapper.

Live RAM confirms the arm pairing and the entry addresses. A probe that decodes the `jal` in each 16-byte `0x801CF4EC` arm reads the same eleven targets. PROT 0907 enters at `0x801F69E8` with `ra = 0x801F1F84` (stub 4 + 8), 0910 at `0x801F69EC` with `ra = 0x801F1FB4`, and 0911 at `0x801F69D8` with `ra = 0x801F1FC4`.

The ports are in `seru_magic_ticks`: `gimard_tick`, `theeder_tick`, `vera_tick`, `gizam_tick`, `nighto_tick`, `zenoir_tick`, `viguro_tick`, `swordie_tick` with `swordie_slash`, `orb_tick`, `freed_tick` and `nova_tick`, plus PROT 0919's `spoon_cure_sweep`. The module heal amounts `vera_heal_amount`, `orb_heal_amount` and `spoon_heal_amount` are in `battle_formulas`. The damage is applied once, at `World::cast_spell_on_slots_prepaid`, with the module's magnitudes passed in (Vera's `level * 0x20 + 0xE0`, Orb's `(level << 6) + 0x1C0`), so no body applies HP twice.

<a id="healing-casts-and-numerals"></a>

#### Numerals on heals

A module that restores HP shows no number over its target. Vera's arm 9 stores `+0x14C += heal` and `+0x10 = -heal` (`0x801F7CFC` / `0x801F7D0C`), and the HP readout then rolls up by itself. None of the three healing images (PROT 0905, 0911, 0919) calls the popup routine `FUN_801F44A0`, which every damaging module calls beside its HP write. The `0x83` and `0x89` recordings show the readout roll and no number. The port omits its heal popup for these casts.

#### Numerals on row sweeps

A row sweep raises each number on the pass that rolls it. The three trampoline-arm sweeps call the popup routine once per swept seat, on the raw wrapper roll, between the roll and the clamp:

| Sweep | Sites |
|---|---|
| PROT 0941 `0xB9` | `jal 0x801dd4b0` / `jal 0x801f44a0` at `0x801F6FAC..0x801F6FC0` |
| PROT 0950 `0xAB` | `0x801F770C..0x801F7720` |
| PROT 0956 `0x71` | `0x801F78D0..0x801F78E4`, the other leg's at `0x801F7A40` |

The tick applies the HP here and the port's later fold is skipped, so the port raises the numerals from the tick as well (`World::push_sweep_popups`). In retail's recording of Water Hazard the three numbers stay over the party through the whole of arm 3. An audit of the arm in which each seat's HP changes finds every other cast of the enemy set applying its hit on retail's arm. Grade `disassembly` + `capture`.

### Other directly-called ticks

| Tick | Owner | Reached from | Phase arms | Damage |
|---|---|---|---|---|
| `0x801F6A00` | 925 (`summon_spikefish`) | `0x801CF4EC` row 22 | `sltiu a0, 0x0A` -> 10, table at file `+0` | none |
| `0x801F6A18` | 924 (`stager_ultimate_rave`) | row 21 | `sltiu a1, 0x0C` -> 12, table at `0x801F69E8` | none; the finale arm zeroes `+0x14C` outright |
| `0x801F6A3C` | 922 (`summon_puera`) | row 19 | `sltiu a0, 0x19` -> 25 | `FUN_801DD0AC(0x12, 7)` at `0x801F8E1C`, shape A |
| `0x801F6A84` | 927 (`summon_juggernaut`) | row 24 | `sltiu a1, 0x1D` -> 29 | `FUN_801DD0AC(0x12, 7)` at `0x801F7E0C`, shape A (`sltu a0, s1`) |
| `0x801F6C70` | 918 (`summon_kemaro`) | row 15 | `beq` / `slti` chain, literals `1 ..= 0x14` + `0xFF` | `FUN_801DD0AC` at `0x801F87A4`, shape A |
| `0x801F6A10` | 949 (`cast_water_crystals`) | `0x801CF56C` row 14 | `sltiu v1, 6` -> 6 | `FUN_801DD4B0(0xC0)` at `0x801F7318`, shape A |

The summon-branch wrapper `FUN_801DD0AC(0x12, 7)` can kill: the ticks of PROT 0922 and 0927 pair it with clamp shape A. PROT 0918's damage arm also credits a kill. Past the clamp it increments the word at `+0x664` of the caster's per-character record in the `0x80084140 + n * 0x414` block (`0x801F87D4..0x801F881C`).

The summon ticks of PROT 0914..0917, 0920, 0921, 0923 and 0928..0934 are ported as directors, not as tick bodies. A director carries the whole phase chain of its module ([summon-creature directors](notes-summon-creatures.md)), and the band applies the damage on the director's hit arm.

### Twelve capture-class bodies with full ports

<a id="the-twelve-bodies-the-trampoline-map-names"></a>

Each of these bodies is a complete cast behind one trampoline arm, ported in `cast_module_ticks`:

| Body | Owner | Action id | Size | Phase bound | Damage |
|---|---|---|---|---|---|
| `0x801F726C` | 938 | `0x4E` Chaos Breath | 2004 B | `beq` / `slti` chain | `FUN_801DD4B0(0x274)` at `0x801F77C0`, shape A, party row |
| `0x801F69EC` | 938 | `0xB7` Mystic Circle | 2176 B | `sltiu 5`, table `0x801F69D8` | `FUN_801DD4B0(0x309)` at `0x801F70EC`, shape A, party row |
| `0x801F6A20` | 951 | `0x36` Chaos Flare | 3528 B | `sltiu 0x0C`, table `0x801F69D8` | `FUN_801DD4B0(0x3A0)` at `0x801F7414`, shape A |
| `0x801F77E8` | 951 | `0x5B` Scythe Wind | 2436 B | `sltiu 6`, table `0x801F6A08` | `FUN_801DD4B0(0x80)` at `0x801F7F88`, shape A |
| `0x801F7118` | 952 | `0x5C` Bloody Horns | 2576 B | `sltiu 7`, table `0x801F69F0` | `FUN_801DD6B4(0x1D0)` at `0x801F7948`, shape A |
| `0x801F69D8` | 965 | `0xB6` Doomsday | 4420 B | `beq` / `slti` chain | `FUN_801DD4B0(0x600)` at `0x801F77B4`, shape A, party row |
| `0x801F8F0C` | 955 | `0x60` White Shield | 920 B | `beq` / `slti` chain | none: a defence buff |
| `0x801F86A4` | 955 | `0x6E` Kiss of Death | 2152 B | `beq` / `slti` chain | no wrapper; a coin flip, a status mark and a literal `-1` HP |
| `0x801F7FA4` | 955 | `0x6F` Melt Spray | 1792 B | `beq` / `slti` chain | none: a five-stat debuff |
| `0x801F767C` | 955 | `0x70` Terror Scream | 2344 B | `beq` / `slti` chain | none: takes the victim's turn |
| `0x801F7158` | 955 | `0x72` Power Charge | 1316 B | `beq` / `slti` chain | none: an ATK buff |
| `0x801F6A28` | 955 | `0x73` Void Accessories | 1840 B | `beq` / `slti` chain | none: strips an equipped accessory |

`0x801F69EC` runs `0x880` bytes to where the `0x4E` body opens, and 0965's
`0x801F69D8` runs `0x1144` bytes from the load base to where its trampoline
begins. The 0955 bodies' writes are under
[stat-block writers](damage-draws.md#the-four-prot-0955-bodies-that-write-no-damage).

### Chaos Breath

Dohati's Chaos Breath draws the party toward him, hits every member and uses up his AP gauge.

#### Gauge cost

Monster `0x8A` picks the breath once its own `+0x170` gauge passes `0x31`, and the pick clamps the gauge to `0x32` (`FUN_801E9FD4`, `0x801EB960..0x801EB984`). Arm 3 spends it. Every seat the sweep hits re-arms the module timer `0x801F8040` to `0x32` (`0x801F7880`), and arm 3 takes that timer out of the caster's `+0x170` one frame step at a time (`0x801F793C..0x801F7978`). The cast leaves the gauge at zero, and the monster can use the breath again only after it has taken more damage. The timer stops on zero: a pass with less than its step left spends the rest and stores `0` (`0x801F7930..0x801F7944`), so the word never goes negative.

The drain is visible. Dohati's arm of the actor pass writes his node scale `+0x72` and radius `+0x58` from the gauge every frame ([battle](../battle.md)), so he shrinks over arm 3 as the gauge empties. RAM images of the arm hold the scale at `3768` and then, twenty vsyncs later, `2949`.

The port spends the gauge one step a pass off the director's word (`CaptureCamArm::caster_gauge_drain`), and only after a sweep that hit a seat. Spent all at once, the gauge would drop Dohati to half size on the sweep's pass. `dohaty_dohati_chaos_breath`'s arm 3 reads `.950` against `.936` on both seats. Grade `disassembly` + `capture`.

<a id="push"></a>

#### Pull toward the caster

Arm 1 moves each party seat toward the caster by `(table * 2 * step) >> 12` on each plane lane, once a pass (`0x801F74E8..0x801F7554`). The heading is the bearing from the caster to the seat plus a half turn (`jal 0x80019B28` at `0x801F74D4`, `addiu v0,v0,0x800` at `0x801F74DC`). The shift truncates, so moving by `2` on each one-vsync tick would move a seat about half of retail's distance on a step-4 pass. The capture-camera differential compares the pair at every step.

#### Wait for the party

The last arm waits for the party to get up. Once arm 3's timer reads `0`, the body checks every `ctx[+0]` party seat before it stores `0xFF` (`0x801F797C..0x801F79F4`). A live seat must be back on idle (`+0x1D9 == 0`) and a downed one on the down clip `8`. Doomsday's arm `0x0C` and Neo Star Slash's arm 6 (PROT 0960, `0x801F7404..0x801F7484`) make the same check.

The port applies the same per-seat rule to all three (`World::capture_party_settled`). Chaos Breath and Neo Star Slash hold on the band (`gated_hit_arm`, the chain arm's `ChainSettle::PartyRow`), and Doomsday holds in its director.
