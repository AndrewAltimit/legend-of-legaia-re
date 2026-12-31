# Controller library and battle rumble

Part of [audio](../audio.md): the `0x801CE628` cluster beside libspu, which is the controller
library libpad, and the controller vibration battles drive through it.

<a id="not-ssapi-the-0x801ce628-cluster-is-libpad"></a>

## The libpad cluster

`0x801CE628` is libpad's two-port driver-context array: stride `0xF0`, `0x1E0` bytes in total, one
context per controller socket. Every entry that resolves a context through the `_DAT_801CE564`
hook is a libpad API call. Nothing in the cluster touches an SPU register, a VAB or a voice key.
It is documented under audio because the `0x8006C000..0x8006F000` band also holds libspu / libsnd
code, and because its hooks over an array of records with a state byte resemble a sequencer worker
table.

The identification starts from the controller + memory-card init `FUN_8001D230`, which `bzero`s
`0x44` = 2 x `0x22` bytes at `0x800840F8` and passes the halves to `FUN_8006E2B4`
(`addiu a1,a0,0x22`). Those are the two buffers the pad pump `FUN_8001822C` decodes as
`[status][type nibble][buttons: inverted u16]`, port 1 at `+0x22`/`+0x23`.

| Function | PsyQ entry | What the instructions show |
|---|---|---|
| `FUN_8006E2B4(buf0, buf1)` | `PadInitDirect` | Clears `0x1E0` = 2 x `0xF0` at `0x801CE628`, stores `buf0`/`buf1` at each context `+0x30`, seeds each report buffer `[0] = 0xFF` / `[1] = 0`, and fills the six bytes at context `+0x5D` with `0xFF` - the actuator-alignment table's unassigned default. |
| `FUN_8006CE30(socket, table, len)` | `PadSetAct` | **Three** arguments: `a0` passes through untouched into the context resolver, `a1`/`a2` are forwarded to `FUN_8006D7B4`. Ghidra's C drops `param_1`. |
| `FUN_8006D7B4(ctx, table, len)` | `PadSetAct` inner | `ctx[+0x28] = table`, `ctx[+0x34] = (u8)len` - the per-port actuator buffer pointer and its length. |
| `FUN_8006CDB0(socket, align)` | `PadSetActAlign` | Two arguments, tail-calling `FUN_8006DDC8`: stores `align` at `ctx+0x20`, installs trampolines at `ctx+0x14`/`+0x18`, sets the port state byte `ctx+0x46 = 1`. |
| `FUN_8006CA7C(socket)` | `PadGetState` | Tests the report buffer's status byte through `ctx+0x30`, then normalises the port state byte `ctx+0x49` (`3 → 1`, `2 → 1`, `6 → 4`). |
| `FUN_8006CB3C(socket, term, offs)` | `PadInfoMode` | `term = 4` returns the id-table length `ctx+0xE3` when `offs < 0`, else `((u16 *)ctx[0])[offs]` bounds-checked against it - `InfoModeIdTable`'s contract verbatim. `1` → byte `+0xE8`, `2` → u16 `+0xE6`, `3` → byte `+0xE4`, `0x64` → u32 `+0x4C`. |
| `FUN_8006D1E0` / `FUN_8006D2AC` | `PadStartCom` / `PadStopCom` | Mirrored pair inside a BIOS critical section: `ChangeClearRCnt(3, 0)` against `(3, 1)`, hooking / unhooking the `_DAT_801CE540` vector. `FUN_8006C9E4` / `FUN_8006CA04` are their argument-free shims. |
| `FUN_8006E600(ctx)` | actuator payload build | Clears the 6-byte staging area `ctx+0x57`, bails when the extended-mode offset `ctx+0xE6` or the act-table pointer `ctx+0x28` is zero, clamps the act length `ctx+0x34` to `6`, and maps the caller's actuator values through the align table at `ctx+0x5D` into the outgoing poll packet. |
| `FUN_8006E46C(ack)` | per-port service step | Advances the port cursor `_DAT_8007B2B4` by one `0xF0` context from the base `_DAT_8007B2A8` and services it via `FUN_8006E9C0` / `FUN_8006EC24`. |
| `FUN_8006DAAC(ctx)` | per-port state dispatch | Branches on the port state byte `ctx+0x46` into `FUN_8006E0A0` / `_E0C0` / `_E0E0` / `_E100`, passing `ctx+0x47`. |
| `FUN_8006D2F0` | per-port transfer kick | Latches `_DAT_8007B2C4` into the cursor, calls `FUN_8006D358` on `base + idx*0xF0`, and on failure invokes the installed callback `_DAT_801CE560` with `0xFFFF`. |
| `FUN_8006CF9C` | hook installer | `_DAT_801CE544 = FUN_8006D030`, `_DAT_801CE548 = FUN_8006CFC8`; called at the tail of `PadInitDirect`. |

The surrounding code is consistent with this:

