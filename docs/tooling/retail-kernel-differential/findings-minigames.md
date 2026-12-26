# Kernel differential findings: minigames

Part of [the retail kernel differential](../retail-kernel-differential.md): the slot machine, Baka
Fighter, the dance hall, fishing, the Muscle Dome and the tile board. Each entry states what
retail's routine does and, where a run exposed one, the defect in the port. The defects are fixed
unless the entry says that the port differs on purpose. A name in parentheses is the test under
`crates/retail-exec/tests/`.

## Slot machine

### Reels and payouts

The kernels of PROT 0975:

| Rule | Port's defect |
|---|---|
| A reach stands until its jackpot lands, and hot mode ends on a one-in-150 LCG draw | Every resolved win ended both |
| The winning line is the one with the highest symbol id | Took the best payout |
| The stop's budget can leave the reel short of its landing row | Always reached it |
| The frame draws the LCG once, so a landing depends on when the stop is pressed | No draw |

The payline pass `FUN_801D3380` matches, and so do the LCG, the landing search, the marquee blits
and the faces and shades of the reel renderer `FUN_801D0FA8`.

### State machine

`slot_machine` runs `FUN_801CF0D8` for whole sessions, frame by frame from its state `0`, on a
generated pad script.

- State `1` bets on Square, Cross or Circle (`andi 0xe0`). The port took Cross alone.
- State `1` ignores the pad and the coin gate for thirty-two frames while `DAT_801D3794` runs
  down. The port had no entry fade.
- The routine discards a `rand()` at its head, so a feature roll depends on when the bet is
  placed. The port did not draw it.
- State `0`'s own frame draws the LCG and steps the frame counter. Without it every landing was
  one draw early and the tally paid on the other frame parity.
- The frame that drops state `4` back to idle does not read the submenu edge or the coin gate. The
  port read them a frame early.

### Marquee

`FUN_801CFFF0` fills the round pips from the right, so one round owed lights the pip at column
`0x40`; the port lit them from the left. It places a payout figure's units digit unconditionally,
where the port dropped it from a negative figure. The init `FUN_801CEC94` expands the message bank
as `parse_messages` reads it, with each texel the nibble times four.

## Baka Fighter

### Combat and rounds

The combat tick `FUN_801D3F44` and the round state machine `FUN_801D3468` run whole rounds at a
time in the pool walk's order.

- The opponent throws only in answer to the player's commit, and does not see which attack it was.
  The port's opponent committed on a cooldown of its own, and the player could read its clip and
  counter it. The "cooldowns" that those arms store are the rumble levels, and pace nothing.
- An exchange continues past the booking. In the port it ended there, so an attack's second strike
  never landed and a struck fighter's pad was never masked.
- The hit streak clears when a reaction clip ends. In the port it climbed across whole rounds and
  every later hit paid its bonus.
- The player cannot throw during the round banners. The push-back, the camera's follow and the
  rumble had no port.

### Round state machine body

`baka_fight` runs the body on an undecided exchange from random seats: actor X either way round,
HPs below zero, both latches, the untouched flag and the trace word. The facing order, round
clock, HP floor and result tail match, PERFECT!! included. The facing comes from X. The port
derived it from the seat, and the whole-rounds walk stood both actors at X `0`, where the equal-X
answer faces the player the wrong way for every duel. The walk stands them where the round setup
does, and compares X, the facing words and the yaw.

### Pause gate

Only a tick that runs its logic half writes `DAT_801DBEC4`. The player's tick raises or drops it
on the idle clip (`0x801D47FC..0x801D4824`), and either fighter's drops it on a knockdown latch
(`0x801D4828..0x801D4848`). A tick on the draw-only exit, with the cabinet off the duel state,
leaves it. The cabinet zeroes it on the way into the duel state (`0x801D05E4`), so no pause press
reads an old value. The port derived the gate from the live motion.

### Damage

`FUN_801D3B18` (`baka_leaves`) runs the same arithmetic for a special as for any attack: a power
of `0` leaves the streak term `(streak - 1) * 0x40`, taken off a struck seat with HP left. The
port zeroed a special's damage. No duel reaches this, since the special is thrown at a seat
already at `0`.

