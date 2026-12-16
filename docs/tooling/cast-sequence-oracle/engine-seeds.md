# Cast-sequence oracle: the engine child's seeds

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): what the engine child drops from the still, the step pin's fallback and the scroller seeds.

The engine stage reads the recording state's RAM through `pcsxr-state` (the frame-cost
ring, the guard stance, the push of the frame the state was saved inside) and refuses to
run when that binary is not built; `--no-build` does not build it. Without those seeds the
child prices its opening pass on the lead-in's table, runs its first sixteen frames a step
slow, and the enemy films read `.03` to `.10` lower under the image table.

## What the child drops

The engine child drops the state's own capture seeds, its gate and its drive, re-seat
included: a strike state's re-seat stands the caster `3500` units from the ground retail
recorded. It also drops the still's pin to the default step (`LEGAIA_BATTLE_PARTY_STEP=0`,
for a replay whose gate counts passes): a film plays the cast through on the party's step,
which `chitei2_cort_pre_mystic_circle`'s recording runs from its first frame. The two Death
Game films and `jou_cort_181_strike` read lower off the pin, which held them on the step
their bodies were tuned to
([the frame step](../../subsystems/battle-stage-camera/frame-cost-gpu.md#the-capture-band-against-the-films)).

The drop has one fallback. A `--physical` film replays the round the seed found on the pin;
on the party's step the walk up to the gate draws other `rand()` words, and the round can
part from the capture's before the gate (`battle_taiku_topaz_strike`'s Topaz picks seat `0`
where the drive waits for a swing at seat `2`, and the film runs to its deadline with no
frame). A physical film that records nothing off the pin is recorded again on it, and
`engine-pin.txt` in the film directory remembers that for the next run. The pin is not kept
for every pinned strike film, because the ones that reach their gate without it score
higher off it.

## The scroller seeds

The scroller rects (`LEGAIA_SEAT_VRAM_RECTS`) are the exception to the drop. A scrolled
page's phase is time since its scroller started, which a pre-cast state carries and the
engine's fresh battle does not: the Cort states whose shield was raised a turn earlier
need the seed to start the sphere's bands where retail's stand. The child holds the rects
only until the cast's first action pass (`LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION`), then lets
them roll. The hold lasts through the fresh fight's intro timer `0x0A` / `0x0B` (the plates
and the banner), which the engine runs ahead of the cast: released on `0x0B`, the shield's
page rolls through the whole intro and stands `72` rows on at the cast's `0x28`; released
on `0x0C` it stands `3` rows on. A harness seat.

The seed is the state's own instant, and retail rolls the page on every pass from it: the
recording opens in the inject state `0x0A` and runs it and `0x0C` before the cast's `0x28`,
one roll each. So the child names the recording's first row's action state
(`LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE`), and the seed lands once on the engine's first pass in
that state, ahead of its rolls (`AmbientFxState::vram_rect_seed_until_state`). Written over
those two passes instead, the engine's page stands two rolls (`6` rows at step `3`) behind,
and the bands in Evil Seru Magic's arms 1 and 2, where the camera stands inside the sphere,
sit a few lines off retail's. A harness seat.

The seed's texels go back one frame from the state's VRAM, not two. A state's VRAM already
holds the roll of the pass its CPU is building: drawn by
[`ot-soft`](../pixel-reasons.md#drawing-a-states-own-table), the table the GPU has just filled
reproduces its frame only over the dome page taken back one fire (`4` rows at step `4` on a
Mystic Circle state at vsync `488`), and the displayed frame, the older buffer, is two back. A
still compares that displayed frame, so its seed takes back two (`retail_scroll_rects`); a
film's child lands the seed on its first pass and rolls it there, so its seed is the drawn
table's (`LEGAIA_RC_SCROLL_LAG=1`, which the driver hands the retail-compare run it seeds
from, `retail_scroll_rects_lagged`). Taken back two, Cort's dome page stands one step-`3`
roll behind retail's through all three chitei2 films and Doomsday's flame-streak backdrop
(`cort_evolved_card_pre_doomsday__B6`). A harness seat.

