# RAM map: overlay slot A

Part of [the RAM map](../memory-map.md): what each slot-A overlay keeps at `0x801CE818+`.

Slot A is the per-mode code window. Every image below links at `0x801CE818` (the base the loader reads from `*DAT_8001038C`), the mode's INIT handler streams its PROT entry in with `FUN_8003EBE4`, and exactly one is resident at a time - the same VA is a dialog routine in the field and the battle state machine in battle. Images, extents and the modes that load them ([`boot.md`](../../subsystems/boot.md#game-mode-state-machine), [`static-overlay-pipeline.md`](../../tooling/static-overlay-pipeline.md)):

| PROT | Extent | Image | Loaded by |
|---|---|---|---|
| 0895 | `0x801CE818..0x801F4017` | Boot `init.pak` - publisher logos, front-end hand-off | the pre-loop boot call, mode 16 |
| 0897 | `0x801CE818..0x801F3817` | Field / town / dialog / world map | mode 2 `MAIN INIT` |
| 0898 | `0x801CE818..0x801F7017` | Battle | mode 20 `BATTLE` |
| 0899 | `0x801CE818..0x801F3817` | Menu: title screen, pause menu, save, shop, casino prizes | mode 22 `CARD INIT` |
| 0902 | `0x801CE818..0x801CF017` | Game over (unreachable in retail) | mode 18 |
| 0970 | `0x801CE818..0x801F3017` | STR / MDEC movie player | mode 26 `STR INIT` |
| 0971 | `0x801CE818..0x801D0017` | Debug menu | mode 0 `CONFIG INIT` |
| 0972 | `0x801CE818..0x801D9817` | Fishing | mode 24 minigame warp |
| 0973 / 0974 | `..0x801CF017` / `..0x801D2017` | Dev modules `OTHER2` / `OTHER3` | mode 24 |
| 0975 | `0x801CE818..0x801D4817` | Slot machine | mode 24 |
| 0976 | `0x801CE818..0x801DC817` | Baka Fighter | mode 24 |
| 0977 | `0x801CE818..0x801D2017` | Muscle Dome contest hub | mode 24 |
| 0979 | `0x801CE818..0x801D2817` | Field-to-battle intro (`efect init`) | mode 8 |
| 0980 | `0x801CE818..0x801D6817` | Dance | mode 24 |
| 0981 | `0x801CE818..0x801CF817` | World-map top-view debug image | mode 12 `MAPDSIP` |
| 0896 | links at `0x801D4DF0` | Foreign-build options / status image - nothing on this disc loads it | - |

The extents are the PROT entries' own sectors, the slice the loader streams. Where an image's code stops short of its extent, the rest is uninitialised data or bytes inherited from the packer's buffer ([`disc-coverage.md`](../../tooling/disc-coverage.md)).

Because the loader streams exactly that many sectors (the TOC gap, unclamped), what sits above a short image is whatever the previous image left there. While the field (0897) or menu (0899) is loaded, `0x801F3818..0x801F69D7` holds leftovers - the battle image's bytes, or `init.pak`'s, whose extent runs to `0x801F4017` and which references the range 104 times. Neither 0897 nor 0899 forms an address in it; the SCUS references at `0x801F53D4` / `0x801F53D8` are battle-only ([`move-power.md`](../../formats/move-power.md)). The menu overlay replaces the field overlay at the same base when the pause menu opens, so a menu-time address in `0x801CE818..0x801F3817` never names field code.

Neither a "title overlay at `0x801C0000`" nor a "menu overlay = PROT 0896 at `0x801C5818`" exists: the title screen is PROT 0899 code (its tick `FUN_801DD35C` is 0899 file `+0xEB44`), and `0x801C5818` is heap.

## Field / dialog / world map (PROT 0897)

