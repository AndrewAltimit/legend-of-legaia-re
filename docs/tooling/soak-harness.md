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
New Game party, mounts an empty two-port card rack, seeds the world RNG from
the run seed, and enters the scene live (`enter_scene_live`) with the random
encounter loop and player-driven battles armed. It then ticks `frames`
frames. The only per-frame actuator is `World::set_pad`.

`BootSession::tick` is not a whole host: both play hosts do several things
around it every frame, and a driver that skipped them would measure its own
omissions. The harness does what the hosts do:

| host duty | what the harness does |
|---|---|
| faithful-play arming | sets what both hosts set on a bare `BootSession`: talk through the inline field-VM runner, the leading-edge wall footprint, solid NPCs, terrain follow and the NPC ambient walk (`environment::arm_host_play_defaults`) |
| presentation queues | drains the field-event, battle-event, hit, SFX, shout, XA, CLUT-stage and minigame-cue queues and routes battle effect spawns after every tick |
| FMV playback | skips the movie (`finish_cutscene`) and runs the shared post-play hand-off, as the headless `play` subcommand does |
| name entry | while the overlay is up, routes the pad edge into `step_name_entry` and skips the field tick, as both hosts' modal arms do |
| shop / prize counter | a shop or prize counter the tick staged opens in a `MenuRuntime`; while it is up the field gets a neutral pad (or is frozen whole, for a session that suspends it), the session steps on the frame's edges, and a closed one unparks the field script (`finish_field_shop` / `finish_prize_exchange`) - the play window's `tick_menu_runtime_session` |
| save screen | a Save pick writes `save_full` into an in-memory card and refreshes the grid's snapshot; a Load pick resumes that block's file through `resume_save` - the play window's `apply_save_commit`, with the card held in memory |
| party wipe | runs the return-to-title hold both hosts run (`take_party_wipe`, then `step_party_wipe_hold` to its resolve) and, when the run has written a save, resumes the latest one the way the title's Continue -> Load does; the title screen itself is not driven. A run with no save on its card ends at the wipe |

The L1 map display on a kingdom map needs no duty of the harness - the tick
runs it - but it is a modal the pad drives, so it is in the progress digest
(mode, cursor, overlay, panned camera, the fade-up ramp) and names its own
holder.

A minigame run is a pseudo-scene `<venue>+mg<sub_id>`: the venue is entered,
then `World::request_minigame_warp` arms the same mode-24 door warp the
cabinet's op-`0x3E` makes, so the next tick loads the minigame overlay
through the retail path. The venue's coin compare is satisfied by giving the
party casino coins first - the one non-pad precondition the harness sets.
The policy's random face buttons leave most minigames within a few hundred
frames (a cancel on a hub, a lost round), so every `MINIGAME_REVISIT_EVERY`
frames that the party stands free in the venue the run requests the warp
again, coins topped up for the door: a minigame run spends most of its budget
in the minigame, and the re-entry path is soaked with it. The report counts
frames ticked per mode, which is how a mode that runs reach but never stay
in shows up.

A round-trip run is a pseudo-scene `<scene>+rt`. Every `ROUND_TRIP_EVERY`
frames, on a frame a player could save on (free field roam: no menu,
timeline, dialogue, name entry, shop or FMV), it takes `save_full`, resumes
that file through `resume_save` exactly as a Load does, and takes `save_full`
again; the two must agree field for field. The run also starts with one save
on the card, so the pause menu's Load row - open in every scene, where Save
is per-scene - has a file to resume, and random menu browsing reaches the
card flow end to end.

Any run label can end in `@<save>` (`town01+rt@PRO-14`): the run lifts that
save from the library card (`LEGAIA_SOAK_CARD`, default the playthrough card)
and plays the scene with its party, bag and story flags instead of the New
Game party's, so late-game scenes are soaked with the party and flags they are
reached with. `LEGAIA_SOAK_SAVE=<save>` applies it to the whole scene set.
Whatever value check the seeded state already fails (the playthrough card
holds a 255-count stack) belongs to the save and is not reported. A save on
another library card is named `@<card>:<save>`
(`bubu2@playthrough-ladder-pro00-14.mcr:PRO-07`); `LEGAIA_SOAK_SAVE` with a
non-default `LEGAIA_SOAK_CARD` labels its runs that way, so a replay written
from one carries its card. The card does not enter the run's seed.

An `@<save>` run still enters its scene by name, not through a door the
save's story opens, so a finding only such a run raises needs that door
before it is an engine defect. Three of the shape are known. From `PRO-04` on,
`map01`'s entry script (`P1[0]`, behind system flag `0x3BA`) walls in Rim
Elm's footprint (tiles `95..97 x 24..27` and row 25 from 94 to 98, leaving
`(96, 27)`); the `town0b` and `town0c` exits land on `(96, 25)`, inside
those walls, so `town0c@PRO-04` leaves the party boxed in on the overworld. That Rim Elm is
the chapter-1 town: in this stretch of the story the party's Rim Elm is
`town0d`, which the spine reaches through `concend`, not the overworld. And `korb3`'s default entry seat is walled
on all four sides once the arrival cutscene that moves the party off it is
gated off by the save's flags; it signs as a `softlock` or, when the walks
keep the pad moving, as `confined`. A third is `dream`: a save whose flags arm one
of its vignettes plays it, and the closing record then picks the scene to
return to (`3F` to `doman`, `bubu1`, `son`, ...) by a flag the sleep that
leads there sets. Entered by name no branch matches, the record ends on its
`0x21`, and the party is left hidden where the vignette put it
(`dream+talk` from `PRO-02`, `PRO-07` and `PRO-12`, each vignette on its own tile). It becomes an engine defect only if a sleep that
sets the flag still ends there. All three are listed in the harness's
`SAVE_ENTRY_ARTIFACTS`: when every hit of such a signature comes from an
`@<save>` run, the report names it on a "known entry artifact" line instead
of the findings table. `dream` is also listed in `HAND_OFF_ONLY_SCENES`: the
story never enters it by name, and its vignette trigger fires for the New
Game party too (the `0x35B..0x35E` flag tests fall through to the default
record), so a plain run that starts there ends on the same hidden party and
counts as the artifact as well.