A scroller the state's fight has retired leaves its rows rolled, and no live part carries
them. Rogue's element change (PROT 0964) seats one over the 4-bit page `(504, 112, 8, 128)`
(op `0x1E`, period `0`, `dy 4`), and the Rogue Wind and Rogue Thunder states hold that page
four rows on from what the disc loads, under the full-screen layer both casts draw from it.
The part's node is back on the pool's free stack (`0x8007C348`, top index `+0x00`, slots from
`+0x28`) and still holds its rect at `+0xD0`, so the seed takes every free slot's part-tick
rect off the display buffers (`x >= 320`, at least `8 x 8`, no live part's) with the texels
the state holds there (`retail_retired_scroll_rects`, `LEGAIA_RC_RETIRED_SCROLLS=1`). A
harness seat.

<a id="the-inject-and-the-gate-stand-on-the-captures-bodies"></a>

## Body pairs at the inject and the gate

Two seats keep the replay's own fight from showing in a film.

Body pairs at the inject. The ground a film's inject stands the combatants on is
the recording's at the cast begin, which in retail is the action seed's recentre
`FUN_801EFE44`: it squashes and centres the live pairs `+0x34` / `+0x38` and
leaves the body pairs `+0x3C` / `+0x40` where the last draw stored them, a pose
offset from each body. The separation pass of that frame measures those. The
ground seat stands a body pair on its live pair, and a body the lead-in's prompt
camera never drew keeps it there, so the inject refreshes every body pair off
the pose (`World::dispatch_inflight_seed` under `seed_mp_unpaid`). Without it
the eight heal films on `battle_jou_party_vahn_power_punch_open` whose patient
is the third member pushed him and the monster standing beside him `(5, 7)`
apart on the seed pass - live gap `(82, 112)` against a drawn `(90, 170)` and a
window of `181` - where retail pushes them `(1, 3)` once, `29` vsyncs into the
cast, and the patient's close-up carried the difference through the whole effect
(worth `.053` of `exact`, and `.998` with the refresh). A harness seat: in play
the port's recentre carries the pair with the body (`move_battle_pool`).

The inject also holds the separation pass until the action seed's own pass has run
(`BattleState::inject_separation_held`). The replay injects at its first prompt, some twenty
passes ahead of the seed, and each of those would measure the bodies on a ground retail's only
reach on the seed's pass: `spirit_gala`'s caster was pushed `(1, 3)` there and her close-up
opened three units of focus off (`exact` `.953`; `.999` held). A harness seat.

The camera a first ghost tests. Retail's near-camera ghost pass tests a body
against the camera of the pass before. An injected film has no such pass, so the
driver hands the engine the recording's own (`LEGAIA_DIAG_FILM_GHOST_POSE`,
`retail_ghost_pose` in `cast-sequence.py`), its focus moved by the action seed's
recentre `FUN_801EFE44`. Without it a member beside the camera drew solid on the
film's first frames. A harness seat.

**Ailments at the gate.** A `--physical` film reaches its gate through a fight the replay
plays itself, and a hit that lands on the way strips Sleep or Numb as it does in play. The
state's status word is the gate's, so the gate stands each seeded seat's ailments back on the
bar seed's word with no cure announced (`bar_seeds::reseat_bar_status`).
`battle_map02_lip_kid_strike` holds Numb `0x400` on the third member, who stands beside the
camera and draws as its near ghost: retail's anim tick skips a Numb idle
(`0x80047638..0x800476D4`), so his panels hold one pose through the strike (cursor `92` on
every row of `pairs.csv`), and a replay that had woken him swayed them across the sky. A
harness seat.

The make-way step at the gate. State `0x14` writes each bystander's heading
`ctx[+0x6E6 + slot*2]` and the countdown `ctx[+0x6D6]` off where the attacker
stood, and the SM tail steps the bystanders until the countdown drains. A replay
that armed on another pass reaches the gate with other words:
`battle_cave01_blue_piura_strike`'s state holds one step due along `0x400` where
the replay had three due along `1043`, and the second monster stood `29` units
off retail's through the strike; `battle_jou_party_noa_super_tempest_open`'s
holds two passes due that the replay had already spent, which left every
bystander `(44, 22)` short and the body beside the camera in another place for
the opening's seventeen passes. A `--physical` film stands both on the action
context at the gate (`LEGAIA_DIAG_FILM_MAKE_WAY`, read off the state by
`state_make_way`). A harness seat.