### Round score

`FUN_801D2A28` matches, but its inputs were not connected: no host installed the two bonus tables,
the match bonus row was never seeded and the running total never reached the cabinet, so neither
secret opponent could appear. Retail scores only the player's round win, from the player's HP.

### Cabinet

`FUN_801CF388` runs over whole sessions from boot through the secret rungs and the all-clear, with
its widget emitter `FUN_801D5ED0`, the title card, the round banner, the announcer, the arena and
HUD passes and the full-screen fade logged (`baka_cabinet`).

- State `0x38` draws a "FIGHT!" card before every round. The port had none.
- The "NEXT GAME / PAY OUT" sheet is drawn inside its arm, between the cursor step and the
  confirm. The port drew it a frame early, on the frame the state is entered, and dropped it on
  the confirm frame.
- The exit state fades to black (`FUN_80024EE4(0, 2, ..)` at the exit clock times six,
  `0x801D1F38..0x801D1F70`). The port had no fade.
- A won secret rung clears its override. In the port the ladder served the same secret opponent
  again with the stage frozen.
- The round index restarts with each match. The port carried it across, so a secret rung's
  first-round intro never played.
- The tally state holds two seconds after the drain. The port left on its first frame.
- The pause menu opens only while the player stands idle. The port opened it in the middle of an
  exchange.
- The scene suppress, two menu latches and the shutout tally were a frame late or inverted in the
  port.

Every other callee agrees.

### Announcer

With the clip starter's hook raising the CD-XA word `_DAT_8007BC20` as the real starter does, the
two opening lines play one after the other. The port started both on one frame, so the second
replaced the first and channel `0x0A` never sounded. Beat `0xFB` holds at full black while a line
plays, where the port moved on.

### Banners and sprite actors

`baka_chrome` calls each routine as its caller does, with the widget emitter, the announcer and
the tint hooked.

- The intro title card `FUN_801D59D4` flashes its subtitle for four frames in the colour word
  `0xFF`, red alone. The port used white.
- The draw callback `FUN_801D67F0` reads the fade level unsigned and takes a plain `>> 4`. The
  port rounded up before the shift, so most frames were one step too bright.

The round banner `FUN_801D5C7C`, the all-clear announcer `FUN_801D21FC`, the impact pair
`FUN_801D4DF8` and the all-clear fighter's tick `FUN_801D6F18` match. So do the result banners,
the help panel `FUN_801D6CBC`, the cameo animator `FUN_801D6310` (`baka_cameo`) and the pack walk
`FUN_801D4C50`.

### Developer tools

No shipped play reaches these two.

- The keyframe editor `FUN_801D4FC8`, run one tick at a time over its globals, both actors and an
  action table, installs or removes a keyframe only when the edit flag changes across the dev menu
  `FUN_8002B984`. That routine ships as an empty stub, so it never does. The port did it whenever
  the frame cursor moved. The wrap at `0x11` is the fighter cursor's, tested unsigned, so a cursor
  stepped below zero lands on `0`; the port applied it to the action cursor. The frame cursor
  resets at `count - 1`, where the port reset past it.
- The dump `FUN_801D553C` prints every action record's eight leading words and each live
  sub-keyframe. The port printed two columns.

## Dance hall

### Judging and feeds

The handler `FUN_801D1358` runs with its award routine over whole songs for every dancer.

- Below the song's states the handler runs whole and only the award answers nothing. The port
  stepped the clips alone there, so a dancer the lesson sent back to its count-in danced on to her
  clip's end instead of idling at once.
- A chain closes when the cursor's count equals the lane's. The port also closed one whose cursor had
  passed a lane that dropped.
- Only the latch and the move clip limit a dancer's presses. The port allowed one press a beat, so
  rivals scored about a fifth low (a hands-off qualifier's two rivals `245` / `208` against `295`
  / `253`).
- A Circle miss does not count one, the feed's schedule stops through move clips, and it moves
  with no stock.
- In free play the rivals follow the lead's gauge, the Disco King's schedule runs past the table's
  end, and his loop-named moves do not lock him.

