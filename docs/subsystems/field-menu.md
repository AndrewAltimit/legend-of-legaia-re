<a id="field-menu---windows--status-panel-renderer"></a>

# Pause menu

The pause menu is the screen the menu button (Triangle; the port adds Start) opens in the field: Items,
Magic, Equip, Status, Options, Load and Save. Retail builds every one of its
screens out of one pool of 52 bordered **windows**, each described by a
16-byte record that gives the window's rectangle and names the routine that
draws its contents. This page documents that window system, every pause
screen's layout and input flow, and where each piece lives in the Rust port.

All of it is code and data in the **menu overlay** (PROT 0899, link base
`0x801CE818`, game mode `0x17`) - the same image that hosts the shop, the
save screen and the casino prize counter - plus a handful of shared drawing
routines resident in `SCUS_942.54`. The port runs the whole menu on both
hosts (native window and browser play page) from one session and one set of
draw builders; the remaining differences from retail are listed under
[Engine port](#engine-port).

## At a glance

| Thing | Where |
|---|---|
| Window descriptor table | VA `0x801E4738`, 52 records x `0x10` bytes (PROT 0899 file `0x15F20`); parser `legaia_game_tables::menu_windows` |
| Window creator / per-frame walker | SCUS `FUN_800326AC` / `FUN_80031D00` |
| Window-script runner | `FUN_801D6628` (programs in [`window-script.md`](../formats/window-script.md), VM in [`actor-vm.md`](actor-vm.md)) |
| Master menu tick + sub-screen table | `FUN_801DC6B4`, pointer table `0x801E4F40` (ids `0x00..=0x20`), selector `DAT_801E46A4` |
| List paging kernel / row builder | SCUS `FUN_80032A44` / `FUN_80030628` |
| Status / party panel renderer | `FUN_801D33D8` (window 28) |
| Live party records | `0x80084708 + n*0x414` ([`save-record.md`](../formats/save-record.md)) |
| Port: session | `engine-menus` (`field_menu`, `pause_screens`, `equip_session`, `spell_menu`, `menu_list_rows`), driven by `engine-session::BootSession` |
| Port: drawing | `engine-ui` (`pause_menu`, `menu::*`, `menu::window_painters`, `menu::window_dispatch`) |

`engine-world-views::pause_screens` holds only the functions that read a `World`;
the screen models are `engine-menus::pause_screens`. Dumps cited as `overlay_menu_<addr>.txt` live in
`ghidra/scripts/funcs/`.

A content renderer draws the contents only; the frame is drawn by the caller.
It receives the live window struct in `a0` and places everything relative to
the content origin `WX = *(i16*)(a0+0xa)`, `WY = *(i16*)(a0+0xc)`;
`a0+0xe` / `a0+0x10` are the content width / height. Offsets on this page are
relative to `(WX, WY)` unless stated.

### Screen navigation

Each screen is one or more **sub-screens**: tick functions indexed out of the
table at `0x801E4F40` by the selector `DAT_801E46A4`. The pause-menu part of
that id space (the shop and save ids are on [`shop.md`](shop.md) and
[`save-screen.md`](save-screen.md#sub-screen-function-pointer-table)):

```mermaid
stateDiagram-v2
    state "0x01 root picker" as Root
    state "0x05 Items command" as ItemsCmd
    state "0x06 Use list" as UseList
    state "0x07 Throw Out list" as Throw
    state "0x09 all-party apply" as ApplyAll
    state "0x0A single-target apply" as ApplyOne
    state "0x0B / 0x0C / 0x0D Door of Light, Door of Wind, Incense" as Special
    state "0x0E Magic caster" as Caster
    state "0x0F spell list" as Spells
    state "0x10 group cast" as CastAll
    state "0x11 target cast" as CastOne
    state "0x12 Equip character" as EqChar
    state "0x13 slot browse" as EqSlots
    state "0x14 candidate list" as EqCand
    state "0x15 Status" as Status
    state "0x17 Options" as Options
    state "0x18 Load / 0x19 Save" as Card

    [*] --> Root: menu button
    Root --> ItemsCmd: Items
    Root --> Caster: Magic
    Root --> EqChar: Equip
    Root --> Status: Status
    Root --> Options: Options
    Root --> Card: Load, Save
    Root --> [*]: cancel
    ItemsCmd --> UseList: Use
    ItemsCmd --> Throw: Throw Out
    ItemsCmd --> ItemsCmd: Arrange
    UseList --> ApplyAll: effect flag 0x20
    UseList --> ApplyOne: default
    UseList --> Special: effect class 0x80..0x82
    ApplyAll --> UseList
    ApplyOne --> UseList
    Special --> UseList
    Special --> [*]: warp or escape
    Caster --> Spells
    Spells --> CastAll: spell +2 bit 0x20
    Spells --> CastOne: otherwise
    CastAll --> Spells
    CastOne --> Spells
    EqChar --> EqSlots
    EqSlots --> EqCand: slot row
    EqCand --> EqSlots
```

Every sub-screen returns to its parent on cancel; the root picker's routes are
`[5, 0x0E, 0x12, 0x15, 0x17, 0x18, 0x19]` in row order (see the
[root command picker](save-screen.md#root-command-picker-fun_801d6b20)).

<a id="how-a-window-gets-on-screen"></a>

### Creating a window

```mermaid
flowchart LR
    S["sub-screen tick"] -->|"script: 01 id"| R["FUN_801D6628<br/>script runner"]
    R -->|"0x801E4738 + id*0x10"| C["FUN_800326AC<br/>create window"]
    C --> L["live window<br/>0x5C struct"]
    L -->|"renderer VA set"| P["content renderer<br/>menu overlay"]
    L -->|"renderer VA 0"| K["FUN_80032A44 list kernel<br/>rows from FUN_80030628"]
```

The per-frame walker `FUN_80031D00` draws each live window's frame and then
calls its renderer or runs the list kernel.

## Contents

- Window system: [descriptor table](#window-descriptor-table) · [live structs](#live-window-structs) · [renderer dispatch](field-menu/windows.md#which-painter-draws-a-descriptor-renderer_va-dispatch) · [which screen opens a window](field-menu/windows.md#which-screen-opens-a-window) · [ported painters](field-menu/windows.md#ported-painters)
- Drawing: [primitives + CLUT staging](#draw-primitives--clut-staging) · [health-tier ink](field-menu/windows.md#health-tier-ink-fun_800349ec--fun_80035ea8)
- [Top-level pause menu](#top-level-pause-menu)
- Status: [tab banner](#tab-banner) · [satellites](#status-satellite-windows) · [main panel](#status-main-panel-fun_801d33d8) · [status page](field-menu/pause-and-status.md#status-page-submenu-0-or-5) · [magic](field-menu/pause-and-status.md#magic-list-submenu-2) · [moves](field-menu/pause-and-status.md#moves-list-submenu-3) · [skills](field-menu/pause-and-status.md#skills-page-submenu-1)
- Lists: [sub-screen state machines](#submenu-state-machines) · [slide input lock](field-menu/submenus.md#the-window-slide-input-lock) · [kind-4 kernel](field-menu/submenus.md#the-kind-4-list-kernel-scus-fun_80032a44) · [Use-list build](field-menu/submenus.md#use-list-row-build-content-id-3-fun_80030628)
- [Items screen](#items-screen) · [Magic screen](#magic-screen) · [Equip screen](#equip-screen) · [stat-compare panels](#equip-stat-compare-panels-windows-25-and-41) · [Options screen](#options-screen)
- [Prize-exchange windows](#prize-exchange-ticket-counter-windows) · [windows 34 and 46](#two-more-descriptor-table-renderers-windows-34-and-46)
- [Name columns](#name-columns-and-translated-text) · [dialog reading box](#dialog-reading-box-fun_801d84d0) · [inn stay](#inn-stay-there-is-no-inn-screen)
- [Battle-panel siblings](#battle-readout-tint-law-the-panels-sibling) · [overlay identity](#overlay-identity--va-aliasing) · [engine port](#engine-port)

## Window descriptor table

- [Field menu: the window system](field-menu/windows.md#window-descriptor-table) - the descriptor table, the live window structs, painter dispatch, which screen opens a window, and the draw primitives and ink CLUTs.

## Live window structs

See [Field menu: the window system](field-menu/windows.md#live-window-structs).

## Draw primitives + CLUT staging

See [Field menu: the window system](field-menu/windows.md#draw-primitives--clut-staging).

## Top-level pause menu

- [Field menu: the pause menu and the Status screen](field-menu/pause-and-status.md#top-level-pause-menu) - the top-level pause menu, the tab banner, the status satellites and the status main panel.

## Tab banner

See [Field menu: the pause menu and the Status screen](field-menu/pause-and-status.md#tab-banner).

## Status satellite windows

See [Field menu: the pause menu and the Status screen](field-menu/pause-and-status.md#status-satellite-windows).

## Status main panel (`FUN_801D33D8`)

See [Field menu: the pause menu and the Status screen](field-menu/pause-and-status.md#status-main-panel-fun_801d33d8).

## Submenu state machines

- [Field menu: sub-screen state machines and the list kernel](field-menu/submenus.md) - the sub-screen state machines, the slide input lock, confirm cues, the kind-4 list kernel and the Use-list build.

## Items screen

- [Field menu: the Items screen](field-menu/items.md) - the Items screen, its Use / Throw Out / Arrange flows and the apply screens.

## Magic screen

- [Field menu: the Magic screen](field-menu/magic.md) - the Magic screen, its target flows and menu-cast spell leveling.

## Equip screen

- [Field menu: the Equip screen](field-menu/equip.md#equip-screen) - the Equip screen, its candidate lists, Best Equipment, the applier and the stat-compare panels.

## Equip stat-compare panels (windows 25 and 41)

See [Field menu: the Equip screen](field-menu/equip.md#equip-stat-compare-panels-windows-25-and-41).

## Options screen

- [Field menu: Options, prize exchange and the remaining windows](field-menu/other-windows.md#options-screen) - the Options screen, the prize-exchange windows, windows 34 and 46, name columns, the reading box, the inn stay and the battle tint law.

## Prize-exchange (ticket-counter) windows

See [Field menu: Options, prize exchange and the remaining windows](field-menu/other-windows.md#prize-exchange-ticket-counter-windows).

<a id="two-more-descriptor-table-renderers-windows-34-and-46"></a>

## Windows 34 and 46

See [Field menu: Options, prize exchange and the remaining windows](field-menu/other-windows.md#two-more-descriptor-table-renderers-windows-34-and-46).

## Name columns and translated text

See [Field menu: Options, prize exchange and the remaining windows](field-menu/other-windows.md#name-columns-and-translated-text).

## Dialog reading box (FUN_801D84D0)

See [Field menu: Options, prize exchange and the remaining windows](field-menu/other-windows.md#dialog-reading-box-fun_801d84d0).

<a id="inn-stay-there-is-no-inn-screen"></a>

## Inn stay

See [Field menu: Options, prize exchange and the remaining windows](field-menu/other-windows.md#inn-stay-there-is-no-inn-screen).

<a id="battle-readout-tint-law-the-panels-sibling"></a>

## Battle readout tint

See [Field menu: Options, prize exchange and the remaining windows](field-menu/other-windows.md#battle-readout-tint-law-the-panels-sibling).

<a id="overlay-identity--va-aliasing"></a>

## Overlay identity and address aliasing

Every menu function here is a body in PROT 0899 (base `0x801CE818`), code
`0x801CF5D0..0x801E435C`; the data segment above carries the equip tables
(`0x801E43E8+`), the options tables (`0x801E4404+`), the prize table
(`0x801E4518`) and the window descriptor table (`0x801E4738`). Its dumps carry
the `overlay_menu_` prefix. Confirm a citation with the classifier
(`scripts/ghidra-analysis/classify-worklist.py --explain <VA>`): the
`image=menu` line is the arbiter, and it also catches interior addresses
(`0x801CF754` decodes inside `FUN_801CF650`).

A VA in `0x801Cxxxx..0x801Fxxxx` does **not** identify a menu function by
itself. The slot is shared at different times by the field (0897), battle
(0898), cutscene and minigame overlays, all based at `0x801CE818`:
`0x801CF650` is the equip aggregator here and a "Give" string in the field
overlay; `0x801D84C0` is a menu body here and a battle-action body in 0898.

<a id="the-0896-dump-band-yields-no-menu-function"></a>
`overlay_0896_*` dumps are never menu code. PROT 0896 is `bat_back_dat`;
its file over-reads the field overlay's bytes from `+0x9000`, so a dump above
`0x801CE818` is field-overlay code, and below it the call targets are
untrustworthy ([`call-target-integrity.md`](../tooling/call-target-integrity.md),
[`dump-corpus-integrity.md`](../tooling/dump-corpus-integrity.md)). Every
worklist row from that band falls in one of these buckets (vocabulary of
[worklist classification](../tooling/worklist-classification.md)):

| Bucket | Addresses |
|---|---|
| Cross-program print collision - phantom prints of field entries `FUN_801D01B0` / `FUN_801D25EC` (`+0x5818`) against `base=0x801C5818` prints of 0896's own content ([`overlay-va-aliases.md`](../reference/overlay-va-aliases.md#prot-0896-two-programs-one-law-each)) | `0x801CA998`, `0x801CCDD4`; `0x801CA850`, `0x801CCBB0`, `0x801C7F38`, `0x801C802C` |
| Prologue-less tail fragment | `0x801D34A4`, `0x801D95A8`, `0x801DCF24`, `0x801DD690`, `0x801DE268` |
| Interior of a resident SCUS function | `0x80016E4C` / `0x80016EB8` (in `0x80016B6C`), `0x800379A8` (in `0x8003774C`, [`motion-vm.md`](motion-vm.md)), `0x8003CD68` (in `0x8003CD00`) |
| Duplicate reprint of a menu body at a shifted VA (cite the right-hand one) | `0x801CC6AC` = `0x801D1EC4`, `0x801CD520` = `0x801D2D38`, `0x801CD6A4` = `0x801D2EBC`, `0x801CD998` = `0x801D31B0`, `0x801EC204` = `0x801F1A1C`, `0x8020E504` = `0x801EED1C` (the Super-Art queue builder) |
| Shared tail (no `jr ra`; mid-routine entry) | `0x801D31D8`, `0x801DABB4`, `0x801DAC78`, `0x801DB6CC`, `0x801DBA78`, `0x801E6548`, `0x801F03C0`, `0x801F20DC` |
| Phantom stub / undecodable | stubs `0x801D0338`, `0x801DB2FC`, `0x801DB4E8`, `0x801DD094`; data decoded as loads `0x801EE5B0`; no disassembly `0x801D56D4`, `0x801DA1F8` |
| Self-entry body below `0x801CE818` (printed VA unattested) | `0x801C5C90`, `0x801C5F40`, `0x801C6A34`, `0x801C7760`, `0x801C8400`, `0x801CA850`, `0x801CB244`, `0x801CB4A8`, `0x801CCBB0`, `0x801C0D1C`, `0x801C2720` (`0x801C0D1C` calls the non-enterable interior `0x8002CDD0`) |
| Self-entry body at / above `0x801CE818` - field or battle code ([`field-locomotion.md`](field-locomotion.md), [`battle-action.md`](battle-action.md)) | `0x801D4A3C` (dialog pager context `0x801C6EA4`), `0x801E7448` / `0x801E8B10` (field SMs), `0x801F69A0` (battle actor `+0x1DD`), `0x802097BC` |

## Engine port

The pause menu is fully playable on both hosts: all seven root rows, every
sub-flow above, the scripted save-point and pre-battle entries, and the shop
and prize counter that share the window pool. The table is parsed from the
user's disc at boot (`legaia_game_tables::menu_windows`, with `MENU_WINDOW_FALLBACK`
as a pinned mirror when no disc table is available) and each section above
names its session and draw builders.

All draw builders live in **`legaia-engine-ui`**, the wgpu-free leaf.
The browser play page links the crate directly, so it builds the same menus
without linking wgpu.
Screens are placed on the shared 320x240 stage via
`engine-ui::scale_stage_text_draws`. Labels, gauges, pictograms, cursors and
element icons are UI-icon sprites whose source rects are the `0x800732a4`
records, staged into the menu atlas (`engine-menus::save_menu_atlas`).

Text labels the menu overlay draws out of its string pool come off the user's
disc: `legaia_game_tables::menu_pool::MenuPoolLabels` reads them by VA, and
`menu_windows::parse` carries them on the `MenuWindowTable` both hosts already
parse, so `MenuRects::label` / `PauseMenuCtx::label` answer wherever the table
is present and the engine's names stand in only without it. Covered: the root
rows and the five tab titles (`0x801CE9D0..`), the Items commands, the Point
Card line, Best Equipment, MP Used, Condition, `ATR:`, Experience / Next Level,
the stat cells (status page and window 25), the Exchange tab, and the Options
rows and values. Each keeps its `@` lead, so the title-tab painter adds the
lead pad only to a stand-in (`window_painters::pool_lead_pad`). Disc-gated
oracle:
`pause_learned_content_ladder::the_root_rows_tab_and_item_commands_are_the_overlay_pool_strings`.

Where the port differs from retail:

| Area | Difference |
|---|---|
| AP gauge fill | linear per-row interpolation; retail's sub-pixel truncation unpinned |
| `FUN_801E4140` | `guarded_box_rect` has no caller on either host (nothing produces an out-of-range `y`); waived in `scripts/ci/ui-host-drift-waivers.toml` |

### Tactical Arts chain editor (engine extension)

The chain editor (`engine-ui::tactical_arts_editor_draws_for`, backed by
`engine-battle::tactical_arts_editor::ChainEditor`) has no retail counterpart:
composing a named command chain outside battle is an opt-in engine extension.
Its entry is Triangle on the **Status** screen
(`field_menu_dispatch::try_open_arts_editor`), which swaps the status
sub-session for an editor on the shown character. Retail's status panel reads
Left / Right / L1 / R1 / Circle / Start only, so the extension takes no retail
input and adds no eighth root row. Both hosts project the editor through
`field_menu_dispatch::arts_editor_view`; saving folds the edit into
`World::chain_library` / `store_chain_library`, so the next battle's Arts rows
reflect it.
While an expansion pack is active, the browse view also lists the expansion
pack arts the character knows, read-only, under the saved chains (name,
commands, AP: `World::expansion_known_arts_lines`).

### Expansion-pack Journal (engine extension)

While an expansion pack is active, **Select** on the root list opens the
pack's Journal; the root list draws `SELECT: Journal` under the money box to
say so. Retail's root picker reads no Select, and with no pack the arm is
absent, so the retail menu is unchanged. The root is suspended on the row
under the hand (`FieldMenuSession::suspend_at_cursor`) and resumes there.

| Piece | Owner |
|---|---|
| Content: quests (active first, then completed) with objectives, progress and rewards; challenges with best scores; the card collection (owned, new, boosters); the pack maps the party has entered | `legaia_engine_expansion::journal::journal_view`, read through `World::expansion_journal` |
| Cursor: six pages - Quests, Challenges, Cards, Travel, Items, Arts (Left / Right or L1 / R1) - rows (Up / Down), Cross, Circle | `journal::JournalSession` |
| Open and fold | `field_menu_dispatch::journal_on_select` + `open_journal`; `FieldMenuSubsession::Journal`; `apply_journal_outcome` from `finish_subsession` |
| Draw | `engine-screens::pause_screens::journal_draws` over `engine-ui::journal_draws_for`, in the generic sub-window frame |

The three hosts that step the root list (the native window, the headless
`BootSession`, the browser play page) call the same two dispatcher steps
before `tick_root_list`, and draw through `field_menu_sub_draws`, so the
Journal is one screen on both play hosts.

Only the selected row expands: its description (two lines), each objective
with `progress/target` (green once done), and the reward. A Cross on the **Cards** page (a pack with trading cards; the root hint reads
`SELECT: Journal / Cards`) closes the menu and opens the card menu - binder,
boosters, sell, deck (`World::open_card_menu`) - on the first free field
tick after it. A Cross on a
**Challenges** row arms that challenge for its next battle
(`World::expansion_arm_challenge`; a refusal comes back as a toast). A Cross
on a **Travel** row closes the menu and asks the scene host for the map
(`World::request_expansion_travel`), which enters it on its next tick. The
page lists the maps the party has entered on this save: the quest runtime
raises the pack flag `@visited:<map>` (`journal::visited_flag`) on the first
entry, by any route, and the save's expansion block carries it with the other
pack flags. A map with a retail-scene entrance whose gate holds now is listed
before its first visit too (`journal::journal_view_with`), so a party that
qualifies reaches it from the pause menu on every path into the game - a New
Game, a loaded save, a launcher start - and a player cannot skip an
entrance's gate through it. The *Unlock
all Travel maps* cheat (`WorldToggles::travel_all_maps`) lists every map - the
way onto a map whose entrance is out of reach
([`expansion-pack-maps.md`](../formats/expansion-pack-maps.md#entrances)). The **Items** page lists the pack
items the party holds and wears; a Cross closes the menu and opens the pack
item screen (its Gear tab for a worn item) on the first free field tick, where
consumables are used and gear is worn with a stat compare
([`expansion-pack-items.md`](../formats/expansion-pack-items.md#the-item-screen)).

<a id="cursor-auto-repeat"></a>

## Cursor repeat

The window kernel reads a cursor word of its own, not the plain edge word: `FUN_80035C24` (inlined at the top of `FUN_80031D00`) folds a chord held unchanged back in after `0x14` vsyncs and then every `3`, the chord being the D-pad and the four shoulder buttons (`0xF00F`), or the D-pad alone in battle (`gp+0x854` the chord, `gp+0x864` the count, `gp+0x86C` the word). A list opening zeroes the chord (`FUN_80030628`), so a direction held across its opening waits the whole delay. The kind-4 list kernel `FUN_80032A44` and the shop's quantity steppers read this word. Port: `retail_pad::MenuRepeat`, folded in where the pause menu, the shop session and the battle spell and item lists take their edges.

The repeat counts on the pad pump, and retail pumps every frame whatever owns it. In the port a field tick pumps through `World::set_pad`; a tick a screen holds (the pause menu, a shop, the naming prompt, a host's title) is pumped by the tick claim from the held word the host hands it (`TickClaims::held`, `InputState::pump_held`), with the count started over on the tick the pause menu opens and the tick it spawns, and on the tick a shop or the prize counter opens (`MenuRuntime::open_field_overlay_requests`).

Nothing else starts the count over. The window steps its closed menu runtime every field tick where the page skips the step, so a reset there would hold a battle item list's held direction still on one host only.

The play hosts hold the pause menu themselves and take its edge word through `BootSession::pause_menu_edge`, the fold the session's own menu step makes. Three host-parity scenarios hold a direction on the naming grid, a shop's stock list and the pause root at 30, 60 and 120 Hz.
