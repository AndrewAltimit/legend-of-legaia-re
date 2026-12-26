# Settled threads: Battle - Summon films, arm by arm

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

Questions that came up when recordings of summons were compared with retail, module by module: creature positions, arm timing, parts, flashes and the effects each arm draws.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Seru-magic summon visual (e.g. Tail Fire)](#seru-magic-summon-visual-eg-tail-fire)
- [Monster steal item (Evil God Icon)](#monster-steal-item-evil-god-icon)
- [Terra slot-3 / story-flag overlap](#terra-slot-3--story-flag-overlap)
- [A scatter's density and Mushura's late rampage hit](#a-scatters-density-and-mushuras-late-rampage-hit)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| What holds the creature at cursor `0` for 256 vsyncs on `chitei2_cort_pre_mystic_circle`? | resolved (its clip rate is `0`) | `disassembly` + `capture` | The recording injects Evil Seru Magic (`0xAD`), not Mystic Circle, which seats no creature. PROT 0966's arm 10 stores `+0x21D = 0` behind the installer (`0x801F7140`), so Juggernaut's node ticks with a step of `0` until arm 11 stores `8` (`0x801F73E0`). The port already makes both stores ([cast port](../../../subsystems/cast-module/port.md)). |
| Why did `s83`, `s86` and `s99` read a colour step off over a whole body? | resolved (three rules) | `disassembly` + `capture` | Vera's arm 1 stores `0x20080200` on the victim (`0x801F6DA0`). The shatter renderer has no handler banks, so bit 26 flattens no shard. The table renderer cues each corner (`0x80027654..0x800277D0`) ahead of its clip (`0x80027878`), so a crossing is floored between cued colours. [Films](../../../subsystems/cast-module/notes-seru-films.md) |
| What is the dark panel over the sky in Koru's Blade Breath close-up? | resolved (a floor tile wholly behind the eye) | `disassembly` + `capture` | The floor's emitter `FUN_801D02C0` tests no `OTZ`, so the tile's GTE-limited corners reach the GPU. It spans over `511` rows, which the console skips and PCSX-Redux draws. The tiles overlap there in link order. [Background](../../../subsystems/battle-stage-camera/background.md#a-tile-behind-the-eye) |
| Why were arms 4 and 7 of the `0x9C` film a step bright in one row of floor? | resolved (the port's cue ramp ended at the far cull) | `disassembly` + `capture` | The far cull tests a cell's probe point, and a kept cell's far corners stand up to a cell deeper. Retail's `SZ >> 2` weight is not clamped there, so the horizon row's corners read `0x28` where the port held `0x2A`. The emulator's edge walk had no part in it. [Background](../../../subsystems/battle-stage-camera/background.md) |
| Why does Nova's creature start bright and Orb's start black? | resolved (the module's own `+0x04` store behind the installer, or none) | `disassembly` + `capture` | The seat installer leaves the colour word white. Nova's arm stores nothing over it, so the tint pass eases it down. Orb's arm 3 stores zero (`sw zero,0x4(s4)` at `0x801F70E0`) and Swordie's arms 2 and 3 the neutral `0x20080200` (`0x801F6E58`, `0x801F6EB4`). [Films](../../../subsystems/cast-module/notes-seru-films.md#arms-settled-by-their-packets) |
| Where does Kiss of Death's last burst go? | resolved (arm 2 halts it on the pass that seats it) | `disassembly` + `capture` | Arm 2 seats the burst ahead of its gate (`0x801F8AB8`) and walks the handle list behind it (`0x801F8B14..0x801F8B60`), the new handle included. [Kiss of Death](../../../subsystems/cast-module/notes-enemy-casts.md) |
| Why did Terra's arm `0xC` cut stand four TR y units off retail's? | resolved (the row's middle is read on the cut's own pass) | `disassembly` + `capture` | PROT 0933's arm `0xC` sums `-(+0x3E)` over the living monsters, shifts by two and divides by their count between its gate and the cut (`0x801F7C70..0x801F7DA4`), PROT 0931's arm 26 the same (`0x801F80C8..0x801F812C`); the port read the mean a tick behind (`4172` for `4176`). Read ahead of the director, `s9F`'s camera equals retail's on every vsync. [Open-threads write-up](../../../subsystems/battle-stage-camera/camera-film-notes.md). |
| Does Kemaro's spear leave its jaws a pass before retail's? | resolved (no: spear and ring move on the same pass on both sides) | `disassembly` + `capture` | Arm 13 gates both the spear's walk and the ring-and-cross spawn on the word as the pass opens (`0x801F7C2C..0x801F7D38`). A `--retail-parts` recording of the `0x90` film (`captures/film-retail/_w84-s5/s90_parts`) and the engine's `LEGAIA_DIAG_CAST_PARTS` on retail's steps and words make the spear's first step on the pass that seats the ring (retail vsync `2293`, engine tick `2201`); arm 13 reads `1.000` and the film `.9997` strict. |
| Why does Zenoir's arm 8 stand a unit and four off retail's focus? | resolved (the creature's last frame blends toward its queued clip) | `disassembly` + `capture` | The seat installer has `FUN_80054CB0` copy the record's `+0x0C` into seat 7's HP word, so the decoder's queued-clip gate passes (`0x80049AAC`) and clip 1's last pass leans into clip 2's first frame: the body pair arm 7 cuts to reads `(254, -2266)`. The `0x86` film reads `.9984` ([the HP word](../../../subsystems/cast-module/damage-draws.md#the-creatures-hp-word-opens-its-last-frames-blend)). |
| Why did Freed's and Gizam's clips run a quarter keyframe and a pass off retail's? | resolved (the seat's poll, and the show's node word) | `disassembly` + `capture` | PROT 0912's creature is no node until arm 2's poll lets through, and PROT 0906's stager arm 1 is called ahead of the last pass's draw, which stores the node word the next tick reads. PROT 0917's arm-4 hide zeroes the node word itself (`sw zero,0x74(v1)` at `0x801F6F20`), so Barra's tick stops on that pass. The `0x8A` film's arm 10 reads `.9999` and the `0x84` film `.9989` ([seat arms](../../../subsystems/cast-module/port.md), [Gizam](../../../subsystems/cast-module/notes-seru.md#prot-0906-gizam)). |
| Does a body hidden on a pass still step its root motion on it? | resolved (yes: the skip reads the last draw's node word) | `disassembly` + `capture` | The zero-colour skip (`0x800474E0`) jumps the whole node tick, root motion included, on the word the last draw stored. Aluru steps `-3051` to `-3075` on the pass PROT 0916's arm `0x11` hides it ([the skip](../../../subsystems/battle-actor-rendering.md)). |
| What drew a creature coming down at the end of Meta's arm 5? | resolved (the node's object clip, raised by arm 4) | `disassembly` + `capture` | Arm 4's pass raises the node's `+0x42 = 2` over object-effect row 1, `[-0x400, 0, 0, -0x1E0, 0x7FFF]` (`0x801F6F00..0x801F6F2C`), in an effect space that has the node's `0x1800` scale (`0x801F6EF8`); arm 5 drops it to the floor row and arm 9 clears it. With the clip, arm 5 reads `.993` on retail's steps. |
| Why does Ozma's first arm-8 frame show no bolts? | resolved (they are linked behind the shell) | `capture` | Arm 7's exit pass deals its ring ahead of the cut, through arm 7's view, and `FUN_801E1D98` links each ribbon at the entry its anchor's projection returned: `342..=570`, behind the shell's `174..=455`. Sorted at their link, arms 7 and 8 read `.983` / `.977` ([the ribbon's link](../../../subsystems/renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)). |
| Why does Mule's arm-17 sphere draw at a ninth of its scale? | resolved (the skip arm's `* 6` wraps the halfword lane) | `disassembly` + `capture` | Arm 17 seats its five records on the camera focus at the TR z global `9830` as the scale (`0x801F8548..0x801F85D4`). `FUN_8001CF50` scales the node matrix by `0x6000` with `ScaleMatrix`, which keeps the low halfword: `14.4` draws as `-1.6` ([the halfword lanes](../../../subsystems/renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50)). |
| Why does Theeder's creature come down white and turn blue? | resolved (arm 4 stores the tint arm and no colour word, so the blue arm eases the installer's `-1`) | `disassembly` + `capture` | Arm 4 stores `+0x21C = 4` behind the installer (`sb v0,0x21c(s4)` at `0x801F6ED0`) and no colour word. A store watch of seat 7 reads `0x3FCF3FCF` on the seat pass and `0x40` a lane off red and green each step-`4` pass after it; arm 5's exit stores arm `0` back (`0x801F70A4`). Carried that way, `0x82`'s arm 5 reads `.999` on `--retail-steps`. [PROT 0904](../../../subsystems/cast-module/notes-seru.md#prot-0904-theeder) |
| What does Theeder's trail ring hold when the sweep starts? | resolved (the rest tip: arm 11's exit runs the fan routine once) | `disassembly` + `capture` | Arm 11's exit calls the fan routine `FUN_801F8634` on the rest tip (`0x801F792C`); it finds the count at `0`, draws the core alone and leaves the count at `1`, so arm 12's first pass draws one pair against the rest tip. The retract fans the count its pass opens on and drops it after the loop (`0x801F8BD4..0x801F8EA0`). [PROT 0904](../../../subsystems/cast-module/notes-seru.md#prot-0904-theeder) |
| Which view do Theeder's beam, prong and fan packets project through? | resolved (the previous pass's: the module tick runs ahead of the frame's camera update) | `disassembly` + `capture` | All four routines call the billboard projector `FUN_800195A8` inside the module tick, so the GTE holds the matrix the previous pass drew through. A prong end is `1 + w` pixels thick, `w = (0x100 - z) >> 5` (`0x801F823C..0x801F8280`), and the packet links at the two ends' average depth (`0x801F8340..0x801F8384`). On `--retail-steps` the `0x82` film reads `.998`: arm 9 `1.000`, arm 12 `.988`, arm 13 `.991`. Arm 12's first frame is still [open](../../../subsystems/cast-module/notes-seru-films.md). [PROT 0904](../../../subsystems/cast-module/notes-seru.md#prot-0904-theeder) |
| Which `rand()` stream deals Theeder's prong cells? | resolved (the game's one stream: two words a prong, four prongs a pass) | `disassembly` + `capture` | `FUN_801F815C` draws `rand() & 3` for the cell and a second word it discards (`jal 0x80056798` at `0x801F8304` and `0x801F8310`), once a prong, behind arm 9's drain and test (`0x801F73E0..0x801F73F4`). The `0x82` recording draws five words a frame through arm 9: the frame driver's and those four. The creature also sheds from its seat pass: arm 4 stores the spark selector `+0x21F = 2` (`0x801F6EDC`) and the recording draws two sparks' words on the frame that leaves arm 4. [PROT 0904](../../../subsystems/cast-module/notes-seru.md#prot-0904-theeder) |
| What angle do Mushura's trail discs keep? | resolved (the creature seat's whole angle trio, so each disc keeps its pass's bank) | `disassembly` + `capture` | Each pass of the chase banks the creature and seats a disc on it (`sh v0,0x48(s4)` at `0x801F7D10`, then `addiu a1,s4,0x44` / `jal 0x80021B04` at `0x801F7D68..0x801F7D74`): the anchor's `a1` is the trio `+0x44..+0x48`. A `--retail-parts` recording holds each disc at `+0x28 = 0x100` or `0xF00` through the turns. On retail's steps `0x8D`'s arm `0xC` reads `.998` and arm `0xD` `.997`. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| When does Barra's module issue its seek? | resolved (on the pass that leaves arm 1, after the climb) | `disassembly` + `capture` | Arm 1 climbs TR y to `0x800` (`slti` at `0x801F6CF8`), then tests the side-band stage `ctx[+0x276]` and seeks (`jal 0x8003EAE4` at `0x801F6D5C`); arm 2 polls the read (`jal 0x8003F2B8` at `0x801F6D7C`) before it seats its three records. A `0x8F` recording holds arm 2 four frames. Issued there, the `0x8F` film holds retail's `rand()` words to the end of the cast on retail's steps. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| Where do Barra's dive parts stand? | resolved (on the creature seat's depth, and the first four ride down on the victim) | `disassembly` + `capture` | Arm `0xB` seats five records at `z = -2 * word` (`0x801F7998..0x801F79B8`), the word being the creature seat's own `z`: a `--retail-parts` recording holds them at the seat's `456` where the display pair reads `503`. The first four are kept in the handle block `0x801F932C`, and arm `0xC`'s pass and every pass of arm `0xD` copy the victim's position trio over each (`0x801F7BA0..0x801F7C30`, `0x801F7D34..0x801F7DC4`). On retail's steps the `0x8F` film reads `.999`. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| What is Viguro's charge ball seated on? | resolved (the creature's display trio, not its seat anchor) | `disassembly` + `capture` | Arm 7's record takes `a0 = creature + 0x3C` (`0x801F6F6C`). A `--retail-parts` recording holds it at `(-3, -269, 386)`, the body's centre, over a seat at `(0, 0, 492)`. On retail's steps `0x87`'s arms 8 and 9 read `1.000`. [PROT 0909](../../../subsystems/cast-module/notes-seru-late.md#prot-0909-viguro) |
| Why does Nova's victim not lie red after the landing? | resolved (arm `0x13`'s landing pass clears the tint arm) | `disassembly` + `capture` | `sb zero,0x21c(s2)` at `0x801F83B8`, ahead of the `+0x16E & 4` guard and the roll, takes the victim off arm `0x0F`'s red. The tint eases home through the knockdown, and the dead-idle fallback (which wants arm `0`) puts a dead victim into the fade. [Arm holds](../../../subsystems/cast-module/notes-seru-late.md#prot-09110913-arm-holds) |
| What held Mule's arms 5 and 6 low on every film seat? | resolved (the bubble emitter's second volley, a frame late) | `capture` | Arm 4's exit seats the bubble emitter `0x801F9194`, which calls stager arm 1 from its seat run and from each walk step after: two volleys of twenty-four on its first frame, one a frame for the next two. Walked with the first volley, arms 5 and 6 read `1.000` and `.998`. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| Can Zenoir's creature step clean over a small victim's range window? | resolved (no: the window counts the creature's own size) | `disassembly` + `capture` | `FUN_8004E2F0(7, victim)` reads slot 7's size off `0x801C9348[4]`, the cast record `FUN_801F19EC` installs (Zenoir `30`, Gimard `18`), and sums it with the victim's: `(30 + 14) * 3 / 5 = 26` against a Theeder, in range under `416`. Forced-battle captures on `battle_jou_theeder_v3_strike` against all three Theeders and one moved between stride points read `1254`, `744`, `0`: arm 8 always exits. [Stepping over the victim](../../../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir) |
| What backs Aluru's creature off through arms 15..18? | resolved (arm 14 stores the running clip's root speed) | `disassembly` + `capture` | PROT 0916's arm-14 pass writes `-16` into the creature's running clip entry (`sh v0,0xc(v1)` at `0x801F79A8`), and a negative root speed steps every pass with no range test. A `--watch` of the creature's `+0x38` reads the anim tick's root-motion store (`0x80047DC0`), `-24` a step-`3` pass, `z` `-2307` to `-3075`. Port: `World::apply_aluru_seat_writes`. Owning page: [cast-module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0916-aluru). |
| Why does `battle_vell_nighto_49_strike`'s headless camera stand its yaw `51` short of retail's? | resolved (the gap does not reproduce; two units are left) | `capture` | Under `LEGAIA_RC_CAM_TRACE` the headless seed's yaw counter reads `588`, retail's, and the ground snap's strike-heading target `2805` against retail's endpoint `2803`; the glide aligned on it reads retail's live `2794` and the camera channel `1.000`. Nighto's facing is still `1911` against retail's `1930`, which the strike-heading rule turns into those two units. [retail-compare](../../../tooling/retail-compare.md#battle-states) |
| Why do the engine's hit-spark parts retire sooner than retail's on `battle_vell_nighto_49_strike`? | resolved (they do not; a burst draws frame `0` on its seat pass) | `disassembly` + `capture` | The list walk reads `next` before a node's tick and the allocator appends at the tail, so the twelve children a tail trigger's `0x17` seats are not reached on their seat pass: they draw frame `0` at the parent's point and tick a pass later. Retail's two extra listed passes draw nothing (`0x80022BB4`). A `--retail-parts` film and the engine's `fxparts.csv` agree pass for pass. [functions/battle.md](../../functions/battle.md#801f30c4) |
| Why does `battle_vell_nighto_49_strike`'s film run its yaw counter slow from `0x20` on? | resolved (the frame's draw load raises retail's step) | `capture` | The probe's `cost` column rises from `392` to `579` as the special clip's two after-image ghosts (`+36` each) and the four hits' spark parts (about `2` a part) come up, so retail's step goes `2` to `3` and `ctx[+0x6DA]` climbs `4` a pass. The engine adds both loads to the ring's push (`World::battle_frame_load_cost`) and reaches step `3` there: the film reads `.728` against `.729` on retail's own steps. [draw load](../../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-frames-draw-load). |
| Why does Aluru's arm 19 read as a white ramp running twice retail's? | resolved (the wash ended early, no ramp is wrong) | `disassembly` + `capture` | The kill of the fade parked at `ctx[+0x102C]` and its white fall are behind `word > 3 * scalar << 6` (`0x801F86AC`) in the tail arms `0x12` and `0x13` share, not on the arm's first pass, which would take the wash away to the night stage. With the verdict's draw held on retail's seed (`--rand-at 0x34:0`), arm 19 tracks retail. [cast-module.md](../../../subsystems/cast-module/notes-summon-holds.md#prot-0916-aluru) |
| What drew the lightning arcs past Aluru's blast in the engine? | resolved (an emitter run on a hidden body) | `disassembly` + `capture` | Effect-`0x10` sparks from the burning-body emitter, shed by the dead victim, which keeps the `+0x21F = 2` of arm `0x12` (`0x801F8684`) after the Done arm hides it. The emitter is in the pose decode, which only the draw callback `FUN_80048A08` reaches, and the draw tick `FUN_800480D8` calls it only for a body it draws (`0x800482E0` / `0x800482F8`). The port takes the draw plan's verdict, and the film holds no arcs. [battle-action-helpers.md](../../../subsystems/battle-action-helpers.md#the-burning-body-emitter-at-the-tail-of-fun_8004998c) |
| Why do Aluru's and Nighto's cast-sequence cues read `.33` and `.40`? | resolved (the verdict's draw, not the cues) | `capture` | Both draw a kill verdict in arm 0. Retail's seed word gives Nighto `22235 % 8 = 3`, no kill, and the engine's stream `30808 % 8 = 0`, a kill, whose death clip sounds the extra cues. Aluru's differs the other way, and `--rand-at 0x34:0` puts it on retail's kill path with cue score `1.00`. Nighto's draw is later in that tick than the hold reaches. |
| Why do Vera's and Spoon's shots miss retail's yaw by `34`? | resolved (the oracle's seed, not the cast) | `capture` | Those arms read `0x800 - caster +0x46`, and a group-target cast does not turn the caster, so the shot keeps the facing `34` the fight left in the state. The cast-sequence seed leaves it `0`. Seeding `34` gives yaw `2014` on both sides and leaves both casts' scores where they were. |
| Why did Zenoir's first hit sound `0x200`, `0x16`, `0x16`? | resolved (the wrong stage on the pre-hit) | `disassembly` + `capture` | Arm 8's hit stages `+0x1EF`, else `+0x1F0`, with no knockdown fork (`0x801F77B4..0x801F77D4`), unlike the shared pre-hit, whose fork takes the knockdown entry on a monster with a get-up. Retail's recording shows clip `2`, then arm 9's `sb zero,0x1da` leaves its cue `0x21C`. |
| What triggers retail's in-battle steal? | resolved (the killing blow, once per strike chain) | `disassembly` + `capture` | Not a command and not a hit: `FUN_8004AD80`'s death-spoils arm (`0x8004B29C..0x8004B65C`) runs when a monster's knockdown clip ends at HP 0, and sets the latch `ctx[+0x27]` at `0x8004B3E4` **before** testing the killer, so an action's first kill spends its attempt. The action SM re-arms it at every strike chain's exit (`sb zero, 0x16(s5)` at `0x801E3A84`, `s5 = ctx + 0x11`). The gates, the roll (doubled by Items Up), the caption record and the table's two readers are on [`steal-table.md`](../../../formats/steal-table.md). |
| What does PROT 0907 (Nighto) roll? | resolved (a kill roll and a resist roll, and the boss case is forced) | `disassembly` + `capture` | `0x801F8534` is `rand() % 8` - zero kills, anything else confuses - and `0x801F853C` is `rand() % (0x13 - level) >= 9` for the resist. The resist is **forced**, not rolled, when `ctx[+0x287]` is non-zero *and* the victim's monster record `0x801C9348[seat-3][+0x20]` is set (`0x801F6BF0..0x801F6C24`), with an extra forced resist on `rand() % 3 == 0` for character index 3 alone. Gaza 2 reproduces it live: `ctx[+0x287] = 4`, record `+0x20 = 1`, boss untouched. |
| What does PROT 0941's `0x51` (enemy Steal) take? | resolved (a bag slot or an item off the steal table; no damage) | `disassembly` | Against a party victim it rejection-samples the 256-slot bag at `0x80085958` (`rand() % 0x100`, up to `0x400` draws), flooring the slot against `*(0x8007B5EA)` while `DAT_8007BD10[1] == 4`, then calls `FUN_80042310(id, 1)`. That gate is `lbu v1, 1($s5)` at `0x801F77E8`, `$s5` formed as `0x8007BD10` at `0x801F77B0`: **seat 1 holding roster character 4**, the split-bag condition - not a context field, since PROT 0941 makes no `+0x11` access. Against a monster victim it rolls `rand() % 100` against `0x80077828 + id*2`, the same table the player's Steal reads. The stolen id lands at `0x801C8FE0 + (seat-3)*4`, the message pointer at `0x800774AC`. |
| What is PROT 0904's arm 12? | resolved (the swept quantity is an **angle**, not a radius) | `disassembly` | `ctx[+0x6D8]` accumulates `frame_delta * 8` and the arm advances when it passes `0x1000` - a full 12-bit turn - so what moves per tick is the direction of a `±0x30` cone, not the radius of a ring. Seats `3..=6` are tested against it by bearing (`FUN_80019B28`); a seat is skipped while `(|d| - 0x30) < 0xFB1` unsigned, which admits both ends of the circle, and `+0x1D9` is what stops a seat being hit twice as the cone comes round. Settled at `0x801F7AC8..0x801F7AF0` (the add), `0x801F7EF0` (`slti 0x1000`), `0x801F7E80..0x801F7E88` (seats), `0x801F7CF0..0x801F7D14` (the two gates). Port `engine-cast::seru_magic_ticks`. |
| What drew Jedo's arms 6 and 7 dark? | resolved (one `rand()` word, from the pass the side-band stage falls on) | `disassembly` + `capture` | The subtractive sparks in front of the creature are placed off the `rand()` stream, whose position turns on the pass after arm 2's seek. `FUN_801F12D0` drops `ctx[+0x276]` behind the action SM, so the next pass is the one that blocks in `CdlSetloc` (`0x801F6D2C`), not the arm's next run inside the same pass. Recordings of `0x9A`, `0x9C`, `0x9D` and `0xA0` hold the one rule, and with it arms 6 and 7 read `1.000` on retail's steps ([the side-band token](../../../subsystems/cast-module/cast-voice.md#the-side-band-token)). |
| What held Terra's arm 10 low on retail's steps? | resolved (the shrunk row's ground shadow, drawn at full size) | `disassembly` + `capture` | PROT 0933's arm 0 seats the row at `+0x72 = 0x800` and halves each monster's `+0x58` (`0x801F6C38..0x801F6C68`), and `FUN_80048A08` draws the shadow disc through the body's scaled matrix (`0x80048AF4`, `0x80049084..0x800490AC`), so the victim's disc is a quarter of its size: about `20` pixels across in a retail ordering table of an arm-10 frame. Scaled, the `0x9F` film's arm 10 reads `.999` on retail's steps ([the ground shadow](../../../subsystems/renderer/battle-actor.md#the-ground-shadow)). |
| What are Enemy Steal's acceptance tests, and what does the consume touch? | resolved (a **third** test on shop price, and a window-bounded consume) | `disassembly` + `capture` | Beyond the roll and the occupied-slot test, the sampled item is accepted only when its `+2` **shop price** is non-zero, so the quest/found-only ids - 96 of the 256 - are unstealable. The consume `FUN_80042310` reads `gp+0x2D2` / `gp+0x2D4` as its first two instructions and scans only `[start, end)`, returning the `0x100` sentinel when it finds nothing; a steal outside the active window banners a success and removes nothing. `gp` is `0x8007B318` live, so `gp[+0x2D2]` is `0x8007B5EA`. |
| Where are the steal-result captions composed? | resolved (in SCUS `FUN_8004AD80`) | `disassembly` | The three `jal FUN_8003CB54` sites on the disc are all in `FUN_8004AD80` (`0x8004B2F8`, `0x8004B338`, `0x8004B60C`), each after a `FUN_8003CA78` copy of a template formed at `0x80077A38` / `0x80077A4C` / `0x80077A64`; `FUN_8003CB54` appends the `0xC2` escape pair. The caption is shown through `FUN_801D8DE8(0x5B)`. Port `engine-battle::battle_steal`, run from `World::tick_battle_animations` ([`steal-table.md`](../../../formats/steal-table.md)). |
| What is Swordie's slash routine `FUN_801F81DC`? | resolved (a four-slot progress timer, not a one-shot hit) | `disassembly` + `capture` | Each slash keeps a progress word at `0x801F8D9C + 4*i` that grows by `rate * speed` per call and lands its hit when it reaches `speed << 6`; arm 9 starts slash `i` once `ctx[+0x6D8]` passes `(i + 2) * speed * 16`. At four vsyncs per tick the timers reproduce the measured dwell (arm 7 sixty-five ticks, arm 9 twenty-five). Engine: `seru_magic_ticks::swordie_slash_step`. |
| Seru-magic summon visual (e.g. Tail Fire) | resolved (player visual; wired) | `capture` | [details ↓](#seru-magic-summon-visual-eg-tail-fire) |
| Monster steal item (Evil God Icon) | resolved | `capture` | [details ↓](#monster-steal-item-evil-god-icon) |
| Terra slot-3 / story-flag overlap | resolved | `capture` | [details ↓](#terra-slot-3--story-flag-overlap) |
| What sets the white pulses' phase in Barra's arm 7? | resolved (the pass count: the cloud cycle steps once a pass) | `disassembly` + `capture` | The emitter `0x801F8B18` calls stager arm 1 once a pass, and arm 1 seats the next of four cloud records by the word `0x801F9364` (`(w + 1) & 3`, `0x801F83DC..0x801F848C`), so where a pulse falls is the number of passes since arm 6's pass seated the emitter. Not `rand()`: on `--retail-steps` the Gobu Gobu film's (`0x8F`) arm 7 reads `.995`, its pulses pair for pair, against `.75` on the engine's own steps. What is left plain is the engine's step cadence through the arm ([cast module](../../../subsystems/cast-module/notes-summon-creatures.md#barras-sky)). |
| What brightens Barra's arm 7 every ten to twelve vsyncs? | resolved (a cloud of the four-record cycle reaching the lens) | `disassembly` + `capture` | The four records `0x801F8B40..0x801F8BE8` differ only in their texture band, each a quarter of the cloud page drawn as a `0x800`-wide sprite flying at the lens for `31` vsyncs. One is seated a pass in turn, so the frame whitens once every four passes: twelve vsyncs at step `3`, irregular because retail's arm-7 frames mix steps `3` and `4`. The same arm's sky is a separate matter: its scanline sample origin `ctx[+0x285]` / `+0x286` slides with the words `0x801F9360` / `0x801F9362`, which the port carries ([cast module](../../../subsystems/cast-module/notes-summon-creatures.md#barras-sky)). |
| Why does Theeder's arm 11 flash read a step ahead once a fade takes its spawning frame's step, and why does Gizam's arm 9 fall with the `0x32` hold? | resolved (neither does now; what is left is not the flash) | `capture` | On the Gobu Gobu films the frame luma tracks retail's pair for pair through both arms: Theeder's arm 11 within `0.6` on average (at most `3`) plain and `0.4` on `--retail-steps`, Gizam's arm 9 within `0.4` (at most `1.6`) on both. Theeder's arm reads `.916` / `.907` on the two seats, its residue the creature's sway and the spark lines over the flash's first frames; Gizam's reads `.97`. |
| Where do Gimard's arm-11 flame puffs spawn from? | resolved (from the walk's own pose, two a pass, as retail's) | `capture` | The burning-body emitter sheds two puffs a pass at the creature's pose of that pass. On `--retail-steps` (`LEGAIA_DIAG_CAST_PARTS` against a `--pose-objects` recording) the port's arm-11 spawns match retail's in number (`32`), in pool count (`10` live), in anim cadence and in the walk's cursor and live pair per pass, and their mean position per quarter of the walk lies within one walk step (`111` units) of retail's. Puff by puff they part by the jitter, a `rand()` deal ([battle-action-helpers](../../../subsystems/battle-action-helpers.md#the-burning-body-emitter-at-the-tail-of-fun_8004998c)). |
| What parts Gimard's late arms from retail? | resolved (the deal: the puffs' jitter words, which the plain film draws as retail does) | `capture` | A `--watch 0x80009010` recording counts arm 10's draws as `48` burning-body emits (four words each), `46` walker words and `24` frame-driver words, and arm 11's as `32`, `32`, `16`, `2`; the engine draws the same `262` and `176` words, and on retail's values only when the pass counts ahead are retail's (the invoke state `7` passes, arm 2 `64`, arm 6 `99`; [the pass counts](../../../tooling/cast-sequence-oracle/seru-set.md#the-bands-pass-count)). With those counts the plain film ends every state and arm on retail's seed word and arms 10, 11 and 12 read `.982`, `.984` and `.975`. |
| What paces and deals Ozma's late arms? | resolved (arm 21 on its own cost; arms 23 and 25 inside retail's own spread) | `capture` | Four recordings of the `0xA0` cast run arm 21 `194` vsyncs at step `4` and `161` at `3`, the ring's newest entry falling under the `0x2D1` threshold; the arm step table holds a row where a recording's frames cross a threshold, so the engine runs retail's passes there, and a part seated behind the frame's draw deal draws on its own frame ([the pass counts](../../../tooling/cast-sequence-oracle/seru-set.md#the-bands-pass-count)). |
| Do Ozma's arms 23 and 25 draw retail's words? | resolved (as nearly as retail repeats itself) | `capture` | The engine draws `4162` and `8574` words against the film recording's `4159` and `8565`, and a second recording of the same cast (`--watch 0x80009010`) draws `4187` and `8560`; over arms 16..25 the two recordings hold `49553` and `49569` words to the engine's `49565`. The emulator's two runs part by more than the engine parts from either. |
| What moves Genocidal Cannon's stars? | resolved (the wash emitter, one whole step a pass from the arming pass on) | `disassembly` + `capture` | A write watch on `ctx[+0x32A]` names one writer: the emitter `FUN_801F2410` (`0x801F2488`, the wrap at `0x801F2498`), called from the dispatcher's tail once a pass, adding `step * rate`. Arm 1's way out arms the wash with the frame step itself (`sb v1,0x27a(t1)` at `0x801F6CC4`) and rate `1`, so the word reads `4`, `8`, `12`. The port armed at one vsync and ran three lines under; armed at the step, both films are retail's frame for frame on retail's steps ([Genocidal Cannon](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0963-genocidal-cannon)). |
| Does the Hell's Rat steal's camera part from retail's on a case-6 yaw step? | resolved (no; the camera is retail's on every vsync) | `capture` | Against both recordings of the steal (`captures/film-retail/_w75-s3/rat_steal` and the set's own), the port's pitch, yaw, translation and focus equal retail's on all `184` vsyncs, on its own steps as on retail's, and the film is identical where it pairs. |
| Why is Evil Seru Magic's sky black under the white fade on one arm-28 frame? | resolved (Cort's Mystic Shield sphere stands a pass on the place his last draw stored) | `disassembly` + `capture` | Arm 28's first pass puts Cort back from his hidden seat, `(0, -896, 1024)`, to `(0, 0, 944)` and shows him. The sphere `0x80078644` takes his trio `+0x3C..+0x43` in the actor pass, ahead of the draw that stores it, so it still stands at `(5, -1100, 1036)` and its eleven additive faces (page `0x36`) miss the shot. Retail's table of that pass, rasterised, is the recorded frame to the pixel. Port: `World::battle_display_trio` ([the shield](../../../subsystems/cast-module/camera.md)). |

### Seru-magic summon visual (e.g. Tail Fire)

*Status:* resolved - player visual wired; enemy "Fire Tail" characterized

A player Seru-magic summon renders as its **namesake `battle_data` creature** through the rigid
TRS-keyframe battle draw. The per-spell slot-B overlay is a **spawn stager** of move-VM scene-graph
records, not the creature's draw; PROT 0900 is a screen-effect + top-view-grid overlay idle during a
summon. The enemy "Fire Tail" is one live move-VM part-actor.

**Dispatch and stager assignment**

- Battle SM `FUN_801E295C` state `0x29` resolves spell id `0x81..0x8b` via `PTR_801f6734[id-0x81]` +
  `FUN_8003EC70(id-0x79)`; `FUN_8003EC70(param)` loads extraction entry `param + 0x37F`
  ([`prot.md` § In-RAM TOC](../../../formats/prot.md#in-ram-toc)), so `0x81..=0x8b` → PROT `903..=913`
  (Gimard `0x81` → 0903, spell `0x83` → 0905). Overlays timeshare the slot-B buffer at link base
  `0x801F69D8` (`*DAT_80010390`).
- Capture: one mid-cast state per spell (the `gimard_summon_*` + `<seru>_summon_mid_cast` scenarios in
  `scripts/scenarios.toml`) holds the loader-B current-id `0x8007BC4C` at exactly `spell_id - 0x79`
  for all eleven ids, `0x81` Gimard → 903 through `0x8B` Nova → 913.
- Stager blocks (`legaia_overlay_images::summon_overlay`): `PLAYER_SUMMON_STAGER_PROT` 0903..=0913;
  `EVOLVED_SUMMON_STAGER_PROT` 0914..=0923 (`0x8c..=0x95`, same `(id - 0x81) + 903` run; 8 of 10 confirmed
  by capture, `0x90` / `0x91` by arithmetic); `HIGH_SUMMON_STAGER_PROT` 0927..=0934;
  `ENEMY_BOSS_STAGER_PROT` = the six Cort stagers 0938 / 0940 / 0944 / 0961 / 0962 / 0966.
  Ordinary-enemy casts bind the same way: the Delilas brothers → 0958 / 0959 / 0960, Zeto → 0946
  (`enemy_stager_binding`).
- Entry 0907 (Nighto) heads with the ASCII title `Hell's Music` + a normal MIPS prologue: the
  attack's display name (SCUS spell-table string `Hell's Music|Kill or confuse enemy.`; a `summon.dat`
  attack-name record, like Gimard's `Burning Attack`). It is not a dance-minigame dual use: the dance
  overlay (0980) has no slot-B loader callsite in any form (jal / tail-call / pointer-word /
  lui+addiu); its only loader-reaching call is the SCUS `FUN_80025BA0` wrapper (ids 5 / 6 → the 0900 /
  0901 move-FX pair), and its music is sequenced BGM.

**Stager records**

- A stager spawns each part through the SCUS part-stager `FUN_80021B04` (`a1` = world pos, `a2` =
  record pointer, `a3 = 0x1000`): `actor[+0x48]` = record move-buffer base, `actor[+0x70] = 2` (PC),
  then `jal FUN_80023070` ticks the move VM on `record+4`. High and enemy stagers spawn mostly
  through the pool wrapper `FUN_80050ED4` (→ `FUN_80021B04`, pool `DAT_801C90F0`).
- Record: `[i16 model_sel][u16 reserved][move-VM bytecode @+4]`, variable length, passed by absolute
  pointer (`lui 0x8020 / addiu`). `model_sel` dispatch in `FUN_80021B04`: negative → transform /
  pivot node (dominant; the mesh is bound by the move-VM anim-bank ops); `0x4000` / `0x4001` →
  render-mode node `+0x5A = 3` / `5`; otherwise `DAT_8007C018[model_sel + gp[0x754]]`. The base
  `gp[0x754]` is one per-battle value, `party_count + 2` (see
  [Per-spell magic power](actions.md#per-spell-magic-power--multiplier)).
- PROT 0905: 22 `FUN_80021B04` sites → 17 part records, all transform nodes, at file
  `0x180C..0x1E00` (runtime `0x801F81E4..`). The addresses resolve only under link base
  `0x801F69D8`; under `0x801F0000` they fall past the `0x5800` file. Parser
  `legaia_overlay_images::summon_overlay::parse` scans the spawn calls (direct + pool wrapper); disc-gated
  `summon_overlay_real`, `summon_overlay_block`, `enemy_stager_real`; CLI `asset summon-overlay`.
- **Trim before parsing.** A stager's extraction `.BIN` over-reads past the next entry's start LBA;
  the footprint is `(next_start_lba - start_lba) * 0x800` (`unique_content_len`), confirmed byte
  for byte by the Cort mid-cast saves against the slot-B resident image. Trimmed, record first words are only
  `-1` / small library indices / `0x4000`; untrimmed `0x1000` / `0x8000`-class "sentinels" and extra
  mesh records are neighbouring stagers' bytes.
- Mesh-bearing records are rare. Gimard's stager (0903) is a pure transform rig (every record `-1`),
  so its draw list is legitimately empty; Nighto (`0x85` → 0907) has one mesh record.
  `summon_scene_real` drives Gimard for the tick path and Nighto for the draw path.
- `0x4000` render-mode records live in five stagers, all player casts: Palma 0928 (4), Mule 0929,
  Jedo 0931, and the evolved casts 0916 (`0x8e`, 4) and 0921 (`0x93`, 6).
- No catalogued state holds a live `0x4000` node: the Cort enemy states' pooled part-actors all
  have `-1` records (`+0x56 = 4` / `+0x5A = 2` after move-VM rebinding), and the three Sim-Seru
  player-cast states hold no live stager part (no RAM reference to any stager record while it is
  byte-resident at slot B). An enemy casting a Sim-Seru creature would seat one
  (`crates/parity/tests/summon_render_mode_node.rs`); the node is decoded statically (next block).

**Part render modes (`FUN_80021DF4`)**

- The per-part tick `FUN_80021DF4` dispatches `+0x5A` into six modes: `2` / `6` parameter / colour
  tween; `3` (the `0x4000` node) a CLUT-cell HSV recolour (`FUN_80019D50`); `4` a cyclic VRAM-rect
  scroller (`StoreImage` / `MoveImage` / `LoadImage` = `0x8005842C` / `0x80058490` / `0x800583C8`);
  `5` (the `0x4001` node) a 3D positional **sound** emitter, not a visual node; `7` a framebuffer
  grab; otherwise a transform pivot. Channels and ports:
  [`move-vm.md` § Part render-tail](../../../subsystems/move-vm.md#part-render-tail-the-0x5a-render-modes-fun_80021df4).
- Port: the classification `engine-effects::summon::RenderMode` (`from_model_sel`,
  `// PORT: FUN_80021B04`), consumed by `SummonScene::special_render_nodes` / `part_draws` to split
  the audio-only node off the mesh draw path (tests `render_mode_classifies_only_the_sentinel_nodes`,
  `special_render_nodes_are_split_from_the_mesh_draw_list`); the move-VM call gate is
  `move_vm::actor_tick`.
- 239 field-resident prescript render-mode nodes (a resident-overworld mednafen read) are the
  non-summon validation source for the integration.

**PROT 0900 - the slot-B screen-effect + top-view-grid overlay**

- Residency: file `0x0640..0x2660` is byte-resident at `0x801F7018..0x801F9038` in
  `battle_gimard_tail_fire_a` (pin: `0x801F8000` ↔ file `0x1628`); function bodies are
  instruction-identical to the dance / Baka Fighter dumps.
- `FUN_801F811C` is the **screen-mask (iris) widget** handler, not a part transform: its four
  tweened channels are a screen rect's edges and its four quads (GP0 `0x28`) the black border bands.
  Each frame re-interpolates from the fixed start, latching only at `+0x9C == +0x9E`.
- It is kind 1 of a four-kind 2D widget family (scripted sprite `FUN_801F7A9C`, mask `FUN_801F811C`,
  image panel `FUN_801F849C`, letterbox `FUN_801F8A34`) driven from field-VM sub-ops inside
  `FUN_801DE840` (the ten ending scenes use op `0x43`):
  [`move-vm.md` § screen-effect widget family](../../../subsystems/move-vm.md#screen-effect-widget-family-prot-0900).
- Port: `engine-effects::screen_fx` (mask / sprite / panel / letterbox + the 4-mode `FUN_801DE4C8`
  interpolator; disc-gated `screen_fx_disc`).
- Apparent references to these handlers from stagers 0910..0915 are VA aliasing: in-file
  `FUN_80021B04` part records at coincident addresses under the shared slot-B base. The routine's
  port is `screen_fx::MaskWidget` (`summon::apply_translation_update` keeps the tween as a glide).
- The matrix code in PROT 0900 is the **top-view grid-instance renderer** `FUN_801F7088` plus a
  parallel second-cluster sibling (`RotMatrixX/Y/Z` x6, GTE `MVMVA`). Per grid cell:
  `TR = R_cam * cell_pos + TR_cam` and `R = R_base * Rx(rec+8) * Ry(rec+0xa) * Rz(rec+0xc)`, with
  `R_base` from the camera Euler `_DAT_8007B790/2/4`, per-axis skipped by record flags
  `0x80` / `0x100` / `0x200`; model `DAT_8007C018[rec+0x10 + base@0x8007B6F8]` into cluster-A
  `FUN_80043390`. It is not the summon or move-FX path (no call during a player summon, below).

**The player summon is a battle creature**

- PCSX-Redux capture of a player Gimard "Burning Attack" cast (Vahn solo; scenarios
  `gimard_summon_start` / `gimard_summon_visible` / `gimard_burning_attack`), exec-breakpoint counts
  across all three phases: `FUN_801F7088` = 0; move VM `FUN_80023070` = 2-3; part-stager
  `FUN_80021B04` = 1; battle per-actor draw `FUN_80048A08` = 35-64 per frame. Draw path:
  `FUN_80048A08` → per-object rigid-TRS keyframe decoder `FUN_8004998C` → cluster-A `FUN_80043390`,
  each object's Euler composed by `RotMatrixX/Y/Z` (ported in `crates/engine-vm/src/anim_vm.rs`).
  Probes `autorun_summon_rotation.lua` + `autorun_summon_path_reconcile.lua`; RAM dumps under
  `captures/summon_rotation/`.
- Creature identity, from the frame-0 RAM of `gimard_summon_visible` (`8aa0...`): battle actor
  table `DAT_801C9370` has slot 0 = Vahn (HP 196) casting `0x81`, slot 3 = a Gobu Gobu enemy (HP 76, 13 parts / ~10 actions; actor `0x8008350C`, `+0x5a = 3`, 13-group mesh table at
  `+0x44`, archive `0x800B2694` at `+0x4C`, `+0x88` self-ptr → `+0x8C`, 13x18 = `battle_data` id 4
  action 0), and a distinct 11-part / 2-action entity whose idle (`0x800BBB20`, 11x40) byte-matches
  `battle_data` id 10 "Gimard" action 0.
- Spell → creature map `0x81..=0x8b` (by name; the `"$2"` / `"$3"` enemy variants excluded): Gimard
  `0x81` → 10, Theeder `0x82` → 25, Vera `0x83` → 28, Gizam `0x84` → 55, Nighto `0x85` → 49, Zenoir
  `0x86` → 64, Viguro `0x87` → 74, Swordie `0x88` → 86, Orb `0x89` → 83, Freed `0x8a` → 92, Nova
  `0x8b` → 95 (`legaia_engine_effects::summon::summon_creature_id`, disc-gated
  `summon_creature_map_real`).
- Evolved block `0x8c..=0x95`, identified by its meshes (each `summon.dat` group's actor-record TMD
  byte-matches an archive record by longest common prefix, 8-17 KB each, for all of `0x81..=0x95`):
  Gola Gola `0x8c` → 98, Mushura `0x8d` → 101, Aluru `0x8e` → 80, Barra `0x8f` → 141, Kemaro `0x90` →
  144, Spoon `0x91` → 147, Slippery `0x92` → 150, Iota `0x93` → 153, Puera `0x94` → 156, Gilium
  `0x95` → 159. Map `legaia_actor_formats::summon_creatures::SUMMON_CREATURES`, disc-gated
  `summon_creature_tmd_map_real`.
- High block `0x99..=0xA0` (Juggernaut / Palma / Mule / Horn / Jedo / Meta / Terra / Ozma) matches no
  archive record: those summons have a bespoke mesh in the `summon.dat` group's raw part-pool slot
  (the same oracle asserts the non-match).

**Enemy "Fire Tail"**

- In the mid-cast frames `battle_gimard_tail_fire_a/_b` (disc + library gated
  `firetail_movefx_liveness`) the slot-B occupant is PROT 0900 (loader-B id `5`), not a per-spell
  stager, and an effect-actor-list walk finds no live widget.
- The live effect is one move-VM part-actor in pool `DAT_801C90F0`, ticked by the SCUS actor tick
  `FUN_80021DF4` (→ `FUN_80023070`; bound at `actor[+0xC]`). Its record (`actor[+0x48]`) is in
  battle-overlay (0898) data at `0x801F5xxx`, below the slot-B base; `model_sel` reads `-1`
  (transform node) / `5` (library mesh).

**Assets and engine**

- The CLUT band is byte-identical across the two frames: the motion is geometric, not palette
  cycling. Flame texture = PROT 870 (three 64x256 4bpp TIMs → battle VRAM
  `(320/384/448, 0)`, CLUT rows 474..476); flame mesh = PROT 871 (`etmd.dat`, 30-TMD pack) at
  `DAT_8007C018[26]`.
- Flame-atlas loader `FUN_80020050` (SCUS): uploads PROT entry `0x366` into VRAM twice via
  `FUN_8001fc00` (→ `FUN_8003e8a8`), VRAM region set up by `FUN_80017888` / `FUN_8001e54c` (param
  `0xf000`); gated on `_DAT_8007b868 == 0` (the gate `FUN_801dbe9c` reads); independent of the
  `FUN_800520F0` battle-bundle path (which pulls `0x367..0x36d`).
- Engine assets: PROT 871 → `World::global_tmd_pool[3..=32]`; the flame atlas uploads on battle
  entry, and the flame renders with the row-478 CLUT (`GIMARD_TAIL_FIRE_MODEL_INDEX = 26`).
- Summon render: a cast (`spell_id` in `0x81..=0x8b`) calls `World::request_summon_spawn` from both
  cast paths (`World::fold_battle_event` on `BattleEvent::SpellAnimTrigger`, and
  `cast_spell_on_slots`); the host drains `World::take_pending_summon_spawn` and
  `spawn_summon_creature` seats the creature (mesh, texture and animation from PROT 867), drawn by the
  pipeline below.
- Battle-actor animation pipeline: `legaia_actor_formats::monster_archive::idle_animation` (action 0, the
  `+0x8c` 9-byte TRS stream) → `legaia_engine_battle::battle_anim::MonsterAnimPlayer` (8.8 fixed-point
  loop cursor producing a `legaia_anm::PoseFrame`) → `legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot`
  (`R*v + T`, `Rz*Ry*Rx`). `enter_battle_render` attaches the clip per actor and
  `World::tick_battle_animations` advances it; disc-gated `battle_anim_real` (monster 1 = 28 frames x
  15 parts).
- Stager scene-graph: `engine_effects::summon::SummonScene` seeds one move-VM `ActorState` per parsed
  part (PC = 2 → `record+4`) and ticks it through the move VM (`World::spawn_summon` / `tick_summon`
  / `active_summon_part_draws`; `summon::summon_stager_prot_entry` maps id → entry; `play-window` `G`
  debug-spawns the Gimard stager); every Gimard part runs without an unimplemented opcode (disc-gated
  `summon_scene_real`). It drives stager records, not the creature draw.

### Monster steal item (Evil God Icon)

*Status:* resolved - static SCUS table `DAT_80077828`

What the player steals with the Evil God Icon equipped comes from a static `SCUS_942.54` table, not
from the PROT 867 monster record.

- Table `DAT_80077828` (file offset `0x68028`), indexed by 1-based monster id: entry at
  `DAT_80077828 + id*2`, a 2-byte `[steal_chance_pct, steal_item_id]` pair. **Chance first, item
  second** - the reverse of the monster record's `[item, chance]` drop fields.
- Capture: a live player-steal RAM read of Skeleton (id 13) gives `1e 8a` = 30% Incense, matching
  the banner; the table is byte-exact against the complete published steal table (item and chance)
  for every resolvable monster id.
- Not in the record, disc-measured: for the 185 monster ids both populated in PROT 867 and stealable
  in the SCUS table, no offset of the LZS-decoded monster blocks (13,030,964 bytes) or the raw
  `0x14000` slots (15,155,200 bytes) has the pair in either order (best 2/185 either way).
- Single-byte offset `0x48` scores 31/185, but `0x48` is `drop_item`, and steal and drop draw from
  the same 39-item consumable pool; none of the 31 also agree on chance at `0x49`. The best non-drop
  offset is 7/185.
- Monster ids `187..190` are stealable in the SCUS table but have no archive slot (PROT 867 is 194
  slots of `0x14000`, 186 populated).
- Parser `legaia_game_tables::steal_table`; randomizer `legaia_patcher::steal`. `enemies.toml` `steal` is
  ground-truth labelling; the SCUS table is authoritative.

Owning page: [`steal-table.md`](../../../formats/steal-table.md).

### Terra slot-3 / story-flag overlap

*Status:* resolved

The character-record base is `game+0x3C8` (live RAM `0x80084708`), with the display name at record
offset `+0x2A7`; `0x66F` is the *name* field, not the header size. Terra's record needs no special
case.

- Six in-game RAM captures: mid-game stats at `record+0x104` / `+0x11C` read back the expected
  per-character HP / MP for all four slots.
- The four-slot array runs into the global region: slot 3's tail (record offset `>= +0x2BC` =
  `game+0x12C0`) aliases the story-flag bitmap and inventory. Terra's meaningful fields (name, live
  stats, RecordStats) are before that boundary. Terra is the New Game template's fourth roster entry
  (HP 400) but never a savable battle-party member, so the aliasing is benign.
- Code: `RETAIL_CHAR_RECORD_HEADER_SIZE = 0x3C8`; `legaia_save::CharacterRecord::name()` /
  `set_name()` at `NAME_OFFSET` (`+0x2A7`); `Party::from_retail_sc_block` reads a populated save's
  stats (checked against an SC block synthesised from a live RAM dump).

### A scatter's density and Mushura's late rampage hit

Grade: capture and disassembly. A pass runs a frame step of one-vsync module ticks (`World::module_pass`), and an arm's per-pass spawn call runs on the pass's first tick only (`CastFxState::module_pass_repeat`); once a tick it would seat a step times the records (PROT 0915's `0x801F8108` trail: retail holds five live parts in one RAM read; PROT 0957's sparks double at step `2`). Mushura's first rampage hit lands on retail's frame because arm 9's pass stores the creature's heading on its target (`jal 0x80019B28`, `sh v0,0x46(s4)` at `0x801F7578..0x801F7594`), so arm `0xC`'s chase sets off along that heading, not arm 8's spin left in `+0x46`; the sound cue score reads `1.000`.