### State machine and song clock

`FUN_801CF470` runs whole songs from the clocks' reset to the results, with the dancers ticked
behind it (`dance_floor`). The port's clock matches. The defects were in what the hosts did around
it:

- The song-end test reads the mode alone (`0x801D00D4..0x801D00FC`), and only the how-to is short.
  The door entry opened every mode on the short song, so a contest ended fifteen seconds early.
- The hall runs a game frame every third vsync on a delta of three. The hosts ran one every vsync
  on a delta of one, so the judge read the phase three times as finely, a rival's feed took three
  turns for one, and rivals closed on different totals.
- State `0xB`'s spawn and state `0xC`'s first add fall on separate frames. The port ran both on
  the frame that reached the song limit, so the finale started two game frames early.
- The wipe's pause flag `DAT_801D5130` stops the judging at `0x349`. It had no port, so rivals
  went on scoring to the results.
- The song belongs to the mode (`0x801CFAC0..0x801CFB80`), and free play rotates three by a
  counter in the save. The port picked it by length.

### Dance lesson

`FUN_801D0750` (`dance_tutorial`) runs whole over the hall's data window. It is the mode's
controller, where the port had only a caption script.

- Its two free-dance steps wait on `900` units of the frames-danced word `DAT_801D5150`, which the
  hall's state `10` raises. The port waited on `900` points of score, which both steps clear on
  every frame.
- It holds the song timer, raises the load gate that refuses presses while the Disco King talks,
  restocks the triangles and sends the hall back to its count-in.
- The triangle window `DAT_801D5144` is stepped by the lesson's practice step alone. The port
  decayed it every frame of every mode, and the whole-song differential had been patching retail's
  word to agree. `dance_floor` reads retail's own word, with the miss window and the frames
  danced.

### Beat track and HUD

The beat track `FUN_801D2524` (`dance_hud`) opens its draw area through column `x + 0x50`, since
the `E4` corner is the last column drawn; the port cropped one column short. It lights its second
note while the human's closed chain flashes (`DAT_801D558C`), a word that nothing in the port
wrote.

These match: the HUD driver `FUN_801D231C`, the count-in banner `FUN_801D2D98`, the hit sting
`FUN_801D3D78`, the floor spawner `FUN_801D0190` (`dance_spawn`), the sprite-part emit
`FUN_801D387C`, the face stamp `FUN_801D03C4` (`dance_parts`) and the teardown `FUN_801D414C`. The
entry `FUN_801CEF54` stages what `dance_scene_entry` records. The displayed-note helper carried
the CPU feed's tag without the feed's schedule.

### Floor pass

`FUN_801D2A10` asks the kind-1 tile table about the neighbour cell that the tile record's `+6` /
`+7` delta points at. The port asked about the spawn cell. The shipped hall's marker tiles carry
zero deltas, so its ten markers are unchanged. The floor's other pass, `FUN_801D3A2C` /
`FUN_801D6BBC`, is a kernel of its own: it runs the columns in the outer loop over end
coordinates, tests the neighbour's block bit and raises the actor's `+0x10` bit.

## Fishing

### Lure tick

`fishing_lure_tick` runs `FUN_801D26CC` whole from its entry, cast by cast through its `+0x22`
states, against `PondSession::tick` on one pad script. The rod actor `FUN_801D1C5C` runs ahead of
it, and the hooked fish, the cadence recogniser and the record are live beneath it.

- The fish ticks on its strike frame, because the hook arm's word opens the tick's gate in the
  same pass. The port's fights ran a frame behind retail's `rand()` stream.
- A hooked frame still takes the band segment's strike draw and discards it. The port drew none.
- The rod's bend clamp is the bound less twice the fish's surge. The port stored the bound, on a
  note that the surge word stayed zero.
- A cast that lands inside `0x136` is an empty line on its landing frame. The port waited a frame
  in the water.

The lure's flight and its movement in the water, with the tail's record, replace what the port had
reconstructed: the record is the lure's distance from its spawn point, and line comes in per press
and not while the button is held.

### Cadence recogniser