- BIOS thunks: `FUN_8005FD68` = `ChangeClearPAD` (B0 `0x5B`), called by `FUN_8006EE8C` /
  `FUN_8006EEE0` to hand the pad from the BIOS handler to the direct driver; `FUN_8005FD78` =
  `ChangeClearRCnt` (C0 `0x0A`); `FUN_8006EF48` / `FUN_8006EF58` / `FUN_8006EF68` = `InitCARD` /
  `StartCARD` / `StopCARD` (B0 `0x4A` / `0x4B` / `0x4C`); `FUN_80056618` = `_bu_init` (A0 `0x70`).
- `FUN_8001D230`'s eight `OpenEvent` / `EnableEvent` pairs on classes `0xF4000001` / `0xF0000011`
  (specs `0x0004` / `0x8000` / `0x0100` / `0x2000`, mode `0x2000`, no handler) are the
  **memory-card** event set, not SPU or DMA interrupts.
- The records do not fit a sequencer, although they have a `0xFF` idle fill and a per-record state
  byte. `ctx+0x30` is the button report `FUN_8001822C` decodes, `FUN_8006CB3C`'s `term = 4` branch
  is an id-table query with no sequencer analogue, and the record count is 2, the number of
  controller sockets.

<a id="consequence"></a>

## Rumble words

