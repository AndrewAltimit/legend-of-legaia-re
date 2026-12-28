# Field script VM: overlay 0897 command support

Part of [the field script VM](../script-vm.md): the support functions beside the dispatcher and the op-`0x49` subsystem actor.

A survey of the high-reference `0x801F` VA band the field overlay shares with the battle overlays. Most rows here are **not** portable function entries: they are interior addresses of larger functions, shared tails that enter with registers preset by a fall-through caller, corpus gaps, or VA-aliased duplicates (see [`worklist-classification.md`](../../tooling/worklist-classification.md) and [`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md)). Each address is classified by its role and the function that contains it.

| Address | Class | What it is | Dump |
|---|---|---|---|
| `0x801D9D3C` | INTERIOR **in 0897 only** | Tail-call fragment here: `a0 -= 0xE10` then block-copy `func 0x8001AA68` with register-arg `a1=s3`/`a2=s5`, no prologue. The **battle**-overlay occupant of the same VA is a different, portable function - see the note below. | `overlay_0897_801d9d3c.txt` |
| `0x801D71B8` | SHARED_TAIL | Fixed-point tail `(v1*v0 + m[0]*base[_DAT_8007B7F8]) >> 12`; enters with `v0`/`v1` preset (2-term q12 accumulate). | `overlay_0897_801d71b8.txt` |
| `0x801E2650` | INTERIOR | Branch-delay-slot entry; decimal splitter storing 8 digit bytes at `&DAT_801F35F0`, tail-jumps `FUN_801F1118`/`FUN_801F1278`. | `overlay_0897_801e2650.txt` |
| `0x801E805C` | INTERIOR | Actor command commit: writes action id to actor `+0x1DF`, reads a per-command descriptor at `0x8007..52C0` (stride 4), branches on bits `0x40`/`0x20`. | `overlay_0897_801e805c.txt` |
| `0x801E0080` | REAL (battle overlay) | The `overlay_0897` dump is an empty 0-instruction stub (corpus gap), but a full 606-instruction body is present in the battle-overlay dump — a real `battle_action(898)` function, not a field-VM entry. | `overlay_battle_action_801e0080.txt` |
| `0x801F0450` | INTERIOR of `FUN_801F03B0` | Per-entry sprite-position lerp over 40×`0xC` records; non-ABI `t0`/`t2` register args. | `overlay_0897_801f0450.txt` |
| `0x801F0ADC` | REAL (field 0897) | A function entry: the dump reports `entry=801f0adc`, 264 instructions, `extent=ghidra function body`. PROT 0897 at this VA has a clean prologue (`addiu sp,sp,-0x20` / `sw s1,0x14(sp)` / `move s1,a0`) followed by the divide-by-100 magic and the character-record table base `0x80084140`, and `locate-entry-image.py` places it at `frame+0` in 897. The INTERIOR classification found for this address belongs to `requested=801f0e68`. | `overlay_0897_801f0adc.txt` |
| `0x801DF6B8` | INTERIOR (epilogue) of `FUN_801DF570` | Two-decimal percent text builder (`v*100/max`, `v*10000/max`) drawn via `80034B78`/`8003C1F8`/`8003CC98`; register-arg. | `overlay_0897_801df6b8.txt` |
| `0x801EC0DC` | INTERIOR | Delay-slot entry; sprite/text draw fragment (`8003CD00` + `8002B994`), register-arg `s1`/`s2`/`s3`. | `overlay_0896_801ec0dc.txt` |
| `0x801F20B0` | DUPLICATE | Interior of `FUN_801F2098`, a copy of the living-slot scanner `FUN_801DB8B4` (below). | `overlay_overlay_0897_xxx_dat_801f20b0.txt` |
| `0x801F6B24` | out-of-scope | NOFUNC in the Legaia field/battle overlays (0897/0967/0898); the only analyzed body at this VA (82 instructions) lives in the unrelated `0978_other_game` overlay, so it is not a Legaia field-VM function. | `overlay_0978_other_game_801f6b24.txt` |
| `0x801F1278` | REAL (C-only) | Subsystem actor installer - the op-`0x49` / menu-button enter half (below). | `overlay_overlay_0897_801f1278.txt` |
| `0x801F159C` | REAL (C-only) | Subsystem actor dispatcher - resume / close (below). | `overlay_overlay_0897_801f159c.txt` |
| `0x801F71E0` / `0x801F5748` | REAL, large | Per-actor command / queue loops over the actor band (below). | `overlay_0897_801f71e0.txt` / `overlay_0897_801f5748.txt` |
| `0x801E0598` | REAL (other subsystem) | Menu/save overlay state-init: zeroes ~25 `0x801Fxxxx`/`0x801EFxxx` globals, calls `Init_card`, installs the save-scan base `&DAT_80084140` at `_DAT_801F32A0`. | `overlay_menu_801e0598.txt` |
| `0x801F6D48` | REAL (other subsystem) | Baka Fighter minigame overlay function; see [`minigame-baka-fighter.md`](../minigame-baka-fighter.md). | `overlay_baka_fighter_801f6d48.txt` |
| `0x801F07AC` | INTERIOR | Confirmed tail fragment (no prologue; `s5`/`s7` low byte = label count, the ≤N i16 screen-X array already on the caller's stack at `sp+0x28`). Label **de-overlap spread**: for each adjacent pair, measures the earlier label's text width (`jal 0x80035F04` over the `+0x29`-strided name) and, where the next label's X underflows, pushes both apart by half the overlap; tail-jumps `801DA0F0`. `0x801F0ADC` is not its loop: in this fragment's dump that address is mid-tail, a draw call's argument setup ahead of `jal 0x8003541c` at `0x801F0AFC`, and the `0x801F0ADC` row above is another image's entry at the same VA. | `overlay_0897_801f07ac.txt` |
| `0x801DA0F0` / `0x801D9978` / `0x801D9804` | UNCERTAIN (truncated) | Decimal-string expansion tails - see [§](overlay-0897-loops-hud.md#the-decimal-string-expansion-tail-family). | dumps as named |
| `0x801F1118` | INTERIOR / continuation | Tail-jump target of the decimal splitter `801E2650`; per-record (stride `0x414`) flag-word scan at `+0x6BC` (tests `0x40000`/`0x20000`/`0x8000`), sets `+0x16C = 1`. Register-arg (`s0..s3` preset). | `overlay_0897_801f1118.txt` |
| `0x801DBDDC` | REAL (battle overlay) | **Not** a field-VM entry: every dumped body at this VA is `battle_action(898)` - a per-frame counter decrementing `DAT_801F2AA0`, clamped to `[0, 0xFFF]`. The 0897 slice (19 insn, `j 0x801EA7AC`) is the truncated alias. | `overlay_battle_action_801dbddc.txt` |
| `0x801D2F38` | REAL (dance overlay) | **Not** a field-VM entry: the 0897 dump is an empty stub (corpus gap); the only real body (240 insn, `jr ra`) is in the `dance(980)` overlay. VA-aliased dance-minigame function. | `overlay_dance_801d2f38.txt` |
| `0x801D43EC` | INTERIOR | VA lies inside the dumped body of `FUN_801D362C` (the cutscene-dialogue SM) in 0897; register-arg (`s0`/`s1`/`s6`), not a standalone entry. | `overlay_0897_801d43ec.txt` |
| `0x801D1EF0` | SHARED_TAIL | No `jr ra`; exits `j 0x801E00BC` inside `FUN_801DE840` - an entry into the field VM's multi-entry epilogue, not a standalone function. | `overlay_0897_801d1ef0.txt` |
| `0x801D06E0` | SHARED_TAIL | No `jr ra`; exits `j 0x801DEE50` (the field VM's "halt-acquire failed / reset to loop start" label) - a multi-entry tail, not standalone. | `overlay_0897_801d06e0.txt` |
| `0x801D30B8` | INTERIOR | No prologue; reads `s1..s8` + a caller stack slot it never writes - a tail fragment reaching the parent's epilogue. | `overlay_0897_801d30b8.txt` |
| `0x801D84C0` | REAL, aliased | ≤6-slot name/label assembler: walks `&DAT_801F29F0` at stride `0xE`, skipping `0x7C` (`\|`) separators + a skip-char, into the `+0x2AF8` draw buffer. The field body (212 insn) VA-aliases a distinct 259-insn `battle_action(898)` body - confirm the image before porting. | `overlay_0897_801d84c0.txt` |
| `0x801D32BC` | REAL (small) | Field opcode-arm helper: `if ((v0 >> 16) == 0x100) func_0x800430AC(*(u8*)(s6+1)); return pc + 3`. Aliases a 98-insn `battle_action(898)` body. | `overlay_0897_801d32bc.txt` |
| `0x801DBC30` / `0x801DBB8C` | WRONG IMAGE | Real entries, but in PROT 0898 (the party-panel pair). The `overlay_0897_*` dumps at these VAs list PROT 0897's `0x801EA448` / `0x801EA3A4` (the `0xE818` re-key) and then a PROT 0898 loop. See [§](overlay-0897-loops-hud.md#the-overlay_0897_801dbc30-dump-is-a-chimera-of-two-prot-entries). | dumps as named |
| `0x801D0D38` | REAL, render-track | Party-roster panel renderer (op-`0x49` submode family) - see [§](overlay-0897-loops-hud.md#party-roster-panel-renderers). Its direct `overlay_0897_801d0d38` dump is a truncated alias; the full body is in the cutscene-dialogue / mapview field captures. | `overlay_cutscene_dialogue_801d0d38.txt` |
| `0x801D095C` | REAL, render-track | Passive-ability indicator HUD above the player - **not** a roster panel; see [§](overlay-0897-loops-hud.md#the-passive-ability-indicator-hud-fun_801d095c). Ported: `legaia_engine_field::field_passive_hud`. | `overlay_cutscene_dialogue_801d095c.txt` |
| `0x801E4470` | REAL, render-track | Attached-sprite projection tick - documented in [`actor-vm.md`](../actor-vm.md). Ported: `legaia_engine_vm::field_actor_billboard`. | `overlay_cutscene_dialogue_801e4470.txt` |

`FUN_801F2098` is a byte-for-byte VA-aliased duplicate of the living-slot scanner already documented as `FUN_801DB8B4` in [`battle-formulas.md`](../battle-formulas.md) (Rust `battle_formulas::round::needs_retarget`): starting at `&DAT_801C937C` it returns the lowest actor slot `3..=6` whose HP field `+0x14C` is nonzero, else `7`. It is not re-ported.

<a id="0x801d9d3c-is-two-functions-and-the-battle-one-is-the-real-entry"></a>

## `0x801D9D3C`

The `0x801D9D3C` row above is about the field overlay (0897), where the address is a fragment. In the **battle** overlay (0898) the code at the same VA is a 388-instruction function with its own prologue and `jr ra` - the **enemy target-selection-menu builder**, documented in [`functions/battle.md`](../../reference/functions/battle.md#battle-command-block-persistence--target-menu-overlay-0898-trace-surfaced). Four dumps of it agree byte for byte (`overlay_battle_action_801d9d3c.txt`, `overlay_magic_capture_…`, `overlay_magic_level_up_…`, `overlay_muscle_dome_…`), so it is a real entry and not an alias artifact.

Two structural facts about it are worth stating where the address is first met, because both invite a wrong reading:

- Only neighbouring duplicates are merged. The function goes through the four-byte formation-id table `_DAT_8007BD0C` and collapses *consecutive* identical ids into one row, resetting its run counter on any id change. So a formation `A A B A` produces **three** rows, not two.
- The suffix overwrites the last character. The second member of a run replaces the label's **final character** with a one-glyph dedup literal (the store at `0x801d9e54` zeroes that byte before the concat), and the third and later members increment that character in place. Labels therefore stay the same byte length as the plain name - there is no `" x2"`-style growth, and the row rect never has to widen.

Its layout half - average the members' projected screen X, centre, then relax overlaps pairwise and clamp inside `[0x06, 0x13A - width]`, repeating until a pass clamps nothing - shares its inner loop with the `0x801F07AC` de-overlap fragment in the table above. Ported as `legaia_engine_battle::target_picker::enemy_menu_rows` + `layout_enemy_menu_rows`.

<a id="the-op-0x49-party-cursor-submode-fun_801f1278--fun_801f159c"></a>

## The op-`0x49` subsystem actor (`FUN_801F1278` / `FUN_801F159C`)

The STATE_RESUME "Done writer (field-overlay `FUN_801F159C`-class)" named above is the dispatcher of the subsystem actor that op `0x49` and the field menu button both spawn. It is not a party picker: its default handler is slot `7` of the table `PTR_FUN_801F33B4`, the state pick `FUN_801F1F4C`, which moves the actor on to the pause-menu session `0x30`; a sub-op whose `0x801F33A4` byte is not `-1` replaces that `7` with its own screen. Ported as `legaia_engine_field::field_subsystem_enter` (the installer) and `field_state_pick` (slot `7`).

- **Enter** `FUN_801F1278(actor)`: suspends field input (`FUN_801DE190`, sets `_DAT_8007C364+0x10` bit `0x80000`, clears pad latch `_DAT_1F800394` bit `0x8000`), forces the submode context `_DAT_801C6EA4+0x3E = 1`, saves the caller's `+0x50` into `+0x40` and installs handler `7` (the state pick), seeds three roster cells `_DAT_801C6EA4+0x36/+0x38/+0x3A` from the roster `DAT_80084594` (count) / `DAT_80084598..A` (member ids), homes the cursor (`+0x46=0xA0`,`+0x48=0x58`), and if a parked op-`0x49` operand `_DAT_8007B450` is live remaps `+0x50` through the sub-op table `&DAT_801F33A4` (below).
- What the enter half changes on screen. It stands the player: clip base
  `_DAT_8007BDD8 = 2`, player `+0x5C = 2 + leader * 7` (the leader's idle clip
  in the locomotion bank) and the party-bank bit `+0x10 |= 0x1000000`
  (`0x801F1318..0x801F1354`). On the park arm it also rewinds `DAT_801F2734`
  from `4` or `7` to `1` (`0x801F1434..0x801F144C`). That word is the dialog
  pager's state ([`mes.md`](../../formats/mes.md)), not a submode word: `4` is the
  idle a `0x24` continuation leaves, which goes on drawing the box's rows, and
  `1` draws nothing, so a screen a script opens under a held box takes the box
  down. Port: `World::run_submode_installer`, run every time op `0x49` starts a screen. The
  current-member byte `_DAT_8007B469` it re-resolves has one reader, the
  equipment sub-draw `FUN_801E5B4C`, whose only caller `FUN_801F16C0` stores the
  entry's code before every call, so the re-resolve is never observed.
- **Resume / close** `FUN_801F159C(actor)`: active only while the pager's state `DAT_801F2734 ∈ {1,4,7}` (a screen opened behind a page's press waits for the box to fold shut); re-arms via `FUN_801F1278` when a pad flag is set, dispatches the per-frame handler `PTR_FUN_801F33B4[actor+0x50]`, and on confirm (`_DAT_801C6EA4+0x3E == 0`) sets the actor yield bit (`+0x10 |= 8`), releases the pad latch, and drops the field/tile-board busy flag (`_DAT_8007B450` / `_DAT_8007C364+0x10 &= ~0x80000`).

<a id="which-screen-a-sub-op-opens-the-table-at-0x801f33a4"></a>

### Sub-screen table at `0x801F33A4`

`&DAT_801F33A4` is **the sub-op to handler-slot map** - 14 signed bytes, one
per op-`0x49` sub-op, `-1` where the sub-op opens no screen. The enter half
reads it straight off the parked operand pointer, so this is what decides
which of the 52 `PTR_FUN_801F33B4` state machines a `49 <sub_op>` runs:

```text
801f1454  lw    a1,-0x4bb0(v0)   ; a1 = _DAT_8007B450, the operand pointer
801f145c  lbu   v0,0x0(a1)       ; sub_op = *operand
801f1460  addiu a2,v1,0x33a4     ; a2 = 0x801F33A4
801f1468  lb    v0,0x0(v0)       ; slot = (i8)table[sub_op]
801f1470  beq   v0,a0,0x801f14b0 ; -1 -> keep the 7 stored at 0x801F140C
801f14ac  sh    v0,0x50(s4)      ; else install the handler
```

The length is the VM's own bound (op `0x49` rejects `sub_op > 0xD`,
`sltiu v0,v0,0xe` at `0x801E098C`), and the table sits immediately before
`PTR_FUN_801F33B4`, whose slot `0` is the close tick `FUN_801F2134`.

| sub-op | slot | routine |
|---|---|---|
| `0`, `1`, `7`, `0xD` | `-1` | no screen of its own; `+0x50` keeps slot `7`, the state pick |
| `2` | `0x21` | `FUN_801EED58` - the **code lock** (below) |
| `3` | `0x22` | `FUN_801F03F0` - the **name-entry** screen above |
| `4` | `0x23` | `FUN_801EF014` |
| `5` | `0x24` | `FUN_801EF2B0` - the **tile-board** walk SM |
| `6` | `0x25` | `FUN_801F0ADC` - the casino coin counter |
| `8` | `0x27` | `FUN_801F1138` - the **Genesis Tree notice** (below) |
| `9` | `0x28` | `FUN_801F1FDC` - the prompt; its window `9` is the **art-learned notice** (below) |
| `0xA` | `0x31` | `FUN_801ED590` |
| `0xB` | `0x32` | `FUN_801F1E48` - the Incense wear-off notice (below) |
| `0xC` | `0x33` | `FUN_801EDF00` - the **return-to-title soft reset** `edlast` ends on ([`cutscene/timeline-port.md`](../cutscene/timeline-port.md#the-ending-vignettes-refuse-the-pad)) |

Rows `3` and `5` cross-validate the read: they name the name-entry screen and
the tile-board walk, the two sub-ops identified independently elsewhere on
this page.

Row `0xB` is a notice and not a sub-menu. `FUN_801F1E48` shows window record `16`, whose painter `FUN_801F1B64` draws one string, `0x801CF1A4` - the `0xC2
0x8A` item-name escape (item `0x8A`, the Incense) and the line saying its
effect is gone - then waits for a confirm or cancel edge and hands back. Its
real caller is not a script: the walk tick `FUN_801D0B90` stores the static
record `0x801F2278`, whose first byte is `0x0B`, into `_DAT_8007B450` on the
tick the Incense window reaches zero, so the enter half's table read lands on
this row ([field-menu.md](../field-menu/items.md#command-sub-flows-use--throw-out--arrange)). The "sub-menu"
name described the state machine's shape, not what it draws. Port: `legaia_engine_field::submode_hub_actors::OP49_SUBOP_SLOTS`, with the disc test in `crates/engine-scene-host/tests/hub_tables_disc.rs`.

### Sub-op `9`: the art-learned notice

`49 09 00 <char> <art>` follows every scripted Hyper Art grant (`4C C7`, the
masters and Drake Castle's book of Biron arts in `dolk2` P1[49]). The prompt
`FUN_801F1FDC` installs descriptor `PANEL_PROMPT`, windows `0` and `9`, waits for a confirm and returns. Window `9`'s painter `FUN_801E733C` draws two
field-overlay strings, `0x801F2B5C` and `0x801F2B6C`, stacked `0x0F` apart at
the record's origin `(0x20, 0x60)` (geometry `0x100 x 0x1A`). Before drawing it
patches the operand of the first `0xC1` in the first string to the parked
payload's `+2` byte (the character) and the operand of the first `0xC5` in the
second to `+3 + (+2) * 0x40` (the art, encoded as the dialog kernel's `0xC5` case decodes it). The search is `FUN_8003CBF8`, which steps over each
`0xCx` operand; both strings carry a zero operand on disc, so a reader that
stops at the first `NUL` loses everything after the token.

Port: `legaia_engine_core::field_submode_screen::art_notice`
(`World::art_notice_shown`, `World::art_notice_lines`), drawn by both hosts
through `legaia_engine_screens::field_messages`; the disc pin is
`crates/engine-scene-host/tests/art_notice_disc.rs`.

### Sub-op `8`: the Genesis Tree notice

`49 08 <meta> <terra> <ozma>` is the panel a woken Genesis Tree raises: the
heading, then a row for each Ra-Seru whose operand is non-zero, naming it and
the level it reached. `FUN_801F1138` counts the rows, sizes window record `8`
(x `0x22`, width `0xFC`) to `14` a line and centres it on `y = 0x2C`; the
painter `FUN_801E71D0` draws the heading `0x801CF114`, and the row template `0x801F2B3C` once per Ra-Seru, setting its text colour from `0x801F2B38` and its name
and level operands. A confirm closes it. Ten records carry it, in `vozz`,
`rikuroa`, `teien`, `retona`, `bubu1`, `korb3` and `noaru`.

Port: `legaia_engine_core::field_submode_screen::genesis_notice`, drawn by both
hosts through `legaia_engine_screens::field_messages`.

<a id="the-panel-windows-slide"></a>

### Panel window motion

A panel window does not appear in place. It travels from its record's park
position to its rest over twelve display frames and back out when its screen
closes it. The walk `FUN_80031AE4` places it at `from + (to - from) * t / 12`
with the way gone truncated (`0x80031C6C..0x80031CDC`), so the two ways round
apart by a pixel: `bubu1`'s Genesis Tree notice opens through `-55, -44, -33`
and closes through `-10, -21, -32`. While a window moves, the latch `_DAT_8007BB80` blocks input to all of these screens. In a film of `bubu1` `P2[1]` at frame step `2`, the confirm sound and the script's next op are fourteen vsyncs apart: one game frame that reads the press and six for the slide.

Port: `field_submode_screen::panel_slide`.

### Sub-op `2`: the code lock

`49 02` has its five-symbol code in the operand bytes after the sub-op,
and `FUN_801EED58` compares the player's entry against `_DAT_8007B450 +
1..+5` (`0x801EEF0C..0x801EEF5C`). The disc has one such site, in `doman`'s
streamed MAN (extraction `0401`, partition 1 record 18, `pc 0x0768`): a line
of dialogue, then `49 02` and its code, then `70 09` - a system-flag test on
flag `9`, the flag in which the lock stores its result
(`FUN_8003CE08(9)` on a match at `0x801EEF74`, `FUN_8003CE34(9)` otherwise
at `0x801EEF8C`). The test jumps to the success path when the flag is set and
falls through to a jump away otherwise.

Symbols are entered with the face buttons, not the d-pad: bits `0x20` /
`0x40` / `0x80` / `0x10` of the packed edge word `_DAT_8007B874` store
symbols `1` / `0` / `2` / `3` (Circle / Cross / Square / Triangle), one per
edge while the busy gate `_DAT_8007BB80` is clear, with cue `0x36` each.
After the fifth the actor waits `0x0C` frame-step units, compares (success
cue `0x25` pushed through `FUN_80035B50`, failure cue `0x23` overwriting the
last ring slot through `FUN_80035BD0`), waits `0x14` more and hands back to
the draw tick. Phase 0 installs descriptor `0x801F32F4`, window record `12`
at `(0x40, 0x90)`, whose painter `FUN_801F17D8` prints the prompt string
`0x801CF09C` and one system-UI cell `0x37 + symbol` per entered symbol, `0x20`
apart, `0x10` below and right of the window origin.

Port: `legaia_engine_field::code_lock_actor` (the state machine),
`legaia_engine_field::field_submode_code_lock` (the slot on the submode
driver, the flag write, the window's pieces), drawn on both play hosts through
`engine-screens::submode_panel_draws`; the disc-gated `code_lock_doman_disc` runs
`doman`'s own bytes through the field VM with the right code and a wrong one.

<a id="the-panel-window-records-and-the-descriptors-that-install-them"></a>

### Panel-window records and descriptors

A state machine draws by installing a **panel descriptor** through
`FUN_801E9B3C`. The descriptor is a list of 8-byte entries
`[i16 op][i16 window][u32]` terminated by a zero op; the walk indexes the
window-record array by the entry's window halfword and reads the record's
geometry:

```text
801e9b70  addiu s4,v0,0x2b98   ; s4 = 0x801F2B98, record 0
801e9b78  lh    s0,-0x2(s3)    ; the entry's window index
801e9b80  sll   v0,s0,0x3      ; v0 = s0 * 0x1C
801e9b8c  addu  v0,v0,s4
801e9b90  lh    s1,0x8(v0)
801e9b94  lh    s2,0xa(v0)
```

So the table is **17 records of `0x1C` bytes based at `0x801F2B98`**, each
`[u32 0][u32 kind][3 geometry words][u32 0x0C][u32 painter VA]` - the painter
at `+0x18`. Records `0..=3` are a `0x2A` kind with no painter; `4..=16` have one. A reading based at `0x801F2C0C` with the painter at `+0x14` sees the same
thirteen painters (the layout is periodic, so a frame shifted one word still
lands on a painter) but starts four records late, so every index it names is
four low - and a cross-check taken inside that frame cannot detect it.

A record is on screen only when a descriptor names it and a state machine
installs that descriptor. `FUN_801E9B3C` has nineteen call sites, all in PROT
0897, and the descriptors
they pass name every record the game can open:

| Record | Painter | Opened by |
|---|---|---|
| `4` | `FUN_801E6400` | nothing: no descriptor names it |
| `5` | `FUN_801F1950` ("Heal" / "Save/Load") | nothing: descriptor `0x801F32C4` has no reference |
| `6` | `FUN_801F1A1C` (the "strength has recovered" line) | slot `0x20` (`FUN_801EE90C`), which no store installs |
| `7` | `FUN_801F16C0` (party list) | panel-script op `12`, which no descriptor carries |
| `8` / `9` / `16` | the Genesis Tree, art-learned and Incense notices | op `0x49` sub-ops `8`, `9`, `0xB` |
| `10` / `11` | the coin counter | sub-op `6` |
| `12` / `13` / `14` | code lock, name entry, floor picker | sub-ops `2`, `3`, `4` |
| `15` | `FUN_801F1AB0` ("Resume" / "End Game") | sub-op `0xA` (`FUN_801ED590`), which no script on the disc carries |

The floor picker (`14`) is the Sol Tower lift's, on `kor`, `kor3` and `kor4`.
Its list runs on the shared cursor `FUN_801E9DC8`, which pushes a cue for each
press it takes: `0x21` for a step, `0x36` for a confirm, `0x37` for a cancel.
The port emits what the cursor returns, and the retail differential compares
the pushes call for call.

So `4`, `5`, `6`, `7` and `15` are unused screens and no host draws them. The
handler slots come from the sub-op table above and from constant stores to the
actor's `+0x50`; none of those stores is `0x20`. `asset field-op-census` reads
no `49 0A` site, and the one parked record built in code
(`0x801F2278`, the Incense notice) starts with `0x0B`.

The painter is therefore selected by the descriptor that a state machine installs, not by the caller: the coin counter's confirm installs the record whose
painter is `FUN_801F1890` (the three-line panel), and the sub-menu's idle and
confirm both install `FUN_801F1B64` (the single label). Port:
`legaia_engine_field::submode_hub_actors::{PANEL_WINDOW_TABLE, window, panel_windows}`.

The install sites, read from the dispatchers' own instructions: the coin
counter builds `a0 = 0x801F3360` and calls `FUN_801E9B3C` at `0x801F0CC0`
(its other two installs, at `0x801F0BC8` and `0x801F0FF0`, both take
`0x801F3340`), and the sub-menu installs `0x801F3294` at `0x801F1E98` and
`0x801F32A4` at `0x801F1EF8`. Walking those descriptors as
`[i16 op][i16 window][u32]` gives window `11` for the coin counter's confirm
and window `16` for both sub-menu entries - records whose `+0x18` painters are
`0x801F1890` and `0x801F1B64`.