`FUN_801D3DB4` walks the ring in its own way. It passes over one slot that does not match between
two steps, spends the template's window as a budget over visited slots, matches within nine frames
rather than ten, and leaves the last-button latch unwritten on a match.

In the waiting arm of `FUN_801D26CC` (`0x801D3198..0x801D382C`) the recogniser is called only from
inside the band body, so its ring stands still through a held band. The port ran it every frame.
The strike draw is taken every frame, held or not, and the countdown runs on below zero at a short
line.

### Power meter

The meter of `FUN_801CF3BC` state `0x14` steps `0x20` per frame-step from zero. The hosts ran it
at four times that. The session machine's meter entry matches.

### Hooked fish and line

The hooked fish `FUN_801D4004` with the gauge's reel arms matches over whole fights at every
species, rod and frame step. The line's clip `FUN_801D56E4` matches `clip_segment_2d`
(`fishing_line_clip`) over random segments against random rectangles and the line's own, read off
the scratchpad halfwords `0x1F800388..0x1F80038E`.

The line actor `FUN_801D4948` fires the catch celebration's stages off a stage word. The stage cue
plays on the arm's second frame and not with the bursts, each stage runs once at any frame step,
and the arm hands back to the tracking sub-state.

### Result, tackle and panels

- The result actor's draw `FUN_801D67BC`, run to its part loop, keeps the low halfword of each
  scale product. The port grew past `i16`; no hook strength reaches a scale that wraps.
- The driver's tail clears the hook banner's timer on every frame that the reel-in timer runs. The
  port cleared it once, at the landing.
- The tackle screen `FUN_801D0F5C` (`fishing_tackle`) draws an equipped lure's count in the row's
  highlight ink, because the numeral draw reads the ink word that the name left. The port drew it
  plain.

The segment projector `FUN_801D5C2C`, the pre-hook readout `FUN_801D2050`, the bring-up
`FUN_801CF070`, the help panel `FUN_801D72A0`, the centred caption `FUN_801D73B8`
(`minigame_panels`), the sky strip `FUN_801D24EC` (`fishing_sky`), the prize gate and the reel
decoder match.

## Muscle Dome

### Contest

The arena re-entry `FUN_801CEA6C`, the leg's rows `FUN_801D1184` and the settlement `FUN_801D0F60`
match the port's `DomeContest` over whole contests. The state around that arithmetic differed:

- The arena copies the `0x2000`-byte SC block out on first entry, and settlement copies it back,
  keeping only the lead's `+0xE8` / `+0xEC`. The port kept the legs' HP, items and gold, and an
  Expert or Master fighter's stripped gear never came back.
- The arena only reads the prize latch `0x6CB`. The lobby's winner's scene sets it after testing
  it. The port set it itself.

The contest-start restore `FUN_801D0ED8` and the leg staging `FUN_801D1510` match.

### Contest hub

`FUN_801CF870` (`muscle_hub`) matches `FirstVisitHub::tick` frame for frame through a first visit.
Retail has a fault that the port does not reproduce: arm `0x15` steps the state once when its hold
runs out and once more for a skip press on that same frame, which leaves the hub on an arm it does
not have ([the hub's arms](../../subsystems/minigame-muscle-dome.md)).

### Fishing and Muscle Dome HUDs

The fishing HUD's sprite path (`fishing_hud`) and the Muscle Dome hub's (`dome_hud`) run into a
packet buffer and ordering table and match the port's primitives packet by packet: the shared
emitters, the digit fields, the banners, the gauge bars, and the hub's ROUND banner and course
card.

## Tile board

### Walk machine

`FUN_801EF2B0` reads the cell under the player flat, `row * width + col` with no column bound, in
its arrival, its pad-octant read and its exit fade's event-tile test. A board under five columns
seats the player off its east edge. The port's bounded lookup found nothing there, so it skipped
the arrival and faded the event tile that retail keeps. The board's install state matches.

### Render tail

With its model draws hooked on the fade-in frames, the windowed arm leaves the event tiles to a
fixed-slot pass that draws each at the point where the fill scattered it, inside the window or
not. The port drew them only as cells inside the window.
