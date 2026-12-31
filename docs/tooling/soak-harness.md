# Soak / softlock harness

[`crates/engine-shell/tests/soak_harness.rs`](../../crates/engine-shell/tests/soak_harness.rs)
sends seeded random pad input to the headless engine in every playable scene and
every minigame, and reports crashes, softlocks and endless loops. The route ladders in
[`determinism-replay.md`](determinism-replay.md) follow a planned path. The soak
harness produces input that a player might give by accident: a confirm pressed during
a door fade, the pause menu opened on the frame a battle starts, or a direction held
into a picker.

Every finding is saved as a `j-replay-v1` pad script that reproduces it
deterministically, reduced to the input that matters.

## The driver

One run is `(scene, seed, frames)`. Each run opens a fresh
[`BootSession`](../../crates/engine-session/src/session.rs), seeds the retail
New Game party, mounts an empty two-port card rack, seeds the world RNG from the
run seed, and enters the scene live (`enter_scene_live`) with the random
encounter loop and player-driven battles armed. It then ticks `frames` frames.
The only input in each frame is `World::set_pad`.

Both play hosts (the native play window and the browser play page) do several
things every frame in addition to `BootSession::tick`. If the harness left them
out, it would report failures that a player never sees. It therefore does the
same work:

| host duty | what the harness does |
|---|---|
| session settings | sets what both hosts set on a bare `BootSession`: talk through the inline field-VM runner, the leading-edge wall footprint, solid NPCs, terrain follow and the NPC ambient walk (`environment::arm_host_play_defaults`) |
| presentation queues | drains the field-event, battle-event, hit, SFX, shout, XA, CLUT-stage and minigame-cue queues and routes battle effect spawns after every tick |
| FMV playback | skips the movie (`finish_cutscene`) and runs the shared post-play hand-off, as the headless `play` subcommand does |
| name entry | while the overlay is up, `BootSession::tick` gives the pad edge to the prompt and runs the field around it, as on both hosts |
| shop / prize counter | a shop or prize counter the tick staged opens in a `MenuRuntime`; while it is up the field gets a neutral pad (or does not run at all, for a session that suspends it), the session steps with the frame's button presses, and closing it lets the field script continue (`finish_field_shop` / `finish_prize_exchange`) - the play window's `tick_menu_runtime_session` |
| save screen | a Save pick writes `save_full` into an in-memory card and refreshes the grid's snapshot; a Load pick resumes that block's file through `resume_save` - the play window's `apply_save_commit`, with the card held in memory |
| party wipe | runs the return-to-title hold both hosts run (`take_party_wipe`, then `step_party_wipe_hold` to its resolve) and, when the run has written a save, resumes the latest one the way the title's Continue -> Load does; the title screen itself is not driven. A run with no save on its card ends at the wipe |

The L1 map display on a kingdom map runs inside the tick, so the harness has
nothing to do for it. It is a modal screen that the pad controls, so the
progress digest includes it (mode, cursor, overlay, panned camera, the fade-up
ramp) and it has its own location name.

Below, a script, screen or battle *parks* when it stops at one point and waits.
A park is normal if something ends it, and a softlock if nothing can.

A minigame run is a pseudo-scene `<venue>+mg<sub_id>`: the venue is entered,
then `World::request_minigame_warp` arms the same mode-24 door warp the
cabinet's op-`0x3E` makes, so the next tick loads the minigame overlay through
the retail path. The harness gives the party casino coins first, so that the
venue's coin check passes. This is the only thing it sets up without the pad.
The policy's random face buttons leave most minigames within a few hundred
frames (a cancel on a hub, a lost round), so every `MINIGAME_REVISIT_EVERY`
frames that the party stands free in the venue the run requests the warp again,
coins topped up for the door: a minigame run therefore spends most of its frames
in the minigame, and it tests entering again as well. The report counts the
frames ticked in each mode, which shows a mode that runs reach but leave at
once.

A round-trip run is a pseudo-scene `<scene>+rt`. Every `ROUND_TRIP_EVERY`
frames, on a frame a player could save on (free field roam: no menu, timeline,
dialogue, name entry, shop or FMV), it takes `save_full`, resumes that file
through `resume_save` as a Load does, and takes `save_full` again. The two saves
must be equal field for field, except for the system flags the scene's own
records write as the load lands (`man_census::landing_flag_writes`). The run also starts with one save on the card, so
the pause menu's Load row - open in every scene, where Save is per-scene - has a
file to resume, and random menu browsing can go through the whole load.

Any run label can end in `@<save>` (`town01+rt@PRO-14`). The run then loads that
save from the library card (`LEGAIA_SOAK_CARD`, default the playthrough card)
and plays the scene with its party, bag and story flags instead of the New Game
party's, so that late-game scenes are tested with a party and flags that could
have reached them. `LEGAIA_SOAK_SAVE=<save>` applies it to the whole scene set.
A value check that the loaded save already fails is not reported (the
playthrough card has a stack with a count of 255). A save on another library
card is named `@<card>:<save>` (`bubu2@playthrough-ladder-pro00-14.mcr:PRO-07`);
`LEGAIA_SOAK_SAVE` with a non-default `LEGAIA_SOAK_CARD` labels its runs that
way, so a replay written from such a run names its card. The run's seed does not
depend on the card.

An `@<save>` run still enters its scene by name, not through a door that the
save's story has opened. This can cause a finding that a player would never see,
so a finding that occurs only in such runs is an engine defect only if a real
door leads to it. Three cases are known. First, from `PRO-04` on, `map01`'s
entry script (`P1[0]`, behind system flag `0x3BA`) walls in Rim Elm's footprint
(tiles `95..97 x 24..27` and row 25 from 94 to 98, leaving `(96, 27)`); the
`town0b` and `town0c` exits land on `(96, 25)`, inside those walls, so
`town0c@PRO-04` leaves the party boxed in on the overworld. That Rim Elm is the
chapter-1 town: in this stretch of the story the party's Rim Elm is `town0d`,
which the main story reaches through `concend`, not the overworld. Second,
`korb3`'s default start position is walled on all four sides. The arrival
cutscene normally moves the party away from it, but the save's flags turn that
cutscene off. It is reported as a `softlock` or, when the policy keeps walking,
as `confined`. The third is `dream`: a save whose flags arm one of its vignettes
plays it, and the closing record then picks the scene to return to (`3F` to
`doman`, `bubu1`, `son`, ...) by a flag the sleep that leads there sets. Entered
by name no branch matches, the record ends on its `0x21`, and the party is left
hidden where the vignette put it (`dream+talk` from `PRO-02`, `PRO-07` and
`PRO-12`, each vignette on its own tile). It becomes an engine defect only if a
sleep that sets the flag still ends there. All three are listed in the harness's
`SAVE_ENTRY_ARTIFACTS`: when every hit of such a signature comes from an
`@<save>` run, the report names it on a "known entry artifact" line instead of
the findings table. `dream` is also listed in `HAND_OFF_ONLY_SCENES`: the story
never enters it by name, and its vignette trigger fires for the New Game party
too (the `0x35B..0x35E` flag tests fall through to the default record), so a
plain run that starts there ends on the same hidden party and counts as the
artifact as well.

