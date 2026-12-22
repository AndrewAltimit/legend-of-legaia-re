# Port renderer: UI layout presets

Part of [the port's wgpu renderer](../renderer-port.md): the data-driven presets that place the HUD, windows and menus.

`OptionsState::ui_layout` (`--ui-layout`, the *UI layout* row on the
launcher, the `F12` panel and the play page) picks where the HUD, the
message windows, the pause menu and the shops sit in a widened frame: **Original** (retail's layout in the
4:3 column), **Wide** (anchored to the frame's edges at the stage's scale)
or **Wide Large** (anchored and an eighth larger, the default). The layer is
`legaia_engine_ui::ui_layout`; it moves finished draw lists and changes no
builder, so every retail pen stays where it was traced and Original is the
builders' output untouched.

**Rules, not branches.** A preset is a `LayoutSpec`: per surface family
(`UiGroup`: the battle HUD, the field party readout, the message windows,
the pause menu, the shops) an ordered list of `LayoutRule`s. A rule claims the elements
whose centre lies in its stage region (optionally only those at least a
given size) and places them by an anchor (the stage's left / centre / right
edge and top / middle / bottom row), a pull toward the frame's edge as a
fraction of the extra width, an offset and a scale about the anchor. Anchors
are the stage's rather than the region's, so rules that share one keep their
elements' relative placement exactly. The spec is
serde data, so a layout can be written outside the code.

**Elements.** The draws of one family - texts and chrome sprites in one call -
join into elements where their rects overlap over half of the smaller
quad (the battle HUD, so window borders that cross by a row stay apart, and
so do the panels sinking under the bar that rises through them, which a
label overlapping the bar's plate by a quarter once chained into one
element for the crossing) or
also where they share an edge (the readout and the message windows, whose
empty windows have no glyph over their pieces). So a window's 9-slice and its glyphs move
as one, and the abutting roster panels (`7`, `109`, `211`, each 102 wide)
stay three. A quad covering most of the stage joins nothing and stays.

**Windows as elements.** The pause menu's and the shops' windows abut
exactly (their borders' transparent margin makes the visible gap), so joining
their draws welds a whole screen. `apply_windows` takes the elements from the
host instead: the pause menu's open windows off the menu window table
(`MenuRects::pause_windows_closing`, the walker's live list, each at its live
origin and its descriptor home) and the gold shop's slide set
(`shop::gold_shop_windows`). A draw belongs to the smallest window holding
all of it, else the smallest holding its centre; windows that overlap at
home move as one (the Equip page's list under its main window); draws in no
listed window join among themselves, and a cursor-sized one rides with the
nearest window. Rules claim a window by its home rect, so a sliding window
keeps its rule.

A screen change runs two screens at once: the windows the press closes slide
out to their parks (the carry, `PauseScreenCarry`) while the new screen's
slide in. Each window carries its role (`WindowRole`): the leaving screen is
placed as its own composition, as it stood while it was up, and the open
screen as its own, so neither moves the other where their windows overlap;
the carry names its draws (`PauseScreenCarry::carried`, the head of each
list), which the windows' rects alone cannot tell apart there. On the frame a
press requests a screen the walker's list stands every window any screen's
program creates on its park; those are `Parked`, part of the screen only
where something is drawn in them, or their homes, joined, would take the
menu for one stage-sized composition.

What a screen's rules keep inside the frame is what its windows draw, each
draw counted where its window rests and only as far as its window's frame:
the composition is the same from a window's first slide frame to its last,
and a hand bobbing past a list's edge moves nothing. The hosts clip the
pause menu to the stage before placing it (a parked window must not show in
the margins), so they hand the layout the lists before the clip as well
(`apply_windows_measured`): measured clipped, a window sliding in from under
the stage's edge grew its screen frame by frame, and a screen too tall for
the larger scale at rest took it until the window had nearly landed.

Where the layout places the menu by window, the clip and the overlap order
follow the windows, not the stage. The layout moves each window to its place
in the wide frame, so the stage's edge and where two windows overlap on the
stage are no longer where the frame shows them: trimmed at the stage, a
window coming in from its park showed the trimmed part as a cutout inside the
frame, and cut where a window of the other screen covered it on the stage, a
leaving window showed a hole where that window no longer was. So the hosts
keep a window's draws whole while any of it is on the stage and drop them
once it is wholly off (`pause_menu::clip_to_stage_by_window`; a draw in no
window still trims to the stage), and the screen carry leaves the overlap to
after the layout (`PauseScreenCarry::set_defer_occlusion`), which cuts each
text draw under every lower-id window where both were placed and only as far
as the covering window draws (`pause_menu::occlude_placed`). Sprites are not
cut but stacked: the carry's sprite draws are reordered so the higher ids
draw first and the lowest last, on top. A cut keeps only one part of the draw
it splits (the lists are placed in place), and on a 720-line surface the
window sliding in over a corner of a fill tile split it, leaving a black
strip where nothing covered it. Each placed window's frame is read off the
box its draws span before and after the layout, to the surface pixel. The
original layout, and a frame with no room to rearrange, keep the stage clip
and the stage-space cut.

Both screens' draws reach the clip and the layout with their window named
(`PauseScreenCarry::owners`, `Measure::owners`). Rects cannot tell whose a
draw is where windows cross as they slide in from two sides (the Equip page's
main window from below, its item list from the right: the main window's pieces
over the list rode in with the list and left a hole behind them), or where a
list widened by a second column stands past the stage's right edge, on top of
the windows parked there for the next screen (its right half was dropped with
them on the press frame).

The carry gives each draw of the leaving screen to the window it rides out
with. Where two closing windows' frames overlap at rest (the Equip page's
main window over the lower span of the item list), a draw inside both is the
window's the draw before it was: each window's chrome and text are emitted as
one run starting at its top-left, inside that window alone. Taken for the
last window holding its corner, the main window's right part rode the list
off to the right and the rest of the main window was cut under itself, in
every layout.

The Save screen coming in stands under the menu's windows sliding out: its
sprites draw before the menu's chrome, and its texts, which the hosts draw
after every sprite, are cut where those windows were placed (each given
`pause_menu::UNDER_EVERY_WINDOW`), so the Load tab's word no longer shows
over the root list crossing it on a 720-line surface.

The shops clip by window too where the layout places them
(`ScreenInputs::clip_by_window`): trimmed at the stage, the party window
sliding out to the left showed as a strip cut off inside the frame. The
Point Card toast that a buy commit raises over both columns is a
`WindowRole::Modal` window: its own element, never joined with the windows
its rect overlaps, and a draw inside it its own. Left off the shop's window
list, the toast's pieces inside the party window rode the left column and
the rest the right, the toast in two halves.

The casino's prize counter is laid out by window as the gold shop is
(`shop::prize_windows`): the plaque and the coin box on the left, the list on
the right, the purchase confirm modal. The coin counter, the floor picker and
the code lock stand over the field rather than in a column, so their windows
are modal, about the frame's centre (`submode_panel_elements`). Each hands the
layout its slide, so a window that parks past the stage's side comes in from
past the picture's edge. With no windows listed, the counter came in from the
4:3 edge, and the picker's list stepped sideways part way up as its second box
came into view and the two joined.

The pause menu's windows over a screen are modal too
(`pause_menu::is_modal_window`): the Door of Light and Incense confirms and
the spell-level and art-learned notices. A modal window stands about the
frame's centre and the columns under it hold still. No rect tells its draws
from the fill tiles of the window under it, so the composition names them
(`PauseMenuDraws::modal`, `Measure::modals`), and the text under it is cut
where the layout puts the window (`occlude_placed`). The Door of Wind's list
closes the Items tab; the layout still measures the screen with it
(`WindowRole::Reserved`), so the screen keeps its scale.

A cursor a window's renderer draws past the window's frame belongs to that
window wherever its bob takes it (`WindowElement::reach`). The Status pager's
triangles stand beside "Condition" (`FUN_801D30A4`: kinds 2 / 3 at `WX-0x10`
/ `WX+0x3A`) and bob two pixels further out on the cursor primitive's table;
at the right triangle's farthest step its centre crossed onto the main
window's frame, and the layout moved it with the main window's column for
those four vsyncs. The reach also counts whole in its window's content, so
the column keeps both triangles on screen at every step without moving with
the bob.

**The shipped presets.** In battle the outer roster panels take the frame's
sides, the breadcrumb trail and the acting member's plaque take the top left
and the target plaque the top right; everything else - the middle panel, the
active-member bar and its AP plate, the command ring and round prompt, the
item and magic windows over the panels, the intro names - scales about the
stage centre as one composition (layout rule names: `prompt`, `banner`, `top-left`,
`top-right`, `panel-left`, `panel-right`, `centre`), so the item window's description box still
sits on the panels (its gradient is 1-pixel rows in 32-pixel tiles, pieces
that only one shared anchor keeps together). The message banner across
the top row (a Seru absorbed, a magic level up: `0x59`, `0x65`) is held
whole about the stage's top centre by the `banner` rule. Its fill columns,
border runs and glyphs abut rather than overlap, so joined from the draws
it fell apart into runs and the top row's two rules took its halves to the
frame's two sides; the HUD builder names it as one piece instead
(`battle_hud_chrome::message_banner_glide`, a glide whose two seats are the
banner's own, so its slide from above the stage rides along). Every other
piece of the HUD is named to the layout the same way, by the draws its
builder made for it: the trail's tabs, the plaques, the bar, the roster
panels (`name_pieces`), the command chips (`battle_command_ui::chip_glides`)
and the arts entry's direction chips. Named by where they stand, two pieces
that crossed in a slide took each other's caps. The sparring tutorial's
prompts and Koru's strip are sized to their text, so they go by the row they
stand on rather than by their width (`Glide::spanning`): a prompt on the top
row takes the `prompt` rule, against the frame's top left margin where the
trail stands, and one at the foot scales with the centre. The outer panels grow from the
middle row too, level with the middle one. The field readout's plates spread like the roster panels.
Message windows (the dialogue reading box, choice windows, notices, the
post-battle report) stay centred and grow from the nearer edge: down from the
top in the top half, up from the bottom in the bottom half, so a box and its
choice window keep their spacing, and then snap to a 6-pixel margin from
that edge, clearing the middle of the picture. The pause menu and the shops
part their two columns (the command list, tabs and small panels left; the
lists, the party column and the status page right) toward the frame's edges
by 0.45 of the extra width; a window spanning most of the stage (a frame
at least 250 stage pixels wide: the Equip page's main window, the options
list) keeps the centre. The Status page's main window (234) is the right
column's: kept centred, it stood apart from the left column by the whole
extra width on 21:9. Under Wide Large they
are drawn an eighth larger and parted fully to the edges, so the larger
columns clear each other - but only where the surface is tall enough for the
whole screen at that scale inside the safe margin: such a group
(`fit_height`) drops its scale whole, and takes its unscaled pull, otherwise.
The battle HUD, the menu, the shops and the save screen drop it as well on a
picture the whole stage does not fit the width of at that scale
(`fit_width`): an upright window or phone, where the scaled columns stood
over each other.
The test counts a full page's height (`MENU_SCREEN_ROWS`) whatever is open, so
the shorter root list never stands at a larger scale than the pages it opens:
at 1080 lines every menu screen is an eighth larger, at 720 and 1440 none is.
Its rules also move vertically as one, so a tab never parts from the window
under it. The pause menu's Save and Load screen is its own group (`save`):
the save select's slot pills, hand, block grid and slot panel point at each
other across the stage, so it is not parted; Wide leaves it, and Wide Large
scales it whole about the stage centre where it fits. The save group is
placed by joining its draws, not by window, and the joined path honours
`fit_height` too: a slot opened on a card stands about 210 stage rows high,
which at an eighth larger overruns a 720- or 960-line surface, so there it
keeps the stage's scale. The rule keeps that whole slot-open screen as its
rest box (`LayoutRule::keep`) from the first frame: measured as drawn, the
screen took the larger scale while short and dropped it, a jump of the
whole screen, the frame the card's grid and the slot panel came in. While
the menu's windows slide out as the screen comes in, its own sprites and
texts (the new screen's, after the carried ones) are still placed by the
save rule, so its tab, bar and pills stand where they settle; placed by the
menu's columns for those frames they jumped as the slide ended. The title's
Continue screen is the same composition under the same rule; the title art
behind it keeps the stage. The arts chain editor,
one large window, keeps the centre and takes the menu's scale where it fits.

**Checking a placement.** `ui_layout::audit` compares a frame's draws before
and after the layout, index for index. Quads the builders drew edge to edge
must still share the edge, the glyphs of a line must keep their spacing, a
glyph must stand on the plate it stood on, windows that stood apart must not
overlap, and what was on the stage must be in the picture. No rule in it names
a window. `crates/engine-shell/tests/window_integrity_disc.rs` plays the
sparring tutorial with every refused choice, full battles with sealed arms and
no MP, the pause menu, the shops, the minigames and the field's windows on
random presses, and runs the check on every new screen under both presets at
thirteen surface sizes from 21:9 to upright, and on every sliding frame at
one of them. It also looks for seams, a gap under a stage pixel between pieces
drawn edge to edge.

**Wider list windows.** Where the frame has room, the Items and Magic list
windows (ids 15 and 18) grow a column: `MenuRects::with_list_columns`
widens the descriptor rect by one list content width (`LIST_COLUMN_STRIDE`,
132) a column, and each column draws one of the list kernel's 12-row pages,
so a page shows 24 rows (`items_screen_model_paged`,
`magic_screen_model_paged`). The kernel's navigation is unchanged: Up and
Down wrap within a column, which is a kernel page, and Left and Right step a
column. A host asks `MenuRects::fitting_list_columns` how many columns fit:
both screens, with the list grown, laid out by the menu's rules
(`ui_layout::windows_fit`), must stay inside the safe margin with no two
windows overlapping. That gives a second column on 21:9; a 16:9 or 16:10
frame has no room for one beside the left column, so the lists stay retail's
there, and Original never widens. The widened list reaches past the stage,
so the pause menu's stage clip (`clip_to_stage_with`) lets it through to the
layout.

**Scale steps.** A rule's scale resolves to surface pixels per stage pixel
(`step_scale`): a whole number where one lies within 4 % of the asked scale,
so glyphs stay pixel-crisp (an eighth larger is exactly 7 at stage scale 6
and 9 at 8), else the nearest half (4.5 at stage scale 4, the 1080-line
class; 3.5 at 3, the 720-line one), a tie going back to the stage's (stage
scale 2 keeps 2). Wide Large is an eighth, not a quarter: a quarter larger
ran the larger windows into each other and, on a 720-line screen, against
the frame's edge.

**The safe margin.** Each rule's elements are nudged back inside the frame
if the scale or the pull pushed them past it, to `SAFE_MARGIN` (4 stage
pixels) in from every edge, where an overscanning television or a rounded
phone corner cannot cut them. A rule with a rest box (`LayoutRule::keep`)
keeps that box inside the frame instead of what it draws: the battle HUD's
rules carry theirs (the panels at row 164, the centre's windows between the
plaque row and the panels' foot), because its chips, panels and item and
magic windows slide in and out in pieces, some of them already inside the
stage while still moving - a command chip rising from the bottom-right
corner as a battle menu opens moved the whole centre composition a dozen
stage pixels up and back at every step through the menus. Otherwise the
nudge measures only the part of a rule's
content inside the stage: its rows always, and its columns too for the
joined families (battle, field readout, message windows), whose builders lay
out inside the stage at rest. What lies past the stage's edge is mid-slide (a
roster panel dropping out at a round's turn, a command chip coming in from
the side), so it slides through the placement as it slides through the
stage, rather than holding at the frame's edge and pushing the rest of its
rule along. The pause menu and the shops keep their columns, since a widened
list window stands past the stage at rest.

**Glides between rules.** A tab that glides from one rule's region into
another's - the `Begin` (or `Run`) tab walking from the round prompt up to
the breadcrumb trail, a chosen command's chip or item name flying from the
ring or the item window onto the trail - would be placed by one rule and then
the other, jumping sideways where it crossed. The battle HUD builder names
each such glide (`BattleHudDraws::glides`, a `ui_layout::Glide`: where the
tab is drawn, where the glide raised it, where it lands;
`battle_screens::battle_sprite_layer` hands them to both hosts), and
`apply_glides` places its draws by the starting rule shifted toward the
landing rule's place by how far along the glide it is: it leaves where the
ring's rule draws it, lands where the trail's does, and moves one way
between.

A glide may list its own draws (`Glide::members`): they are placed with it
whatever crosses them, and a piece that only slides in place is held to its
rule the same way (`Glide::held`). The active-member bar is, because it drops
out under the roster panels rising in, and so are the item, magic and arts
lists, which the command chips cross. Found by where they lie, the bar came
apart into three and followed the panels to the sides, and a chip's halves
and a list's rows traded places for the slide.

**Slides past the stage's sides.** Retail parks what it slides in from the
side just past the 320-pixel stage: the command chips, the attack-mode
prompt, the arts entry's direction chips, the target name and the AP plate at
`x = 328` and beyond, the exit twins of `Begin` and `Reselect`, the commit
log, the item, magic and arts lists, the Yes / No box at `x = 336`, and the
menu and shop windows on their left and right parks. In a widened picture
those seats are inside the picture. A piece on such a slide carries a
`ui_layout::SideSlide` (its columns at rest, where it stands off them, how
far its other seat is), and `place` adds the same rule for all of them: from
nothing at rest to, at the stage's edge, as much as puts the piece past the
picture's. The stretch is even, so a slide runs the same passes at one speed
and lands where it did, and a piece wholly off the stage is off the picture on
the same pass. It is measured through the rule that places the piece, so it
holds under every preset and a modder's layout file. Each chip has a slide of
its own; a commit-log row's plates share one. Where the window runs on past
the view (an aspect narrower than the window), the part of a piece past the
picture is cut, so nothing shows in the bars.

The shop's windows cross in one column as a screen changes, one sliding out
and one in, each stretched by its own distance, so the shop leaves its
overlap to after the layout as the pause menu does: every draw stays whole,
names its window (`Measure::owners`), and `shop_screen::ShopStacking::place`
puts the lower id on top where the windows were placed.

The hit counter draws with the battle's effects and no rule places it, so
`battle_value_readout` widens its slide itself (`SideSlide::widened_dx`). The
save screen's pieces start further out by the same room
(`SaveSelectOverlayView::side`).

**Minigame title banners.** Fishing's `HIT!`, `CATCH!` and line-break banners,
the dance's `READY...` pair and the Baka Fighter's round banner also slide in
from the sides, but retail starts them with their centre on the stage's edge or
just past it, so part of the art is in view on the first pass.
`ui_layout::banner_slide_x` keeps that: the same part shows at the picture's
edge, on the same pass, and the way to the landing seat is stretched evenly. It
is a `SideSlide` over the banner's centre column, so past the edge the banner
runs on at retail's rate. The minigames draw outside the layout's rules, so
each builder takes the room past the stage's side (`side_room`), which is `0` at
4:3 and under *Original*. The Muscle Dome's `ROUND` banner fades in place and
does not slide.

The magic window is one composition with its `Lv` / `MP` tabs (the
`spell-window` rule): it takes the larger scale where the rows above the stage
have room for the tabs, and the stage's on a 720-line frame (`LayoutRule::fit`).
The item window is placed the same way while a sparring prompt is up
(`prompted-items`), since its page count stands two rows under the prompt's
foot: scaled, the two grew into each other and the prompt covered the count.
The arts list fills the rows between the breadcrumb trail and the command
bar, so it keeps the stage's scale at every size (`arts-list`).

An edge a snap or a nudge holds to a frame line is each axis's reference
line: every draw of the rule maps by its offset from that edge, so the edge
lands on the line's pixel exactly and the rule's borders and glyphs keep
their pixel distances from it while the content under the hold moves.
Mapped from the anchor, the anchor's rounding and each draw's own rounding
put the held edge a pixel either side of the line as the content moved, and
on the half-pixel scales the whole rule shook by a pixel for as long as a
slide ran.

`tests/side_slides.rs` in `engine-ui` walks every slide past the stage's sides
pass by pass, from 16:10 to 32:9, under both presets and a layout file;
`battle_side_slides_disc` in `engine-session` plays a whole command round and
asserts that no piece off the stage stands in the picture on any frame.
`tests/ui_layout_fit.rs` in `engine-ui` lays
the battle HUD, the field readout, the dialogue box, every pause screen and
the gold shop out at 16:9, 21:9 and 16:10 from 720 to 2160 lines and asserts
that every window stays inside the margin and no two windows apart in the
retail layout overlap. The frame is the 3D view's current width, the pillarbox ease
included on the window (the page takes the 4:3 column while its bars hold); on a frame less than 16 stage pixels wider than 4:3
(a 4:3 view, a window just wider) every preset is the original.

**What it leaves alone.** World-anchored overlays - the damage numerals,
the passive badges over the player, the value readout's font fallback - keep
their projected place. So do the overworld map display's place labels and
compass letters, though they ride the field message layer beside the message
windows: each label is a box on its place's projected point and each letter
stands on a plate the screen-primitive pass draws, so while the display is up
the hosts leave that layer as drawn (`field_messages::layout_leaves`). Placed
by the dialogue rules, the labels left the points they name and every letter
left its plate. The title screen and its Continue save select, the
minigames and the F12 panel stay in the stage. Message windows keep retail's
width under every preset: no retail text surface wraps, so every line break
in a dialogue is authored (a `0x7C` or a new `0x1F` line,
[dialog-font](../../formats/dialog-font.md#line-width-and-wrapping)), and the
pager reveals and pages by those rows. A wider box would show the same rows
beside empty space; using the width means re-breaking the authored text,
rejoining rows across `0x7C` while keeping the name and item substitutions,
the ink codes and the typewriter's per-row cap, which the layer does not
do.

A title card is left as drawn too. It is the dialog pager's box on a seat and in
a frame style its script names (op `0x4F`, `DialogBoxRegister::is_caption`), text
composed on the picture: placed as a message window, the opening's card went from
mid-screen to the frame's top edge.

**Layout files.** A `LayoutFile` (`ui_layout.toml`) gives a modder the
rules: under `[wide]` and `[wide_large]`, any group it names
(`battle`, `field_hud`, `dialogue`, `menu`, `shop`, `save`, each with `join`,
`fit_height`, `fit_width` and its `[[...rules]]`) replaces that group's shipped rules,
and a group it leaves out keeps them. An unknown preset or group is refused
(`LayoutFile` and `SpecPatch` deny unknown fields); an unknown key inside a
group or rule is read past, and `LayoutFile::ignored_keys` names it for the
load log and the pack validator (`ui_layout_keys`) as a warning. Original
has no entry. `--ui-layout-file FILE` and the page's `set_ui_layout_file`
install one for the session, and an active expansion pack's
`assets/ui_layout.toml` is laid over it (`sync_pack_layout`, keyed by the
pack, so a reload swaps it). The pack format is unchanged: the file rides the
pack's `assets/` like any modder file.

```toml
# The battle HUD down the left edge, a quarter larger, in Wide Large.
[wide_large.battle]
join = "overlap"
[[wide_large.battle.rules]]
name = "everything-left"
h = "left"
v = "middle"
scale = 1.25
```

**The pickers.** `preset_thumbnail` draws a schematic of each preset (a
dialogue window over the three roster panels on a 16:9 frame) by running the
preset's own rules on stand-in quads, so a picture cannot disagree with its
layout; the launcher's help box, the `F12` panel's help band and the play
page's row (`LegaiaRuntime::ui_layout_previews_json`) draw it.

**Where it is off.** `pin_retail` pins Original (the preset rides the
widescreen pin), and a scripted run draws Original unless `--ui-layout`
names one; an automated browser holds the page at Original unless its URL
names `?ui-layout=` (`set_ui_layout_session`, not persisted). The retail
comparison corpus runs PSX mode at 4:3, where every preset is the original.

**Where it is off.** `OptionsState::pin_retail` (`--retail`, the page's
No enhancements box) pins 4:3, and a scripted run (`--screenshot`, every
retail-compare, film and capture child) draws 4:3 unless `--aspect` names
one; an automated browser holds the page at 4:3 unless its URL names
`?aspect=`. The simulation never reads the view: the same pad script yields
the same world traces at 4:3 and 21:9.

**Cost.** One wider viewport: more fragments, and the widened culls draw the
geometry that falls in the margins. Per frame on the host, the rect and the
widening are a few float operations; the screen-primitive pass divides each
vertex's `x` once. The battle intro ticks up to 384 margin tiles beside the
retail grid's 256 and lands the two margin pages once; the fog pool steps
its margin sheets (at most 80) after its own walk.