The per-frame kernel `FUN_80018DB0` drives the controller's vibration motors. It writes
`DAT_800915DA` / `DAT_800915DB`, port 0's two actuator bytes ([`80018DB0`
row](../../reference/functions/audio.md),
[settled](../../reference/re-settled-threads/audio.md#fun_80018db0-is-a-rumble-cadence-not-an-audio-one)).
Its inputs `gp+0x614` / `gp+0x618` (`gp = 0x8007B318`) are the absolute words `_DAT_8007B92C` /
`_DAT_8007B930`, the game's **rumble state**. The first sets the small motor's pulse and the
second the large motor's level:

| Writer | What it does |
|---|---|
| field-VM op `0x4C` nibble-4 subs `6` / `7` | write or ramp either word; gated by the Events vibration word `_DAT_800845A8`, which clears both instead (215 sites in 40 scenes) |
| the options screen | committing Events Off zeroes both |
| the field entity SM `FUN_801DA51C` | the encounter jolt: both words `0xFF` on the battle handoff, gated by the Encounters word `0x800845CC` |
| the field-to-battle intro (PROT 0979) | zeroes both at its init and on every tick |
| the battle overlay (PROT 0898), the SCUS anim decoder, the summon and cast modules | store both words with a decay rate each on hits, blocks, quakes and casts, gated by the Battles word `0x800845C8` ([below](#battle-side-rumble)) |
| `FUN_80046A20` (battle frame driver) | runs both words down a battle pass ([below](#battle-side-rumble)) |

The kernel paces the small motor's one-frame pulse by `gp+0x614` (period
`15 - (clamp(word + 0x20, 0, 0xFA) >> 4)`, pulsing below `11`) and passes the large motor the low
byte of `gp+0x618`.

Port: `legaia_engine_system::rumble` (the kernel), `World::rumble` (the two words, the field
writes and their ramps, the Events commit), and `BootSession::rumble_frame`, whose result both
play hosts send to their controller: the event device's force feedback (Linux) or
`Windows.Gaming.Input` (Windows) natively, through `window::rumble`, and the Gamepad API's
`vibrationActuator` on the page. Both write only when a level changes, and again while one holds.
gilrs' own force feedback stays off: it writes to an idle controller 20 times a second. The small motor's pulse reaches a host as its duty over the last
eight ticks, the level a DualShock motor's inertia averages it to.

Provenance: `see ghidra/scripts/funcs/8006e2b4.txt`, `8006ce30.txt`,
`8006d7b4.txt`, `8006cdb0.txt`, `8006ca7c.txt`, `8006cb3c.txt`, `8006d1e0.txt`,
`8006d2ac.txt`, `8006e600.txt`, `8006e46c.txt`, `8006daac.txt`, `8001d230.txt`,
`8001822c.txt`.

## Battle-side rumble

Hits, blocks, quakes and casts start a vibration and give it a decay rate, and the battle frame
driver runs it down. Every writer stores five words in one block: the two motor words, a decay
rate for each (`gp+0xA30` / `gp+0xA34`, `0x8007BD48` / `0x8007BD4C`) and a hold timer (`gp+0xA1C`,
`0x8007BD34`) that no shipped writer sets to anything but `0`. Each block is behind
`lw ..,0x45c8(..)` / `bnez`, so turning the Battles option off skips it. The battle controller's
spawn `FUN_80055B6C` sets both rates to `8` and the hold to `0` (`0x80055B7C..0x80055BB8`).

### Decay

The frame driver `FUN_80046A20` runs the words down once a battle pass (`0x80047164..0x8004725C`, after the `ctx[+0x328]` accumulator), on the frame step `DAT_1F800393`:

```text
if hold > 0: hold -= step; if hold > 0: skip the decay
hold = 0
for word, rate in (pulse, gp+0xA30), (level, gp+0xA34):
    if word > 0: word -= step * rate; if word >= 0x100: word = 0xFF
    if word < 0: word = 0
```

A negative rate grows a word up to `0xFF`; a zero rate holds it flat. The battle-exit pass jumps
past the block (`0x80046E80` / `0x80046EE4`), so a word still up when the fight ends stays up.

### Writers

The battle overlay's writers (PROT 0898) and the SCUS one:

| Writer | When | Pulse / level / rates |
|---|---|---|
| `FUN_801EC3E4` block roll and juggle-window block (`0x801EC890..0x801ECA00`) | a block the roll grants or the window forces, before the block-break cancel | party defender `FF / FF / 40 / 40`, then party attacker `C0 / B0 / 30 / 2C` |
| `FUN_801EC3E4` landed hit (`0x801EDCD0..0x801EDD58`) | every unblocked swing, after the Spirit accrual | party defender `FF / FF / 20 / 20`, then party attacker `C0 / B0 / 18 / 16` |
| `FUN_801EC3E4` impact kind `5` (`0x801EE514..0x801EE568`) | a party defender, ahead of the Rot immunity test | `FF / 80 / 4 / 2` |
| `FUN_801DDB30` shared finisher (`0x801DE2E4..0x801DE364`) | every spell, special and module hit, unless the defender is Stoned | party defender `FF / FF / 4 / 4`, monster `C0 / C0 / 3 / 3` |
| `FUN_801DEA50` floor part (`0x801DEF24..0x801DEF54`) | effect-script codes `0x81..=0x83` | `80 / 80 / C / C` |
| `FUN_8004998C` burning body (`0x8004A838..0x8004A8BC`) | each selector-`2` puff | `A0 - rand % 64` / `80 - rand % 64` / `8 / 8`, two `rand()` draws only while the row is on |

`FUN_801EC3E4` has one more store, not behind the option test, in the arm that forces a block
while `_DAT_8007BD84` is up (`0x801ECAC4..0x801ECAF8`); the port does not take that arm.

### Encounter start

An encounter vibrates both motors at full strength for the time the intro overlay takes to load:
six vsyncs in a PCSX-Redux capture of the Queen Bee ambush. `FUN_801DA51C`'s battle handoff
(`0x801DA6F0..0x801DA718`, beside its game-mode-`8` store) sets both words to `0xFF` with no rate.
The intro overlay zeroes them at its init (`FUN_801CE8CC`, `0x801CF134..0x801CF144`) and at the
head of every tick (`FUN_801CF5BC`, `0x801CF5D8..0x801CF5E4`).

### Cast modules

The slot-B modules' stores are inside their tick bodies' phase arms. Each runs on one part of its
arm: the arm's own pass, every pass the phase holds it, held passes only (Ozma's arm 9), or a
countdown window (Gilium's arm 11). `legaia_engine_cast::cast_module_rumble::MODULE_RUMBLE` is the
table, one row per store with its gate address. The irregular ones are:

- Two stores change only the rates: Chaos Flare's arm 7 to `-1` and Genocidal Cannon's arm `0x10`
  to `4`.
- Guilty Cross's arm 0 clears all five words.
- Ozma's spray arms draw two `rand()` inside the gate.
- Puera's arms 14 / 15 alternate their strength on the word `0x801FA0BC`, and its arm 20 stores
  once per falling part as each lands.
- PROT 0924's `0x801F7F68` block is a byte copy of PROT 0923's arm-14 block in its inherited tail,
  reached by no 0924 dispatch.

### Capture and port

A retail capture (`scripts/pcsx-redux/autorun_rumble_words.lua` over `rim_elm_queen_bee_battle`)
reads the words every vsync and logs each writer site's hit. It shows the encounter store, a
monster swing on the party (`FF / FF / 20 / 20`, then `0xFF -> 0x9F -> 0x3F -> 0` on three-vsync
passes) and a floor part (`80 / 80 / C / C`, `0x80 -> 0x5C -> 0x38 -> 0x14 -> 0`). The emulator's
pad reports no extended mode, so its actuator pair has the other layout, and the capture compares
the words.

Port: `legaia_engine_system::rumble::BattleRumbleDecay` (the driver's block), `BattleRumbleWrite` and the `battle_writes` table; `World::battle_rumble` (the Battles gate) at each writer's call site, `World::tick_battle_rumble_decay` on every battle pass, `World::apply_module_rumble` in the module runner, and `World::encounter_rumble` on the transition's first frame. The port loads the intro at once, so the transition holds the retail load window (`ENCOUNTER_JOLT_VSYNCS`) before the intro's zeroing starts. Puera's arm 20 is not carried: the port runs no per-part landing.

Provenance: `see ghidra/scripts/funcs/80046a20.txt`, `overlay_battle_action_801ec3e4.txt`,
`8004998c.txt`, `801da51c.txt`, `overlay_field_battle_intro_0979_801ce8cc.txt`,
and the slot-B module dumps the table cites.