`other7` is listed in `NEVER_RUN_FIELD_SCENES`: the block is an earlier revision
of `koin3`'s MAN ([`cdname.md`](../formats/cdname.md)), and the one retail path
that loads it, the dance minigame's init, takes its map, trigger sidecar and art
pack and never runs its MAN as a field
([`minigame-dance.md`](../subsystems/minigame-dance.md#the-staging-chain-in-the-init)).
Two of its records park forever, and they would do so in retail too. A `49 0B`
opens the Incense notice (handler slot `0x32`), whose close stores
`_DAT_8007B450 = 0` (`0x801F1F20`), so the op's next pass finds the park Idle
and opens the notice again. A `49 0E` is past the op's sub-op bound (`sltiu
v0,v0,0xe` at `0x801E098C`), and the Idle arm returns the same PC
(`0x801E0990`); a modal record's `49 48` parks the same way.

`opurud+rt` failed its save / load round trip on the party records (records 1
and 2 were zero at their first byte after the resume). This was an engine
defect, not an entry artifact. A field save copied actor slots 1 and 2 back into
the records, but in a field those slots belong to the scene, and `opurud`'s
scripts fill them from zeroed nodes. The save therefore zeroed both pools, and
the load filled the "unjoined" members from the New Game template.
`World::save_party` now copies the actors' values back only in a battle. The
replay is `fixed/opurud_field_save_zeroes_party_records`. It needs the library
card that the `@PRO-00` label names.

The soak makes the round trip only at places that a random walk reaches. A
separate test, `engine-session/tests/save_roundtrip_library.rs`, covers the
whole save library. It loads every Legaia save on the library cards through the
card code that both hosts use (`MountedCard::save_at`, then
`BootSession::resume_save`), checks it field for field against the block it came
from, plays on, and saves it through a blank card
(`card_write::write_save_into_card`), the LGSF codec and a second resume. Each
card's latest save repeats the round trip in several scenes. Both comparisons
leave out what the resume writes anew: the field VM's scratchpad word
(`ext.story_flags`), which no retail block contains, and the MAN loader's
first-scene flag (system flag `0x16`).

A shop run is a pseudo-scene `<scene>+shop`, one per scene whose MAN has a
priced gold shop. Every `SHOP_VISIT_EVERY` free field frames it hands one of the
scene's shops (`World::scene_shop_session`) to the menu runtime, as the
merchant's op `0x49` would. Random walking almost never reaches a merchant and
picks Buy, so without this run the buy / sell / quantity screens would not be
tested.

A talk run is a pseudo-scene `<scene>+talk`, one per field scene. Every
`TALK_VISIT_EVERY` free field frames it puts the player in front of the scene's
next action-button target, facing it, and presses the button on the frames that
follow. It takes the NPC anchors and the walk-touch placements with an
interaction first, then the solid interact-gated props that have a record (a
spring, a cupboard, a switch). The *seat* (the player's position) is a place
where the engine's own probe finds that target
(`World::field_interact_probe_slot`, then `World::field_interact_prop_anchor`).
It must also be reachable in normal play:

- on the authored walk-visible floor, in an open-floor component of at least
  48 sub-cells (a scene's interiors share its grid, so the component need not
  be the one the player stands in).
- where the locomotion's own wall and body probes let the player walk a whole
  tile away. `son`'s camp has a wall nook at (74..75, 68) blocked by two NPCs
  who never move, and a seat there was reported as `confined`.
- where that walk still gets out when every placement counts as solid.
  Placements outside the camera's view are normally not solid, and at first the
  camera still shows the place where the player stood before. The seat in
  `son`'s nook looked open to the north through slot 25, which was outside the
  old view. Once the camera followed the player, slot 25 blocked the only way
  out.
- where a walk could also come back in from a tile away. The body probes test
  points 64 ahead of the player, so a pocket can let the player out and never
  back in: `dolk`'s monk formation stands its rows 128 apart, and a seat in the
  gap between two of them left the player blocked on all four sides after one
  diagonal step.

The player faces an actor from 112 units if possible, else 96, else 64. A player
who walks straight at a standing NPC stops 104 units away (the body probe
reaches 64 ahead into a ±40 box). A walk therefore rarely reaches a seat at 64
units, where the probe point is on the anchor. From 112 units the probe point is
still well inside the action button's ±72. The player faces a prop from 128.

The press is recorded in the pad stream. The seat depends only on the frame and
the world, so a replay uses the same seats. Random walking reaches only a few of
a scene's conversations and almost none of its props, so it would rarely open a
conversation that cannot be left. Random encounters are off in a talk run,
because it tests the records and a New Game party loses a dungeon's first fight.

A Rage run is a pseudo-scene `<label>+rage`, the outermost suffix
(`jou+talk+rage@PRO-10`). Every frame it raises the Evil Medallion's Rage
passive (character record `+0xF8` bit `0x2000`) on every roster member, so in
every battle the game picks the actions of the whole party (the anim tick's Rage
arm *delegates* them,`+0x16E |= 0x380`,
[`battle-round-loop.md`](../subsystems/battle-round-loop.md)): The command ring
refuses every member, and the round must still open, accept `Begin` and play
out. The harness sets the bit again each frame, because an equipment change
rebuilds the ability bits from what is worn.

A run-rules run is a label ending in `+rules=<preset>` (before any `@<save>`):
the New Game slate starts under the port's run rules
([`run-rules.md`](../subsystems/run-rules.md)), staged as the New Game rules
screen stages them (`BootSession::stage_run_rules`). The presets are `easy`,
`hard`, `nightmare`, `rando` (every randomizer part, seeded from the run seed),
`ironman`, `hardcore`, `ngplus` (cycle 1; with an `@<save>`, progress is carried
over from that save, and the run does not start from it) and `bossrush`, which
starts through the rules screen's Start (`BootSession::start_run`). Every frame
the run does the same as `poll_run_rules` in both hosts. It enters and arms the
next Boss Rush stage when it is due. The Boss Rush intermission or result screen
gets the button presses instead of the field tick. Ironman's autosave and erase
use the soak card. Closing the Boss Rush result ends the run. The scene set has
each story preset in `town01`, `map01` and `keikoku`, and the Boss Rush from
`town01`.

### Front-end runs

Every other run enters its scene by name. Two labels enter through the boot
front end instead (`soak_harness/front_end.rs`), stepping the same
`engine-session::front_end::FrontEnd` both play hosts step:

- `title` cold-boots on the publisher logos, goes on to the title card through
  the mode seat, and picks New Game, which enters the opening
  (`BootSession::start_new_game`).
- `title+continue[@<save>]` mounts the library card in port 1, opens the title
  with Continue available, picks it, and moves through the retail save-select
  (the session's `ContinueScreen`, the screen both play hosts step) onto the
  named save's cell - the save number its filename's two digits spell, which is
  not its card block on a card written out of order
  ([`save-screen.md`](../subsystems/save-screen.md)) - then resumes it through
  `BootSession::resume_save`. With no `@<save>` it takes the card's first save.

The input in the front end is scripted from the run's own state and not chosen
by the policy, so a replay of the recorded pads ends in the same place as the
run. The library is `LEGAIA_SAVES_LIBRARY`, else the first `saves/library` found
walking up from the crate, so a worktree reads its main checkout's.

Two deterministic tests check each path from the boot to the field:
`front_end_new_game_reaches_free_roam` (title, New Game, the prologue, the
`town01` naming prompt confirmed through its retail Yes / No, the controls
handed back in `town01`) and `front_end_continue_lands_a_library_save` (the save
resumes in its own scene with its money, and keeps ticking). The native window's
own boot-UI arm is checked through its headless frame path in
`native_front_end.rs`, New Game and a Continue over a library card mounted in
port 2 (`HeadlessPlayWindow::open_boot_ui`'s card).

### Expansion runs

A label `xp:<target>[+nopack][+am][+rt][+seat=<id>|+seat=picker][+cards]`
soaks the expansion layer (`soak_harness/expansion_runs.rs`). The run
activates the soak pack - `packs/sample`, or the pack directory or
`.lxpack` that `LEGAIA_SOAK_PACK` names - through the hosts' one activation
path (`SceneHost::activate_expansion_pack`), then enters `<target>`: one of
the pack's maps (`BootSession::enter_expansion_map_live`, at its first
spawn) or a retail scene played with the pack active. The suffixes are
session switches applied before the first frame:

| Suffix | Switch |
|---|---|
| `+nopack` | no pack (the mode seat offers the built-in practice set) |
| `+am` | `WorldToggles::action_movement` on |
| `+rt` | the save / load round trip of a retail `+rt` run, the pack's save block in the save |
| `+seat=<id>` / `+seat=picker` | the mode seat on that instance, or on its picker |
| `+cards` | the card menu |

The policy adds two presses to an expansion run that a retail run never
draws, so a retail run's stream is unchanged: with action movement on, a
walk segment holds the jump button for six frames in every 37; with a pack
active, half the pause menu's Triangle presses are Select, which opens the
Journal on the root list. Under `SceneMode::Expansion` the progress digest
reads the mode seat's stage and its session's `state_hash`, and the card
screen.

The run set is derived from the pack: each map without a suffix, with `+am` and
with `+rt`; `town01+am` (the Rim Elm entrance); the seat on each of the pack's
mode instances and on each built-in one (`+nopack`); the picker; the card menu.
`soak_expansion` runs it on a fixed budget (one seed, 1800 frames) and fails on
any panic, tick error, hang or entry failure, and on any finding in a run that
uses a mode or the card screen, because these take all pad input.
`LEGAIA_SOAK_EXPANSION=1` makes it the long form: the `LEGAIA_SOAK_SEEDS` /
`LEGAIA_SOAK_FRAMES` budget (`LEGAIA_SOAK_SCENES` may list `xp:` labels instead
of the set), findings confirmed and written as replays, strict under
`LEGAIA_SOAK_STRICT=1`.

### Window runs

The runs above press pad buttons only. A window run
(`soak_harness/window_runs.rs`) drives the native play window's own frame code
without a window or a renderer (`HeadlessPlayWindow`), so its input is
everything a player at a keyboard has:

- keys held, released and tapped, bound or not, the function keys and `Ctrl`
  chords among them, and opposite directions held together
- a controller's pad word, which can change on every tick or have every button
  down
- the window losing and gaining focus, closing, `Escape`, and pictures drawn at
  any size
- rows of the Tools page, jumps from the scene list, a shop and a fight, at any
  moment

A run has two halves. The first sends this input without looking at the game.
Then everything is let go, and a player who does look takes the controller. They
must walk 48 units and open and close the pause menu, through whatever scene,
fight, menu or front-end screen the first half left. A run that cannot is a
finding, named after the screen and mode it stopped in. So is a panic, a line
the engine logs as an error, a value the `value` detector rejects, and a picture
that stays black for 600 ticks while the player is free to walk.

What this cannot see is what needs a renderer or a sound device: a GPU error, a
load that holds the game, a sound that never stops. The
[growth script](#long-sessions)'s `--keys` form covers the GPU.

A finding is saved as a *tape*, a text file with one line a frame (`2x1 +Up tool:5`
is two frames of one tick, the first pressing Up and picking the sixth row of
the Tools page). `LEGAIA_SOAK_TAPE` replays one. `soak_window_smoke` runs six
scenes on fixed seeds in every test run with a disc and accepts no finding.
Fixed findings are tests in `crates/engine-shell/tests/odd_input_disc.rs`.

### The scene set

The set has every CDNAME label that resolves to a playable scene (a kingdom
overworld, or a scene whose field MAN resolves), the decoded `0x3F` destinations
of those scenes, and the five minigame pseudo-scenes. It also has a `+rt`
round-trip version of every scene, a `+talk` version of every field scene, a
`+shop` version of every scene with a shop, the two front-end runs and the
run-rules runs. The scene list is derived from the disc.

## Policies

The input depends only on the seed and on the state of the session, so `(scene,
seed, frames)` is enough to repeat a run. What the policy presses depends on
what the game is currently showing:

| state | policy |
|---|---|
| field / overworld | segments of: held walks (one direction or a diagonal, sometimes with Cross taps), Cross/Circle mashing, a Start tap, idle, and chaos (random masks of every button but Start) |
| dialogue owns input, or a script holds the player | mostly Cross, some directions, some Circle. A cutscene timeline pages its own text boxes, and the ending's last record waits for a held confirm |
| a script polls the held pad | holds the face button that the script polls. Op `0x42` mode 1 reads the held word on one frame of its loop (`edlast`'s credits end on `4A 08 00 42 01 08`: wait eight frames, test a held Circle or Cross), and a tap would hit that frame only by luck |
| a picker is up | a random number of Down taps, then Cross. Pressing only confirm would choose only the first rows, and a conversation that ends on its last option would look like one that cannot be left. The policy waits until the box has stopped sliding (`picker_takes_input`), because a press during the slide does nothing and the choice would then be too close to the first row. It starts at a random row and aims at the next one each time the same picker comes back, so a quiz that asks again after a wrong answer (`cave01`'s Mist question) gets every answer. A planned choice is always completed, because a stray press in the middle would confirm the row that the taps had reached. This matters for `town01`'s panoramic map, which exits only on its fourth row |
| pause menu | random taps for a random budget, then Circle until it closes |
| battle | mostly a fighter (Begin, Attack, Auto, confirm the target, Cross any message box) that now and then takes Item, Magic, Spirit, a typed Command art or Run instead and completes that choice; otherwise random taps. The report lists the battle surfaces runs reached (command phases, item / spell pickers, arts entry), and for the Baka Fighter the cabinet states and ladder rungs. In the sparring tutorial it follows the lesson - Item, Spirit, then the `Up Down Up` drill in Command mode - because any other choice restarts the lesson each time, in retail as in the port |
| minigame / other | random face buttons and held directions, and rarely Start, which leaves the minigame |
| Baka Fighter cabinet | in the duel, Square / Circle / Cross strikes (the three attack bits) and only rarely Triangle, half of the in-duel menu edge `0x110`; in the pause menu `0xBF`, Continue four times in five, else Quit or How to Play; on every other cabinet screen mostly Cross. With the general minigame policy, Triangle opened the menu every few seconds and its Quit row ended the run, so no run got past rung 3 of the ladder |
| Boss Rush intermission | chooses a row ("Next battle" half the time), moves the cursor there with Down, then presses Cross. The result screen gets Cross. With the field policy, the confirm chose whatever row the walking had left the cursor on |

Every menu and text box reads `just_pressed`, so a press is a tap: the wanted
mask on one frame, and no button on the next.

## Detectors

| detector | fires when |
|---|---|
| `panic` | a tick (or scene entry, or the FMV hand-off) panics; the location and the first engine frames of the backtrace are kept |
| `tick_error` | `tick()` returns an error |
| `hang` | one tick runs past `LEGAIA_SOAK_HANG_SECS` of wall time; the watchdog writes `HANG.txt` and exits, since a hung tick cannot be interrupted |
| `softlock` | the progress digest is unchanged for a whole window while the pad took at least three distinct masks |
| `script_stall` | the modal timeline (or first helper context) stays at one PC for a whole window of field frames, even while something else moves. A record whose scripted walkers are still moving counts as progress (a `0xC7` walk, or the `B3 <id> 0A` wait on one: `bylon`'s Zopu walks some 2400 frames; a player walk the context armed, whichever op waits on it: `cave01`'s "Come with me!" `A3 F8` waits some 2000 frames on its `C7 F8` from a far seat), and so is a walk-on record under the re-poll bit (`2E 13`), re-run from its top every tick while the player, free to walk off, stands on its tile |
| `battle_loop` | three battles start from the same timeline PC |
| `menu_stuck` | the pause menu stays open although Circle is pressed to leave it |
| `battle_endless` | one battle lasts longer than `LEGAIA_SOAK_BATTLE_FRAMES`. Exceptions are a long fight (below) and a command prompt that got no input in the last quarter of the window, because it is waiting for the player |
| `control_starved` | for `LEGAIA_SOAK_STARVE_FRAMES` the player never gets control, the script reaches no PC that it has not already been at, and the window contains the confirm presses that would page through a conversation |
| `confined` | after the player gets control back, 900 frames with a direction held, using all four directions, do not move the player 48 units |
| `door_loop` | six scene changes inside 600 frames with no direction pressed between them |
| `dropped_to_title` | the world mode becomes `Title` without a game over |
| `unknown_scene` | a transition names a map id with no scene, or a label outside the scene set - including the run's own start label, which is refused at entry rather than entered as an empty field |
| `non_finite` | a camera float or the caption alpha is NaN or infinite |
| `value` | roster HP / MP over max, a live HP / MP maximum that differs from what the stat aggregator calculates from the base window, a level outside `1..=99`, battle HP over max, money out of range, a bag stack over 99, a count on a free slot, or two stacks of one id inside the active window |
| `unbounded_growth` | an engine queue grows past a cap |
| `effect_residue` | on the first field or world-map frame after a battle exit or a scene load, `World::battle_effect_residue` names a battle effect still live (the `efect.dat` pool, a move-FX / effect-script / summon scene-graph, the streak block, a cast-band request) - retail resets the whole actor pool at both points ([`effect-vm.md`](../subsystems/effect-vm.md#battle-effects-die-with-the-battle)) |
| `wipe_continue` | after a party wipe, the hold never resolves, leaves the world in Battle, or the Continue does not land in the saved scene or leaves the wipe raised. Effects of the wipe that are still live after the resume are reported by `effect_residue` on the next frame |
| `timeline_cap` | the engine's anti-hang frame cap ended a script context (`CutsceneState::capped`); retail has no such cap, so the record was cut short. Either a wait never ended, or a wait of the correct length is longer than the cap. The location is the context and its PC / opcode |
| `save_roundtrip` | in a `+rt` run, the save taken after a resume disagrees with the save it resumed; the location names the first differing field (`party[i]+offset`, `ext.money`, `ext_v2.field_position`, `ext_v2.previous_scene`, `ext_v2.expansion`, ...) |

The **progress digest** is a hash of everything that a player could see change:
mode and scene, the player's position and heading, every script context's PC,
the dialogue and menu state, shop and name-entry state, scripted NPC glides, the
battle command session and every actor's HP, the running minigame's session, the
Boss Rush intermission (cursor, last line) and result screen, money and bag
size. It includes a lot on purpose, so that a game that is still moving is not
reported as frozen. The cost is that some findings may be missed.

The **location** of a softlock says what the game is waiting on:
`pause-menu:<row>:<phase>`, `battle:command:<phase>`, `battle:state:<action
state>`, `timeline@pc:op`, `helper@pc:op`, `dialogue`, `shop`, `name-entry`,
`mode:<minigame>`, or `free-roam:immobile@tile(x,z)`. The pond names its
sub-screen (`mode:Fishing:<phase>`, `:hub-<screen>`, `:exchange`), so that a
reduction cannot replace a park on one screen with an idle shore that only waits
for a cast. The arena names its leg phase or, between legs, its contest state
(`mode:MuscleDome:leg-Select`, `:contest-Tally`), and its digest includes the
full state of the leg and the contest. When it included only whether they exist,
moving the cursor on the selection grid looked like a frozen screen. A battle
can also get stuck because the two HP-bar values can no longer become equal (`hp
!= hp_display` with a zero accumulator, see `BattleActor::set_hp_synced`), so
that the `0x51` bar-drain gate never opens. The location then ends in
`:hp-bar-absorbing`.

`script_stall` does not count frames spent in battle, the pause menu or a
minigame (they suspend the field VM by design), nor frames under a
player-owned modal (name entry, a shop).

A **long fight** is not reported as endless. A change in a battle actor's HP or
MP counts as progress, and a fight in which none changed for a whole window is
always endless. If one changed in the window's last quarter and the monsters
have more than `LEGAIA_SOAK_BATTLE_HP_POOL` HP left, the fight continues. Random
input takes about 200 HP a round off Cort's 50000, and without this rule every
such soak of `chitei2` was reported as a hang in whatever state the time ran
out. The end-of-action gate `0x5A` cannot be used as a sign of progress, because
in the middle of a round it passes inside one tick. When the monsters have less
HP than that, only the clock decides, because a fight that takes too long
because of wrong damage (a summon hitting for 1) still changes HP.

`control_starved` finds scripts that repeat in a loop. The softlock and
script-stall clocks restart whenever anything changes, so they never report a
conversation that keeps reopening its own question, or a cutscene that cycles
through its PCs. The clock of `control_starved` restarts on a free-roam frame,
on a scene change, and whenever the modal timeline, its dialog panel, the first
helper or the inline runner reaches a PC that it has not been at since the last
restart. A linear scene that is still playing, such as the ending's credits, is
therefore not reported. The window must contain confirm presses, also in its
last quarter, because a text box waits for its confirm without a time limit. If
only one option of a picker ends the conversation, the detector can fire simply
because the policy has not chosen it yet. When it reports a picker, check the
input first: it is a defect if *every* option returns to the picker, but not if
only the first one does.

`confined` is measured with the walk controller and not calculated from the
collision grid. The controller's leading-edge probes let a player stand on some
sub-cells that the grid marks as walled, and an actor can block a place that the
grid marks as open.

`door_loop` ignores a scene change made while a direction is held. A two-way
stair puts the player one tile from the door back, facing away from it (`kor4`
and `koin4`: each `0x3F` names the tile next to the other's pad), so a direction
held during the arrival leads straight back in.

## Findings, signatures and reports

A finding's **signature** is `detector|scene|location`. Findings are
deduplicated by signature and ranked: panics, hangs and tick errors first;
softlocks, battle loops, door loops, stuck menus, endless battles, drops to
title, unknown scenes and failed wipe continues next; free-roam immobility, script stalls, starved
control and confinement after; value, non-finite, queue-growth and save
round-trip checks last.

A soak writes `target/soak/<tag>/` (gitignored with `target/`):

- `report.md` - volume, mode coverage, and the ranked signature table;
- `findings.json` - the same rows, machine-readable;
- `replays/<slug>.replay.toml` - one `j-replay-v1` file per signature, named
  by the signature with every non-alphanumeric character turned to `_` (cut
  at 96 characters).

For each signature the first occurrence is **confirmed** (replayed from its
pads, truncated to the finding frame, and checked to fire again) and then
**reduced**: chunks of the pad stream are zeroed while the signature still
fires, a bounded delta-debugging pass (`LEGAIA_SOAK_MINIMIZE` attempts). While a
softlock is reduced, the detector also fires when no button is pressed at all
(the *neutral-pad control*, `min_distinct = 1`). This removes the presses that
were made only during the freeze. The replay records it in a `#
soak-min-distinct` header. For a `control_starved` finding, only the input
before the detector's window is reduced. If the window itself were reduced to
one option that loops, a normal conversation would trigger the detector too.

The neutral-pad control has one limit: with it, any screen that waits for a
press looks frozen. Suppose a softlock is on a *stale* screen, one that no press
can move. The reduction can then produce the same screen in its normal state,
waiting for a press. The signature is the same, and the replay still fires after
the stale screen is fixed. This happened with the records screen in `edlast`'s
credits: the reduction removed the press that reloads to the title, and the
first records screen waited under the same signature. Such a finding is reduced
with `LEGAIA_SOAK_REDUCE_LIVE=1`, or cut by hand to the input that leads to the
defect, and checked in two ways (below).

The replay format has no scene field, so the start scene and seed are in header
comments (`# soak-scene`, `# soak-seed`, `# soak-signature`) that TOML ignores.
A replay recorded with a non-default starve window names it too (`#
soak-starve-frames`) and is checked with it. The same is true for a non-default
endless-battle threshold (`# soak-battle-frames`). Every replay names the
session configuration it ran under (`# soak-arming = "host"` or `"bare"`, with a
`-retail` suffix for a run under the hosts' retail mode); A replay without the
tag was recorded before the harness applied the hosts' settings. It is replayed
bare, so that its input still leads to the same finding.

A run uses the same CD timing as the play hosts, which is a console's in field
and battle (`native::play_cd_timing`, which the `LEGAIA_FIELD_CD_TIMING` /
`LEGAIA_BATTLE_CD_TIMING` overrides reach), and its replay names it (`#
soak-cd-timing = "field=console,battle=console"`). A replay without the tag was
recorded on PCSX-Redux's, the engine's own default, and replays there. The
presses of a replay only fit the frames that they were recorded on. With another
CD response time, a frame with voice playback takes a different number of
vsyncs, the same presses fall on other frames, and the run no longer reaches the
finding. With a console's timing, eight of the fixed replays go wrong.
`cave01_come_with_me_player_walk` runs into a third fight that was not in its
recording. `retockin_monster_curse_folded_as_capture` wins its fight and stops
`4688` frames before the frame that it should check, with a `menu_stuck` that
its own run did not have. A fixed finding cannot be recorded again, because its
defect no longer reproduces, so a replay keeps the timing it was recorded with.

## Running

```bash
# the smoke test: a few scenes + the five minigames, fails on a panic
cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_smoke

# the expansion runs: the fixed budget, then the long form
cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_expansion
LEGAIA_SOAK_EXPANSION=1 LEGAIA_SOAK_SEEDS=24 LEGAIA_SOAK_FRAMES=12000 \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_expansion -- --nocapture

# a long soak (report-only unless LEGAIA_SOAK_STRICT=1)
LEGAIA_SOAK_SEEDS=30 LEGAIA_SOAK_FRAMES=18000 LEGAIA_SOAK_JOBS=8 LEGAIA_SOAK_TAG=big \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_long -- --nocapture

# window runs: the long form, then one tape again, reduced into <tape>.reduced
LEGAIA_SOAK_WINDOW=1 LEGAIA_SOAK_SEEDS=16 LEGAIA_SOAK_FRAMES=20000 LEGAIA_SOAK_TAG=keys \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::window_runs::soak_window_long -- --nocapture
LEGAIA_SOAK_TAPE=$PWD/target/soak/keys/<run>.tape LEGAIA_SOAK_MINIMIZE=300 \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::window_runs::soak_window_replay -- --nocapture
```

| variable | meaning |
|---|---|
| `LEGAIA_DISC_BIN` | required; every disc-gated test skips and passes without it |
| `LEGAIA_EXTRACTED_DIR` | extracted tree to read (falls back to `extracted/` in the workspace or the nearest ancestor that has one - a worktree finds its enclosing checkout's - then to the disc image itself) |
| `LEGAIA_SAVES_LIBRARY` | save library the `@<save>` runs and replays read (falls back to `saves/library/` up the tree the same way) |
| `LEGAIA_SOAK_SEEDS` / `LEGAIA_SOAK_SEED_BASE` | seed count and first seed |
| `LEGAIA_SOAK_FRAMES` | frames per run |
| `LEGAIA_SOAK_SCENES` | comma list of scenes / pseudo-scenes instead of the full set |
| `LEGAIA_SOAK_SHARD` | `i/n` - run every n-th scene, to split a long soak into several invocations |
| `LEGAIA_SOAK_JOBS` | worker threads |
| `LEGAIA_SOAK_TAG` / `LEGAIA_SOAK_OUT` | report directory name / base |
| `LEGAIA_SOAK_SOFTLOCK_FRAMES` | softlock and script-stall window |
| `LEGAIA_SOAK_STARVE_FRAMES` | `control_starved` window (default 5400) |
| `LEGAIA_SOAK_BATTLE_FRAMES` | endless-battle threshold |
| `LEGAIA_SOAK_BATTLE_HP_POOL` | monster HP above which a fight that still changes HP or MP counts as long, not endless (default 20000) |
| `LEGAIA_SOAK_HANG_SECS` | single-tick watchdog |
| `LEGAIA_SOAK_MINIMIZE` / `LEGAIA_SOAK_CONFIRM_MAX` / `LEGAIA_SOAK_NO_CONFIRM` | reduction budget per signature / signatures confirmed / skip confirmation |
| `LEGAIA_SOAK_SAVE` / `LEGAIA_SOAK_CARD` | play every run from that card save / read saves from that library card |
| `LEGAIA_SOAK_NO_ENCOUNTERS` | disarm the random-encounter roll (a triage control: a battle that still starts is scripted) |
| `LEGAIA_SOAK_RETAIL` | soak under the hosts' retail mode (`--retail`, the play page's retail mode): the options screen's engine knobs pinned (`OptionsState::pin_retail`) and every fidelity toggle pinned (`WorldToggles::pin_retail`), so `retail_deviations` is empty. Each pad word is held for three frames, since the field reads the pad once per game pass |
| `LEGAIA_SOAK_BARE` | skip the hosts' faithful-play arming and soak a bare `BootSession` (simplified talk, candidate-centre walls, walk-through NPCs) |
| `LEGAIA_SOAK_WINDOW` | `soak_window_long`: seeds, frames, jobs, scenes and tag as above |
| `LEGAIA_SOAK_TAPE` | `soak_window_replay`: the tape to play. `LEGAIA_SOAK_TRACE=N` prints where the game stands every N ticks |
| `LEGAIA_SOAK_EXPANSION` / `LEGAIA_SOAK_PACK` | `soak_expansion`'s long form / the pack its runs activate (default `packs/sample`) |
| `LEGAIA_SOAK_REDUCE` / `LEGAIA_SOAK_REDUCE_SIG` / `LEGAIA_SOAK_REDUCE_OUT` | `soak_reduce`: reduce a saved replay again, towards that signature (default: its recorded one), into that file |
| `LEGAIA_SOAK_REDUCE_LIVE` | reduce a softlock with the pad live in its window instead of under the neutral-pad control (below) |

The headless engine ticks far faster than real time, so most of the time of a
soak goes into reducing the findings, not into the runs. Split long soaks with
`LEGAIA_SOAK_SHARD` to keep each invocation short.

Overflow and debug-assertion coverage comes from building the same test with
the checks on, into its own target directory:

```bash
CARGO_TARGET_DIR=target/soak-checked \
CARGO_PROFILE_RELEASE_TEST_OVERFLOW_CHECKS=true \
CARGO_PROFILE_RELEASE_TEST_DEBUG_ASSERTIONS=true \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_long -- --nocapture
```

## Long sessions

Two scripts repeat the same round of play and print what the process holds after
each round. A figure that climbs from round to round is a leak. One that rises
and settles is a cache, or memory the allocator keeps.

| script | plays | prints |
|---|---|---|
| [`scripts/engine/session-growth.py`](../../scripts/engine/session-growth.py) | the desktop game, in its window | resident memory, GPU memory (`nvidia-smi`), open files, threads, CPU time a frame |
| [`scripts/engine/session-growth-web.mjs`](../../scripts/engine/session-growth-web.mjs) | the play page in headless Chromium | wasm memory, JS heap, DOM nodes, listeners, live WebGL objects, the browser's processes, script time a frame, page errors |

```bash
cargo build -p legaia-engine-shell --features test-control --profile dev-fast
xvfb-run -a -s "-screen 0 2560x1440x24" \
  python3 scripts/engine/session-growth.py --engine target/dev-fast/legaia-engine --out target/growth --rounds 20
scripts/ci/build-wasm.sh --fast --only play
node scripts/engine/session-growth-web.mjs --rounds 40
```

A round of the desktop script goes through a list of scenes, with the pause menu
and a save and a load in each and a fight in every second one. It ends with a
count of what was done and what the game refused. Read it before the figures: a
round whose fights were all refused measures scene changes only.

`session-growth.py --keys 300 --seed 7` sends random keys and window sizes to the
real window instead, for that many seconds, and prints every error line the game
logs.

## Reproducing and triaging a finding

```bash
LEGAIA_SOAK_REPLAY=target/soak/big/replays/<slug>.replay.toml LEGAIA_SOAK_TRACE=60 \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_replay -- --nocapture
```

`LEGAIA_SOAK_REPLAY` takes a file or a directory of them. `LEGAIA_SOAK_TRACE=N`
prints a state line every `N` frames - mode, scene, holder, player position, the
bytes at every live script context's PC, scripted NPC glides with their targets,
and in battle the action state, frame timer and every actor's HP / display /
accumulator / target / playing clip `+0x1D9` (`C`) - plus each distinct script
body a timeline or helper runs, once, as hex (the first
`LEGAIA_SOAK_TRACE_BYTES` bytes, `0x400` by default).
`LEGAIA_SOAK_TRACE_NPC=<slot>` adds that placement's position to every line,
walking or not, which shows where an actor stood before a walk started.
`LEGAIA_SOAK_TRACE_WALLS=1` adds the wall bits of the 9 x 9 sub-cells around the
player (`#` wall, `@` the player), which shows what encloses a player who is
walled in, and the body-probe candidates within two tiles: the placement centres
(`bodies[..]`) and the solid prop boxes (`props[..]`, `m` moving, `s` static,
`x` exempt), so an `A` in the direction probes names its actor. The inline
runner's record (an NPC talk, a prop record) is dumped with the script bodies,
and a roster line prints whenever a member's level, base maxima or live maxima
move - the frame a level-up or a stat item landed on. The trace goes to the
terminal only; it is never written into a report.

For any `softlock` or `script_stall`, first check whether the input matters: run
a replay with no presses and `LEGAIA_SOAK_MIN_DISTINCT=1`.

`soak_reduce` runs the minimiser over a replay that already exists: one
whose first reduction ran out of budget, or a run that should pin a
different finding than the one it was written for (a value check that fires
six thousand frames before the symptom it was caught by).

A fix is checked in two ways. The replay must stop firing on the fixed engine.
It must also still fire on the engine without the fix, with the current harness,
because a detector may have changed since the replay was written and the replay
would then pass for the wrong reason.

## Fixtures

[`scripts/replays/soak/`](../../scripts/replays/soak/) holds reduced replays of
open findings - pad input only. `soak_fixtures` parses every one without a disc
and, with one, replays each and reports whether it **still reproduces**. It does
not fail if a finding no longer reproduces. That means the finding is fixed, and
the fixture then moves to `fixed/`.

[`scripts/replays/soak/fixed/`](../../scripts/replays/soak/fixed/) holds the
replays of fixed findings as regression tests. `soak_fixed_fixtures` replays
each and fails if its recorded signature fires again. An `@<save>` replay whose
card save does not load runs no frames and so proves nothing: with no save
library found at all it is reported as a skip and listed at the end, and with a
library that lacks its card or save it fails. A `# soak-expect-max-battles = N`
header also limits the number of battles in the replay, because a loop that is
no longer reported as `battle_loop` could still start the fight twice. A fixed
replay's `frames` may run past the finding frame, so that the check covers what
happens after it. The replay of the bee fight in town0c, for example, continues
through the lost fight and the return to the field. Only the recorded signature
is checked. A replay reduced under the neutral-pad control (`# soak-min-distinct
= 1`) may now wait at another place and be reported as a softlock there. That is
an effect of the control, not a regression.

| fixed replay | finding | fix |
|---|---|---|
| `town0c_scripted_battle_loop` | the Rim Elm bee fight re-fired on every return | the record that a touch resumes ends at its `0x21`; the system script does not run while the player is held or during the battle intro |
| `town0d_dual_player_walk` | two first-talk records walked the player at once | a playing timeline steps only the placements it addresses |
| `rugi_npc_walk_from_hide_box` | a placed NPC walked in from the off-map hide box | the position that a spawned record sets with `4C 51` takes effect before a `C7` walk in the same slice |
| `urudre3_npc_walk_from_hide_box` | the same, for a position written by an earlier op of the slice | any cross-context write that moves an actor takes effect at once |
| `bylon_party_actor_from_hide_box` | a party actor walked in from the hide box | `4C 37` copies the player onto the actor (the host hook answered "no player") |
| `urudre1_player_seat_dropped` | a scripted player walk ran 8000 units, then free roam resumed on a camera spot | a record's `A3 F8` / `CC F8 51`, which places the player, now uses the player's code path |
| `town0d_tetsu_picker_loop` | a conversation looping on its first picker option was reported as parked | harness: the digest counts timeline slices and the panel position |
| `vell_attack_short_step_park` | an attack approach parked a short step from its target | `+0x3C` is the per-frame body pair |
| `taiku2_hp_bar_absorbing_park` | the `0x51` bar-drain gate parked on an absorbing HP-bar pair | the restaged action clip replays |
| `station3_door_of_light_head_define` / `conc3_door_of_light_head_define` | a Door of Light used where the region record stores an all-zero return triple warped to `init_data` and failed the scene entry | a travel word inside the TOC header rows is a miss (`World::drain_staged_menu_warp`) |
| `jouinb_long_scripted_walk` | a scripted player walk across most of the map outlasted the stall window | harness: a walk op still stepping is progress |
| `ropeway_player_parked_on_gondola` | Octam's first-arrival cutscene (`ropeway` `P2[6]`) ended with the player seated on the gondola (`A3 F8 24 1F`), unable to step off in any direction | only the scene-init sweep's placements collide: the walk controller's candidate gather `FUN_801CF754` walks the `+0x0C` actor list, and the window sweep's placements (the gondola among them) live on `+0x24` |
| `edlast_ending_soft_reset` | after the credits' press the party stood in `edlast` with no way out | `49 0C` runs slot `0x33`, the return-to-title soft reset, instead of closing at once |
| `koin2_fatal_decision_stone_party` | a fight sat in Fatal Decision's capture band for 18000 frames | the `0x5A` wipe scan reads the packed `+0x16E` (`status_word`), so a petrified party counts as defeated. Before, the caster was selected again forever |
| `map01_overworld_beat_walk_never_steps` | the scene on `map01` that follows `urudre2` walked two placements with `C7` and parked on `B3 12 0A` forever | the world-map arm steps cross-context walk legs, as the field arm does |
| `jouine_camera_glide_pan` | `jouine` `P2[16]` parked on `4C CD` for longer than the softlock window | harness: the camera glide countdown is in both digests, because the camera moves during the whole pan of about 2200 frames |
| `opurud_field_save_zeroes_party_records` | `opurud+rt@PRO-00` lost records 1 and 2 on its save / load round trip | a field save keeps the records; the actors' values are copied back only in a battle |
| `conc3_ambient_walker_seat_snapback` | a cutscene walk ran from the walker's off-stage wander box across the whole map | an ambient walker uses the position that a script's `0x23` writes. Before, it wrote back its own old coordinates on its next step |
| `balden_fishing_exchange_pad_dead` | the prize list opened from the pond's hub menu did not react to the pad | the engine drives the list with button presses (state `0x78`'s keys) |
| `bubu2_bag_stack_past_99` | `bubu2@...:PRO-07`: a battle grant raised a held stack of 99 to 100 | every item added to the bag (drop, steal, refund, prize, shop, unequip) goes through the retail routine, which stops a merged stack at 99 |
| `jouina_final_heal_readout_overshoot` | `jouina@...:PRO-01`: a member downed and Final-Healed by one enemy hit parked the `0x51` bar-drain gate | the Final Heal sweep re-syncs the readout before its revive seed; the killing hit's undrained remainder had stacked above max HP |
| `retockin_monster_curse_folded_as_capture` | `retockin+rt@...:PRO-04`: a monster's Curse took a party member off the field and parked the `0x51` gate | a capture roll can only take out a monster; the boot catalog resolves Curse's `0x40` to the disc-free demo "Reseal" capture |
| `tower_floor_door_glides_ignored` | `tower@PRO-10`: a floor door set the player down inside the far door's doorway, walled on every side | a touched object's record plays its cross-context compass walks on the player (`B7 F8` / `C1 F8`) as walks that it does not wait for, and the walk out moves the player clear of the doorway |
| `town0d_tetsu_talk_never_ends` | `concend+talk`: Tetsu's conversation in `town0d` restarted from its greeting on every way out, "Nothing in particular." included | a touch-resumed placement context ends at the parking byte after a dismissed box, as the inline runner does |
| `izumi_spring_question_never_ends` | `izumi`: the spring asked "Do you wish to drink this water?" again after either answer, for good | a prop record ends at the parking byte after a dismissed box too |
| `map01_life_water_live_max_stale` | `map01@...:PRO-01`: a Life Water under a Max HP +10% accessory left the live maximum one short of the base's rebuild, and the next battle healed past it | a stat-up item raises the base window and the live maxima are rebuilt from it |
| `edlast_ending_unequip_live_max_stale` | `edbalden+rt@...:PRO-00`: the ending's scripted unequip left a Max HP +10% on a record whose accessory was gone | the aggregator pass every equipment change runs rebuilds the live maxima with the ability bits |
| `map01_door_of_wind_carries_cupboard_run` / `map02_door_of_light_carries_conversation` | `chitei2+talk@PRO-03` / `ropeway2+talk@...:PRO-02`: a cupboard or a conversation opened while a Door's travel art ran, and its record parked in the overworld for good | a scene load drops the departing scene's conversation and prop runs with its actor list |
| `jouind_ledge_hop_walled_landing` | a diagonal step-up hop under Right+Down set the player in the corner of a raised pocket at (2880, 2886), every direction walled and no step left to hop out | retail tests no landing (`FUN_801d1878` checks only `2s` / `3s`, the arc runs no collision); the port's landing guard (`WorldToggles::hop_landing_guard`, an enhancement, off under `pin_retail`) refuses a hop no step could leave |
| `chitei2_cort_long_fight` | `chitei2@...:PRO-02`: a random-pad fight against Cort (50000 HP) lasted longer than the 18000-frame window and was reported as a hang in whatever state the time ran out | harness: a fight still moving HP / MP against a monster side above the HP pool is long, not endless |
| `edlast_credits_end_takes_a_held_confirm` | `edbylon@...:PRO-01`: the credits ended parked on their last loop for 1800 frames | not an engine defect: the loop polls a held Circle / Cross and the policy only tapped; the policy holds a polled button, and the replay (holding Cross) pins that the engine leaves on it, into the `49 0C` soft reset |
| `jou_level_up_bakes_accessory_into_base` | `jou@...:PRO-01`: Noa, wearing Max HP / MP +25%, levelled to base 2691 / 446 - her boosted live maxima plus the growth - and the live maxima no longer matched the aggregator's rebuild | a level-up grows the base window and the aggregator rebuilds the live maxima from it |
| `genesis_resume_previous_scene` | `xp:genesis_1f+rt`: a save made on the pack map came back from its load naming the map's base scene (`tower`) as the previous scene instead of the scene the party came from | the resume re-enters the pack map over its base scene, which is a scene change; the save's own previous scene is restored after it (`BootSession::resume_save`) |
| `jouina_terra_summon_hits_for_one` | `jouina@PRO-10` under a 7200-frame battle window: Noa's Terra summon hit each Bio Castle Freed for 1, and the fight outlasted the window | every player cast's summon body is its own `summon.dat` record (`FUN_80054CB0(record, 4)` from `FUN_801F19EC`); no summon rolls an MP-scaled placeholder - see [summon-readef.md](../formats/summon-readef.md#the-stat-head-is-the-summon-body) |
| `teien_mist_question_cursor_carried` | `teien+rt`: after a No, the Mist question (`P2[5]`) asked again with the cursor still on No, so a confirm with no Down took No again and the question never let go | loading a line sets the option cursor to the `4C E0` preset, or else to row 0 (`FUN_80039B7C` `0x80039F88..0x80039F98`); a box carried over a `0x24` had kept its old cursor - see [mes.md](../formats/mes.md#the-option-cursor) |
| `vell_bridge_grass_envelope_never_latches` | `vell+talk`: Yes to the Fertilizer on the Bridge Grass (`P0[1]`) parked the examine on `AD 01 0B` for good | the record's own context and the object's channel share the envelope words (`+0x62 & 0xFC00`, `+0x10 & 0x1000`), so the spin sees the ADVANCE latch `FUN_80020740` raises when the lanes drain (`0x80020A78`) - see [field-ambient-fx.md](../subsystems/field-ambient-fx.md#a-record-that-drives-its-own-objects-morph) |
| `son_nook_seat_through_culled_npc` | `son+talk`: a talk seat in the camp's wall nook left the player `confined` | harness: the search for a seat counts placements outside the view as solid (the camera had not yet followed the player) |
| `kor3_warp_pad_parks_on_capped_screen` | `other7+rt@...:PRO-09`: the anti-hang cap ended `other7`'s modal `49 0A` with its screen up, and in `kor3` the Sol Tower warp pad's `49 04` read that stale screen as its own and parked for good | when the cap ends a record, the op-`0x49` screen that it opened closes too (`World::drop_capped_op49_screen`); retail has no cap |
| `town01_hardcore_spar_item_lesson` | `town01+rules=hardcore`: Tetsu's sparring tutorial never got past its Item lesson, because the hardcore rule refused the Item chip | hardcore allows items during the tutorial's Item lesson (`command_ring.rs`) |
| `town01_spar_item_lesson_under_pack_challenge` | `xp:town01+seat=spiral-circuit`: with the sample pack's Bare Hands challenge armed ("win your next battle with no items"), Tetsu's sparring tutorial refused the Item chip and never got past its Item lesson | the sparring tutorial does not count as a battle for challenges: the challenge checks get no formation for it (`World::expansion_battle_formation`). Hardcore already made the same exception for the Item lesson |
| `edlast_soft_reset_screen_survives_continue` | `edlast+rt`: after the credits' records screen reloaded to the title and the card's save was continued, the next credits' `49 0C` parked for good, and the records kept drawing | the title's card load and New Game drop the op-`0x49` screen and park (`World::drop_field_submode_screen_for_title`): retail reaches the title through the executable reload (`FUN_80017714`), which takes the field overlay's actor pool and `_DAT_8007B450` with it |
| `cave01_come_with_me_player_walk` | `cave01+talk`: "Come with me!" parked on `A3 F8` for longer than the stall window | harness: a player walk the context armed (`walk_wait`, `player_glide`) puts the player's motion in the stall digest, whichever op waits on it - `C7 F8 C1 6D 33` from a far talk seat is some 2000 frames |
| `town0b_boss_rush_intermission_unread` | `town01+rules=bossrush`: the party stood in `town0b` under the intermission for 1800 frames while the cursor moved and supplies were bought | harness: the progress digest reads the Boss Rush screen, and the policy confirms a planned row |

The field-side fixes are described with their retail evidence in
[`script-vm/engagement.md`](../subsystems/script-vm/engagement.md);
the stat-up item's in
[`item-effect-table.md`](../formats/item-effect-table.md#stat-up--buff-items-class-567).

<a id="what-it-cannot-detect"></a>

## Limits

- **Wrong picture or sound.** The harness renders no frames and mixes no sound.
  A scene that draws garbage or plays the wrong track passes as long as its
  state advances.
- **Differences from retail.** Every detector only checks that the port is
  consistent with itself. A battle with the wrong damage, a door that leads to
  the wrong tile or a script branch that retail does not take all look like
  progress. The parity oracles check for these.
- **Anything past the first finding in a run.** A run stops at its first
  fatal finding (panic, tick error, softlock, stuck menu, endless battle,
  drop to title), and at a game over.
- **Deep progression.** A plain run starts from a New Game party in the scene it
  names, and a New Game party loses most late-game encounters; the harness does
  not help it (raising only the HP value would itself cause a false softlock,
  because of the two HP-bar values). An `@<save>` run uses the save's party and
  flags instead, but only the states on the library card are available.
- **Differences between the harness and a host.** The harness does the host work
  listed above. It cannot see a defect in work that a real host does and this
  list does not have. If a host stops doing something that the harness still
  does, the defect is hidden.
