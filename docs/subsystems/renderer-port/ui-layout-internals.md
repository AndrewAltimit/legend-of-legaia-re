# Port renderer: UI layout internals

Part of [the port's wgpu renderer](../renderer-port.md): how the [layout presets](ui-layout-presets.md) find a screen's windows and follow them while they move.

A preset only has to place a screen that is not moving. Most of this page is about the
frames in between: windows slide, cross each other and are cut at the stage's edge, and
the stage's edge is no longer the picture's. The design rests on three rules:

- a draw is identified by the window or piece its builder made it for, and not by its
  position;
- a screen is measured at rest, so its size and place are the same on every frame of a slide;
- clipping and overlap are worked out after the placement, where the windows really are.

## Joining draws into elements

The draws of one family are its texts and chrome sprites in one call. They join into one element where their rects overlap over half of the smaller quad. The readout and the message windows also join where rects share an edge, because their empty windows have no glyph over their pieces. A quad that covers most of the stage joins nothing and stays.

A window's 9-slice and its glyphs therefore move as one, and the abutting roster panels
(`7`, `109`, `211`, each 102 wide) stay three. In the battle HUD, window borders that
cross by a row stay apart, and so do the panels that sink under the bar rising through
them. A looser rule joined those panels into one element for the crossing, through a
label that overlapped the bar's plate by a quarter.

## Windows as elements

The windows of the pause menu and the shops abut exactly (the visible gap is their borders' transparent margin), so joining their draws would weld a whole screen. `apply_windows` takes the elements from the host instead:

| Screen | Window list |
|---|---|
| Pause menu | The open windows off the menu window table (`MenuRects::pause_windows_closing`, the walker's live list), each at its live origin and its descriptor home |
| Gold shop | Its slide set (`shop::gold_shop_windows`) |
| Casino prize counter | `shop::prize_windows`: the plaque and the coin box on the left, the list on the right, the purchase confirm modal |
| Coin counter, floor picker, code lock | `submode_panel_elements`: modal, about the frame's centre, because they stand over the field and not in a column |

- A draw belongs to the smallest window holding all of it, else to the smallest holding its centre.
- Windows that overlap at home move as one, such as the Equip page's list under its main window.
- Draws in no listed window join among themselves, and a cursor-sized one moves with the
  nearest window.
- Rules claim a window by its home rect, so a sliding window keeps its rule.

**Modal windows.** A `WindowRole::Modal` window is placed about the frame's centre and
the columns under it do not move. It is never joined with the windows its rect overlaps.
The pause menu's are the Door of Light and Incense confirms and the spell-level and
art-learned notices (`pause_menu::is_modal_window`). In the shops it is the Point Card
toast that a buy raises over both columns. No rect tells a modal window's draws from the
fill tiles of the window under it, so the composition names them
(`PauseMenuDraws::modal`, `Measure::modals`), and the text under it is cut where the
layout puts the window (`occlude_placed`).

**Reserved windows.** The Door of Wind's list closes the Items tab. The layout still measures the screen with that tab (`WindowRole::Reserved`), so the screen keeps its scale.

**Cursors outside their window.** A cursor that a window's renderer draws past its frame belongs to that window wherever its bob takes it (`WindowElement::reach`). The Status pager's triangles stand beside "Condition" (`FUN_801D30A4`: kinds 2 / 3 at `WX-0x10` / `WX+0x3A`) and bob two pixels further out on the cursor primitive's table. The reach counts whole in its window's content, so the column keeps both triangles on screen at every step without moving with the bob.

## Two screens at once

A screen change runs two screens together. The windows the press closes slide out to
their off-stage parking positions while the new screen's windows slide in. The code
calls the leaving windows the carry (`PauseScreenCarry`).

- **Placed apart.** Each window has a role (`WindowRole`). The leaving screen is placed
  as the composition it was while it was up, and the open screen as its own, so neither
  moves the other where they overlap. The carry names its draws
  (`PauseScreenCarry::carried`, the head of each list).
- **Parked windows.** On the frame a press requests a screen, the walker's list has
  every window that any screen's program creates at its parking position. Those are
  `Parked`, and part of the screen only where something is drawn in them. Otherwise
  their homes, joined, would make the menu look like one stage-sized composition.
- **Owners.** Both screens' draws reach the clip and the layout with their window named (`PauseScreenCarry::owners`, `Measure::owners`).
- **Which window a leaving draw belongs to.** Where two closing windows' frames overlap at rest, a draw inside both belongs to the window of the draw before it. Each window's chrome and text are emitted as one run that starts at its top left, inside that window alone.

## Measuring a screen

The size of a screen is what its windows draw, with each draw counted where its window rests and only as far as its window's frame. The composition is then the same from a window's first slide frame to its last, and a hand that bobs past a list's edge moves nothing.

The hosts clip the pause menu to the stage before placing it, because a parked window must not show in the margins. They hand the layout the lists before the clip as well (`apply_windows_measured`), so the measure does not see the clip.

**Rest boxes.** A rule with a rest box (`LayoutRule::keep`) keeps that box inside the frame instead of what it draws:

- The battle HUD's rules carry theirs: the panels at row 164, the centre's windows between the plaque row and the panels' foot. The HUD's chips, panels and windows slide in and out in pieces, some already inside the stage while still moving.
- The save rule keeps the whole slot-open screen from its first frame. A slot opened on
  a card is about 210 stage rows high, which at an eighth larger overruns a 720- or
  960-line surface, so there it keeps the stage's scale. The save group is placed by
  joining its draws and not by window, and that path honours `fit_height` too.

**Other rules.** Without a rest box the nudge measures only the part of the rule's content inside the stage: its rows always, and its columns too for the joined families (battle, field readout, message windows), whose builders lay out inside the stage at rest. What lies past the stage's edge is in mid-slide, such as a roster panel dropping out at a round's turn or a command chip coming in from the side. It slides through the placement as it slides through the stage. The pause menu and the shops keep their columns, since a widened list window stands past the stage at rest.

**Vertical moves.** The menu's rules move vertically as one, so a tab never separates
from the window under it.

**Held edges.** An edge that a snap or a nudge holds to a frame line is that axis's reference line. Every draw of the rule maps by its offset from that edge, so the edge lands on the line's pixel exactly, and borders and glyphs keep their pixel distances from it while the content under the hold moves.

## Clipping and overlap

The layout moves each window to its place in the wide frame, so the stage's edge, and the place where two windows overlap on the stage, are no longer where the frame shows them. Where the layout places the menu by window, both follow the windows:

1. The hosts keep a window's draws whole while any of it is on the stage, and drop them once it is wholly off (`pause_menu::clip_to_stage_by_window`). A draw in no window still trims to the stage. The pause menu's stage clip (`clip_to_stage_with`) lets a [widened list](ui-layout-presets.md#wider-list-windows) through to the layout.
2. The screen carry leaves the overlap to after the layout (`PauseScreenCarry::set_defer_occlusion`).
3. Each text draw is cut under every lower-id window where both were placed, and only as far as the covering window draws (`pause_menu::occlude_placed`).
4. Sprites are stacked and not cut: the carry's sprite draws are reordered so that the higher ids draw first and the lowest last, on top.

Each placed window's frame is read off the box its draws span before and after the layout, to the surface pixel. The original layout, and a frame with no room to rearrange, keep the stage clip and the stage-space cut.

**Shops.** The shops clip by window too where the layout places them (`ScreenInputs::clip_by_window`). Their windows cross in one column as a screen changes, one sliding out and one in, each stretched by its own distance. Every draw stays whole and names its window (`Measure::owners`), and `shop_screen::ShopStacking::place` puts the lower id on top where the windows were placed.

**Save screen.** The Save screen coming in is under the menu's windows sliding out. Its
sprites draw before the menu's chrome. The hosts draw its texts after every sprite, so
they are cut where those windows were placed (each given
`pause_menu::UNDER_EVERY_WINDOW`). While the menu slides out, the new screen's own
sprites and texts, which follow the carried ones, are placed by the save rule, so its
tab, bar and pills are already at their final positions.

## Naming the pieces of the battle HUD

The HUD builder names every piece to the layout by the draws it made for it: the trail's
tabs, the plaques, the bar, the roster panels (`name_pieces`), the command chips
(`battle_command_ui::chip_glides`) and the arts entry's direction chips. When they were
identified by position, two pieces that crossed in a slide took each other's caps.

- **Message banner.** Its fill columns, border runs and glyphs abut and do not overlap,
  so joined from the draws it fell into runs and two rules took its halves to the
  frame's two sides. The builder names it as one piece
  (`battle_hud_chrome::message_banner_glide`, a glide whose start and end are both the
  banner's own place, so its slide from above the stage is kept).
- **Sparring prompts and Koru's strip** are sized to their text, so they go by the row they stand on and not by their width (`Glide::spanning`). A prompt on the top row takes the `prompt` rule, and one at the foot scales with the centre.

## Glides between rules

Some tabs glide from one rule's region into another's: the `Begin` (or `Run`) tab from the round prompt up to the breadcrumb trail, or a chosen command's chip or item name from the ring or the item window onto the trail. Placed by one rule and then the other, such a tab would jump sideways where it crossed.

The builder names each glide (`BattleHudDraws::glides`, a `ui_layout::Glide`: where the tab is drawn, where the glide raised it, where it lands). `battle_screens::battle_sprite_layer` hands them to both hosts. `apply_glides` places the draws by the starting rule, shifted toward the landing rule's place by how far along the glide is, so the tab moves one way from one rule's place to the other's.

A glide may list its own draws (`Glide::members`), which are placed with it whatever crosses them. A piece that only slides in place is held to its rule the same way (`Glide::held`): the active-member bar, which drops out under the roster panels rising in, and the item, magic and arts lists, which the command chips cross.

## Slides past the stage's sides

Retail parks what it slides in from the side just past the 320-pixel stage, and in a
widened picture those positions are inside the picture:

| Piece | Parked at |
|---|---|
| Command chips, attack-mode prompt, the arts entry's direction chips, target name, AP plate | `x = 328` and beyond |
| Exit twins of `Begin` and `Reselect`, the commit log, the item, magic and arts lists, the Yes / No box | `x = 336` |
| Menu and shop windows | their left and right parks |

A piece on such a slide has a `ui_layout::SideSlide`: its columns at rest, its current
offset from them, and how far away its off-stage position is. `place` stretches the
slide evenly, from nothing at rest to as much as puts the piece past the picture's edge
when it is at the stage's. The slide takes the same number of passes at one speed and
ends where it did, and a piece wholly off the stage is off the picture on the same pass.

- The slide is measured through the rule that places the piece, so it holds under every preset and a modder's layout file.
- Each chip has a slide of its own. A commit-log row's plates share one.
- Where the window runs on past the view (an aspect narrower than the window), the part of a piece past the picture is cut, so nothing shows in the bars.
- The hit counter draws with the battle's effects and no rule places it, so `battle_value_readout` widens its slide itself (`SideSlide::widened_dx`).
- The save screen's pieces start further out by the same room (`SaveSelectOverlayView::side`).
- The coin counter, the floor picker and the code lock each hand the layout their slide, so a window that parks past the stage's side comes in from past the picture's edge.

**Minigame title banners.** Fishing's `HIT!`, `CATCH!` and line-break banners, the
dance's `READY...` pair and the Baka Fighter's round banner also slide in from the
sides. Retail starts them with their centre on the stage's edge or just past it, so part
of the art is in view on the first pass. `ui_layout::banner_slide_x` keeps that: the
same part shows at the picture's edge on the same pass, and the way to the final
position is stretched evenly. It is a `SideSlide` over the banner's centre column, so
past the edge the banner continues at retail's rate. The minigames draw outside the
layout's rules, so each builder takes the room past the stage's side (`side_room`),
which is `0` at 4:3 and under *Original*. The Muscle Dome's `ROUND` banner fades in
place and does not slide.

## Case notes

What each rule above prevents, as it was seen on screen.

| Seen | Without the rule |
|---|---|
| A window trimmed at the stage edge showed the missing part as a cutout inside the frame | Clip by window |
| A leaving window cut where another covered it on the stage showed a hole where that window no longer was | Overlap after the layout |
| A black strip on a 720-line surface: a cut keeps one part of the draw it splits (the lists are placed in place), and a window sliding over a corner of a fill tile split it | Sprites stacked and not cut |
| A window sliding in from under the stage's edge grew its screen frame by frame, and a screen too tall for the larger scale took it until the window had nearly landed | Measuring before the clip |
| The Equip page's main window (from below) and item list (from the right): the main window's pieces over the list rode in with the list and left a hole | Named owners |
| The right half of a list with a second column, which stands past the stage's right edge over the windows parked for the next screen, dropped with them on the press frame | Named owners |
| The Equip page's main window: its right part rode the list off to the right and the rest was cut under itself, in every layout | A leaving draw belongs to the window of the draw before it |
| The Load tab's word showed over the root list crossing it on a 720-line surface | `UNDER_EVERY_WINDOW` |
| The shop's party window, sliding out to the left, was a strip cut off inside the frame | `clip_by_window` |
| The Point Card toast in two halves, one riding each column | A modal window |
| The coin counter came in from the 4:3 edge, and the floor picker's list stepped sideways part way up as its second box came into view and joined it | Listed windows |
| The Status page's main window, kept centred, stood apart from the left column by the whole extra width at 21:9 | It is the right column's |
| The Status pager's right triangle crossed onto the main window's frame at its farthest step and moved with that column for four vsyncs | `WindowElement::reach` |
| The Save screen jumped when the card's grid and slot panel came in, taking the larger scale while it was short; its tab, bar and pills jumped as the menu's slide ended | The save rule's rest box, and the save rule for its own draws |
| A command chip rising from the bottom-right corner moved the whole centre composition a dozen stage pixels up and back at every step through the menus | The battle rules' rest boxes |
| The active-member bar came apart into three and followed the panels to the sides; a chip's halves and a list's rows traded places | `Glide::held`, `Glide::members` |
| The whole rule shook by a pixel for as long as a slide ran, on the half-pixel scales | The held edge as the reference line |
| A sparring prompt covered the item window's page count, which stands two rows under the prompt's foot, when both were scaled | `prompted-items` |
| The overworld labels left the points they name, and every compass letter left its plate | `layout_leaves` |