`other7` is listed in `NEVER_RUN_FIELD_SCENES`: the block is an earlier
revision of `koin3`'s MAN ([`cdname.md`](../formats/cdname.md)), and the one
retail path that loads it, the dance minigame's init, takes its map, trigger
sidecar and art pack and never runs its MAN as a field
([`minigame-dance.md`](../subsystems/minigame-dance.md#the-staging-chain-in-the-init)).
Two of its records park for good, and both parks are retail's own. A `49 0B`
opens the Incense notice (handler slot `0x32`), whose close stores
`_DAT_8007B450 = 0` (`0x801F1F20`), so the op's next pass finds the park Idle
and opens the notice again. A `49 0E` is past the op's sub-op bound
(`sltiu v0,v0,0xe` at `0x801E098C`), and the Idle arm returns the same PC
(`0x801E0990`); a modal record's `49 48` parks the same way.

`opurud+rt` once failed its save / load round trip on the party records
(records 1 and 2 read zero at their first byte after the resume). That one
was an engine defect, not an entry artifact: a field save folded actor slots
1 and 2 back into the records, and in a field those slots are the scene's -
`opurud`'s scripts re-stamp them from zeroed nodes - so the save zeroed both
pools and the load re-seeded the "unjoined" members from the New Game
template. `World::save_party` now folds actor mirrors back only in a battle.
Its repro is `fixed/opurud_field_save_zeroes_party_records`; it needs the
library card the `@PRO-00` label names.

The soak reaches the round trip only where a random walk takes it. Its
library-wide sibling is `engine-session/tests/save_roundtrip_library.rs`: every
Legaia save on the library cards is loaded through the card path both hosts
take (`MountedCard::save_at`, then `BootSession::resume_save`), checked field
for field against the block it came from, played on, and saved through a
blank card (`card_write::write_save_into_card`), the LGSF codec and a second
resume; each card's latest save repeats the round trip in a spread of
scenes. Both comparisons leave out what the landing stores afresh: the field
VM's scratchpad word (`ext.story_flags`), which no retail block carries, and
the MAN loader's first-scene flag (system flag `0x16`).

A shop run is a pseudo-scene `<scene>+shop`, one per scene whose MAN carries
a priced gold shop. Every `SHOP_VISIT_EVERY` free field frames it hands one of
the scene's shops (`World::scene_shop_session`) to the menu runtime, as the
merchant's op `0x49` would. Random walking almost never reaches a merchant
and picks Buy, so without it the buy / sell / quantity screens go unsoaked.

A talk run is a pseudo-scene `<scene>+talk`, one per field scene. Every
`TALK_VISIT_EVERY` free field frames it stands the player in front of the
scene's next action-button target, facing it, and presses the button on the
frames that follow: the NPC anchors and the interaction-carrying walk-touch
placements first, then the solid interact-gated props that carry a record (a
spring, a cupboard, a switch). The seat is where the engine's own probe
answers with that target (`World::field_interact_probe_slot`, then
`World::field_interact_prop_anchor`) and is taken only where play could put
the player:

- on the authored walk-visible floor, in an open-floor component of at least
  48 sub-cells (a scene's interiors share its grid, so the component need not
  be the one the player stands in).
- where the locomotion's own wall and body probes let the player walk a whole
  tile away. `son`'s camp has a wall nook at (74..75, 68) shut by two NPCs who
  never move, and a seat there read as `confined`.
- where that walk still gets out with every placement solid. The visibility
  cull is the camera's, and at the seat the camera still frames where the
  player stood: `son`'s nook seat flooded out north through slot 25, culled
  from the old view, and once the camera followed, slot 25 shut the nook's one
  way out.
- where a walk could also come back in from a tile away. The body probes test
  points 64 ahead of the player, so a pocket can let the player out and never
  back in: `dolk`'s monk formation stands its rows 128 apart, and a seat in the
  gap between two of them, one diagonal step later, left the player boxed on
  all four sides.

An actor is faced from 112 units where it can be, else 96, else 64: a face-on
walk stops 104 short of a standing NPC (its body probe reaches 64 ahead into a
±40 box), so the 64-unit seat where the probe point lands on the anchor is
mostly one no walk reaches, while from 112 the probe point is still well
inside the action button's ±72. A prop is faced from 128.

The press is recorded in the pad stream; the seat is a function of the frame
and the world, so a replay takes the same seats. Random walking reaches a
handful of a scene's conversations and almost none of its props, and a
conversation that cannot be left is invisible to it until someone opens that
one. A talk run leaves the random encounter roll disarmed: a New Game party
loses a dungeon's first fight, and the run is there for the records.

A Rage run is a pseudo-scene `<label>+rage`, the outermost suffix
(`jou+talk+rage@PRO-10`). Every frame it raises the Evil Medallion's Rage
passive (character record `+0xF8` bit `0x2000`) on every roster member, so
the anim tick's Rage arm delegates the whole party in every battle
(`+0x16E |= 0x380`, [`battle-round-loop.md`](../subsystems/battle-round-loop.md)):
the command ring refuses every member, and the round must still open, take
`Begin` and play out. It is re-applied each frame because an equipment change
rebuilds the ability bits from what is worn.

A run-rules run is a label ending in `+rules=<preset>` (before any
`@<save>`): the New Game slate starts under the port's run rules
([`run-rules.md`](../subsystems/run-rules.md)), staged as the New Game rules
screen stages them (`BootSession::stage_run_rules`). The presets are `easy`,
`hard`, `nightmare`, `rando` (every randomizer part, seeded from the run
seed), `ironman`, `hardcore`, `ngplus` (cycle 1; with an `@<save>` the save is
the carry source, not the starting state) and `bossrush`, which starts through
the rules screen's Start (`BootSession::start_run`). Every frame the run does
what both hosts' `poll_run_rules` does: a due Boss Rush stage is entered and
armed, its intermission or result screen takes the frame's pad edge in place
of the field tick, and ironman's autosave and erase land on the soak card. A
dismissed Boss Rush result ends the run. The scene set carries each story
preset in `town01`, `map01` and `keikoku`, and the Boss Rush from `town01`.

### Front-end runs

Every other run enters its scene by name. Two labels enter through the boot
front end instead (`soak_harness/front_end.rs`), stepping the same
`engine-session::front_end::FrontEnd` both play hosts step:

- `title` cold-boots on the publisher logos, takes the mode seat's hand-off
  to the title card and picks New Game, which enters the opening
  (`BootSession::start_new_game`).
- `title+continue[@<save>]` mounts the library card in port 1, opens the
  title with Continue live, picks it, and walks the retail save-select
  (the session's `ContinueScreen`, the screen both play hosts step) onto the
  named save's cell - the save number its filename's two digits spell, which
  is not its card block on a card written out of order
  ([`save-screen.md`](../subsystems/save-screen.md)) - then
  resumes it through `BootSession::resume_save`. With no `@<save>` it takes
  the card's first save.

The front-end leg is scripted from the run's own state, not drawn from the
policy, so a replay of the recorded pads lands where the run did. The library
is `LEGAIA_SAVES_LIBRARY`, else the first `saves/library` found walking up
from the crate, so a worktree reads its main checkout's.

Two deterministic tests pin each chain end to end:
`front_end_new_game_reaches_free_roam` (title, New Game, the prologue, the
`town01` naming prompt confirmed through its retail Yes / No, the controls
handed back in `town01`) and `front_end_continue_lands_a_library_save` (the
save resumes in its own scene with its money, and keeps ticking). The native
window's own boot-UI arm is checked through its headless frame path in
`native_front_end.rs`, New Game and a Continue over a library card mounted
in port 2 (`HeadlessPlayWindow::open_boot_ui`'s card).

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

The run set is derived from the pack: each map plain, with `+am` and with
`+rt`; `town01+am` (the Rim Elm entrance); the seat on each of the pack's
mode instances and on each built-in one (`+nopack`); the picker; the card
menu. `soak_expansion` runs it on a fixed budget (one seed, 1800 frames)
and fails on any panic, tick error, hang or entry failure, and on any
finding in a run that seats a mode or the card screen, which own the pad
whole. `LEGAIA_SOAK_EXPANSION=1` makes it the long form: the
`LEGAIA_SOAK_SEEDS` / `LEGAIA_SOAK_FRAMES` budget (`LEGAIA_SOAK_SCENES` may
list `xp:` labels instead of the set), findings confirmed and written as
replays, strict under `LEGAIA_SOAK_STRICT=1`.

### The scene set

Every CDNAME label that resolves to a playable scene (a kingdom overworld, or
a scene whose field MAN resolves), unioned with the decoded `0x3F`
destinations of those scenes, plus the five minigame pseudo-scenes, a `+rt`
round-trip twin of every scene, a `+talk` twin of every field scene, a
`+shop` twin of every scene with a shop, the two front-end runs and the run-rules runs.
Nothing else is hand-listed.

## Policies

The input source is a pure function of its seed and the observed session, so
`(scene, seed, frames)` alone regenerates a run. What it presses depends on
what holds the frame:

| state | policy |
|---|---|
| field / overworld | segments of: held walks (one direction or a diagonal, sometimes with Cross taps), Cross/Circle mashing, a Start tap, idle, and chaos (random masks of every button but Start) |
| dialogue owns input, or a script holds the player | mostly Cross, some directions, some Circle - a cutscene timeline pages its own text boxes, and the ending's last record waits on a held confirm |
| a script polls the held pad | the face button it polls, held - op `0x42` mode 1 reads the held word on one frame of its loop (`edlast`'s credits end on `4A 08 00 42 01 08`: wait eight frames, test a held Circle or Cross), which a tap reaches only by luck |
| a picker is up | a random number of Down taps, then Cross - mashing confirm only ever takes a picker's first rows, and a conversation whose way out is its last option then reads as one that cannot be left. The plan waits for the box's slide to come to rest (`picker_takes_input`): a press during the slide moves nothing, and taps spent there biased every pick toward the first row. The row a plan aims at steps on by one each time the same picker comes back, from a random first row, so a quiz that asks again after a wrong answer (`cave01`'s Mist question) gets every answer within its option count. A plan under way runs to its confirm: a stray press drawn mid-plan confirmed the row the taps had reached, and `town01`'s panoramic map, whose one way out is its fourth row, kept landing above it |
| pause menu | random taps for a random budget, then Circle until it closes |
| battle | mostly a fighter (Begin, Attack, Auto, confirm the target, Cross any message box) that now and then takes Item, Magic, Spirit, a typed Command art or Run instead and goes through with the pick; otherwise random taps. The report lists the battle surfaces runs reached (command phases, item / spell pickers, arts entry), and for the Baka Fighter the cabinet states and ladder rungs. In the sparring tutorial it follows the lesson - Item, Spirit, then the `Up Down Up` drill in Command mode - since any other pick rewinds the lesson for as long as the player keeps making it, in retail as in the port |
| minigame / other | random face buttons and held directions, and rarely Start - the minigames' escape |
| Baka Fighter cabinet | in the duel, Square / Circle / Cross strikes (the three attack bits) and only rarely Triangle, half of the in-duel menu edge `0x110`; in the pause menu `0xBF`, Continue four times in five, else Quit or How to Play; on every other cabinet screen mostly Cross. The general minigame arm's Triangle opened the menu every few seconds and its Quit row ended the run, so no run climbed past rung 3 |
| Boss Rush intermission | a row - "Next battle" half the time - the cursor walked there with Down, then Cross; the result screen takes Cross. Under the field policy the confirm landed wherever the walks had left the cursor |

Every UI surface reads `just_pressed`, so a press is a tap: the wanted mask
on one frame and neutral on the next.

## Detectors

| detector | fires when |
|---|---|
| `panic` | a tick (or scene entry, or the FMV hand-off) panics; the location and the first engine frames of the backtrace are kept |
| `tick_error` | `tick()` returns an error |
| `hang` | one tick runs past `LEGAIA_SOAK_HANG_SECS` of wall time; the watchdog writes `HANG.txt` and exits, since a hung tick cannot be interrupted |
| `softlock` | the progress digest is unchanged for a whole window while the pad took at least three distinct masks |
| `script_stall` | the modal timeline (or first helper context) sits at one PC for a whole window of field frames, even while something else moves - except that a record whose scripted walkers are still stepping is progressing (a `0xC7` walk, or the `B3 <id> 0A` wait on one: `bylon`'s Zopu walks some 2400 frames; a player walk the context armed, whichever op waits on it: `cave01`'s "Come with me!" `A3 F8` waits some 2000 frames on its `C7 F8` from a far seat), and so is a walk-on record under the re-poll bit (`2E 13`), re-run from its top every tick while the player, free to walk off, stands on its tile |
| `battle_loop` | three battles open from one parked timeline PC |
| `menu_stuck` | the pause menu stays open through the Circle back-out |
| `battle_endless` | one battle outlasts `LEGAIA_SOAK_BATTLE_FRAMES` - except a long fight (below) and a command prompt the pad has left alone for the window's last quarter, which waits on the player |
| `control_starved` | the field refuses the pad for `LEGAIA_SOAK_STARVE_FRAMES` with no free-roam frame, the script reaches no PC it has not already been at, and the window holds the confirm presses that would page a conversation through |
| `confined` | from the frame the field hands the player back, 900 direction-held frames, each of the four directions among them, never carry them 48 units |
| `door_loop` | six scene changes inside 600 frames with no direction pressed between them |
| `dropped_to_title` | the world mode becomes `Title` without a game over |
| `unknown_scene` | a transition names a map id with no scene, or a label outside the scene set - including the run's own start label, which is refused at entry rather than entered as an empty field |
| `non_finite` | a camera float or the caption alpha is NaN or infinite |
| `value` | roster HP / MP over max, a live HP / MP maximum that is not the stat aggregator's rebuild of the base window, a level outside `1..=99`, battle HP over max, money out of range, a bag stack over 99, a count on a free slot, or two stacks of one id inside the active window |
| `unbounded_growth` | an engine queue grows past a cap |
| `effect_residue` | on the first field or world-map frame after a battle exit or a scene load, `World::battle_effect_residue` names a battle effect still live (the `efect.dat` pool, a move-FX / effect-script / summon scene-graph, the streak block, a cast-band request) - retail resets the whole actor pool at both points ([`effect-vm.md`](../subsystems/effect-vm.md#battle-effects-die-with-the-battle)) |
| `wipe_continue` | after a party wipe, the hold never resolves, leaves the world in Battle, or the Continue does not land in the saved scene or leaves the wipe raised. What the wipe leaves live past the resume is the `effect_residue` check's, on the next frame |
| `timeline_cap` | the engine's anti-hang frame cap ended a script context (`CutsceneState::capped`); retail has no such cap, so the record was cut short - a wait that never cleared, or a retail-length wait the cap stands below. The location is the context and its PC / opcode |
| `save_roundtrip` | in a `+rt` run, the save taken after a resume disagrees with the save it resumed; the location names the first differing field (`party[i]+offset`, `ext.money`, `ext_v2.field_position`, `ext_v2.previous_scene`, `ext_v2.expansion`, ...) |

The **progress digest** hashes everything a player could see move: mode and
scene, the player's position and heading, every script context's PC, the
dialogue and menu state, shop and name-entry state, scripted NPC glides, the
battle command session and every actor's HP, the running minigame's session,
the Boss Rush intermission (cursor, last line) and result screen, money and
bag size. It is deliberately broad - a false "frozen" costs a
triage, a false "moving" only a missed finding.

A softlock is **located** by what holds the frame: `pause-menu:<row>:<phase>`,
`battle:command:<phase>`, `battle:state:<action state>`, `timeline@pc:op`,
`helper@pc:op`, `dialogue`, `shop`, `name-entry`, `mode:<minigame>`, or
`free-roam:immobile@tile(x,z)`. The pond names its sub-screen
(`mode:Fishing:<phase>`, `:hub-<screen>`, `:exchange`), so a reduction cannot
trade a park on one screen for an idle shore that merely waits for a cast.
The arena names its leg phase or, between legs, its contest state
(`mode:MuscleDome:leg-Select`, `:contest-Tally`), and its digest hashes the leg
and contest whole: hashing only their presence read a cursor walk on the
selection grid as a frozen screen. A battle park whose HP-bar pair is absorbing
(`hp != hp_display` with a zero accumulator - the shape that holds the
`0x51` bar-drain gate for good, see `BattleActor::set_hp_synced`) carries a
`:hp-bar-absorbing` suffix.

`script_stall` does not count frames spent in battle, the pause menu or a
minigame (they suspend the field VM by design), nor frames under a
player-owned modal (name entry, a shop).

A **long fight** is not an endless one. A battle actor's HP or MP moving
is progress, and a fight in which none moved for a whole window is endless
however it started. A fight with one moving in the window's last quarter,
against a monster side holding more than `LEGAIA_SOAK_BATTLE_HP_POOL`, runs
on: a random pad chips about 200 a round off Cort's 50000 HP, and every such
soak of `chitei2` read as a hang at whatever state the clock hit. The
end-of-action gate `0x5A` is no progress signal, since mid-round it passes
inside one tick. Below the pool the clock alone decides, because a fight
that runs long on wrong damage (a summon hitting for 1) still moves HP.

`control_starved` is the detector for a script going round. The softlock and
script-stall clocks restart whenever anything moves, so a conversation that
reopens its own question, or a cutscene that cycles its PCs, passes both for
as long as it likes. Its clock restarts on a free-roam frame, on a scene
change, and whenever the modal timeline, its dialog panel, the first helper
or the inline runner stands on a PC this stretch has not seen - a linear
scene still playing, the ending's credits among them, is not starved. The
presses must be in the window and still arriving in its last quarter: a text
box waits for its confirm for as long as it takes. A conversation whose
picker has one way out is starved only until the policy picks it, so a
finding there is first a question about the stream: a picker whose *every*
option returns to it is the defect, one whose first option does is not.

`confined` is measured with the walk controller rather than predicted from
the collision grid: the controller's leading-edge probes let a player rest
on sub-cells a flood of the grid calls walled, and a seat it calls open can
be shut by an actor.

`door_loop` ignores a change made under a held direction. A two-way stair
sets the player down one tile from the door back, facing away from it
(`kor4` and `koin4`: each `0x3F` names the tile next to the other's pad), so
a direction held across the arrival walks straight back in.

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
fires, a bounded delta-debugging pass (`LEGAIA_SOAK_MINIMIZE` attempts). A
softlock is reduced under the neutral-pad control (`min_distinct = 1`), so the
input that only fed the frozen window drops out; its replay records that in a
`# soak-min-distinct` header. A `control_starved` finding is reduced only
ahead of its window: the window is evidence as the policy pressed it, and a
stream cut down to confirming one looping option starves on a healthy
conversation too.

The neutral-pad control has one limit: under it, any screen that waits
for a press reads as frozen. A softlock on a *stale* screen - one no press can
move - then reduces to the same screen merely waiting, which keeps the
signature and still fires once the stale screen is fixed. `edlast`'s credits
records were such a case: the reduction cut the press that reloads to the
title, and the first records screen idled under the same signature. Such a
finding is reduced with `LEGAIA_SOAK_REDUCE_LIVE=1`, or cut by hand to the
windows that walk the defect's path, and checked both ways (below).

The replay format carries no scene field, so the start scene and seed ride in
header comments (`# soak-scene`, `# soak-seed`, `# soak-signature`) that
TOML ignores. A replay recorded under a non-default starve window carries it
too (`# soak-starve-frames`), and is judged by it; so does one recorded under
a non-default endless-battle threshold (`# soak-battle-frames`). Every replay names the
session configuration it ran under (`# soak-arming = "host"` or `"bare"`,
with a `-retail` suffix for a run under the hosts' retail mode);
one without the tag predates the hosts' arming and replays bare, so a fixed
finding recorded before it still replays the input that once raised it.

A run plays on the players' CD timing, a console's in field and battle
(`native::play_cd_timing`, which the `LEGAIA_FIELD_CD_TIMING` /
`LEGAIA_BATTLE_CD_TIMING` overrides reach), and its replay names it
(`# soak-cd-timing = "field=console,battle=console"`). A replay without the
tag was recorded on PCSX-Redux's, the engine's own default, and replays there.
A pad tape is the input of the frames it was recorded over: under another
machine's CD response time a voiced frame spans other vsyncs, the same pads
land on other frames, and the run leaves the path the finding took. Replayed
on a console's, eight of the fixed tapes drift: `cave01_come_with_me_player_walk`
walks into a third fight its tape never met, and
`retockin_monster_curse_folded_as_capture` wins its fight and stops
`4688` frames short of the frame its finding guards, with a `menu_stuck` its
own run never raised. A fixed finding cannot be recorded again (its defect no
longer reproduces), so a tape keeps the timing it was made on.

## Running

```bash
# the fixed-budget gate: a few scenes + the five minigames, asserts no panic
cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_smoke

# the expansion runs: the fixed budget, then the long form
cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_expansion
LEGAIA_SOAK_EXPANSION=1 LEGAIA_SOAK_SEEDS=24 LEGAIA_SOAK_FRAMES=12000 \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_expansion -- --nocapture

# a long soak (report-only unless LEGAIA_SOAK_STRICT=1)
LEGAIA_SOAK_SEEDS=30 LEGAIA_SOAK_FRAMES=18000 LEGAIA_SOAK_JOBS=8 LEGAIA_SOAK_TAG=big \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_long -- --nocapture
```

| variable | meaning |
|---|---|
| `LEGAIA_DISC_BIN` | required; every disc-gated test skips and passes without it |
| `LEGAIA_EXTRACTED_DIR` | extracted tree to read (falls back to `extracted/` in the workspace or the nearest ancestor that has one - a worktree finds its enclosing checkout's - then to the disc image itself) |
| `LEGAIA_SAVES_LIBRARY` | save library the `@<save>` runs and replays read (falls back to `saves/library/` up the tree the same way) |
| `LEGAIA_SOAK_SEEDS` / `LEGAIA_SOAK_SEED_BASE` | seed count and first seed |
| `LEGAIA_SOAK_FRAMES` | frames per run |
| `LEGAIA_SOAK_SCENES` | comma list of scenes / pseudo-scenes instead of the full set |
| `LEGAIA_SOAK_SHARD` | `i/n` - run every n-th scene, to chunk a long soak across invocations |
| `LEGAIA_SOAK_JOBS` | worker threads |
| `LEGAIA_SOAK_TAG` / `LEGAIA_SOAK_OUT` | report directory name / base |
| `LEGAIA_SOAK_SOFTLOCK_FRAMES` | softlock and script-stall window |
| `LEGAIA_SOAK_STARVE_FRAMES` | `control_starved` window (default 5400) |
| `LEGAIA_SOAK_BATTLE_FRAMES` | endless-battle threshold |
| `LEGAIA_SOAK_BATTLE_HP_POOL` | monster HP left above which a fight still landing actions is long, not endless (default 20000) |
| `LEGAIA_SOAK_HANG_SECS` | single-tick watchdog |
| `LEGAIA_SOAK_MINIMIZE` / `LEGAIA_SOAK_CONFIRM_MAX` / `LEGAIA_SOAK_NO_CONFIRM` | reduction budget per signature / signatures confirmed / skip confirmation |
| `LEGAIA_SOAK_SAVE` / `LEGAIA_SOAK_CARD` | play every run from that card save / read saves from that library card |
| `LEGAIA_SOAK_NO_ENCOUNTERS` | disarm the random-encounter roll (a triage control: a battle that still starts is scripted) |
| `LEGAIA_SOAK_RETAIL` | soak under the hosts' retail mode (`--retail`, the play page's retail mode): the options screen's engine knobs pinned (`OptionsState::pin_retail`) and every fidelity toggle pinned (`WorldToggles::pin_retail`), so `retail_deviations` is empty. Each pad word is held for three frames, since the field reads the pad once per game pass |
| `LEGAIA_SOAK_BARE` | skip the hosts' faithful-play arming and soak a bare `BootSession` (simplified talk, candidate-centre walls, walk-through NPCs) |
| `LEGAIA_SOAK_EXPANSION` / `LEGAIA_SOAK_PACK` | `soak_expansion`'s long form / the pack its runs activate (default `packs/sample`) |
| `LEGAIA_SOAK_REDUCE` / `LEGAIA_SOAK_REDUCE_SIG` / `LEGAIA_SOAK_REDUCE_OUT` | `soak_reduce`: reduce a saved replay again, towards that signature (default: its recorded one), into that file |
| `LEGAIA_SOAK_REDUCE_LIVE` | reduce a softlock with the pad live in its window instead of under the neutral-pad control (below) |

The headless engine ticks far faster than real time, so a
soak is bounded by the minimiser, not the runs. Chunk long soaks with
`LEGAIA_SOAK_SHARD` to keep each invocation short.

Overflow and debug-assertion coverage comes from building the same test with
the checks on, into its own target directory:

```bash
CARGO_TARGET_DIR=target/soak-checked \
CARGO_PROFILE_RELEASE_TEST_OVERFLOW_CHECKS=true \
CARGO_PROFILE_RELEASE_TEST_DEBUG_ASSERTIONS=true \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_long -- --nocapture
```

## Reproducing and triaging a finding

```bash
LEGAIA_SOAK_REPLAY=target/soak/big/replays/<slug>.replay.toml LEGAIA_SOAK_TRACE=60 \
  cargo test -p legaia-engine-shell --profile release-test --test integration soak_harness::soak_replay -- --nocapture
```

`LEGAIA_SOAK_REPLAY` takes a file or a directory of them. `LEGAIA_SOAK_TRACE=N`
prints a state line every `N` frames - mode, scene, holder, player position,
the bytes at every live script context's PC, scripted NPC glides with their
targets, and in battle the action state, frame timer and every actor's HP /
display / accumulator / target / playing clip `+0x1D9` (`C`) - plus each distinct script body a timeline or helper
runs, once, as hex (the first `LEGAIA_SOAK_TRACE_BYTES` bytes, `0x400` by
default). `LEGAIA_SOAK_TRACE_NPC=<slot>` adds that placement's position to
every line, walking or not, which is how to find where an actor stood before a
walk started. `LEGAIA_SOAK_TRACE_WALLS=1` adds the wall bits of the 9 x 9 sub-cells
around the player (`#` wall, `@` the player) - what a walled-in landing is
walled by - and the body-probe candidates within two tiles: the placement
centres (`bodies[..]`) and the solid prop boxes (`props[..]`, `m` moving,
`s` static, `x` exempt), so an `A` in the direction probes names its actor. The inline runner's record (an NPC talk, a prop record) is
dumped with the script bodies, and a roster line prints whenever a member's
level, base maxima or live maxima move - the frame a level-up or a stat item
landed on. The trace goes to the terminal only; it is never written into a
report.

A useful first question for any `softlock` or `script_stall` is whether the
input matters at all: `LEGAIA_SOAK_MIN_DISTINCT=1` with an all-neutral replay
is the control.

`soak_reduce` runs the minimiser over a replay that already exists: one
whose first reduction ran out of budget, or a run that should pin a
different finding than the one it was written for (a value check that fires
six thousand frames before the symptom it was caught by).

A fix is checked both ways. The replay must stop firing on the fixed engine,
and it must still fire on the engine without the fix under the harness as it stands - a detector that changed since the replay was written can leave
it passing for the wrong reason.

## Fixtures

[`scripts/replays/soak/`](../../scripts/replays/soak/) holds reduced replays
of open findings - pad input only. `soak_fixtures` parses every one without a
disc and, with one, replays each and reports whether it **still reproduces**.
It never fails on a fixture that stopped reproducing: that is the signal a fix
landed, and the fixture then moves to `fixed/`.

An open finding's replay stays here until its fix moves it
to `fixed/`.

[`scripts/replays/soak/fixed/`](../../scripts/replays/soak/fixed/) holds the
closed findings as regressions. `soak_fixed_fixtures` replays each and fails
if its recorded signature fires again. An `@<save>` replay whose card save does
not load runs no frames and so proves nothing: with no save library found at
all it is reported as a skip and listed at the end, and with a library that
lacks its card or save it fails. A `# soak-expect-max-battles = N`
header also bounds the battles the replay may open, since a loop that stops
signing as `battle_loop` could still fight twice. A fixed replay's `frames`
may run past the finding frame, so the check covers what happens after it -
the town0c bee beat's replay runs through the lost fight and the field
return. Only the recorded signature is asserted: a replay reduced under the
neutral-pad control (`# soak-min-distinct = 1`) that now idles somewhere
new still reads as a softlock there, which is the control working, not a
regression.

| fixed replay | finding | what closed it |
|---|---|---|
| `town0c_scripted_battle_loop` | the Rim Elm bee fight re-fired on every return | the touch-resumed beat ends at its `0x21`; the system script sits out a held player and the battle intro |
| `town0d_dual_player_walk` | two first-talk records walked the player at once | a playing timeline steps only the placements it addresses |
| `rugi_npc_walk_from_hide_box` | a placed NPC walked in from the off-map hide box | a spawned record's `4C 51` seat is published before a same-slice `C7` walk |
| `urudre3_npc_walk_from_hide_box` | the same, for a seat poked in an earlier op of the slice | any cross-context poke that moves an actor is published at once |
| `bylon_party_actor_from_hide_box` | a party actor walked in from the hide box | `4C 37` copies the player onto the actor (the host hook answered "no player") |
| `urudre1_player_seat_dropped` | a scripted player walk ran 8000 units, then free roam resumed on a camera spot | a record's `A3 F8` / `CC F8 51` seat takes the player arm |
| `town0d_tetsu_picker_loop` | a conversation looping on its first picker option read as parked | harness: the digest counts timeline slices and the panel position |
| `vell_attack_short_step_park` | an attack approach parked a short step from its target | `+0x3C` is the per-frame body pair |
| `taiku2_hp_bar_absorbing_park` | the `0x51` bar-drain gate parked on an absorbing HP-bar pair | the restaged action clip replays |
| `station3_door_of_light_head_define` / `conc3_door_of_light_head_define` | a Door of Light used where the region record stores an all-zero return triple warped to `init_data` and failed the scene entry | a travel word inside the TOC header rows is a miss (`World::drain_staged_menu_warp`) |
| `jouinb_long_scripted_walk` | a scripted player walk across most of the map outlasted the stall window | harness: a walk op still stepping is progress |
| `ropeway_player_parked_on_gondola` | Octam's first-arrival cutscene (`ropeway` `P2[6]`) ended with the player seated on the gondola (`A3 F8 24 1F`), unable to step off in any direction | only the scene-init sweep's placements collide: the walk controller's candidate gather `FUN_801CF754` walks the `+0x0C` actor list, and the window sweep's placements (the gondola among them) live on `+0x24` |
| `edlast_ending_soft_reset` | after the credits' press the party stood in `edlast` with no way out | `49 0C` runs slot `0x33`, the return-to-title soft reset, instead of closing at once |
| `koin2_fatal_decision_stone_party` | a fight sat in Fatal Decision's capture band for 18000 frames | the `0x5A` wipe scan reads the packed `+0x16E` (`status_word`), so a petrified party wipes - the caster had been re-seeded forever |
| `map01_overworld_beat_walk_never_steps` | `urudre2`'s hand-off beat on `map01` walked two placements with `C7` and parked on `B3 12 0A` for good | the world-map arm steps cross-context walk legs, as the field arm does |
| `jouine_camera_glide_pan` | `jouine` `P2[16]` parked on `4C CD` for longer than the softlock window | harness: the camera glide countdown is in both digests - the pan is about 2200 frames and is the shot moving |
| `opurud_field_save_zeroes_party_records` | `opurud+rt@PRO-00` lost records 1 and 2 on its save / load round trip | a field save keeps the records; actor mirrors fold back only in a battle |
| `conc3_ambient_walker_seat_snapback` | a cutscene walk ran from the walker's off-stage wander box across the whole map | an ambient walker adopts the live seat a script's `0x23` writes; it had re-published its own stale coordinates on its next step |
| `balden_fishing_exchange_pad_dead` | the prize list opened from the pond's hub menu answered no pad input | the engine steps the list off the pad edge (state `0x78`'s keys) |
| `bubu2_bag_stack_past_99` | `bubu2@...:PRO-07`: a battle grant raised a held stack of 99 to 100 | every bag grant (drop, steal, refund, prize, shop, unequip) goes through the retail add, which caps a merged stack at 99 |
| `jouina_final_heal_readout_overshoot` | `jouina@...:PRO-01`: a member downed and Final-Healed by one enemy hit parked the `0x51` bar-drain gate | the Final Heal sweep re-syncs the readout before its revive seed; the killing hit's undrained remainder had stacked above max HP |
| `retockin_monster_curse_folded_as_capture` | `retockin+rt@...:PRO-04`: a monster's Curse took a party member off the field and parked the `0x51` gate | a capture roll downs only a monster seat; the boot catalog resolves Curse's `0x40` to the disc-free demo "Reseal" capture |
| `tower_floor_door_glides_ignored` | `tower@PRO-10`: a floor door set the player down inside the far door's doorway, walled on every side | a touched object's record plays its cross-context compass walks on the player (`B7 F8` / `C1 F8`) as legs it runs on past, and the out leg carries the player clear |
| `town0d_tetsu_talk_never_ends` | `concend+talk`: Tetsu's conversation in `town0d` restarted from its greeting on every way out, "Nothing in particular." included | a touch-resumed placement context ends at the parking byte after a dismissed box, as the inline runner does |
| `izumi_spring_question_never_ends` | `izumi`: the spring asked "Do you wish to drink this water?" again after either answer, for good | a prop record ends at the parking byte after a dismissed box too |
| `map01_life_water_live_max_stale` | `map01@...:PRO-01`: a Life Water under a Max HP +10% accessory left the live maximum one short of the base's rebuild, and the next battle healed past it | a stat-up item raises the base window and the live maxima are rebuilt from it |
| `edlast_ending_unequip_live_max_stale` | `edbalden+rt@...:PRO-00`: the ending's scripted unequip left a Max HP +10% on a record whose accessory was gone | the aggregator pass every equipment change runs rebuilds the live maxima with the ability bits |
| `map01_door_of_wind_carries_cupboard_run` / `map02_door_of_light_carries_conversation` | `chitei2+talk@PRO-03` / `ropeway2+talk@...:PRO-02`: a cupboard or a conversation opened while a Door's travel art ran, and its record parked in the overworld for good | a scene load drops the departing scene's conversation and prop runs with its actor list |
| `jouind_ledge_hop_walled_landing` | a diagonal step-up hop under Right+Down set the player in the corner of a raised pocket at (2880, 2886), every direction walled and no step left to hop out | retail tests no landing (`FUN_801d1878` checks only `2s` / `3s`, the arc runs no collision); the port's landing guard (`WorldToggles::hop_landing_guard`, an enhancement, off under `pin_retail`) refuses a hop no step could leave |
| `chitei2_cort_long_fight` | `chitei2@...:PRO-02`: a random-pad fight against Cort (50000 HP) outlasted the 18000-frame window and signed as a hang at whatever state the clock hit | harness: a fight still moving HP / MP against a monster side above the HP pool is long, not endless |
| `edlast_credits_end_takes_a_held_confirm` | `edbylon@...:PRO-01`: the credits ended parked on their last loop for 1800 frames | not an engine defect: the loop polls a held Circle / Cross and the policy only tapped; the policy holds a polled button, and the replay (holding Cross) pins that the engine leaves on it, into the `49 0C` soft reset |
| `jou_level_up_bakes_accessory_into_base` | `jou@...:PRO-01`: Noa, wearing Max HP / MP +25%, levelled to base 2691 / 446 - her boosted live maxima plus the growth - and the live maxima no longer matched the aggregator's rebuild | a level-up grows the base window and the aggregator rebuilds the live maxima from it |
| `genesis_resume_previous_scene` | `xp:genesis_1f+rt`: a save made on the pack map came back from its load naming the map's base scene (`tower`) as the previous scene instead of the scene the party came from | the resume re-enters the pack map over its base scene, which is a scene change; the save's own previous scene is restored after it (`BootSession::resume_save`) |
| `jouina_terra_summon_hits_for_one` | `jouina@PRO-10` under a 7200-frame battle window: Noa's Terra summon hit each Bio Castle Freed for 1, and the fight outlasted the window | every player cast's summon body is its own `summon.dat` record (`FUN_80054CB0(record, 4)` from `FUN_801F19EC`); no summon rolls an MP-scaled placeholder - see [summon-readef.md](../formats/summon-readef.md#the-stat-head-is-the-summon-body) |
| `teien_mist_question_cursor_carried` | `teien+rt`: after a No, the Mist question (`P2[5]`) asked again with the cursor still on No, so a confirm with no Down took No again and the question never let go | every line load seats the option cursor on the `4C E0` preset, else row 0 (`FUN_80039B7C` `0x80039F88..0x80039F98`); a box carried over a `0x24` had kept its old cursor - see [mes.md](../formats/mes.md#the-option-cursor) |
| `vell_bridge_grass_envelope_never_latches` | `vell+talk`: Yes to the Fertilizer on the Bridge Grass (`P0[1]`) parked the examine on `AD 01 0B` for good | the record's own context and the object's channel share the envelope words (`+0x62 & 0xFC00`, `+0x10 & 0x1000`), so the spin sees the ADVANCE latch `FUN_80020740` raises when the lanes drain (`0x80020A78`) - see [field-ambient-fx.md](../subsystems/field-ambient-fx.md#a-record-that-drives-its-own-objects-morph) |
| `son_nook_seat_through_culled_npc` | `son+talk`: a talk seat in the camp's wall nook left the player `confined` | harness: the seat floods count culled placements as solid (the camera had not yet followed the seat) |
| `kor3_warp_pad_parks_on_capped_screen` | `other7+rt@...:PRO-09`: the anti-hang cap ended `other7`'s modal `49 0A` with its screen up, and in `kor3` the Sol Tower warp pad's `49 04` read that stale screen as its own and parked for good | a record the cap ends takes the op-`0x49` screen it opened with it (`World::drop_capped_op49_screen`); retail has no cap |
| `town01_hardcore_spar_item_lesson` | `town01+rules=hardcore`: Tetsu's sparring tutorial held its Item lesson for good, the Item chip refused by the hardcore rule | hardcore leaves the tutorial's Item lesson its window (`command_ring.rs`) |
| `town01_spar_item_lesson_under_pack_challenge` | `xp:town01+seat=spiral-circuit`: with the sample pack's Bare Hands challenge armed ("win your next battle with no items"), Tetsu's spar refused the Item chip and held its Item lesson for good | the sparring tutorial is no challenge's battle: its formation reads as none to the challenge checks (`World::expansion_battle_formation`), as hardcore already leaves it the Item lesson |
| `edlast_soft_reset_screen_survives_continue` | `edlast+rt`: after the credits' records screen reloaded to the title and the card's save was continued, the next credits' `49 0C` parked for good, and the records kept drawing | the title's card load and New Game drop the op-`0x49` screen and park (`World::drop_field_submode_screen_for_title`): retail reaches the title through the executable reload (`FUN_80017714`), which takes the field overlay's actor pool and `_DAT_8007B450` with it |
| `cave01_come_with_me_player_walk` | `cave01+talk`: "Come with me!" parked on `A3 F8` for longer than the stall window | harness: a player walk the context armed (`walk_wait`, `player_glide`) puts the player's motion in the stall digest, whichever op waits on it - `C7 F8 C1 6D 33` from a far talk seat is some 2000 frames |
| `town0b_boss_rush_intermission_unread` | `town01+rules=bossrush`: the party stood in `town0b` under the intermission for 1800 frames while the cursor moved and supplies were bought | harness: the progress digest reads the Boss Rush screen, and the policy confirms a planned row |

The field-side fixes are described with their retail evidence in
[`script-vm/engagement.md`](../subsystems/script-vm/engagement.md);
the stat-up item's in
[`item-effect-table.md`](../formats/item-effect-table.md#stat-up--buff-items-class-567).

<a id="what-it-cannot-detect"></a>

## Limits

- **Visual or audio wrongness.** No frame is rendered and no sample mixed; a
  scene that draws garbage or plays the wrong track while its state advances
  reads as healthy.
- **Retail divergence.** Every detector is an internal-consistency check. A
  battle that resolves with the wrong damage, a door that lands on the wrong
  tile, a script branch the port takes and retail does not - all look like
  progress. The parity oracles own that question.
- **Anything past the first finding in a run.** A run stops at its first
  fatal finding (panic, tick error, softlock, stuck menu, endless battle,
  drop to title), and at a game over.
- **Deep progression.** A plain run starts from a New Game party in the
  scene it names, and a New Game party loses most late-game encounters; the
  harness does not cheat past that (the HP-bar pair makes a bare HP top-up a
  false softlock of its own). An `@<save>` run brings the save's party and
  flags instead, but only the states the library card holds.
- **Host drift.** The harness mirrors the host duties listed above; a duty a
  real host performs that the list does not name is invisible here, and one
  the harness performs that a host has dropped is masked.