| Address | Type | Purpose |
|---|---|---|
| `0x801CEC40` |  | `u32[8]` screen-frame **corner-writer table**. The eight `jr` targets `801DDA90` / `AB8` / `AE0` / `B00` / `B20` / `B4C` / `B78` / `BA0` that the per-actor frame emitter `FUN_801DD9D4` dispatches through, one per iteration; each writes four `POLY_F4` corner halfword pairs at `a1[+0x08..+0x16]` and `j`s the shared tail `0x801DDBC8`. These words are the family's only references. |
| `0x801CF344` | text | The world-map **dev-menu row strings**, PROT 0897 file offset `0xB2C`, formed by the `lui`/`addiu` pairs at `0x801EAE44` and `0x801EB320`. PROT 0981 aliases the VA as the other slot-A occupant and the two are never co-resident. |
| `0x801D065C` / `0x801D06BC` / `0x801D071C` / `0x801D078C` | code | `Walk Thru Walls` cheat sites. Each word is a `beq v0,zero,...` in the player movement controller `FUN_801D01B0`'s collision path (`0x10400025` / `0x1040000D` / `0x10400028` / `0x1040000C`); the cheat writes `0x06` over the low byte, i.e. it rewrites the branch displacement - a code patch, not a collision-state byte. |
| `0x801D5C08` / `0x801D5D60` |  | The `+0x08` handlers of two ledge-hop templates. The templates are at `0x801F227C` and `0x801F22AC` (`[0, 0xFFFF0000, handler, 0, 0, 0]`), spawned through `FUN_80020DE0` at `0x801D245C` / `0x801D2634` / `0x801D57C0` and `0x801D2760`. The handler addresses are referenced only as data words in those templates, which a five-form reference sweep run `--tables-only` drops as incidental code ([falsified](../re-do-not-re-walk.md#field--locomotion)). |
| `0x801F21B4` / `0x801F2214` / `0x801F2254` |  | The **three probe tables**. Not one twelve-row table: the actor-collision probes at `0x801F21B4` (six rows, formed at `0x801CFE74` / `0x801D5A70`), the leading-edge wall probes at `0x801F2214` (four rows, `0x801CFEE8` / `0x801CFFC0` / `0x801D009C`) and the interact facing compass at `0x801F2254` (eight `±64` points, `0x801D0834`); the last ends at the `lw`/`sw` scalar `0x801F2274`. Together the head of the overlay's **data segment** (file `0x2399C..0x25000`), which is not one table. `legaia_disc_audit::field_probe_tables`. |
| `0x801F271C` |  | The one plain **actor template** MAIN INIT spawns. 24-byte descriptor whose `+0x08` handler is `FUN_801D6058`. Materialised once, by `addiu a1,0x271c` at `0x801D6FC0` -> `jal 0x80024c88` at `0x801D6FD8`, with `sh s0,0x1a(v0)` seeding the `+0x1A = 1` scene arm; gated on `_DAT_8007B8B8 == 0`, a **per-scene** gate rather than a boot-only one, so the template is spawned on every ordinary scene entry. Its spawn seat is `(0xA40, 0, 0xA40)` - the template's, not the player's. It is not a cutscene element. |
| `0x801F2738..0x801F3538` |  | The dialog pager's row window: `0x801F2738` row scroll (1/16 px), `0x801F273C` hide countdown, `0x801F2748` reveal counter, `0x801F274C` collapse ramp, `0x801F2750` scroll speed / skip latch (`0x24` / `0x25`), `0x801F275C` short-row hold, `0x801F3534` rows on the page, `0x801F3538` pending text pointer. See [`mes.md`](../../formats/mes.md). |
| `0x801F2778` / `7C` / `80` / `84` | 4 × i32 | Write-only mirrors of the scratchpad visible tile window `0x1F8003E8..EB`; no reader on the disc. |
| `0x801F2798` / `0x801F279C` |  | The **camera ease descriptor list**. Six records of `(live global, staging field, width code)` the ease `FUN_801DB510` and the snap `FUN_801DB8EC` walk: pitch `0x8007B790` from staging `+0x02`, yaw `0x8007B792` from `+0x06`, the eye trio `0x800840B8` / `BC` / `C0` from `+0x0E` / `+0x12` / `+0x16`, and GTE `H` `0x8007B6F4` from `+0x26`. Roll is not in the list - the follow camera never rolls. |
| `0x801F2804` |  | The **ease shift table**. Sixteen bytes indexed by the parameter block's `0x8007B60B >> 4`. Each step is `delta >> shift` plus the sign of the delta; a code of `0` snaps in one frame and a code of `0x40 + n` takes the two-shift form `delta >> n` + `delta >> (n + 1)`. |
| `0x801F291C+` | records | Field-overlay effect-descriptor records `[0xFFFF0000][handler ptr][4 param words]`, in PROT 0897's data segment. Slot `0x801F2920` holds the CLUT cross-fade SM `FUN_801E4794` (the world-map palette-cycling writer); sibling slots point at `FUN_801E4D8C` / `FUN_801E5154` / `FUN_801E5338`. |
| `0x801F2948` |  | The **reflection-controller descriptor**. `[0xFFFF0000][0x801E5154][4 param words]`, one slot of the effect-descriptor run above. Materialised by the `lui`/`addiu` pair at `0x801E5780` inside the spawner `FUN_801E573C`, which field-VM `4C 86` calls; `4C 87` retires every actor on the same handler. The spawned actor carries `+0x90` = the executing script's context (the image) and `+0x94` = the actor its last operand byte named (the source), with the mirror line and tracking rect in `+0x80..+0x8A`. |
| `0x801F2B98` |  | **Panel-window descriptor table**, seventeen `0x1C`-byte records, painter pointer at `+0x18` (base formed at `0x801E9B70`). The world-map panel sizer `FUN_801ECA08` and the dev-menu panels index it ([`world-map.md`](../../subsystems/world-map.md)). |
| `0x801F33B4` |  | The **subsystem-handler id table**. 52 words, `jalr`-dispatched by `FUN_801F159C` on the actor's `+0x50` id: `7` the state pick `FUN_801F1F4C`, `0x30` the pause-menu session `FUN_801ED308`, `0x29` / `0x2B` Riremito / Rula. Reached by value, so no address reference names a slot. |
| `0x801F3518` | u32 | Running camera angle for the cos-rotation POLY_FT4 batch. Advanced by `DAT_1F800393 * _DAT_801F3524` per `FUN_801D7EA0` call; masked to the 4096-entry trig LUT reached through `0x8007B81C` (the sine base). |
| `0x801F351C` | u32 | One-shot gate flag for the world-map POLY_FT4 batch emitter. `FUN_801D8258` sets it to `1`; `FUN_801D7EA0` clears it after one emission. It is field-overlay data (PROT 0897's image runs to `0x801F3818`), so it is reloaded with the overlay rather than surviving a swap. |
| `0x801F3520` | u32 | Render scale / range. Sourced from `_DAT_8007BCD4` via `FUN_801D8258`'s `param_2`. Used both as `local_3c` and `local_3c / 5`. |
| `0x801F3524` | u32 | Angle step per frame tick. Sourced from `_DAT_8007BCD8` via `FUN_801D8258`'s `param_3`. |
| `0x801F3528` | u32 | OT layer / draw priority. Sourced from `_DAT_8007BCDC` via `FUN_801D8258`'s `param_4`. |
| `0x801F3580` |  | The **camera staging descriptor**. The composer `FUN_801DAB90`'s output and the ease's input: pitch `+0x02`, yaw `+0x06`, roll `+0x0A` (always zero), the eye-space translation trio `+0x0E` / `+0x12` / `+0x16`, the focus trio `+0x1A` / `+0x1E` / `+0x22`, GTE `H` `+0x26`. Every store into it is a `sh`. |
| `0x801F35C0` |  | Tile-board **cell buffer pointer**. `DAT_801F35C0 = FUN_80017888(0, width * height)` at `0x801EF3E8..0x801EF3F4` - exactly one byte per cell and nothing pads it. Freed with the tile-actor table `DAT_801F35BC` by the walk SM's teardown state `0xE` (`FUN_80017B94`, `0x801EFE78` / `0x801EFE88`). See [`tile-board.md`](../../subsystems/tile-board.md). |

## Battle (PROT 0898)

| Address | Type | Purpose |
|---|---|---|
| `0x801CED44` | u32[] | **battle action-SM jump table** (PROT 0898), indexed by `ctx[+0x07]`. It is what names an arm's owning state: the word at `0x801CEE38` holds `0x801E3DD8`, so that arm is slot `0x3D` - the Spirit / Item wait state and the only caller of the cast-cue dispatcher `FUN_801F3990` ([`battle-action.md`](../../subsystems/battle-action.md)). |
| `0x801CF56C` | u32[32] | **capture-class cast-tick arm table** (PROT 0898 data; sibling of the `0x801CF4EC` table behind `FUN_801F1ED4`). Read by `FUN_801F2160`, indexed by the spell record's `+1` sub-id; arm `i` calls into PROT `935 + i`. |
| `0x801F4DFC` | ptr[3] | PROT 0898: the per-character Ra-Seru absorb-caption prefixes (index character id - 1); `0x801F4C28` is the shared suffix. Battle element `0x59` composes prefix + Seru spell name + suffix into `ctx+0x1F9`, the buffer elements `0x59` and `0x65` both render. Parser `legaia_game_tables::absorb_caption`. |
| `0x801F5CF8` / `0x801F5D90` | code | The `effect_id` special-case handlers of the battle effect cluster ([`effect-vm.md`](../../subsystems/effect-vm.md)). |
| `0x801F6950` | u32 | **battle-action overlay PRNG state** (`FUN_801D0290`). Overlay-resident, so it is not the SCUS `rand()` seed and its draws do not perturb that stream. |
| `0x801F696C` |  | The arts queue builder's **special-trigger** flag: cleared at the head of `FUN_801EED1C` (`0x801EED88`), set to `1` by the Miracle arm, the Super tail match and `FUN_801F0450`'s auto-fill arm. Its one reader, `0x801E3840`, gates the strike loop's per-frame swing drift. [Details ↓](cells.md#0x801f696c---the-special-trigger-flag) |
| `0x801F6978` / `0x801F6980` |  | Battle-overlay data just below the slot-B base: `0x801F6980..0x801F6987` is the multi-cast **value-readout window** (four slots, count at `0x801F6974`, row `0x801F6834`) that `FUN_801E805C` renders and tears down. PROT 0915 also writes it (seven pairs), reaching *down* into PROT 0898's data ([`cast-module.md`](../../subsystems/cast-module.md)). |
| `0x801F6990` | u32[16] | The arts queue-builder's per-token side array: `1` = an accepted art's starter (build loop), `4` = a Super tail-replace starter; read by the marked-starter reorder pass `0x801EF8A0..0x801EF968`, and by SCUS `FUN_8004AD80` at `0x8004B804`, whose store at `0x8004B80C` raises the Arts banner selector `ctx[+0x28B]` over the `3` written just before it. |

## Menu, title, save and shop (PROT 0899)

| Address | Type | Purpose |
|---|---|---|
| `0x801E43E8` / `0x8007B42C` |  | The two tables behind the equip browse column, which is a **slot map** rather than the equip-byte index. Row `0` is the **weapon** row and takes a per-character halfword from `0x8007B42C` (`2, 3, 2` in `SCUS_942.54` - Vahn and Gala's weapon byte is `2`, Noa's `3`); rows `1` and up index `0x801E43E8`, `00 01 00 04 05 06 07`, so the order is weapon, helmet, body, footwear, three Goods. The panel's `slti v0, s0, 4` guard silences exactly the four gear rows. The panel's window-25 row is the **browse row**, not the `EquipSlot` index. |
| `0x801E43F0` | u8[4] | The per-character equip **mask bits** `01 02 04 00`, `and`ed with the equipment record's `+6` character mask; read at `0x801CFA0C`, `0x801D5808`, `0x801DB580`. The byte below it, `0x801E43EF`, is alignment - no word, `lui`/`addiu` pair or branch in any image reaches it, which is what makes the `0x801E43E8` run three tables rather than one. |
| `0x801E43F4` | u16[8] | The per-row slot **pictogram ids** (four gear codes, `0x46` three times for the Goods rows, `0` terminator), read with `lh` at `0x801D22B4`, `0x801D252C`, `0x801D3F44`. |
| `0x801E4404` / `0x801E442C` / `0x801E44B8` / `0x801E4518` |  | The **options tables** and the casino prize table. The options display layout (ten `[u16 row_id, u16 advance]`), its shared string-pointer table, the eight-byte row-node list (zero-terminated; `lw` / `bnez` at `0x801D2A0C`), and the prize-exchange table (`0x60`-byte blocks of eight-byte rows). Each is formed by its consumer's `lui`/`addiu` pair ([`field-menu.md`](../../subsystems/field-menu.md#options-screen)). The same VA `0x801E4404` in PROT 0897 is unrelated data ([`overlay-va-aliases.md`](../overlay-va-aliases.md)). |
| `0x801E46B0` | i32 | Menu-overlay **selected / staged item id**. The window-34 description box (`FUN_801D4A80`) draws nothing at `<= 0`, and the window-25 compare panel `FUN_801D1290` returns outright at `== 0` (`beq` at `0x801D12BC`) - which is why that panel appears and disappears with the candidate list rather than persisting across the browse step. |
| `0x801E46B4` / `0x801E46B8` | u32 | Shop **quantity** under edit, and the stock cap it is clamped to. The pad handlers `FUN_801DB7F4` / `FUN_801DBD94` step the quantity by `+1` / `-1` (`addiu v0,v0,0x1` at `0x801DB9C0`) and `+10` / `-10` (`addiu v0,v0,0xa` at `0x801DBA58`), clamping against the cap and `1`; the cap is `min(gold / price, 0x63, 0x63 - held)`, derived in phase 0. So the quantity is a value with a stepper, not a cursor into a row list ([`shop.md`](../../subsystems/shop.md)). |
| `0x801E46D0` | u32 | Menu-overlay packed **toggle state word** for window 46 (`FUN_801D603C`); bits `0x4000` / `0x2000` / `0x1000` and the low 12 bits select each row's marker kind. |
| `0x801E4DC0` | u8[8] | The equip browse step's **content-id table** (`00 17 15 16 18 1C 1D 1E`, PROT 0899 file `0x165A8`). The step writes one of these into window 23's descriptor `+0` per row, which is what sends the four gear rows and the three Goods rows to different candidate builders. |
| `0x801EF018` | struct | Title-overlay **state struct** base. `+0x154` (`0x801EF16C`) = title-attract countdown (init `0x8000`, decremented by `0x1F800393` per frame; underflow writes `0x8007B83C = 0x1A` -> STR FMV mode 26 -> `MV1.STR`); `+0x158` (`0x801EF170`) = title-overlay frame counter. |
| `0x801EF120` |  | `state[-0xEE0]` **pre-roll / fade ramp**. Counted **down** by `0x80 * frame_scalar` by `AttractIdle` (`0x10`) while the screen is still animating in, and counted **up** to `0x1000` by sub-mode `0x18` before it hands to `0x14`. |
| `0x801F0204` |  | `state[+0x204]` **sub-mode selector**. Drives `FUN_801DD35C`'s jump table; 56 stores across the graph. `0x801DD920` is the *instruction* address of the `sw v0,0x204(a2)` that writes it, not the word - see [`boot.md`](../../subsystems/boot.md#a-cold-boot-always-shows-sub-mode-0x10-never-0x02). |
| `0x801F0208` |  | `state[+0x208]` **previous sub-mode**. The sub-mode the previous frame ran; the tick preamble compares it against `+0x204` to log a mode change. |

## Boot `init.pak` (PROT 0895)

| Address | Type | Purpose |
|---|---|---|
| `0x801F369C..0x801F3EB0` |  | `init.pak`'s own globals: `0x801F369C` six-record logo sprite-descriptor table; `0x801F3714` / `0x801F3764` effect-part tables; `0x801F3978..0x801F39A4` memory-card driver state; `0x801F3EA8` fade level; `0x801F3EB0` boot flags. All sit above the image's code, a cross-check that the slot-A base is right. |

## STR / MDEC movie player (PROT 0970)

| Address | Type | Purpose |
|---|---|---|
| `0x801D0D4C` |  | The one-shot init flag. Head of the **initialised** data segment, distinct from the uninitialised region above - the reason the entry has two separate runs. |
| `0x801D0D58` / `0x801D0DDC` |  | The two **MDEC command packets**. `0x801D0D58` = header `0x40000001` then the luma / chroma quant matrices at `0x801D0D5C` / `0x801D0D9C`, which `FUN_801CFCDC` copies from its caller; `0x801D0DDC` = header `0x60000000` then a static IDCT matrix. Both go out through `FUN_801CFFDC(pkt, 0x20)`. |
| `0x801D0E60..0x801D0E9B` |  | The **hardware-register pointer block**. Fifteen words, loaded by `FUN_801CFFDC` and its siblings: DMA channels 0-2 (`0x1F801080..0x1F8010B8`), MDEC0 / MDEC1 (`0x1F801820` / `0x1F801824` at `0x801D0E90` / `0x801D0E94`) and DPCR (`0x1F8010F0` at `0x801D0E98`). A pointer block, not a strided table. |
| `0x801D19A0` |  | The play loop's **decode context**. `0x50` bytes, formed by `801cf10c addiu a0,v0,0x19a0` as the argument to the ring/rect init and passed to every play-loop helper. Head of the image's uninitialised data region, which its loader transfers as part of the sector extent - so the region reads as a zero hole in the extracted entry. |
| `0x801D19F0` / `0x801D91F0` |  | The two **slice staging buffers**. `0x7800` bytes each, stored to `ctx+0x0C` / `ctx+0x10` and ping-ponged on `ctx+0x14`. |
| `0x801E09F0` / `0x801E0A00` |  | Four globals, then the **STRv2 VLC table**. The globals include the demuxer's end-frame latch and the decoder selector; the `0x11000`-byte table destination ends flush against its unpacker `FUN_801F1A00`, whose packed source is at `0x801F1AE8` in the same image. Port: `psx_mdec::strv2_table`. |

## Fishing (PROT 0972)

| Address | Type | Purpose |
|---|---|---|
| `0x801D90DC` / `0x801D912C` / `0x801D9194` |  | Shared tackle / prize sub-screen cursor (seeded from `_DAT_80084450` by hub rows 2 / 3); the hub menu cursor; the line's **projected second endpoint**, filled by `FUN_8003D368` at `0x801D1FB4` (projecting `*s4 + 0x128`) and copied to the fishing line packet's `+0x10` - that it is the rod tip is an inference. |
| `0x801D9168` |  | Tension gauge. |
| `0x801D9174` / `0x801D9178` / `0x801D917C` | 24.8 fixed | The fishing **lure's (x, y, z)** accumulators, seeded from the halfword triple below shifted `<< 8`. The `x` copy is drifted by `frame_delta << 11` each frame the walk-grid probe `FUN_801D7030` reports an obstructed sub-cell (`0x801D2E34..0x801D2E58`), the sign taken from the low bit of `_DAT_80084460`. |
| `0x801D9184` / `0x801D918C` |  | Two tracked 2-D points in the **fishing** overlay, read as `(i16 x at +0, i16 at +4)`; `FUN_801D765C` returns their separation in 64-unit sub-cells and `FUN_80019B28` the bearing between them. The second is the **lure**, and it is a 3-D triple: `0x801D918C` x, `0x801D918E` its **height** (the spawning actor's `+0x16` less `0x80`, `sh a0, 2(a2)` at `0x801CFCEC`), `0x801D9190` z - which is the `+4` the 2-D readers take, stepping over the height. |
| `0x801D91B4` |  | **Hooked latch**, set when the fish takes. It is the *only* gate on the catch HUD's depth readout and tension bar (`FUN_801d1580`), and the strike-splash seed reads it clear - so a host that adds an idle-phase gate of its own draws a different HUD from retail's between the strike and the hook. |
| `0x801D91B8` / `0x801D9108` | i32 | The **caught fish's size** and its copy. Summed from four terms, one of them the remainder of a random draw taken modulo the per-cell water weight (`div s0, s4` at `0x801D3728`, `mfhi` at `0x801D3750`), and stored at `0x801D3814`; `size + 0x400` becomes the spawned object's render scale (`sh a0, 0x72(s1)` at `0x801D381C`). |
| `0x801D91CC` |  | Active fish ID. |
| `0x801D91D0` | ptr | The **hooked object**: the actor the catch spawns through `jal 0x80024C88`, and the one the size above scales. |
| `0x801D91DC` / `0x801D91E4` |  | Fishing overlay **reel-cadence ring**: write index, then 16 `(button, duration)` records of two words. `FUN_801D746C` clears both; `FUN_801D3DB4` walks them. Not a catch log. |
| `0x801D9274` |  | Casting power. |
| `0x801D9298` |  | Fish life. |

## Dev module `OTHER3` (PROT 0974)

| Address | Type | Purpose |
|---|---|---|
| `0x801CEF40` |  | Dev module PROT 0974 (`other3`): the **roster table**. 81 records on a `0x84` stride, walked by `FUN_801CED68` (`801cee00 addiu s3,v0,-0x10c0` forms the base). Its text is Shift-JIS stored as little-endian `u16`; the image itself is a USA build, so the Japanese text is an encoding rather than a foreign link. Parser `legaia_disc_audit::other3_roster`. |

## Slot machine (PROT 0975)

| Address | Type | Purpose |
|---|---|---|
| `0x801D3CAC` |  | Punch-mode unlock. |

## Baka Fighter (PROT 0976)

| Address | Type | Purpose |
|---|---|---|
| `0x801D70C4` / `0x801D711C` / `0x801D7134` |  | Three data blocks at one end of the image. A `u32[22]` gold ladder (`0` to about 70k), a packed-pair block, and the help panel's eleven-word **string pointer table**. The last one's words descend from `0x801CE948` to `0x801CE818` - the slot-A base itself - because they address the image's own head string pool, laid out backwards; the lowest word is the leading NUL, so line eleven is a deliberate blank. |
| `0x801D7DC8` |  | Player special-camera table (three `0x20`-byte rows, indexed by actor `+0x5A`). |
| `0x801DBF06` |  | Gates the secret opponent's tally variant `0x6D` and the `0x33` / `0x34` camera variant. |
| `0x801DBFC4` |  | Player life. |
| `0x801DBFF0` |  | Rounds-won counter. |
| `0x801DC06C` |  | Computer life. |

## Muscle Dome contest hub (PROT 0977)

| Address | Type | Purpose |
|---|---|---|
| `0x801D1A78` |  | The contest hub's **arm word**, dispatched by `FUN_801CF870` through the 51-entry table at `0x801CE990`; the re-entry init seeds `0x0A` at `0x801CEE2C`, and a natural second visit reads `0x0A` beside latch `1`. |
| `0x801D1A7C` |  | The still's **level** - broadcast into all three colour bytes of each quad, the call skipped at zero (`beqz a0, 0x801D00B8`). Six hub arms own it: the re-entry init zeroes it at `0x801CECD0`; arm `0x0A` raises it `4 dt` to `0x80`, `0x0B` lowers it `2 dt` to `0x40` while tally lane 0 sits at its clamp, `0x0C` and `0x15` hold, `0x14` raises it again on the latch-`1` arm, and `0x16` drains it `2 dt` to `0` at `0x801D002C..0x801D0040` ([`ringside-still.md`](../../formats/ringside-still.md#on-a-natural-re-entry)). |
| `0x801D1ABC` / `0x801D1AC0` / `0x801D1AC4` / `0x801D1AB8` |  | The tally screen's four per-lane **fade counters**, each clamped at `0x10` - the brightness source the six drawn rows pick from, using four of them (`[0, 1, 2, 0, 3, 3]`) rather than six. |
| `0x801D1AC8` |  | The shared **sink** lanes 0..2 drain into - the HP-restore accumulator - drawn as row **3**, between lanes 2 and 3 rather than under them. Lane 3's own sink is `_DAT_80084440`, the running contest tally, drawn as row 5. |
| `0x801D1ACC` / `0x801D1AD0` / `0x801D1AD4` / `0x801D1AAC` |  | The four per-lane **pending** values the count-up drains, drawn as rows 0, 1, 2 and 4. `0x801D1ACC` is lane 0's: `FUN_801D1184` re-forms the `0x801D` base into a different register between the product and the store (`0x801D11E0` / `0x801D11F0`), so the store's lane has to be read off the second base. |
| `0x801D1AE0` |  | **Panel-still latch** in the contest hub PROT 0977. Zero draws the hub's live six-tile scene; non-zero draws the ringside still as two `POLY_FT4` quads (`FUN_801D00F8`). Written only by the arena init `FUN_801CEA6C` - `0` at `0x801CEB54` on a first entry, `1` at `0x801CEC04` on every re-entry - so the still is a re-entry screen. |
| `0x801D1AE4` |  | Free-running **SFX voice counter**; `FUN_801D1288` round-robins one key-on per frame across voices `0x10..=0x13` on `counter & 3`. Not a brightness cell. |

## Dance (PROT 0980)

| Address | Type | Purpose |
|---|---|---|
| `0x801D46CC` | records | Dance-overlay **HUD widget table**, 34 records x 20 bytes (`addiu v0,v0,0x46cc` at `0x801D2F74`, index `(a2 & 0x3FF) * 20`). Record 0 is the count-in banner: CBA `0x7D0A` at `+0x06`, texel seat `(0x48, 0x90)` at `+0x08`, texel cell `0xA0` x `0x20` at `+0x0A`. The cell is a full extent, not a half-extent: `FUN_801D2F38` halves both at the caller's `0x1000` unit scale (`(w * scale) >> 13` at `0x801D3180..0x801D319C`) before centring on the seat, so the drawn banner is 160 x 32. Layout and the slide / hold callers (seats `0x77` / `0x78`) in [`minigame-dance.md`](../../subsystems/minigame-dance.md#hud-widget-table-dat_801d46cc--emitter-geometry). |
| `0x801D53CC` |  | Dance-points counter. |

## PROT 0896 (never loaded)

| Address | Type | Purpose |
|---|---|---|
| `0x801D4DF0` |  | **PROT 0896's link base.** Recovered from the image's own call graph, not from a capture: ten corroborating `jal` targets, all 218 internal `j` landing in-file, and three in-image VA word runs, one holding the base itself. Nothing on this disc loads the image - zero of its 322 SCUS-range calls reach a `SCUS_942.54` function entry - so no runtime window ever holds these addresses ([`static-overlay-pipeline.md`](../../tooling/static-overlay-pipeline.md#a-resolution-ratio-is-not-a-base-test)). |