A flash still draining at the gate. The decay arm of the tint state machine
drains a flash's blend `+0x0C` by `0x20` a vsync, and while any is left the tint
pass skips the distance fade (`0x8004AA04`), so a far body draws at its own
colour. The still's seat (`LEGAIA_SEAT_TINT_BLENDS`) is stood at the settle
tick, and the replay's walk to the gate drains it:
`battle_taiku_terror_face_strike`'s state holds `0xD00` on all three party
seats, `104` vsyncs of the film, and the replay's party drew under the fade from
the first pass, a colour step dark over the whole `0x1F` band. A `--physical`
film stands the state's blend and lanes on every decay-arm seat at the gate
(`LEGAIA_DIAG_FILM_TINT`, read off the state by `state_tint_blends`): that film
reads `.9949` exact with it and `.9855` without, `deene_lapis_strike` `.9987`
and `.9807`. A harness seat.

A decay-arm seat whose flash has fully drained is seated too, with its blend `0`: the replay's
walk to the gate can end inside a flash of its own that retail's state no longer holds.
`battle_nilboa_aluru_v2_strike`'s state holds Aluru at `+0x0C = 0`, its node at
`0x707070` / `0x3CC` (the distance fade at `+0x34 = 4652`), while the replay reached the gate
with a blend of `0x8E0` still draining, so Aluru drew at its own colour, one level bright on
its red texels, for the film's first `35` passes: `.9989` exact with the zero seat, `.9801`
without.

The same seat covers a bystander in the dim arm (`+0x21C == 1`, the field's fourth value `1`,
`World::seat_battle_dim`): the replay's gate pass eases the lanes on its own step, where the
state's RAM eased them on retail's, and `nilboa_aluru_v2_aluru_cannon`'s two dimmed monsters
drew `0x1C0` on the gate where the RAM holds `0x180`, their near-camera ghosts (`B + F/4`) a
pass too bright to vanish when retail's do. A spell film (no gate) stands the decay-arm seats
on its cast begin instead, wound on from the state by `0x20` times the step of every pass
between (`cast_tint_blends`): `taiku_topaz_pre_hyper_heal`'s state holds `0x17C0` on the
party, its recording `0x1700` at the begin, and the replay had drained the still's seat to `0`,
the party a colour step dark through `0x3D` and `0x3E`.

## A gate film's seed

A gate film (`--physical`) opens on the capture's gate, not on the first pass in the state,
and a state saved partway into its action state reaches that gate many passes later.
Genocidal Cannon's (`battle_noaru_songi_genocidal_cannon_mid_cast`) is saved `40` vsyncs into
`0x70`, and its sphere (node `0x80081F1C`, word `0xE9000000`, mode `0x300`) samples the
scroller `(512, 0, 128, 256)` (`dy 1`). The sphere's own packets are retail's: against the
state's record-0 table (`ot-soft`, `848` `GT3`s on page `0xA8`, CLUT `0x7A00`) the census of
the engine's first frame gives every corner, `UV` and depth-cued colour. Landed on the
engine's first pass in `0x70`, the page rolls `23` rows before the gate and stands `20` rows
on from retail's through arm 3. So a gate film's child holds the seed to the gate and lands
it there (`LEGAIA_SEAT_VRAM_RECTS_ON_OPENING`, `World::land_vram_rect_seed_at_opening`), taken
back by nothing (`LEGAIA_RC_SCROLL_LAG=0`): the gate frame shows the state's own instant, and
a phase sweep of the landed page peaks there.

A retired rect that overlaps a live scroller's is that page's older rect, and the seed leaves
it out: written after the live rect, Genocidal Cannon's `(512, 0, 64, 255)` stands the
sphere's left half on the state's untaken-back texels, three rows on from its right. No other
state of the Seru and enemy sets holds an overlapping retired rect. A harness seat.
