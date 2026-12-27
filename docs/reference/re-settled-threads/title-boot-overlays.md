# Settled threads: Title / boot / overlays

One area of the [settled reverse-engineering threads](../re-settled-threads.md) register.
The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../re-settled-threads.md#the-evidence-column).

This area covers what happens between power-on and the first playable scene: the boot logos, the
title screen and the opening of a New Game. It also covers the *overlays*, pieces of code that the
game loads from the disc into RAM beside the executable `SCUS_942.54`. Most of the game logic is
in overlays. Many of them use the same load address, so a function address means something only
together with the overlay it belongs to: which disc entry that is, for which address it was
linked, and what loads it. The entries below also deal with the flags for the build and for
debugging, the Muscle Dome's place in the battle engine, and the limits of the item bag.

Some terms are used throughout. *Slot A* and *slot B* are the two areas of RAM for overlays, at
`0x801CE818` and `0x801F69D8`. An *image* is the executable or one overlay as stored on the disc,
and its *base* or *link base* is the address it was linked for. The overlays are entries of the
archive `PROT.DAT`. *Extraction* numbers count the entries as the extraction tools name them, and
*raw* numbers index the table of contents in RAM, which is 2 higher. An *over-read* is a file that
was once extracted with too large a size, so that it also contains the entries behind it. A *mode*
is one of the 28 states of the main loop, numbered in `_DAT_8007B83C`.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Title sub-mode after a cold boot](#title-sub-mode-after-a-cold-boot)
- [`_DAT_8007B98F` and the debug-mode word](#_dat_8007b98f-and-the-debug-mode-word)
- [New-Game opening chain + narration roller](#new-game-opening-chain--narration-roller)
- [Overlay-loader index offset of 2](#overlay-loader-index-offset-of-2)
- [Muscle Dome match structure](#muscle-dome-match-structure)
- [The Muscle Dome's two state machines](#the-muscle-domes-two-state-machines)
- [Battle arts-input UI](#battle-arts-input-ui)
- [Slot-B overlay cluster (`0900..0969`) per-entry identity](#slot-b-overlay-cluster-09000969-per-entry-identity)
- [`0x80010390`, the slot-B overlay destination pointer](#0x80010390-the-slot-b-overlay-destination-pointer)
- [PROT 0968 - the Cort battle stage overlay](#prot-0968---the-cort-battle-stage-overlay)
- [PROT 0977 / 0978 extraction + the dump re-key](#prot-0977--0978-extraction--the-dump-re-key)
- [Slot-B capture-module band `0935..0966` per-entry identity](#slot-b-capture-module-band-09350966-per-entry-identity)
- [New-game world-state seed store widths](#new-game-world-state-seed-store-widths)
- [`_DAT_8007B8C2` polarity and writer](#_dat_8007b8c2-polarity-and-writer)
- [Key-item area consumers](#key-item-area-consumers)
- [`title.pak` PROT entry](#titlepak-prot-entry)
- [Title screen mode-table PROT](#title-screen-mode-table-prot)
- [XP-table source + reader](#xp-table-source--reader)
- [Overlay identity from the disc (static extraction)](#overlay-identity-from-the-disc-static-extraction)
- [PROT 0896 (`bat_back_dat`) identity](#prot-0896-bat_back_dat-identity)
- [SCUS recomp gap - render/GTE + boot/init clusters](#scus-recomp-gap---rendergte--bootinit-clusters)
- [Full-window item-add OOB reachability](#full-window-item-add-oob-reachability)
- [Phantom-VA sweep of the PROT 0897 imports](#phantom-va-sweep-of-the-prot-0897-imports)
- [The publisher-logo quads](#the-publisher-logo-quads)
- [Rules of the title menu](#rules-of-the-title-menu)
- [`FUN_801E5A08`, the per-slot equip applier](#fun_801e5a08-the-per-slot-equip-applier)
- [The dead Return view mode](#the-dead-return-view-mode)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Why does a scene take longer to load after a movie than without one? | resolved (the movie overwrites an overlay and a data pack, which must be read again) | `disassembly` + `capture` | The movie player uses the memory of the overlays and the buffer of the player's data pack. The load after it must read the field overlay and the player pack again (`0x8007B9C4` is `0` after a movie and `1` on a plain reload). `town01` therefore takes `399` vsyncs to load after its movie, against `299` ([doors out of a movie](../../subsystems/cutscene/credits-hold.md#a-door-on-a-seeking-drive)). |
| Which routine uploads the TIMs of the system UI that come before extraction entry 0? | resolved (`FUN_801CECD0` in `init.pak`, PROT 0895) | `disassembly` + `capture` | The TIMs are raw TOC entry 0 (CDNAME `init_data`). Step 2 of the state machine that loads the boot files calls `FUN_8003EB98(0, buf, 1)` (`clear a0` at `0x801CEDA8`, `jal` at `0x801CEEF8`; the development build reads `h:\prot\field\init\init.pak`). Step 3 uploads each member of the `TIM_LIST` through `FUN_800198E0`. Raw entry 1 (`gameover_data`) is loaded by the GAME OVER overlay (PROT 0902, `FUN_8003EB98(1, ..)` at `0x801CE94C`), and none of its CLUT is in 98 retail states. [boot.md](../../subsystems/boot.md#the-loader-fun_801cecd0) |
| Are `MOV15.STR` and `MV1A.STR` on the disc? | resolved (no, only their path strings) | `capture` | The movie overlay (PROT 0970) contains `\DATA\MOV15.STR;1` and `\MOV\MV1A.STR;1` beside the six numbered movies. Only the development slots 9 / 10 of the movie table select them, and these are also the only slots that choose the STRv2 / v3 decoder. The directory `MOV` on the disc has `MV1.STR`..`MV6.STR`, and there is no directory `DATA` ([cutscene.md](../../subsystems/cutscene.md)). `MOV15` is the test file with 15 fps; `MV1A` is another cut of MV1. |
| What does `FUN_801E0418` draw, and which entry uploads its texture page at VRAM `(512, 256)`? | resolved (parts of the title picture; PROT 0890) | `capture` + `disassembly` | It draws the strips of the title TIM again behind the Load window if that was opened from the title (tested through `_DAT_8007BB00`). They are records 0/3/4/2/5 of the table at `0x801E50A8` (wordmark, NEW GAME, CONTINUE, TM line, copyright), centred at `(0xA0, 0x50/0xA0/0xAE/0xBE/0xCC)`. The menu row without the title cursor `_DAT_8007B820` has half brightness. The page is the title TIM in PROT 0890 at `0x14228`: in `save_select_idle` all 256 VRAM rows of the page and the CLUT row equal it byte for byte. Ported and in use: `engine-ui::title_strip_rows`. [`save-screen.md`](../../subsystems/save-screen.md). |
| How many rows does retail's title menu have? | resolved (two) | `disassembly` | The title tick limits its row counter with `andi v1,v1,0x1` at `0x801DDC00`, and the confirm code separates only row 0 from everything else (`overlay_title_801dd6b8.txt`). The title therefore never leads to Options; retail opens them from the pause menu ([`host-drift.md`](../../tooling/host-drift/decisions-input-menus.md#the-boot-options-screen-is-the-pause-menus-on-both-hosts)). |
| How does a slot-B module pass the address of a record to a spawn call? | resolved (in three ways besides two adjacent instructions) | `disassembly` | The second instruction of the address pair can be in the delay slot of the `jal`. The pointer can come from a saved register that was loaded up to 256 words earlier. Or the branches of a `switch` each load `$a2` in the delay slot of a `j` to one shared call (PROT 0912's `lui s4,0x8020` at `0x801F6C38`; PROT 0957's shared `jal 0x80050ED4` at `0x801F7F08`). A tool that knows only adjacent pairs resolves 97 spawn calls to addresses outside the image, in a neighbour's records; the delay slot explains 52 of them ([`slot-b-module-layout.md`](../../formats/slot-b-module-layout.md#resolving-the-pointer-a-spawn-call-is-handed)). |
| To which images does the analysis of the slot-B layout apply? | resolved (the seventy images linked at the slot-B base, not only the sixty-four of the cast modules) | `disassembly` | The analysis finds each of its three regions by resolving a word against `0x801F69D8`, so it fits every image at that address: the 64 cast modules and 0900 / 0901 / 0967 / 0968 / 0969 / 0978. With it, the table at the head of these six is recognised (share of bytes explained: 0968 `60.4% -> 99.8%`, 0969 `78.7% -> 99.4%`, 0978 `51.3% -> 91.6%`). `is_slot_b_module` tells which images the cast code can load, and `is_slot_b_image` which ones have the layout. |
| What do the unexplained bytes of PROT 0967 contain? | resolved (a jump table, code, one small function, prompts and the end of another file) | `disassembly` | It has 408 bytes of jump table, 2,744 of dumped code, one 92-byte function `FUN_801F7628` at file `0xC50..0xCAC`, 1,757 of prompts and 1,143 left over from PROT 0966. The code uses twenty-eight of the strings, at forty-one places between file `0x278` and `0xA7C`. The small function is called by `jal` from `0x801F7184` and `0x801F7460` in the same image, so a slot-B image can call itself. The slot-B layout analysis explains 96.6% of 0967, though it is not one of the cast modules (`0903..=0966`). [`byte-accounting.md`](../../tooling/byte-accounting.md#what-the-overlay-residue-that-is-left-actually-is) |
| What does the head of PROT 0898 below `0xDF8` contain? | resolved (a pool of strings and **twenty-two** jump tables; two more follow above it) | `disassembly` | A table is read by `sltiu` / `beqz` / base / `sll 2` / load / `jr`, so its size is the `sltiu` limit times four. Twenty-two tables with 850 entries fill the head, among them `0x801CF1CC` (179 entries, `jr` at `0x801EA9FC`) and `0x801CF49C` (5 entries, `ctx[+0x28A]`). Above are nine entries at `0x801CF614` (`jr` at `0x801F3AC0`) and seven at `0x801CFA2C` (`jr` at `0x801F3EB4`), with messages for Seru side effects between. Runs of address words give only nine, because adjacent tables merge. `legaia_disc_audit::battle_jump_tables`; [`byte-accounting.md`](../../tooling/byte-accounting.md#the-0898-head-is-twenty-two-jump-tables) |
| What are the 131,172 zero bytes in PROT 0970? | resolved (the **uninitialised data** of the overlay) | `disassembly` | The instructions of the image use all of it: the `0x50` bytes of the decoder's context at `0x801D19A0`, two buffers of `0x7800` bytes for picture slices at `0x801D19F0` and `0x801D91F0`, four globals at `0x801E09F0`, and the `0x11000` bytes for the STRv2 VLC table at `0x801E0A00`, which end where the unpacking code begins. The loader copies all sectors of an entry, so the `.bss` of an overlay is stored with its code and looks like a hole. The packed form of the table is in the same image at `0x801F1AE8`. [`byte-accounting.md`](../../tooling/byte-accounting.md#an-overlays-uninitialised-data-region-travels-with-its-code). |
| What are the 10,836 bytes of readable text in PROT 0974? | resolved (a **roster** of 81 records of `0x84` bytes) | `disassembly` | It is a table and not a pool of strings: the loop in `FUN_801CED68` goes through the records at `0x801CEF40` in steps of `0x84`, and the text in each is Shift-JIS, read as little-endian `u16`. The image is a development module of the USA build with Japanese text. Of its 37 `jal` targets in SCUS, 34 are the starts of functions on this disc; for an image of another build the same test gives 0 of 42. Japanese text is therefore no proof of a foreign build. Parser `legaia_disc_audit::other3_roster`. |
| What are the bytes of PROT 0975 at `0x801D4138` that no dump covers? | resolved (**code** of PROT 0972, left over at the same file offset) | `capture` (disc byte compare) | The 1,760 bytes from file `0x5920` to the end of the entry (`0x801D4138..0x801D4818` at the slot-A base) are byte-identical to PROT 0972 at the same file offset. The program that built the archive used one buffer for all files and never cleared it, so a short entry ends with bytes of the image before. The run therefore has no prologue, no `jr ra` and no caller, and it is no jump table, data block or function of 0975. [`disc-coverage.md`](../../tooling/disc-coverage.md). |
| Which of PROT 0978 / 0979 / 0980 is the dance overlay? | resolved (**only** 0980) | `disassembly` | 0978 is `field_back_read`, which loads backgrounds in stages (slot B, `jal 0x801F6B24` at `0x80025404`). 0979 is the battle intro (`jal 0x801CE8CC` at `0x80025ED4`). 0980 is the dance overlay: minigame case 6 of `FUN_80025980` calls `0x801CEF54` (`jal` at `0x80025AE0`), and only 0980 has the start of a function there (`addiu sp,sp,-0x138`, file `0x73C`). |
| Does an independent search confirm the chain of modes from boot to the field? | resolved (yes: the six stores, the four cleared words and the changes made by the INIT handlers) | `disassembly` | A search for three forms of stores to the mode word over 84 images finds **53** places. Every row of the boot chain, the four `gp` words cleared when the mode changes, and the next mode that each INIT handler stores agree with it. Mode 18 stores its next mode with `li v0,0x13` at `0x801CE8D4` and the store at `0x801CE8DC`, in `0x801CE844` of PROT 0902. |
| In which mode does retail's title screen run? | resolved (**card** mode `0x17`, not `0x10`) | `disassembly` | Six stores of the mode lead to the first scene. Each is made by the handler that ends, and not taken from a `next` field of a table: `0x8001D5B8` -> `0x10`, `0x801CEC94` -> `0x11`, `0x801CF4D4` -> `0x16`, `0x80025974` -> `0x17`, `0x801DFC00` -> `0x02`, `0x80025E50` -> `0x03`. Mode `0x10` is one frame that prepares the logos. The other branch, at `0x801CF4E4`, leads to the CONFIG screen of the developers and depends on the entry word. `0x80025974` is `li v0,0x17` + `sh v0,-0x47c4(at)` at `0x8002596C`; `0x801CEC94` is the `sh` in the delay slot of a `jal`. See [`boot.md`](../../subsystems/boot.md). |
| What reads the title entry word `_DAT_8007BB00`? | resolved (two readers) | `disassembly` | `0x801CF4B0` in the boot image and `0x801DD97C` in the title overlay read it. The matching constant in the port is `mode_entry_init::ENTRY_WORD_ADDR`. |
| What is cleared when the mode changes? | resolved (**four** words, not three) | `disassembly` | The code at `0x800161E8..0x800161F8` clears `gp+0x3D8` (the frame-begin-skip flag), `gp+0x538`, `0x8007B938` and `gp+0x55C`; `gp+0x564` and `gp+0x494` are *copies* of the mode and are not cleared. |
| How many places write `_DAT_8007B8C2`? | resolved (exactly one) | `disassembly` | Only `main()` at `0x80015F08` (`sh v0,0x5aa(gp)`) writes it, as 70 accesses in 84 images confirm. The word for the build mode is set once at startup and never again. The choice between the development and the retail path in `FUN_8001F87C` therefore never changes while the game runs. |
| Which value of `_DAT_8007B8C2` means retail, and what writes it? | resolved (`!= 0` is retail, `== 0` is the development build) | `disassembly` + `capture` | [details ↓](#_dat_8007b8c2-polarity-and-its-writer) |
| Where are the programs of the actor VM (`FUN_801D6628`), and what selects one? | resolved (in a table inside the menu overlay) | `disassembly` | The programs are data in PROT 0899 itself (file `0x16260..0x16740`), one for each `jal FUN_801D6628`, whose caller forms the address with `lui`+`addiu` (or passes on a register). Byte 1 of each instruction is an index into the table of window descriptors at `0x801E4738`: the VM opens, moves and closes the windows of the menu. No scene has such programs of its own. Format [window-script.md](../../formats/window-script.md); scanner `legaia_game_tables::widget_script::scan`; use in the engine `engine-menus::menu_widget`. The falsified reading as a sprite VM: [re-do-not-re-walk.md](../re-do-not-re-walk.md#menus--ui). |
| Which PROT entry contains `title.pak`? | resolved | `capture` | [details ↓](#titlepak-prot-entry) |
| Does `FUN_801CE9C0` define the quads of the publisher logos? | resolved (no, it only uploads the pictures; the quads come from a table in the same image) | `disassembly` | [details ↓](#the-publisher-logo-quads) |
| How does the title menu (`FUN_801DD35C` sub-mode `0x10`) work? | resolved + ported in both players | `disassembly` | [details ↓](#rules-of-the-title-menu) |
| What are `FUN_801D71F0` and its "shared armament placer" `0x801E5AE8`? | resolved (one routine, `FUN_801E5A08`, which nothing calls) | `disassembly` | [details ↓](#fun_801e5a08-the-per-slot-equip-applier) |
| Can view mode `4` ("Return") of the info panel on the save screen be reached? | resolved (no; the grid has 15 cells) | `disassembly` | [details ↓](#the-dead-return-view-mode) |
| Which row of the mode table is the title screen? | resolved (no row has its name; it runs under the pair `CARD`, 22/23, and `FUN_801DD35C` is PROT 0899 `+0xEB44`) | `disassembly` | [details ↓](#title-screen-mode-table-prot) |
| Of which pieces does the panel of the load screen consist? | resolved (the engine draws it byte for byte the same) | `capture` | Retail builds the 81×29 panel at `(6, 4)` from 14 textured sprites (GP0 cmd `0x64`) out of the system-UI sheet with CLUT `(32, 511)`. No sprite fills the inside: the "marbled blue" is the darkened title picture, seen through the empty middle of the frame. The rectangles are in [`save-screen.md`](../../subsystems/save-screen.md#pinned-9-slice-tile-rects-system-ui-tim-clut-row-2), exported as `legaia_ui_formats::title_pak::OVERLAY_SYSTEM_UI_PANEL_*` and drawn by `legaia_engine_ui::save_select_chrome_draws_for` (test `save_select_chrome_emits_9slice_panel_and_pills`). |
| What reads the area of the key items (`0x800859E8..0x80085A40`)? | resolved (a limited negative; the list of readers is complete) | `disassembly` | [details ↓](#key-item-area-consumers) |
| Where is the XP table, and what reads it? | resolved + ported | `capture` | [details ↓](#xp-table-source--reader) |
| How wide are the stores of `FUN_80034A6C`, which set the start values of a new game? | resolved (the port matches the disassembly) | `disassembly` | [details ↓](#new-game-world-state-seed-store-widths) |
| Can overlays be identified from the disc alone (static extraction)? | resolved (yes, with the pipeline `legaia_overlay_images::static_overlay`) | `capture` | [details ↓](#overlay-identity-from-the-disc-static-extraction) |
| What are the functions of the SCUS that only the static recompilation lists (render/GTE and boot/init)? | resolved (other names of known functions, unused libgte code and development tools; `main()` is documented) | `disassembly` | [details ↓](#scus-recomp-gap---rendergte--bootinit-clusters) |
| Which PROT entry is the overlay of the options and pause menus? | resolved (PROT 0899 @ `0x801CE818`; checked in RAM) | `capture` | The overlay with the options, pause, inventory, equipment and status menus is **PROT 0899**, not 0896. The signature of `FUN_801CF650` matches PROT 0899 at file `0xe38` byte for byte, and `.text`+`.rodata` are byte-identical in six saves with an open menu. The menu overlay replaces the field overlay 0897 in slot A, so the same addresses belong to other functions while a menu is open. |
| What is PROT 0896 (`bat_back_dat`)? | resolved | `capture` | Its own ~`0x9000` bytes at the start are the **field, config and status menus of the Japanese build, which this disc no longer uses**. It is the counterpart of the English menu overlay PROT 0899, with debug strings: its window code has addresses in the same range `~0x801D0000`, it has a printf `"FWIN ERR %d"` at file `0x3D4`, and it uses character records of `0x414` bytes. 0899 contains the English labels and no `FWIN`. A search for its signature in the catalogued save states finds 0896 in **none** (as a check, the English "Battle Voices" is in 10 of them), so the USA build never loads it. [details ↓](#prot-0896-bat_back_dat-identity) |
| Which other overlays besides field, battle and menu are loaded into slot A? | resolved (they are in the static map) | `disassembly` | The others at `0x801CE818` were read from the disc: **0970 cutscene_str** (movies, modes 26/27) and the minigames **0972 fishing / 0975 slot_machine / 0976 baka_fighter / 0980 dance** (door op `0x3E` in mode 24, sub-ids 0/3/4/6). For each, a documented function has its prologue in the right place at that base. They were found with `asset overlay scan` and their leading development string. The older "slot_machine = 0973 @ `0x801CA818`" has a wrong base: that image is in the over-read end of 0973. The right entry is 0975, whose base comes out as `0x801CE818` and which the door loads. |
| Which PROT entries are the overlays "world-map", "save" and "shop"? | resolved (they are not entries of their own) | `disassembly` | The controller of the world map, `FUN_801E76D4`, is in the **field overlay 0897** (base+0x18EBC). The save screen's dispatcher `FUN_801DC6B4` and the buying and selling of the shop are in the **menu overlay 0899** (save at base+0xDE9C). The instructions of each function match only that one entry (`asset overlay find-sig`): the 32 bytes from `lui v0,0x8008` at `0x801E76D4` and from `lui a0,0x801E` at `0x801DC6B4` occur in no other PROT entry. World map, save and shop are therefore *parts* of known slot-A overlays, as the notes for 0897 / 0899 in the map say. |
| Which images do the old `overlay_0977_*` / `overlay_0978_*` dumps come from? | resolved | `disassembly` | [details ↓](#prot-0977--0978-extraction--the-dump-re-key) |
| Which cast module is which of the entries `0935..0966` in slot B? | resolved (derived from the code, confirmed by captures) | `disassembly` | [details ↓](#slot-b-capture-module-band-09350966-per-entry-identity) |
| Which functions do the dumps of PROT 0897 with wrong addresses show? | resolved | `disassembly` | [details ↓](#phantom-va-sweep-of-the-prot-0897-imports) |
| What is the debug flag `0x8007B98F`? | resolved (the highest byte of the debug word `_DAT_8007B98C`) | `disassembly` + `capture` | [details ↓](#_dat_8007b98f-is-byte-3-of-the-debug-mode-word-_dat_8007b98c) |
| How do the opening scenes of a New Game and their scrolling text work? | resolved (the scenes, the caption, the scrolling text and the gold colour; the remaining difference in distant geometry is resolved-negative) | `capture` + `disassembly` | [details ↓](#new-game-opening-chain--narration-roller) |
| Which overlay do the loaders load, given that their index is 2 higher than the extraction number? | resolved (slot A is corrected; the slot-B module of each spell is confirmed by captures) | `capture` + `disassembly` | [details ↓](#overlay-loader-index-off-by-2---remaining-ripple) |
| What is each of the entries `0900..0969` in slot B? | resolved for every entry | `capture` + `disassembly` | [details ↓](#slot-b-overlay-cluster-09000969-per-entry-identity) |
| What is PROT 0968, what loads it, and how large is it really? | resolved (what it is and its size from the code, its presence in RAM from captures) | `capture` | [details ↓](#prot-0968---the-cort-battle-stage-overlay) |
| Does the SCUS word `0x80010390` lead to PROT 0968? | resolved (no: it is the load address of slot B, common to all its entries) | `disassembly` | [details ↓](#0x80010390-is-the-slot-b-overlay-destination-pointer) |
| What installs `FUN_801CFE98`, the callback for the MDECin DMA? | resolved (nothing; it is an unused part of libpress, and retail installs only the counterpart for the output) | `disassembly` (the residue reading `inference`) | A search for eight forms of reference over 1234 images (SCUS, 31 overlays with a known base, every raw PROT entry) finds none. Its counterpart `0x801CFEBC` has the same nine instructions but uses channel 1. The two differ only in the delay slot of `jal 0x8005FDE8`: `clear a0` at `0x801CFEA8` against `li a0,1` at `0x801CFECC`. PROT 0970 calls that one at `0x801CF524` (remove) and `0x801CF9C4` (install). See [`cutscene.md`](../../subsystems/cutscene.md). |
| What is PROT 0895 (`init.pak`), and what is its base? | resolved (slot A `0x801CE818`; mode 16 consists only of its `FUN_801CE9C0`) | `disassembly` | The base follows from the `jal` instructions of the image itself (8 agree, 22/25 pointers resolve, 7 strings fit). `0x801CE9C0` starts with `addiu sp,sp,-0x230` at file `+0x1A8` and has 784 bytes. It builds the four records of the logos and stores mode `0x11` at `0x801CEC94`. The code (20 functions) ends exactly at `+0x216C`, before the first TIM at `+0x21C4`. `FUN_8002612C` in SCUS (mode 16) contains nothing but that `jal`. |
| Does anything draw the WARNING screen in `init.pak`? | resolved-negative (the picture is uploaded and never drawn) | `disassembly` + `capture` | PROT 0895 uploads the TIM with the health warning to VRAM `(704, 0)` and has a record for it, number `1` of the six in the sprite table at `0x801F369C`. None of the five calls of `FUN_801CFBB8` in the image passes `1`, nothing else on the disc refers to the table, and a capture of the boot never draws from that page. The USA build loads the screen and skips it. See [`boot.md`](../../subsystems/boot.md#the-health-warning-is-never-drawn). |
| Which title sub-mode does a cold boot show, `0x02` or `0x10`? | resolved (`0x10`, always) | `disassembly` + `capture` | [details ↓](#a-cold-boot-always-shows-title-sub-mode-0x10) |
| Where is the script op that starts the movie `fmv_id 5`? | resolved (in the streamed MAN of `taiku`, `P2[28]`; every op that starts a movie is in partition 2, none in partition 1) | `capture` (disc census, `asset field-op-census --only '4C E2' --context`) | Entry 0373 is a DATA_FIELD stream, and its type-3 chunk is an uncompressed MAN. `P2[28]` `+0x20` contains `4C E2 05 00 00 00`, after an op for the BGM and one that sets flag `0x55A`; then the script stops. In all scripts there are nine real `4C E2` in nine scenes. The matches of a search over raw bytes in `koin1b`, `level_up`, `card_data` and the VAB entries are therefore not script. Page: [`str-fmv-table.md`](../../formats/str-fmv-table.md#per-scene-trigger-assignment-disc-sourced). |
| How does the slot-B loader find the PROT entry for a request? | resolved (`extraction entry = a0 + 895`, with no upper bound) | `disassembly` | `FUN_8003EC70` adds the constant `895` to its argument and loads that extraction entry into slot B, with no upper limit. The call at `0x8005269C` passes `_DAT_8007B64A + 71`, so the values `2` and `3` of that byte lead to PROT `0968` and `0969`, and `0` skips the load. What writes the byte is described in [`battle.md`](../../subsystems/battle.md#stage-overlay-dispatch-the-0x47-loader-band), and the store of `2` [below](#prot-0968---the-cort-battle-stage-overlay). |
| For which address is PROT 0896 linked? | resolved (`0x801D4DF0`; it calls no function of this disc's executable) | `disassembly` | `recover_base` finds it from ten of eleven different internal `jal` targets, which are also the ten that start with `addiu sp, sp, -X`. All 218 internal `j` instructions stay inside the file at this base, and none does at `0x801C5818` or `0x801C0000`. Three runs of address words resolve completely, one of them with the base itself. Of its 322 calls into the SCUS range, **zero** reach the start of a function in `SCUS_942.54`; for `0897` it is 1203 of 1307 and for `0899` 793 of 884. No USA loader reaches it, so no capture is needed to show that it is never in RAM. [details ↓](#prot-0896-bat_back_dat-identity) |
| What does PROT 0970 contain above the flag for its one-time init? | resolved (two **command packets for the MDEC**, then a block of register pointers) | `disassembly` | `0x801D0D58` is the header `0x40000001` of the packet with the quantisation tables, with the luma and chroma tables at `0x801D0D5C` / `0x801D0D9C`. `0x801D0DDC` is the header `0x60000000` of the IDCT packet, with a fixed IDCT matrix. `0x801D0E60..0x801D0E9B` are fifteen pointers to hardware registers (`0x1F801080..0x1F8010B8` DMA channels 0-2, `0x1F801820` / `0x1F801824` MDEC0 / MDEC1, `0x1F8010F0` DPCR). So the bytes are neither code nor uninitialised data. The byte accounting lists them through `legaia_game_tables::fmv_dispatch::MDEC_*_PACKET_VA`. |
| What does PROT 0970's `FUN_801CFCDC` do? | resolved (it uploads the **quantisation tables** of the MDEC; it does not set an output rectangle) | `disassembly` | It copies sixteen words from `a0[0..0x40]` to `0x801D0D5C` and sixteen from `a0[0x40..0x80]` to `0x801D0D9C`. Then it calls `FUN_801CFFDC(pkt, 0x20)` twice, for the packet with the tables `0x801D0D58` (`0x801CFD48`) and for the fixed IDCT packet `0x801D0DDC` (`0x801CFD58`), which it does not change. `FUN_801CFFDC` sets the bits `0x88` in DPCR, prepares DMA0 (`MADR = pkt + 4`, `BCR = (n >> 5) << 16 \| 0x20`), writes the header of the packet to MDEC0 through the pointer at `0x801D0E90`, and starts DMA0 with `CHCR 0x01000201`. [`cutscene.md`](../../subsystems/cutscene.md) |
| What are the 3,552 zero bytes of PROT 0899 at file `0x1EB28`? | resolved (fill between two pictures, not uninitialised data) | `disassembly` | They are between the end of the save menu's texture atlas and the sheet of save icons at `0x1F908` (`0x801ED340..0x801EE120` at the slot-A base). No instruction in any image forms an address in them (`find-gp-relative-refs.py --prot`, zero hits), whereas the `.bss` of an overlay is addressed by the overlay's own instructions. |
| What are the tables of the options screen in PROT 0899? | resolved (four, each with a known reader) | `disassembly` | They are the layout `0x801E4404` (ten `[u16 row_id, u16 advance]`), the table of string pointers `0x801E442C`, the list of rows `0x801E44B8` (nodes of eight bytes, ended by zero, `lw` / `bnez` at `0x801D2A0C`) and the casino's prize table `0x801E4518` (blocks of `0x60` bytes with rows of eight). `lui`/`addiu` pairs in the code that draws the options rows and in the code for the prize exchange form all four addresses. [`field-menu.md`](../../subsystems/field-menu.md#options-screen) |
| Where do the bytes that belong to PROT 0901 itself end? | resolved (file `0x252A`; the rest comes from PROT 0900) | `disassembly` | The code of 0901 ends with `jr ra` at file `0x24DC` (`0x801F8EB4`). The bytes from `0x252A` on begin in the middle of a routine, at the end of 0900's routine at `0x801F8E6C` (whose prologue is at 0900 file `0x2494`), and only 0900 refers to it. They were left in the buffer of the program that built the archive. The end is not at `0x26B0`, and 0900 / 0901 are not shifted copies of each other; that impression came from an over-read of the entry. |

<a id="a-cold-boot-always-shows-title-sub-mode-0x10"></a>

### Title sub-mode after a cold boot

*Status:* resolved. Evidence: `disassembly` + `capture`.

When the title screen starts, `FUN_801DD35C` (sub-mode `0x00`, `Init`) stores
`state[+0x204] = 0x02` and overwrites it with `0x11` if the entry word `_DAT_8007BB00` is not
zero. In retail it never is zero, so a cold boot cannot reach sub-mode `0x02`, a menu of two rows
(rows y 107 / 120, confirm mask `0x44`, going on to `0x14`).

- **The entry word is always set.** The boot image `init.pak` sets it in every case, with
  `li s2,0x1` / `sw s2,-0x4500(s0)` at `0x801CEB84` and `s0 = 0x80080000`, in the code of mode 16.
  The three places that store zero again all need a development flag or a held button.
- **A `0x02` would be replaced in any case.** Sub-mode `0x11` (`AttractDelay`) stores `0x10` at
  `0x801DDAC4` when its time is over; the exits at `0x801DFED8` / `0x801DFEF8` in the common end
  of the function do the same.
- **Capture.** In a cold boot read at every vsync, `_DAT_8007BB00` changes `0 -> 1` in the frame
  in which the master mode goes `0x10 -> 0x11`. The sub-mode becomes `0x11` one frame after the
  title mode starts and `0x10` about 75 vsyncs later. `0x02` never appears. After the demo movie
  the word is `2`, so the overwrite also happens when the title comes back.
- **The function.** It is at PROT 0899 file `+0xEB44`, with 12 104 bytes / 3 026 instructions. It
  selects its code by `0x801F0204` through the jump table of 24 words at `0x801CF244` (entry
  `0x11` = `0x801DDA90`), stores to that word at 56 places and has one common end at `0x801DFC3C`.
  `_DAT_8007BAB4` is the wait before the demo and not the index of an open submenu.

Falsified readings:
[the sub-mode word's address](../re-do-not-re-walk/title-boot-overlays.md#the-title-sub-mode-word-lives-at-0x801dd920-and-0x02-is-a-screen-a-player-can-see),
[the slider clamp](../re-do-not-re-walk/title-boot-overlays.md#the-title-slider-state-0xeb4-is-clamped-to-0-0x2c).
This is described in full in
[`boot.md`](../../subsystems/boot.md#a-cold-boot-always-shows-sub-mode-0x10-never-0x02).

<a id="_dat_8007b98f-is-byte-3-of-the-debug-mode-word-_dat_8007b98c"></a>

### `_DAT_8007B98F` and the debug-mode word

*Status:* resolved; nothing reads the byte by itself, and all code reads the 32-bit word.
Evidence: `disassembly` + `capture`.

`0x8007B98F` is the highest byte (little-endian byte +3) of the debug word `_DAT_8007B98C`.
Nothing reads or writes the byte alone. `SELECT+START`, or a GameShark write of `0x8007B98F = 1`,
therefore makes the word non-zero, and every test `_DAT_8007B98C != 0` then treats debug mode as
active.

- **References to the byte:** none in SCUS or in any overlay dump (`ghidra/scripts/funcs/` has no
  `8007b98f`).
- **Readers of the word in SCUS:** `FUN_8001822c` (`8001822c.txt:500/533`), and `80016230` /
  `80016444` / `800173bc` / `800188c8` / `8003cbf8` / `8004ad80` / `80025cb4`.
- **Readers of the word in overlays:** a search of the 23 static overlays finds 14 reads
  `lw ...,-0x4674(reg)` (base reg `0x80080000`), all in the field overlay 0897.
- **The only `sw` that writes it** is in the shared init routine of menu, title and save
  (`overlay_menu_801de234` / `overlay_title_801ddccc`, internal offset `0x4158`). It clears the
  word. Debug mode is therefore lost when a scene starts, and the word has to be written again and
  again to keep it.
- **The BIOS does not clear it:** the PS-X EXE header has `b_addr = 0, b_size = 0`, so no BSS is
  cleared for this executable. The same applies to
  [`_DAT_8007B8C2`](#_dat_8007b8c2-polarity-and-its-writer).
- **In the static recompilation:** with the word set, a press of `SELECT + △` on controller **port
  2** opens the game's own developer menu. It is port 2 because of the mask
  `_DAT_8007B850 &= 0xFFFF`, which leaves all debug buttons in the upper half. Forcing game mode 0
  instead loads the full-screen configuration tester of PROT 0971, as the row `CONFIG INIT` in
  [`boot.md`](../../subsystems/boot.md#game-mode-state-machine) says. The code for MAP CHANGE in
  the developer menu is in the field overlay 0897, which agrees with the 14 reads there.

This is described in full in [`boot.md` § Debug flags](../../subsystems/boot.md#debug-flags); the
button combinations are in [`builds.md` § Debug input
bindings](../builds.md#debug-input-bindings).

### New-Game opening chain + narration roller

*Status:* resolved for the chain of scenes, the caption, the scrolling text and the gold colour;
the difference in the brightness of distant geometry is resolved-negative. Evidence: `capture` +
`disassembly`.

The opening consists of five scenes, `opdeene` → `opstati` → `opurud` → `map01` → `town01`, all in
master mode 3 and without input. The narration scrolls up from the bottom. It runs in a child
context of the script while the parent script goes on changing the camera. The gold look comes
from changed palettes and not from a depth cue.

- **Chain.** In each scene one call of `FUN_8003BDE0` starts the record (exactly 5 breakpoint
  hits). In the first three scenes the call comes from field-VM op `0x44` SPAWN_RECORD in the
  entry script, in `map01` / `town01` from a walk-on tile (`FUN_801D1EC4` → `FUN_801D5630`). The
  `town01` packet of `FUN_801D1344` is for skipping the intro and does not control the change of
  scene. The name entry is opened by op `0x49` STATE_RESUME sub-op 3 at `town01` P2[3] body offset
  `0x02c6` (`_DAT_8007B450` stays there while it waits). Retail's order is the pan over the town →
  name entry → Vahn walks out.
- **Scrolling text.** The actor `FUN_80037174` draws it. `CC F8 80 N` starts it as a child context
  (`N` = number of pages). Retail never waits for the text when it starts it; it waits only at the
  last `0x3F` SceneChange of the record while the narration is active. A cold-boot capture
  (`scripts/pcsx-redux/autorun_crawl1_capture.lua`) shows the camera cutting through the leaves of
  the Genesis grove to the group of villagers while the creation text scrolls. Single captions are
  drawn by another op, the balloon op `4C E1` (`FUN_8003C764` / `FUN_801DA7F0`).
- **Settings of the text.** `CC F8 E8 ...` (nibble-`E` sub-8 `0xE8`; handler `0x801E3378` in
  `overlay_0897_801e0c3c.txt`, reader `80037174.txt`) reads four signed-16 LE words and stores
  three into `_DAT_801C6EA4` (`sh` at `0x801E34B0` / `34B4` / `34BC`): `+0x4C` top Y of the
  window, `+0x4E` number of visible lines, `+0x50` divisor of the scroll speed. `word3` chooses
  between start values, pause, resume and end, and is not stored. The op is not op0 `0x88`, which
  writes `_DAT_80084628/...`. `RollerSeed::config_op_before`
  (`crates/engine-field/src/cutscene_narration.rs`) reads the settings from the script of the
  scene.
- **Caption.** *"It was the Seru."* is a picture and not text: a 112×32 4bpp TIM (two CLUT
  palettes = the steps of the fade) in PROT 0749 (`opdeene`) at LZS-decoded offset `0x01EC30`,
  VRAM `fb=(384,0)`, drawn as a textured quad on the screen. While it is shown, no routine that
  draws UI text or pictures runs, and the string is not in RAM in any encoding
  (`autorun_text_census.lua`, `autorun_seru_blit_probe.lua`, a full-RAM dump).
  `tim-scan extracted/PROT/0749_opdeene.BIN` renders it.
- **Camera.** `FUN_801DC0BC` moves the camera each frame (`FUN_801DB510` is the camera that
  follows the player). `FUN_801DD310` gives an actor ten pairs `(start, end)` and one common
  progress, duration and curve. A camera move therefore runs beside the record that started it,
  and a new move that comes before the end starts every axis from the current position. One curve
  applies to all ten axes. Mode 1 is linear for pitch and yaw too (seen in three separate moves,
  one a yaw over 2000+ frames). The change of `H` on arrival in `town01` (`P2[3] +0x00C4`, `apply`
  600, H 412 → 512) uses mode 4, slow at both ends (`op0 0x13 >> 2`; disc test
  `town01_arrival_camera`). The distance behind the eye is slot 5 of the offsets, `0x800840B8`;
  there is no separate value for it. The parameters of op `0x45` go to the camera globals, and
  `FUN_800172C0` -> `FUN_80026988` builds the rotation.
- **Timing.** Durations in the records count displayed retail frames (op `0x4A` and the camera
  both add up `DAT_1F800393`). `FUN_8002519C` goes through all actor lists in every frame, so
  nothing advances more than once in a frame unnoticed
  ([`script-vm.md`](../../subsystems/script-vm.md#per-frame-scheduling)).
- **Gold colour.** Four palette effects in the effect scripts of the prologue turn the CLUT rects
  `(0, 473, 320, 2)` / `(0, 476, 320, 34)` grey and then tint them to
  `L = max(r,g,b) → (L, (L*247)>>8, L>>1)` (5-bit, STP preserved; [settled](rendering-camera.md)).
  The scripts also change the stored packet colours to amber `~(M, 0.94M, 0.43M)`; neutral `0x80`
  ground quads stay neutral. Node `+0x78` (`IR0`) is 0 on every drawn node (`0x8007C34C..`) all
  the time, so no node has a depth cue
  ([`re-do-not-re-walk.md`](../re-do-not-re-walk.md#field--locomotion)).
- **Brightness of distant geometry (resolved-negative).** Retail's spires and wings have
  `B/R ≈ 0.15..0.16` at brightness ~51, the port's 0.27 at ~80; the ground below the villagers is
  identical. No loop that rewrites a CLUT exists in overlay 0970 (28 functions, only MDEC/STR),
  field 0897 (690) or `SCUS_942.54` (945), so the palettes are changed by an upload. The
  difference comes from neutral packets of primitives with a lit descriptor, which retail draws
  with the GTE far/back colour that `FUN_80029888` loads (`DAT_8007B788 = 0x00202020` in
  `opdeene`, `0x00FFFFFF` in `town01`). The port does not have this light in the field ([Field
  decoration path](world-map.md#field-decoration-path---does-it-dispatch-the-ncc-light-handlers)).

In the port:

- The text runs beside the field script, timed by the 60 Hz clock. `opening_chain_wall_time` finds
  it within ~4 % of retail's time. Each scene is short by the time for loading, which is not
  modelled, so the limits of the test are asymmetric.
- `legaia_engine_camera::camera_mover` matches 2471 of 2480 values of a live capture; the rest are
  within the reading error of the probe. `camera_mover_recomp_oracle` under
  `LEGAIA_RECOMP_TRACE_DIR` repeats the moves of the kinds snap / mode-1 / mode-2 / mode-4 bit for
  bit.
- `Renderer::set_palette_grade` (`palette_law_word` / `palette_collapse_prim`) makes the gold
  colour; `play-window` switches it on while `World::scene_color_grade` is active. The ground
  below the villagers has `G/R` 0.890 against retail's 0.88.
- `play-window` renders through `psx_camera_mvp`.

This is described in full in
[`cutscene.md`](../../subsystems/cutscene.md#in-engine-3d-opening-the-five-scene-new-game-chain),
with parts on the [scrolling
text](../../subsystems/cutscene/narration.md#narration-playback---the-crawl-roller-fun_80037174),
[its operands](../../subsystems/cutscene/narration.md#roller-op-operands-ghidra-traced) and [the
gold
colour](../../subsystems/cutscene/tint-sepia.md#full-scene-sepia-grade-the-gold-prologue-look).

<a id="overlay-loader-index-off-by-2---remaining-ripple"></a>

### Overlay-loader index offset of 2

*Status:* resolved; slot A is corrected, and the slot-B module of each spell is confirmed by
capture for every group (player, evolved, flutes, enemy). Evidence: `capture` + `disassembly`.

The overlay loaders (`FUN_8003EBE4` / `FUN_8003EC70` → `FUN_8003E8A8(param + 0x381)`) use the TOC
in RAM at `0x801C70F0`, which is `PROT.DAT` from byte 0 (compared byte for byte with the
`door_warp_town01_to_map01` state). Extraction numbers start two words later. The loaded entry is
therefore **extraction `param + 0x37F`**, and `param + 0x381` as an extraction number is 2 too
high.

**Slot A** (each checked by its content or by function prologues;
[`boot.md`](../../subsystems/boot.md)): field 0897 = mode 2, battle 0898, menu 0899 = mode 22,
STR-path 0969, cutscene 0970, debug menu 0971 = mode 0, the seven `0x3E` minigame slots,
efect-test 0979 = mode 8.

**Slot B, the modules of the spells.** For the player's spells `0x81..=0xA0` the numbers run on
without a gap: `loader id = spell - 0x79`, `extraction = loader id + 895 = 903 + (spell - 0x81)`.

| Spell ids | Loader ids | Extraction | What | Evidence |
|---|---|---|---|---|
| `0x81..=0x8B` | `0x08..0x12` | 903..=913 | base Seru summons (0907 = Nighto) | one state in mid-cast per spell |
| `0x8C..0x95` | `0x13..0x1C` | 914..923 | evolved Seru: Gola Gola 914, Mushura 915, Aluru 916, Barra 917, Kemaro 918, Spoon 919, Slippery 920, Iota 921, Puera 922, Gilium 923 | eight by states in mid-cast (`evolved_summon_binding`); `0x90` / `0x91` by casts forced through memory |
| `0x96` / `0x97` | `0x1D` / `0x1E` | 924 / 925 | rare-Seru flute summons Lippian / Spikefish | `flute_lippian_midcast` / `flute_spikefish_midcast`, probe `autorun_flute_cast.lua` |
| `0x98` | - | 926 | unused: one sector with only `jr ra` | disc bytes |
| `0x99` | `0x20` | 927 | Evil Seru Magic (Juggernaut) | mid-cast mednafen state |
| `0x9A..0x9D` | `0x21..0x24` | 928..931 | Sim-Seru Palma / Mule / Horn / Jedo | mid-cast mednafen states |
| `0x9E..0xA0` | `0x25..0x27` | 932..934 | Ra-Seru Meta / Terra / Ozma (entries without a title start with a linked slot-B pointer table) | mid-cast mednafen states |

- **Method.** The id that the slot-B loader stored last (`gp+0x934` = `0x8007BC4C`) is read from
  catalogued save states (`scripts/pcsx-redux/match_prim_groups_to_disc.py::extract_ram` unpacks
  the RAM from the gzipped-protobuf `.sstate`), and the predicted entry is compared with the bytes
  at slot B `0x801F69D8`. The id only says what was loaded last. A state that waits in the
  Begin/Run menu has an old `6`. So only states taken during a cast are evidence.
- **Gimard.** All three states of the player's cast (`gimard_summon_start` / `_visible` /
  `_burning_attack`) have `id = 8` → 0903 from the appearance to the attack. The id never changes,
  so 0900 does not overwrite the module during the cast. The states of the enemy Gimard's "Fire
  Tail" (`battle_gimard_tail_fire_a/_b`) have `id = 5` → 0900: the enemy's special loads the
  module for move effects and not a summon module.
- **Attack names at the head of an entry are display names** and not other uses of it: 0907
  "Hell's Music" (Nighto; the dance overlay never calls the slot-B loader), 0927 "Dark Eclipse",
  0924 "Ultimate Rave" (shown if the instant kill fails; if it succeeds, "Ultimate Death" is
  shown), 0925 "Blowfish", 0918 "Canine Fangs", 0919 "Holy Eyes".
- **Evolved Seru.** All ten entries, cut to their real size, are move-VM modules with 4..67 spawn
  calls (`EVOLVED_SUMMON_STAGER_PROT`, disc-gated `summon_overlay_block`). The forced casts
  (`autorun_evolved_cast.lua`; states `evolved_0x90_midcast` / `evolved_0x91_midcast`) write the
  spell into the spell list of the caster's record, and MP into the record and battle-actor
  `+0x150`. This is needed because the Magic submenu reads the list of the record, and the test
  for MP reads actor `+0x150`. The loader's id changes when the load is *requested*, so the script
  saves 90 frames later. The image then matches 100 % over all sectors of the entry. The two
  modules with render mode `0x4000` (916 Aluru, 921 Iota) are player casts, so neither one creates
  an active part with a render mode.
- **Flutes.** Items of the kind SummonFlute (effect classes 126 / 127) queue the spell id directly
  and use the same modules.
- **Enemy spells** (six catalogued states during casts of the final boss Cort), ids `0x2B..0x47` →
  `938..966`: Mystic Circle `0x2B` → 938, Mystic Shield `0x2D` → 940, Guilty Cross `0x31` → 944,
  Final Crisis / Ultra Charge of the evolved form `0x42` / `0x43` → 961 / 962, Cort's Evil Seru
  Magic `0x47` → 966. The player and the enemy have separate modules for the same spell (927 vs
  966).

**The minigame with sub-id 5, PROT 0977.** 0977 ("Ronginus") is loaded for case 5 of mode 24. It
has the init function `0x801CEA6C`, the list of monster names for the arena and development paths
`other6`. The state machine of the Muscle Dome match, `FUN_801D0748`, and all its data are in the
battle-action overlay PROT 0898: the arena is a mode of the battle engine.
`asset overlay find-sig` finds the start of the controller (`lui v0,0x8008; lw v0,-0x42dc(v0)`,
which reads the ctx `_DAT_8007bd24`) in 0898 at base `0x801CE818`, file offset `0x1F30`, and the
tables for the deck, the draw and the victory are in the same overlay
(`legaia_minigame_formats::muscle_dome::verify_resident`). The Duckstation capture
`overlay_muscle_dome.bin` shows the slot of that overlay.

**Port.** `OVERLAY_PROT_BASE` is the `0x37F` for extraction numbers, because `prot_one_shot_load`
→ `entry_start_lba_retail` expects those; its `toc` array starts at raw dword 2. A unit test
documents the shift between raw and extraction numbers.
`engine-effects::summon::summon_stager_prot_entry` gives the entry for a spell id.

<a id="muscle-dome-match-shape-an-ordinary-battle-ladder-not-a-card-battle"></a>

### Muscle Dome match structure

*Status:* resolved. Evidence: `disassembly`.

The arena is a series of ordinary battles. The four "cards" are the four direction commands of the
d-pad, `0xC..=0xF`, each with that fighter's own AP cost. This is the input of a normal battle
command screen, limited by AP.

- The table of courses is at `0x801D1A08` in PROT 0977: three records `{ i32 rounds; ptr first }`
  that point to 29 round records `{ u32 label; u32 monster_id }` at `0x801D1920`.
- `FUN_801D1510` stores the monster id of the round into formation slot 0 at `0x8007BD0C`.
- The courses have 8 / 8 / 13 rounds, as many as the filled rows of the score table at
  `0x801D1860`. The 29 ids, looked up in PROT 867, are the line-ups in the curated `casino.toml`,
  29 of 29 in order.
- The HP ratio is `x 100`. The reading "out of 108" (`0x6C`) used only part of the compiler's
  sequence of shifts and additions at `0x801d0f38..0x801d0f4c`.
- `0x8007BD0C` is the monster in the formation and not a type of battle. The test of the input
  strip asks whether the first enemy is monster `0xB6`, Koru, the one boss with a limit of four
  turns, and no round in the dome uses that id.

Port: `engine-world-views::muscle_dome` (`parse_course_ladder`, `course_score_cell`,
`resolve_turn`, which plays all commands of a fighter in one go, and `DomeDamageModel`, retail's
damage calculation, used by both players). Falsified readings:
[`re-do-not-re-walk.md`](../re-do-not-re-walk/battle-presentation.md#muscle-dome-was-never-a-card-battle).
This is described in full in
[`minigame-muscle-dome.md § Course ladder`](../../subsystems/minigame-muscle-dome.md#course-ladder-the-opponent-per-course-round).

<a id="the-dome-runs-two-state-machines-the-outer-one-is-the-contest"></a>

### The Muscle Dome's two state machines

*Status:* resolved. Evidence: `disassembly`.

The inner state machine is `FUN_801D0748`, which runs the rounds of a battle. Only one part of it
tests for the contest (`0x801D322C`, the escape). The contest itself is a second state machine,
completely in PROT 0977. It decides which `(course, round)` comes next, whether the run continues,
what a won battle is worth and what the run pays.

- **Contest:** `FUN_801CEA6C`, entered again after every battle, and the hub `FUN_801CF870`, which
  selects its code by `DAT_801D1A78` through a jump table of 51 entries at `0x801CE990`.
- **Course and round** are packed in the low byte of the word with the mode-24 sub-id,
  `_DAT_8007BAC0` (`course = ((w-1) & 0xFF) >> 4`, `round = (w-1) & 0xF`). After a battle,
  `w += 1`.
- **Story flags:** `0x536` / `0x537` / `0x538` choose which course opens. Only the length of the
  Master course is limited, by `0x378` / `0x382` / `0x471`.
- **Battle survived:** `DAT_8007BD60 & 0x80` at `0x801CEDD8`, which the battle clears in state
  `0x5A` when it finds the whole party defeated, and not in a part of `FUN_801D0CD4` or
  `FUN_801D0068`. The input `continuing` of `settle_contest` is therefore computed and not a
  question to the player.
- **Rows of the result:** three of the six are HP recovery (`round*2`, `min(turns,8)`,
  `[8,12,4,2][outcome]`, each `× max_hp / 100`), which goes into the accumulator `DAT_801D1AC8`.
  Only the score for `(course, round)` counts towards the coins.
- A cleared course pays its whole row of scores. The Master reward is **13830** (the 13856 of the
  curated table is wrong).

Port: `engine-minigames::muscle_dome::DomeContest`, called by `World::report_muscle_leg` /
`World::settle_muscle_contest` and by the browser's `muscle_contest_*` functions. This is
described in full in
[`minigame-muscle-dome.md § Two state machines`](../../subsystems/minigame-muscle-dome.md#two-state-machines-not-one).

<a id="battle-arts-input-ui-decomposition-dome--standard-battle-input"></a>

### Battle arts-input UI

*Status:* resolved. Evidence: `capture`.

The screen for entering arts (state `0x50` of `FUN_801D0748`) was taken apart piece by piece. The
source was a live match in the dome in the static recompilation (slot-5 savestate + scripted pad),
read from the runtime's `gpu_frame_dump` GP0 ring and a dump of the whole VRAM at the same moment.

| Piece | Source |
|---|---|
| High / Left / Right / Low chips | hexagon pieces of the widget page + drawn label strips + diamond ends |
| Input bar | maroon bar of repeated widget pieces that fills with command pennants, each as wide as its cost |
| AP plate (right) | shows the Spirit gauge; the AP left for the input is visible only in the bar |
| Triangle list | window with 5 learned arts per page: system-UI tiles inside, shaded `0x40..0x88`; the columns name / arrows / AP come from the arts-name table in SCUS and use the orange sub-palette 15 |
| Green Triangle circle | its own 64x32 gap TIM at `PROT.DAT 0x7B00` |

Behaviour: each press lowers `ctx+0x6dc` and adds the command at `actor+0x1df`. The input ends by
itself when the AP is used up (`0x50 -> 0x5a`). Then `0x5a -> 0x6e` shows Begin|Reselect. Triangle
does nothing if the constant for learned arts is 0.

Port: `engine-world-views::muscle_dome` (`selection_exhausted` / `reset_selection`),
`web-minigames::muscle_web` (the `arts_input` pieces + `muscle_arts_list_json`). This is described
in full in
[`minigame-muscle-dome.md § Arts command input`](../../subsystems/minigame-muscle-dome.md#arts-command-input-packet-pinned).

### Slot-B overlay cluster (`0900..0969`) per-entry identity

*Status:* resolved for every entry. Evidence: `capture` + `disassembly`.

The entries `0900..0969` are loaded one at a time into the slot-B buffer (link base `0x801F69D8`).
Each was extracted from the disc at that base and checked by the share of its pointers to itself
that resolve inside the file (`static_overlay::pointer_resolution`, ≥70%). A second check of every
entry (its `lui 0x801F/0x8020; addiu` addresses, the number of `FUN_80021B04` / `FUN_80050ED4`
spawn calls, and the `jal` words to the damage wrapper) also shows slot B for all except 0902,
which belongs to slot A. The CDNAME label of all these entries is `xxx_dat`, a placeholder of the
developers that identifies nothing.

| Entries | Identity |
|---|---|
| 0900 / 0901 | the default pair for drawing effects: `FUN_80025BA0` loads param 5 or 6 by flag `DAT_8007B6A8` (0900 field scenes, 0901 world-map scenes) |
| 0902 | GAME OVER, a **slot-A** image (`FUN_8003EBE4(7)` in the mode-18 init); `pointer_resolution` wrongly accepts it for slot B |
| 0903..0913 | modules of the player's summons, spells `0x81..=0x8B` |
| 0914..0923 | modules of the evolved Seru, `0x8C..0x95` |
| 0924 / 0925 / 0926 | the rare-Seru flutes Lippian `0x96` / Spikefish `0x97`, and the unused `0x98`, one sector with only `jr ra` |
| 0927..0934 | Evil Seru Magic (Juggernaut), the four Sim-Seru, the three Ra-Seru (`0x99..0xA0`) |
| 0935..0966 | the cast modules of capture-class spells, `extraction = 935 + sub_id`, described in [their own section](#slot-b-capture-module-band-09350966-per-entry-identity) |
| 0967 | the overlay of the sparring tutorial (confirmed by a capture, s5 needle sweep); battle-stage id `1` |
| 0968 | the stage overlay of the battle against the evolved Cort, battle-stage id `2` ([details ↓](#prot-0968---the-cort-battle-stage-overlay)) |
| 0969 | the STR-path table that the init of the movie mode loads (`FUN_8003EC70(0x4A)`; [`boot.md`](../../subsystems/boot.md)), and the module for Cort's change of form |

The evidence for each spell of 0903..0934 is in [the section on the loader
index](#overlay-loader-index-off-by-2---remaining-ripple).

**The load of 0969 in battle** depends on the same byte as that of 0968. At `0x801E6D04` the
battle state machine reads `*(u8 *)0x8007BD0C`, the id of the first monster in the formation,
compares it with `0xB5` and loads `0x4A` (`jal 0x8003ec70` at `0x801E6D14`,
`overlay_battle_action_801e6968`). The test just before is `lhu v0, 0x14C(actor)` on slot 3 of the
actor table `0x801C9370` and passes only when the HP of that actor are zero. So 0969 is loaded
when a form of Cort dies. The `0xB5` is not the spell id of Lapis Wave: the byte is a formation
id, and `0xB5` is Cort (monster-archive id 181).

<a id="0x80010390-is-the-slot-b-overlay-destination-pointer"></a>

### `0x80010390`, the slot-B overlay destination pointer

*Status:* resolved; it is a constant of the slot and says nothing about 0968. Evidence:
`disassembly`.

`0x80010390` is a global in SCUS with the load address of slot B, `0x801F69D8`; `0x8001038C` is
the same for slot A. A search for references over all 1234 images (SCUS and the 1233 PROT entries)
finds `0x801F69D8` as a word outside the overlays only there (`SCUS_942.54 +0x390`). It says
nothing about any single slot-B entry.

- `FUN_8003EBE4` reads `*(0x8001038C)` at `0x8003EC24`, and `FUN_8003EC70` reads `*(0x80010390)`
  at `0x8003ECCC`. Both then run `FUN_8003E8A8(param + 0x381)` and `FUN_8003E800` into that
  buffer.
- The two loaders differ otherwise only in where they store the id of the loaded overlay:
  `gp+0x924` (slot A) or `gp+0x934` (slot B).
- No instruction in `SCUS_942.54` stores to either word. A search for `lui 0x8001` with a memory
  access at `+0x38C` / `+0x390` finds nine places, all `lw`.
- Matches inside the overlays do not help either. About 70 images share the address, and every
  `jal` / `j` / branch to it is code of that same image. If overlays share a load address, a
  reference to the address means the slot and not one particular overlay.

### PROT 0968 - the Cort battle stage overlay

*Status:* resolved. Evidence: `capture` (presence in RAM), `disassembly` (the way it is loaded,
and its size).

PROT 0968 is the stage overlay of the battle against Cort's evolved form. It runs a scripted scene
in 7 states and is loaded into slot B for battle-stage id `2`. Only 2600 bytes of its two sectors
are its own.

**How it is loaded**

- The parameter for a stage overlay is computed, so the constant `0x49` appears nowhere.
  Sub-states `0x0E` / `0x10` of the battle loader read the byte with the stage id,
  `_DAT_8007B64A`, and call `FUN_8003EC70(stage_id + 0x47)`
  ([`battle.md`](../../subsystems/battle.md)).
- The stage id is set by a fixed test at the end of the code that completes the formation in
  `FUN_80055B6C`, which prepares a battle scene, at `0x80055D2C`:

```
lbu   v1, -0x42f4(v1)   ; v1 = *(u8 *)0x8007BD0C - the first formation monster id
addiu v0, zero, 0xb5
bne   v1, v0, 0x80055d48
addiu v0, zero, 2       ; delay slot
sb    v0, -0x49b6(at)   ; *(u8 *)0x8007B64A = 2 - the battle-stage id
```

- Formation id `0xB5` is monster-archive id 181, Cort's evolved second form (HP 65535). The battle
  against the first form is another formation, which starts with `0xB4` (id 180, HP 50000). Both
  are displayed as "Cort" (`asset monster-archive --id 181` on PROT 867).
- Stage id `2` therefore gives param `0x49` and extraction 968. The same comparison of the same
  byte loads 0969 during the battle, when the HP of a Cort form reach zero.

**Presence in RAM**

- In `cort_evolved_battle_first_menu` (PCSX-Redux; scene `jouine`, first command-input screen,
  before any cast; fingerprint in [`scenarios.toml`](../../../scripts/scenarios.toml)) the slot-B
  loader's id is `0x8007BC4C = 0x49`, entry 968 is at `0x801F69D8` with 100% of its `0xA28` bytes,
  and the formation starts with `*(u8 *)0x8007BD0C = 0xB5`. Script
  [`check-0968-residency.py`](../../../scripts/mednafen/check-0968-residency.py). The same two
  observations identify 0967 for the Tetsu tutorial.
- The field states before the battle, `cort_evolved_approach_cutscene` /
  `cort_evolved_pre_battle`, contain 0900 at 100% with id `0x05`, so 0968 is loaded with the
  battle.
- In the six `cort_*_mid_cast` mednafen states the formation starts with `0xB4` (four, first form)
  or `0xB5` (two, evolved form). In each, slot B is 100% byte-identical over `0x1000` bytes to the
  cast module of that state (0938 / 0940 / 0944 / 0961 / 0962 / 0966), and the loader's id is that
  module's. 0968 matches only by chance (10.5-12.1%). A cast module fills all of slot B, so the
  first special attack or summon of the battle replaces the stage overlay.
- `_DAT_8007B64A` is `0x00` in all nine states during and around the battle. It is set only for
  the time of the load and does not mark a running battle.
  the load, not a mid-battle marker.

**Size**

- The entry's own bytes are file `0x00..0xA28`: a table of 7 code addresses at offset 0 (all
  inside this range) and code from `0x1C` on. Every `jal`, `j` and LUI+ADDIU address in the range
  points into it, into `SCUS_942.54`, or into the battle overlay in slot A; none points past
  `0xA28`. The code starts by reading the pointer to the battle context, `_DAT_8007BD24`, and
  writes `ctx[+0x6D6] = 0x100`.
- The last 1496 bytes are byte-identical to PROT 0967 at the same file offsets and stop in the
  middle of a string at the end of the sector. They were left in the buffer of the program that
  built the archive. They contain `FUN_801F747C`, which places a text box and selects its code
  with `jr *(0x801F6B48 + style*4)`. In 0967 that address is a jump table of 10 entries at file
  `0x170`, right after 0967's table of 91 steps; in 0968 there is code at file `0x170`. These
  bytes also form the address `0x801F7C80`, a string that exists only in 0967, past the end
  of 0968.
- Counts taken over all 4096 bytes ("pointer-table head, 10 of 11 self-pointers, 2+8 spawn calls")
  therefore mix the two modules.

**What it calls**

| Callee | Role | Calls |
|---|---|---|
| `FUN_80050ED4` | allocates summon and effect actors | 8 |
| `FUN_80021B04` | creates an actor | 2 |
| `FUN_80024E80` | starts a screen fade | 2 |
| `FUN_8003541C` | text actor | 1 |
| `FUN_8004FCC8` | plays a cue or a streamed voice | 1 |
| `FUN_80058490` | copies in VRAM (`MoveImage`) | 1 |
| `FUN_80035F04`, `FUN_80050E74` | - | 1 each |
| `0x801D829C` | in the co-resident slot-A battle overlay | 4 |

These are the external functions that the tutorial overlay 0967 calls too, without its helpers for
prompts. This is described in full in
[`battle.md`](../../subsystems/battle.md#stage-overlay-dispatch-the-0x47-loader-band).

### PROT 0977 / 0978 extraction + the dump re-key

*Status:* resolved; both entries are in the static overlay map, and the origin of every
`overlay_0977_*` / `overlay_0978_*` dump is known. Evidence: `disassembly`.

The static map ([`static-overlays.toml`](../../../crates/asset/data/static-overlays.toml))
contains **0977** (`arena_init`, the slot-A overlay that starts the Muscle Dome, at `0x801CE818`,
checked by `FUN_801D0F60`) and **0978** (`field_back_read`, slot B `0x801F69D8`, identified by the
call of `FUN_801F6B24` in state 2 of the SCUS function `FUN_80025358`). `asset overlay verify`
reproduces both fingerprints from the disc. With these images, `check-dump-base-integrity.py`
finds the origin of all 22 dumps with the two prefixes, and none is `NOT_FOUND`. *MATCH* means
that the address printed in the dump is right, and *SHIFTED* that it is wrong by the given amount:

| Dumps | Verdict | The bytes belong to |
|---|---|---|
| `801d050c` `801d08ec` `801d1288` `801d1308` `801d14b0`, `slotA_801d0f60` | MATCH | 0977 at the printed address |
| `other_game_801f6b24` | MATCH | 0978 at the printed address |
| `0977 801c085c` `801c0f48` `801c2748` | SHIFTED `+0xE818` | 0977's own code (`801C085C→801CF074`, `801C0F48→801CF760`, `801C2748→801D0F60`, which awards the War God Icon) |
| `0977 801c614c` `801c6268` `801c6804` `801c6cf8` | SHIFTED `+0xA018` | 0979 (`801C614C→801D0164`, `801C6268→801D0280`, `801C6804→801D081C`) |
| `0978 801c2b58` `801c3004` `801c39b8` | SHIFTED `+0xD818` | 0979 (`→801D0370` / `801D081C` / `801D11D0`) |
| `0978 801c5c58` `801c7b40` `801c82dc` `801c8b04` `801c8d0c` | SHIFTED `+0x9818` | dance 0980 (`801C5C58→801CF470`, the documented state machine of the beat clock) |

Each difference comes from one wrong base, because an over-read file was imported at `0x801C0000`:

- The file of 0977 contains its own `0x3800` bytes, then 0978 (`0x1000`), then 0979. Addresses of
  its own code are wrong by `+0xE818` (`0x801CE818 − 0x801C0000`), those of 0979 by
  `0xE818 − 0x4800 = +0xA018`.
- The file of 0978 contains 0979 from `+0x1000` (`+0xD818`) and the dance overlay from `+0x5000`
  (`+0x9818`).
- The signature of `801c614c` occurs twice (a run of 10 instructions that is repeated in 0979).
  The common difference of the other dumps from the same import decides it: they have a single
  match, at `+0xA018`.
- A match "`baka_fighter_0976` at `+0x5710`" is a sequence that several overlays share. It is a
  MATCH for 0977 at its printed address.
- `801c2b58`, `801c3004`, `801c39b8`, `801c614c`, `801c6804` are four different routines of 0979,
  the overlay of the battle intro. Two of the dumps are the same routine `FUN_801D081C`, reached
  through two different wrong bases, which confirms the method.

### Slot-B capture-module band `0935..0966` per-entry identity

*Status:* resolved; the table of spells in `SCUS_942.54` assigns the entries, and captures confirm
it. Evidence: `disassembly`.

A spell record of the capture class (class byte `'c'` at stats `+0`) loads its cast module with
`FUN_8003EC70(record[+1] + 0x28)` (`lbu a0,0x1(v0)` at `0x801E44E4`, `jal 0x8003EC70` with
`addiu a0,a0,0x28` in its delay slot at `0x801E44EC`, PROT 0898). The loader uses raw TOC index
`param + 0x381` (`addiu a0,s1,0x381` at `0x8003ECC4`) = extraction `param + 0x37F`. The module is
therefore **extraction entry `935 + record[+1]`**. Listing all records of class `'c'` gives the
complete map. The values cover `0935..=0966` exactly, and no entry is left without a spell.

- Parser `legaia_game_tables::spell_names::capture_class_records` / `capture_module_prot`. The
  disc-gated test `spell_names_real` checks that all entries are covered, and also every entry
  that was confirmed in another way (boss modules 938 / 940 / 944 / 961 / 962 / 966 from captures;
  Delilas / Xain modules 952 / 953 / 958 / 959 / 960 from playtests).
- The form of the entries agrees: in every one the `lui 0x801F/0x8020; addiu` pointers to itself
  resolve in the file at the slot-B base, it creates actors through `FUN_80021B04` or
  `FUN_80050ED4`, and it calls the damage wrapper where the [list of wrapper calls in
  battle-formulas](../../subsystems/battle-formulas.md) says.
- **0957** is the module of Death Game and Thunder Storm. The strings at its head,
  `Dies/Puera/Both/Damage/Recover`, are the results of Death Game's roulette and neither a
  descriptor of a summon effect nor a debug table.
- **0965** is the module of Doomsday. It is not a shifted copy of 0967: the claimed shift `0x5FE8`
  is past the real end of 0965 at `0x2000` bytes, and the two entries have no content in common.

This is described in full in
[`spell-table.md § capture-class module index`](../../formats/spell-table.md#capture-class-module-index-prot-09350966).

### New-game world-state seed store widths

*Status:* resolved; the port agrees with the disassembly. Evidence: `disassembly`.

Every entry `(offset, width, value)` in `legaia_game_tables::new_game::new_game_seed_words` agrees
with the stores of `FUN_80034A6C`, decoded from `SCUS_942.54`. Ghidra's names `DAT_` / `_DAT_`
come from a guess of the symbol size and are no evidence for the width
([`ghidra.md`](../../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)).

- The routine keeps the base of the save context (`SC`) in `$s0` (`lui $s0, 0x8008` /
  `addiu $s0, $s0, 0x4140` = `0x80084140`, at `0x80034A74`) and stores each start value with `sb`
  or `sw` at `$s0 + off`: six `sb` over `0x454..0x45B` and nine `sw` over `0x45C..0x478` /
  `0x590..0x59C`, all in `0x80034A88..0x80034AE8`.
- The globals `DAT_80085958` / `DAT_80085959` in the C code are `sb $v0, 0x1818($s0)` /
  `sb $v0, 0x1819($s0)`, the starting item and its count at `INVENTORY_SC_OFFSET`. They are
  relative to `SC` too, and are stored after the template has been expanded, so they do not belong
  to the values stored before that.
- The pair is stored at `0x80034B10` / `0x80034B18`, after the `jal 0x800560B4` at `0x80034AFC`.
- The story flags are cleared by a loop that counts down from `$s0 + 0x1FF` over
  `sb $zero, 0x1618($v1)` (`0x80034B04..0x80034B28`, loop on `bgez`). It covers
  `SC + 0x1618..0x1817`, `0x200` bytes, the port's `STORY_FLAGS_LEN`.
- The disc-gated test `new_game_seed_disc::world_state_seed_matches_the_routines_stores` derives
  the table again from the instructions in the user's executable and fails if an offset, value or
  width is wrong.

This is described in full in
[`new-game-table.md`](../../formats/new-game-table.md#world-state-seed-code-literals-not-a-table).

<a id="_dat_8007b8c2-polarity-and-its-writer"></a>

### `_DAT_8007B8C2` polarity and writer

*Status:* resolved; **`!= 0` is retail, `== 0` is the development build**. Evidence:
`disassembly` + `capture`.

The halfword at `0x8007B8C2` selects the build mode. `main()` stores `1` into it once at cold
boot. In every reader, the branch for a non-zero value is the one that works with a retail disc.

- **Writer:** `main()` (`FUN_80015E90`) at `0x80015F08`, `sh v0,0x5aa(gp)` with `gp = 0x8007B318`.
  It stores the result of `FUN_8003F084`, a function of two instructions (`jr ra` /
  `addiu v0,zero,0x1`) that is called only from `0x80015F00`. The development build presumably
  returned `0` there (inference).
- **Readers:** every read is an `lh`. There are 43 in `SCUS_942.54` (40 in the absolute form
  `lui 0x8008` / `lh -0x473e`, three relative to gp, `lh v0,0x5aa(gp)` at `0x80015FD4` /
  `0x80016038` / `0x8001631C`), and 57 in all dumps including the overlays.
- **Branch `!= 0`:** loads files by their index in the PROT TOC (`FUN_8003E8A8` + `FUN_8003E800`,
  or `FUN_8003EB98`).
- **Branch `== 0`:** opens a path through `FUN_800608F0`, which consists only of `break 0x103`, a
  call to the host computer of a PsyQ development station, for `h:\` paths that are not on a
  retail disc. There is no exception. At `0x80016038` the `bnez v0` at `0x80016040` skips the call
  `jal FUN_8003E6BC` for the development path if the flag is not zero.
- **`FUN_8003E6BC` does not look up CDNAME names.** It consists of `strcpy` → `break 0x103` →
  fseek / fread / fclose. The label `path_opener` is Ghidra's and is no evidence.
- **Capture:** the halfword is `1` in 60 of 60 Mednafen save states, from field, battle and world
  map, with original and randomized discs.
- **Nothing clears it at the start:** the PS-X EXE header has `b_addr = 0, b_size = 0`, so the
  BIOS clears no BSS for this executable.

The store and three of the reads are relative to gp. A search for only the absolute form
`lui 0x8008` / `-0x473e` therefore finds no writer and 40 readers:
[`ghidra.md`](../../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims).

### Key-item area consumers

*Status:* resolved as a limited negative; the list of readers is complete. Evidence:
`disassembly`.

The question concerns the inventory slots `>= 72` of `&DAT_80085958`. No code uses the byte of a
key item as an index that could leave its table, and no instruction on the disc contains an
address inside this area.

**An index cannot leave its table.** Readers use the id byte as an index into item tables of 256
entries with 12 bytes each. An `lbu` gives `0..255`, so the largest offset is 3060 in a table of
3072 bytes. The only signed `lb` reads (`0x8004250C`, `0x80042510`, in `FUN_800423E0`) move an
item to another slot. Their value is stored again at once with `sb` and is not used as an index.

**Three facts show that the list of readers is complete.**

- The array starts `0xA640` above `gp` and ends at `gp + 0xA840`, so no `imm(gp)` instruction can
  reach any byte of it.
- Neither `0x80085958` nor the base `0x80084140` of the block occurs as a 32-bit word anywhere in
  SCUS or the 1233 PROT entries, so no table of pointers leads to it.
- Every access forms the base of the block in place (`lui` + `addiu 0x4140`, `sll slot,1`, `addu`,
  `lbu|lb|sb ...,0x1818/0x1819`).

A search for these two offsets finds **125 places in six images**:

| Image | Places | Notes |
|---|---|---|
| `SCUS_942.54` | 51 | 13 functions, `0x8003004C..0x800430A0` |
| PROT 0899 (menu) | 55 | 19 functions; for four the `lui` is in the delay slot of a branch |
| PROT 0897 (field) | 5 | |
| PROT 0898 (battle) | 2 | |
| PROT 0941 (Steal) | 7 | does not use the window of active slots; limits its random slot by the current number of items (`0x801F7828`) |
| PROT 0954 (Fatal Decision) | 5 | no window and no limit: `rand & 0xFF` over all 256 slots (`0x801F81A4..0x801F81B0`, at most `0x400` tries); the only reader outside the menu's window that reaches the key items |

All other overlays with a known base and all other PROT entries have none. Matching only the
offset gives 156 hits in 11 files; 31 of them are data in five scene entries that match by chance.
The two absolute accesses are slot 0 in the new-game start values (`0x80034B10` / `0x80034B18`).

**Other facts**

- The mask `& 0x3ff` is used by four places that read packed handles, and not by readers in
  general. It allows slot 1023, `0x5FE` past the array, so it does not limit an index to 256
  slots.
- The functions that add, find and use items limit their *searches* to the current window of
  slots, but the store of the id at `0x800422BC` is not limited. If the loop at `0x80042270` finds
  no free slot, the index equals the end of the window, and `sb` writes one slot past it. The test
  `slt` at `0x800422C0` comes later and protects only the byte for the count. The index comes from
  the global for the end of the window and not from an item byte, so exactly one slot can be
  written. The effect is a damaged game state, and it does not lead to running foreign code
  ([whether this can happen](#full-window-item-add-oob-reachability)).
- The "hits" `lb $reg,0x5aXX($zero)` in overlay dumps are tables of data decoded as code: 117 in
  74 files. The 7 in SCUS are at `0x80010AE4..0x80010AFC` and increase in steps of `0x10`, a table
  of pointers.

This is described in full in [`inventory.md`](../../subsystems/inventory.md).

### `title.pak` PROT entry

*Status:* resolved. Evidence: `capture`.

There is no single entry `title.pak`. The contents of the developers' `title.pak` are in two PROT
entries. Both were confirmed by comparing them with the RAM of a save state at the title
(`title_screen_new_game`). The same method identifies `0895_bat_back_dat` as `init.pak`, where the
CDNAME label is misleading in the same way.

- **TIM with the title wordmark:** PROT 0890 at file `0x14228` (parser
  `legaia_ui_formats::title_pak`); the TIM of the large logo in RAM at `0x80170DF8` has the same
  fingerprint. Offsets given for 0888 (`0x1AA28`) or 0889 (`0x19A28`) are the same bytes on the
  disc, reached through over-read entries.
- **Options and config menu:** PROT 0899 (`xxx_dat`). Its indexed payload starts with the strings
  of the config menu ("Display Off / Gradual / Immediate / Field HP Display / Encounters /
  Vibration / Dual Shock / Voices / Battle Camera / Monaural / Stereo ..."), followed by the small
  config TIMs (the four TIMs in RAM at `0x8010FEF0..0x80110130`, whose CLUTs match byte for byte
  at 0899 offsets `0x169DC` / `0x1F91C`+).
- **Code of the title screen:** the same entry; the title tick `FUN_801DD35C` is PROT 0899 file
  `+0xEB44` ([below](#title-screen-mode-table-prot)).

### Title screen mode-table PROT

*Status:* resolved; no row has its name, but it is a mode, the pair `CARD`, 22/23. Evidence:
`disassembly` + disc bytes.

The title screen runs in the two `CARD` modes. The mode table has 28 records of 24 bytes at
`0x8007078C`, with fourteen pairs of names,
`CONFIG / MAIN / MONSTER / TMD / EFECT / TEST / MAPDSIP / MAP / READ / GAME OVER / BATTLE / CARD / OTHER / STR`.
None says "title".

**From `main()` to the title tick**

| Step | Site | Effect |
|---|---|---|
| Start value | `FUN_8001D424` at `0x8001D5B8` | `_DAT_8007B83C = 0x10` (mode 16 `READ`) |
| Overlay loaded before the main loop | `0x8001612C jal 0x8003ebe4`, `a0 = 0` | extraction 0895, the boot `init.pak` |
| Mode 16 init `FUN_8002612C` | calls `0x801CE9C0` (0895 `+0x1A8`) | prepares the publisher logos; sets mode 17 at `0x801CEC94` |
| 0895 | `0x801CF4D4` | writes mode 22 |
| Mode 22 init `FUN_8002574C` | `0x800258B4`, `a0 = 4` | loads PROT 0899, starts the actor with descriptor `0x800706D4`, sets mode 23 |
| Handler of that descriptor, `0x801E36A0` (0899 `+0x14E88`) | `jal 0x801dd35c` at 0899 `+0x14E94` | calls the title tick every frame |

`main()` does pass loader param 0, so code on the disc loads 0895. 0896 is not reached in this way
([`boot.md`](../../subsystems/boot.md)).

**To which entry `FUN_801DD35C` belongs**

- Its first 48 bytes occur exactly once in all of `PROT.DAT`, at extraction 0899 file `+0xEB44`
  (`0x801CE818 + 0xEB44` gives the address), and not in `SCUS_942.54`.
- It stores the master mode itself at `0x801DDCF0` (`0x1A`, from the title to the demo movie) and
  `0x801DFC00` (`2`, NEW GAME → field).
- `overlay_801dd35c.txt` is another routine: the 436 bytes of `FUN_801DD310` from PROT 0897, which
  has the same address range.
- The engine has two ports of the routine (`menu.rs`, `title_overlay.rs`):
  [`vm-inventory.md`](../../subsystems/vm-inventory.md#one-function-two-ports).

### XP-table source + reader

*Status:* resolved + ported. Evidence: `capture`.

Retail's XP curve is the table `DAT_80076AF4` (u16) in SCUS, with the difference for each level.
The difference follows the formula `delta(n) = ⌊n²/4⌋ + 1`.

- **Reader:** `FUN_801E9504`, which applies a level-up (in an overlay, called by the reward code
  `FUN_8004E568` at `0x8004F34C`). It adds up the table to the current level, scales the sum to
  `(sum × 9999999) / 0x140FE` for `level < 0x11` (else `sum × 0x79`) and compares it with
  `≤ record cumulative XP`, in a `do...while` loop that can raise several levels. In the listing,
  the test of the level is `sltiu 0x11` at `0x801E95D0`, the shifts for `x 9999999` and the
  reciprocal `0xCC2ABE13` (`>> 48`, a division by `0x140FE`) are at `0x801E95D8..0x801E9614`, and
  the `x 0x79` branch is `0x801E9618..0x801E9624`.
- **Not `0x8007123C` / `0x80070A3C`:** the first confuses file offsets and addresses, which differ
  by `0x800`, and the other is a part of the sine table. A New Game shows "Next Level 121" in the
  Status menu, the real threshold for level 2, and not 50.
- **Port:** `legaia_save::RETAIL_XP_CUMULATIVE` / `retail_xp_table()` contain the derived curve
  (`121, 365, 730, ..., 9_646_483`). When the game starts, the table is also read from the disc
  (`legaia_game_tables::level_up_tables::xp_thresholds_from_scus` → `BootSession`), and the two
  agree byte for byte.
- **Capture:** the records in all library states (`+0x0` XP / `+0x4` next threshold / `+0x130`
  level at `0x80084708 + slot×0x414`) agree up to L37, including the ± corrections for Noa / Gala
  (New Game 121 / 102 / 140; L99 has 0). The Status menu (`FUN_801D33D8`) shows `+0x0` / `+0x4`
  unchanged.

This is described in full in [`level-up.md`](../../subsystems/level-up.md#xp-table).

### Overlay identity from the disc (static extraction)

*Status:* resolved (pipeline `legaia_overlay_images::static_overlay` + `asset overlay ...`). Evidence:
`capture`.

An overlay in RAM is an exact copy of a blob that was linked for a fixed address (FlushCache and a
jump, no relocation at load). Each can therefore be extracted from its `PROT.DAT` entry and
disassembled at its load address, and the entry identifies it, so that no label has to be guessed.
This also resolves addresses that several overlays share (`0x801DD864` = battle-action in one
overlay, muscle-dome in another).

- **Test of the method:** the battle overlay (PROT 0898 @ `0x801CE818`) is byte-identical to its
  image in RAM over all of `.text` + `.rodata` (`0x28800` of `0x29800` bytes; only the `.bss` at
  the end differs).
- **Finding the base:** from the `jal` calls inside the overlay (`static_overlay::recover_base`).
  If there are too few, it is checked by a documented function whose prologue is in the right
  place (`anchor_va`, slot A), or by the share of absolute pointers to the overlay itself that
  resolve inside the file (`static_overlay::pointer_resolution`, slot B).
- **Map in the repository** (`crates/asset/data/static-overlays.toml`): the slot-A overlays (field
  / battle / menu, the cutscene/STR overlay 0970, the minigame overlays 0972 / 0975 / 0976 / 0980)
  and the slot-B entries (render 0900, the summon modules including 0903 Gimard, 0905 spell
  `0x83`, 0907 Nighto "Hell's Music", 0924, 0927; GAME OVER 0902 is slot A; 0957, labelled
  `summon_effect_table`, is the cast module of Death Game).
- **Searching:** `asset overlay scan` (goes through a range of entries and prints the base and the
  leading development string) and `asset overlay find-sig` (finds the start of a function and so
  the overlay that contains it).
- The method does not replace captures: values that exist only at run time still have to be read
  from the running game.

This is described in full in
[`static-overlay-pipeline.md`](../../tooling/static-overlay-pipeline.md).

### PROT 0896 (`bat_back_dat`) identity

*Status:* resolved. Evidence: `capture` (what it is, and that it is never in RAM), `disassembly`
(link base).

The entry's own ~`0x9000` bytes at its start are the field, config and status menus of the
Japanese build, the counterpart of the English menu overlay PROT 0899 with debug strings in it. It
is linked at `0x801D4DF0` against an executable that is not on this disc, and the USA build never
loads it.

**What it is** (from decoding the start of extraction entry `896`, found by its bytes
`"FWIN ERR"`)

- It has a pool of Shift-JIS labels: the switches of the config menu, the top menu Item / Summon /
  Equip / Status / Config / Save, and the status labels ATK / UDF / LDF / SPD / INT / AGL + EXP.
- At file `0x3D4` is the debug printf `"FWIN ERR %d"` of the window manager (`FWIN` = Field
  WINdow); `SCUS_942.54` has no reference to `fwin` / `bat_back`.
- It contains real MIPS code (~54 prologues): a routine that draws the status and names and reads
  the character records of `0x414` bytes, and tables of function pointers at the head with ~61
  addresses in `0x801D81C0..0x801DC700` (the code that draws windows and screens). That is the
  address range of 0899's status screen `0x801D33D8` and save state machine `0x801DC6B4`. There is
  also a large block of data that looks like a map of bytes, in rows whose values change
  gradually.
- 0899 has the English versions of the same labels and no `FWIN`.
- The bytes from file `+0x9000` on, in an over-read file, belong to the field overlay and not
  to 0896.

**Link base `0x801D4DF0`**

- Recovery from the calls over the `0x9000` bytes: ten of eleven different internal `jal` targets
  agree, and ten of them are `addiu sp, sp, -X` prologues.
- All 218 internal `j` instructions stay inside the file at this base; none does at `0x801C5818`
  or `0x801C0000`.
- In three runs of consecutive address words, every word resolves; one run contains the base
  itself.
- It explains the two imports with wrong bases among the dumps: the function printed at
  `0x801C6534` and at `0x801C0D1C` is one function at file `+0xD1C`.
- `0x801C5818` (which 60 `jal` instructions support) comes from the over-read. The code of the
  field overlay, consistent at `0x801CE818`, moves the result for the whole file to
  `0x801CE818 − 0x9000`. The share of `lui` pairs that resolve can only support a base and not
  test it ([falsified](../re-do-not-re-walk.md#measurement-readings)).

**The USA build never loads it**

- **It was linked against another executable.** Of its 322 calls into the address range of SCUS,
  none reaches the start of a function in this disc's `SCUS_942.54` (in the same test 0897 has
  1203 of 1307 and 0899 793 of 884). No constant shift of the executable within +-`0x20000` brings
  more than 7 of its 42 different SCUS targets onto the start of a function.
- **No loader reaches it.** A search of all of `SCUS_942.54` for `jal FUN_8003EBE4` /
  `FUN_8003EC70`, with the value of `a0` decoded, finds 16 places. Every constant param leads to
  extraction 897..902, 969..981, or the ranges for spells and stages (`id - 0x79` summon modules,
  `+0x28` special attacks, `+0x47` battle stage). Extraction 0896 needs `param == 1`, which none
  of them gives (the three with a computed param have the bases `+0x74` / `+0x47` / `5-or-6`). The
  raw indices `0x381` / `0x382` appear as constants only in the `param + 0x381` of the two
  loaders, so no other code opens the file through `FUN_8003E8A8` either. The `+0x47` place
  reaches only 967 / 968 ([`battle.md` § Stage-overlay
  dispatch](../../subsystems/battle.md#stage-overlay-dispatch-the-0x47-loader-band)).
- **It is never in RAM.** A search for its signature in the catalogued RAM states (37 PCSX
  `.sstate` + 98 gzipped mednafen states, all phases) finds 0896 in none. As a check, the English
  "Battle Voices" (0899's config menu) is found in 10 states with a menu. (The search was first
  reported as 140 states, five more than the two groups add up to; the source of the other five
  is not recorded.) A second search over every state of the save-state library, for `FWIN ERR`
  and for a run of the image's code, also finds it in none. The note "overlay 0896
  paged in" for `save_select_idle` in `scenarios.toml` uses the extraction-index name for what is
  the English 0899.
- **It is not the overlay of mode 24, OTHER.** A live capture of the start of Baka Fighter
  ([`autorun_minigame_overlay_capture.lua`](../../../scripts/pcsx-redux/autorun_minigame_overlay_capture.lua),
  started by the write `0x8007B83C = 0x18`; sub-id `0x8007BA34 = 4`, which confirms that it is the
  `0x3E` operand−100) saves the overlay memory at +0 / +10 / +30 vsyncs. In that time the OTHER
  INIT handler in SCUS finishes (it prints `"other init end"`) and the minigame overlay is loaded
  into slot A. The bytes of 0896 are at no offset of any of these dumps, nowhere in main RAM in
  the save before the change, and in none of 45+ other library states.

Nothing supports the CDNAME label `bat_back_dat`: no captured battle state contains the data, and
because of the shift of the raw TOC index the `#define` for 0896's extraction slot may belong to a
neighbour. Now that its base is known, the code of the image is dumped and accounted for. That
does not mean anything calls it
([`byte-accounting.md`](../../tooling/byte-accounting.md#a-base-is-not-a-dump-and-a-dump-is-not-a-caller)).
This is described in full in
[`static-overlay-pipeline.md`](../../tooling/static-overlay-pipeline.md#a-resolution-ratio-is-not-a-base-test).


### SCUS recomp gap - render/GTE + boot/init clusters

*Status:* resolved, including the group of general game functions. Evidence: `disassembly`.

The list of functions from the static recompilation contains SCUS entries without a dump, a
document or a port tag, in groups by address. All of them are explained. Most are parts of
documented functions, or start 4 bytes after one. According to `disc-coverage.py`, every code byte
of `SCUS_942.54` is inside a dumped function.

**The group "COP2 render gap" (`0x43000..0x47000`) is not render code**

| Inventory entry | Is |
|---|---|
| `0x800430D4..0x80043134` | inside `FUN_800430AC` (removes an accessory by id from the whole party) |
| `0x80043238..0x8004325C` | inside `FUN_800431FC` (knows a spell?) |
| `0x80043290` / `0x800432A8` | inside `FUN_80043264` (accessory equipped?) |
| `0x80043580` / `0x8004361C` | blocks inside the cluster-A renderer `FUN_80043390` (sets far colour / ZSF, and its end with a special calling convention) |
| `0x80046498` | `FUN_80046494` + 4, which resolves collisions of movement (not a call from rendering to an overlay) |
| `0x8004697C` | `FUN_80046978` + 4, fades a palette |

**The 14 `gte_execute` entries** are functions of the libgte library for single GTE operations
(`MulMatrix0`, `Square12/0`, `AverageZ3/4`, `OuterProduct12/0`, `DCPL` / `DPCT` / `INTPL`, the
RTPT projector in the form of `RotTransPers3`). Nothing in the code calls them, and they never ran
in the runtime profile. They were linked in but are not used, since the render code contains its
COP2 instructions directly. All are on the ignore list; table in [`functions.md` § libgte
primitives](../functions/runtime-libs.md#libgte-primitives).

**The boot/init group consists of other addresses of documented functions**

| Inventory entry | Is |
|---|---|
| `0x80016448` | `FUN_80016444` |
| `0x80016B74` | `FUN_80016B6C` |
| `0x800173C0` | `FUN_800173BC` (profiler display of the developers, ignored) |
| `0x80016998` | inside `FUN_8001698C` |
| `0x80017914` | `FUN_80017910` |
| `0x80017A04` family | inside `FUN_800179C0` |
| `0x8001A078` | inside the development printf `FUN_8001A068` |
| `0x8001A814` | inside `FUN_8001A78C` (RGB→HSV) |
| `0x8001AA04..0x8001AA60` | the six jump-table branches for the sextants of the hue in `FUN_8001A8DC` (HSV→RGB) |
| `0x80019BC0..0x80019D48` | inside the atan2 routine `FUN_80019B28`, which computes a direction |
| `0x8005B2A4` / `0x8005B340` | inside PushMatrix `0x8005B268` / PopMatrix `0x8005B308` |

**Newly identified**

- `FUN_80015E90` = `main()` ([`boot.md` § The main
  loop](../../subsystems/boot.md#the-main-loop-fun_80015e90)).
- Drawing functions of the developers: `FUN_8001CE34` (3-D line), `FUN_8001CAD8` (wireframe box;
  all 12 calls of `8001CE34` come from it, so that is not a widely used function), `FUN_8001CCFC`
  (2-D line), `FUN_8001C7A0` (prints 4x8 digits).
- `FUN_800430AC`. Ghidra's automatic analysis gives a wrong body for it until the function is
  created by hand.
- `FUN_8004CE2C`, the largest SCUS function in the list. It updates the battle actors in every
  frame ([`battle.md` § Per-frame actor
  maintenance](../../subsystems/battle.md#per-frame-actor-maintenance-fun_8004ce2c)) and does not
  select between modes.

**General game functions**

- `0x8002A9F8` is where `FUN_8002A9CC`, the decoder of the `"ME"` channel deltas, continues after
  testing the header. `beq v0,v1,0x8002a9f8` at `0x8002A9E8` goes there if `(b0 & 0xC0) == 0x40`;
  otherwise the function rejects the data with `jr ra; clear v0`. It is a part of a function and
  therefore has no caller ([`functions.md` § battle](../functions/battle.md)).
- `0x80025DA4` is `FUN_80025DA0` + 4, the handler of mode 12 `MAPDSIP INIT`, split after its first
  instruction `lw v0,0x798(gp)` ([`boot.md`](../../subsystems/boot.md)).
- `0x8004DC68` draws actors near the camera as ghosts (see the Battle area); `0x80036D80` is the
  actor template of the pool for ambient ramps (see the Animation area).
- `0x80056208` does not belong to libgpu, although its address is close to PsyQ code. It is a part
  of the battle tick (three submodes by `DAT_8007B64A`), ported in `engine-render`.
- `0x8002149C` and `0x80059E10` are both completely disassembled.
- The PsyQ sound driver is covered in the Audio area.

### Full-window item-add OOB reachability

*Status:* resolved; the write past the end is real, but normal play cannot reach it. Evidence:
`disassembly` (whole window) + `inference` (the case of half a window).

`FUN_800421D4`, which adds an item, can store an item id one slot past the active window of the
inventory. The places in retail that add items cannot make it do so in normal play.

**The write**

- The store of the id, `sb t0,0x1818(a0)` at `0x800422BC`, always happens. It comes before the
  test `slt` / `beq` (`0x800422C8` / `0x800422CC`), which protects only the store of the count at
  `0x80042300`.
- If the search for a free slot (`0x80042254..0x8004229C`) finds none in the window, the index is
  `== end`, and the id is stored at `base + end*2`: `0x80085A58` for `end = 128`, `0x80085B58` for
  `end = 256`.
- Only `FUN_8004313C` sets the window, to `[0,256)`, `[0,128)` or `[128,256)`, and never to 72
  slots.
- No caller tests for room first. Each loads an item id and calls the function with `jal` (the
  confirmation of a purchase at `0x801C38A4`, which loads `a0 = rec+8`; battle loot `0x8004F380` /
  `0x8004F608`; the menus, save, fishing, world map, minigames and the return of equipment). The
  search in the function is the only protection.

**Can it happen?**

| Window | Set when | Verdict |
|---|---|---|
| `[0,256)` | a party of `>= 2` (checked live with 3 members) | no: an id that is already there is found first (`andi a3,t0,0xff` @ `0x800421F4`), so each non-zero id uses at most one slot, and `0` means empty. At most 255 different ids can be in 256 slots, so one is always free |
| `[0,128)` / `[128,256)` | one playable member and story flag 20 clear | not excluded by the size: the table of item names `0x80074368` has 250 names for 256 ids (blank: `0x00`, `0x12`, `0x1A`, `0x52`, `0xB9`, `0xFD`), so 128 different ids are possible in theory. The limit is how many of them one character alone can obtain, which has not been measured (the `inference`) |

- Cast module PROT 0954 (Fatal Decision) reads the whole array and uses neither the window nor the
  current number of items (`rand & 0xFF` over 256 slots).
- Other ways to add items (debug menu, cheat device, an edited save with the same id in several
  slots) can still cause the write, with a byte that the user chooses. That is not normal play.

Port: `legaia_save::retail_inventory` (`ItemWindow::oob_reachability`, `MAX_DISTINCT_ITEM_IDS`,
`OobReachability`). Dumps: `ghidra/scripts/funcs/{800421d4,8004313c,8004e568,8003ce64}.txt`,
`overlay_0971_801c36b0.txt`. This is described in full in
[`inventory.md`](../../subsystems/inventory.md).

### Phantom-VA sweep of the PROT 0897 imports

*Status:* resolved; the three cases that the two known differences leave open are decided by
comparing bytes. Evidence: `disassembly`.

Some dumps of PROT 0897 print addresses that are wrong because the image was imported with a wrong
base or with bytes of its neighbours. The two measured differences (`0xE818` for the base,
`0x25000` for the over-read) correct most of them. The others are decided word by word
([`resolve-phantom-va.py`](../../../scripts/ghidra-analysis/resolve-phantom-va.py)). Each dump is
compared with every possible pair (image, base) for the printed address. Where Ghidra printed data
as instructions (`nop`, `<load> rt,imm(zero)`), the script turns them back into the exact 32-bit
words, so data can be compared as well as code. Every result matches word for word or token for
token with the images at their right size, and the same comparison excludes every other candidate.

- **The border `0x801E4000..0x801E6000`:** every dump has exactly one candidate, and the source
  changes exactly at `0x801E5000`. The two open addresses are data of 0897 itself, tables of
  pointers at the true addresses `0x801F3308` / `0x801F3450` (14/14 and 13/13 words; the other
  candidate, 0898, has 0). Two programs print `0x801E5134` for two different functions: one print
  is right, the other is really 0898 `0x801CE94C`.
- **`0x8020D05C`:** constant data of 0898 at the true address `0x801F6874`, a table of
  `(pointer, count)` that points into `0x801CF9xx` of 0898. Some of its words are not R3000
  instructions, which agrees with the dump (zero instructions, `halt_baddata`); with every other
  candidate the address would contain code that decodes. It is not a function in any case.
- **PROT 0896:** the prefix `overlay_0896_*` covers two imports of the over-read file. One has no
  tag and the base `0x801C0000` (with three parts: its own content `< 0x9000`; field `+ 0x5818`;
  battle `- 0x1F7E8`). The other has the tag `base=0x801C5818` (0896's own bytes at
  `printed - 0x801C5818`). Every dump with an address fits exactly one of the two, and the tag and
  the bytes always agree. A function that both programs print confirms this: file `+0x5C90` at
  `0x801C5C90` / `0x801CB4A8`, file `+0xD1C` at `0x801C0D1C` / `0x801C6534`.
- **`0x801FD4C0`:** its dump starts at the printed address `0x801FD150` and is `FUN_801E6968` of
  the battle image. The address is inside that function, at 0898 `0x801E6CD8`, and is not
  `FUN_801E6B34` of the field image.

This is described in full in
[`overlay-va-aliases.md § the byte-level sweep`](../overlay-va-aliases.md#the-byte-level-sweep).

### The publisher-logo quads

*Status:* resolved; `FUN_801CE9C0` uploads the pictures and does not draw. Evidence:
`disassembly`; the table of sprites can be read from the extracted image.

`FUN_801CE9C0` (PROT 0895 `+0x1A8`) sets the VRAM rects for the CLUT and the pixels of the four
`init.pak` TIMs and uploads them through `FUN_800198E0`. It then selects the 640x480 display
(`FUN_8001DAF8(0x400)`) and starts the two actors of the boot. It creates no primitive. Its `jal`
instructions are the four uploads (`0x801CEA68`, `0x801CEA9C`, `0x801CEC40`, `0x801CEC54`), the
display call (`0x801CEB18`) and the two starts of actors (`0x801CEB60`, `0x801CEB70`), and none
calls `FUN_8003D2C4`, which links primitives into the ordering table.

- **Quads:** a table of six sprite records with 20 bytes each at `0x801F369C` (file `+0x24E84`,
  right after the fourth TIM):
  `[u32 scale][u16 tpage][u16 clut][u8 u,v,w,h][rgb top][stp][rgb bottom][tpage adder]`.
- **Drawing:** `FUN_801CFBB8` draws opaque `POLY_GT4`s, called in order by `FUN_801CEFD4` (jump
  table of 13 entries at `0x801CE8E8`).
- **Textures:** the `tpage` / `clut` of each record match a rect that was uploaded: `0x9A/0x7ED4`,
  `0x9C/0x7F54`, `0x0A/0x7F14`, `0x0B/0x7E80`.
- **Order:** SCEA, Contrail, PROKION.
- **Fade:** the vertex colour is scaled by a level `0..0x80` and used in the PSX texture blend
  `texel * colour / 128`. It is not alpha.

This is described in full in [`boot.md`](../../subsystems/boot.md#the-per-logo-quads).

<a id="the-title-menus-law"></a>

### Rules of the title menu

*Status:* resolved + ported in both players. Evidence: `disassembly`.

Sub-mode `0x10` of `FUN_801DD35C` (`0x801DDB74..0x801DDCF4`) is the menu with the two rows NEW
GAME / CONTINUE.

- **Rows:** two (`andi 0x1` at `0x801DDC00`). Down `0x4000` +1 / Up `0x1000` -1, cue `0x21`.
- **Confirm:** mask `0x844`, cue `0x20`. Row 0 -> mode `0x16`; row 1 -> mode `0x18`, and stores
  `state[+0x200] = 1`.
- **Countdown to the demo:** `0x5DC`. It starts again whenever a button is held (`_DAT_8007B850`
  not zero) and is lowered by scratchpad `0x1F800393`. While it is below `0x11`, input is ignored.
  When it runs out, the menu writes `_DAT_8007BA78 = 0` and mode `0x1A`.
- **Entry:** a cold boot reaches `0x10` through `0x11`
  ([above](#a-cold-boot-always-shows-title-sub-mode-0x10)).

Port: the executable half of `legaia_engine_title::title_overlay`, called by `engine-title::title`
in both players.

### `FUN_801E5A08`, the per-slot equip applier

*Status:* resolved; one routine, which nothing refers to. Evidence: `disassembly` + bytes.

"`FUN_801D71F0`" and its "shared armament placer `0x801E5AE8`" are one routine of 324 bytes,
`FUN_801E5A08`, and nothing on the disc calls it.

- `ghidra/scripts/funcs/overlay_0897_801d71f0.txt` (and the `_801d7210` one beside it) prints
  addresses that are `0xE818` too low: the bytes are PROT 0897 file `+0x171F0`, true address
  `0x801E5A08`.
- The code for each of the four classes ends with `j 0x801E5AE8` / `j 0x801E5AEC`. These are jumps
  inside the function. Their targets are printed correctly, while the addresses of the function
  itself are printed too low. `0x801E5AE8` is the part of the routine at `+0xE0` that stores the
  item.
- Class -> equipment byte: 0 -> 0, 1 -> 1, 2 -> the weapon index (`_DAT_8007B42C`, `2/3/2`), 3 ->
  4 (an `addiu v1,zero,4` in the delay slot at `0x801E5AB0`). The class is bits `0x60` of byte
  `+7` in the equipment table (`0x801E5A80..0x801E5A8C`). With a slot argument of 4 or more the
  class is not used, and the item is stored at `slot + 1` (`0x801E5A4C..0x801E5A50`,
  `0x801E5AE4`).
- No `jal`, data word or `addiu` in any image forms `0x801E5A08`. The game confirms an equipment
  change in the candidate branch of `FUN_801D9C14`.

Port: `legaia_engine_dev_menu::dev_equip_commit::commit_equip`.

### The dead Return view mode

*Status:* resolved; it cannot be reached, because the grid has 15 cells. Evidence: `disassembly` +
bytes.

Mode `4` of `FUN_801E3F74` ("Return", `0x801CF384`) exists, but no input leads to it.

- The function returns `4` only for cell `0xF` (`li v0,0xf` / `bne` at `0x801E3F74..0x801E3F84`).
- Its only caller computes the cell as `col + row*5` (`0x801E06D0..0x801E06E0`).
- The code that moves the cursor **wraps** at the edges and does not stop there, but the range is
  the same: `col < 0` becomes `4` and `col >= 5` becomes `0` (`0x801E0170..0x801E019C`), `row < 0`
  becomes `2` and `row >= 3` becomes `0` (`0x801E01A4..0x801E01CC`). The largest cell is `14`.
- The start value `_DAT_8007B7CC` has three references on the disc, all in PROT 0899. Its only
  writer (`0x801DED2C`) stores the same `col + row*5`.
