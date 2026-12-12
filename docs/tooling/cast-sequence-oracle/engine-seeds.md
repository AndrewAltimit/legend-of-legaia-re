# Cast-sequence oracle: the engine child's seeds

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): what the engine child drops from the still, the step pin's fallback and the scroller seeds.

The engine stage reads the recording state's RAM through `pcsxr-state` (the frame-cost
ring, the guard stance, the push of the frame the state was saved inside) and refuses to
run when that binary is not built, which `--no-build` does not do for it. Without those
seeds the child prices its opening pass on the lead-in's table and runs its first sixteen
frames a step slow, and the enemy films read `.03` to `.10` under the image table.

The engine child drops the state's own capture seeds as well as its gate and
drive, its re-seat among them: a strike state's re-seat left in stood the
caster `3500` units from the ground retail recorded. It drops the still's pin
to the default step too (`LEGAIA_BATTLE_PARTY_STEP=0`, for a replay whose gate
counts passes): a film plays the cast through on the party's step, which
`chitei2_cort_pre_mystic_circle`'s recording runs from its first frame, and on the
pin Mystic Circle read `.717` against `.852` without it. Over the strike and enemy
cast films the drop lifts most (`ropeway_curry_devil` `.63` to `.90`,
`geremi_ogre_strike` `.72` to `.93`); the two Death Game films and
`jou_cort_181_strike` read lower off the pin, which had held them on the step their
bodies were tuned to ([the frame step](../../subsystems/battle-stage-camera/frame-cost-gpu.md#the-capture-band-against-the-films)).

The drop has one fallback. A `--physical` film replays the round the seed found, and
the seed found it on the pin: on the party's step the walk up to the gate draws other
`rand()` words, and the round can part from the capture's before the gate.
`battle_taiku_topaz_strike`'s Topaz then picks seat `0` where the drive waits for a
swing at seat `2`, the gate never opens and the film runs to its deadline with no
frame. A physical film that records nothing off the pin is recorded again on it
(`engine-pin.txt` in the film directory remembers, so a re-run starts there). The pin
is not kept for every pinned strike film, because it costs the ones that reach their
gate without it: over the thirteen of them the strike set's image mean reads `.978`
off the pin and `.917` on it.

The scroller rects
(`LEGAIA_SEAT_VRAM_RECTS`) are the exception: the child holds them only until the
cast's first action pass (`LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION`), then lets them
roll. A scrolled page's phase is time since its scroller started, which a pre-cast
state carries and the engine's fresh battle does not: the Cort states whose shield
was raised a turn earlier start the sphere's bands where retail's stand, and
`cort_guilty_cross` reads `.801` against `.611` without the seed. The hold lasts through
the fresh fight's intro timer `0x0A` / `0x0B` (the plates and the banner), which the
engine runs ahead of the cast where the state stood past it: released on `0x0B`, the
shield's page rolled through the whole intro and stood `72` rows on at the cast's
`0x28` (a `LEGAIA_DIAG_CAST_VRAM_AT` image against the seed), and the sphere drew
another band's colour through every arm. Released on `0x0C` it stands `3` rows on,
and `chitei2_cort_pre_mystic_circle` reads `.676` to `.893`,
`chitei2_cort_pre_guilty_cross` `.686` to `.826`. A harness seat.

The seed is the state's own instant, though, and retail rolls the page on every pass from
it: the recording opens in the inject state `0x0A` and runs it and `0x0C` before the
cast's `0x28`, one roll each. Written over those two passes, the seed left the engine's
page two rolls (`6` rows at step `3`) behind, and the bands in Evil Seru Magic's arms 1
and 2, where the camera stands inside the sphere, sat a few lines off retail's. The child
now names the recording's first row's action state
(`LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE`), and the seed lands once on the engine's first pass
in that state, ahead of its rolls (`AmbientFxState::vram_rect_seed_until_state`):
`chitei2_cort_pre_mystic_circle__B7` `.908` to `.981`, `chitei2_cort_pre_guilty_cross__37`
`.904` to `.945`, Evil Seru Magic `.955` to `.974` (arms 1 and 2 `.79` to `.99`). A harness
seat.

The seed's texels go back one frame from the state's VRAM, not two. A state's VRAM already
holds the roll of the pass its CPU is building: drawn by
[`ot-soft`](../pixel-reasons.md#drawing-a-states-own-table), the table the GPU has just filled
reproduces the frame it is displayed as only over the dome page taken back one fire (`4` rows
at step `4` on a Mystic Circle state at vsync `488`), and the displayed frame, the older
buffer, is two back. A still compares that displayed frame, so its seed takes back two
(`retail_scroll_rects`); a film's child lands the seed on its first pass and rolls it there,
so its seed is the drawn table's (`LEGAIA_RC_SCROLL_LAG=1`, which the driver hands the
retail-compare run it seeds from, `retail_scroll_rects_lagged`). Taken back two, Cort's dome
page stood one step-`3` roll (`3` rows) behind retail's through all three chitei2 films, and
the dome drew another band's colour wherever Mystic Circle, Evil Seru Magic and Guilty Cross
frame Cort inside it: `chitei2_cort_pre_mystic_circle__B7` reads `.893` to `.996`,
`chitei2_cort_pre_guilty_cross__37` `.914` to `.996`, Evil Seru Magic `.936` to `.957`, and
Doomsday's flame-streak backdrop (`cort_evolved_card_pre_doomsday__B6`) `.941` to `.952`;
no other film moves. A harness seat.

A scroller the state's fight has retired leaves its rows rolled, and no live part carries
them. Rogue's element change (PROT 0964) seats one over the 4-bit page `(504, 112, 8, 128)`
(op `0x1E`, period `0`, `dy 4`), and the Rogue Wind and Rogue Thunder states hold that page four
rows on from what the disc loads, under the full-screen layer both casts draw from it: drawn
by `ot-soft`, retail's own packets give retail's frame with the state's VRAM and the engine's
with the engine's. The part's node is back on the pool's free stack (`0x8007C348`, top index
`+0x00`, slots from `+0x28`) and still holds its rect at `+0xD0`, so the seed takes every free
slot's part-tick rect off the display buffers (`x >= 320`, at least `8 x 8`, no live part's)
with the texels the state holds there (`retail_retired_scroll_rects`,
`LEGAIA_RC_RETIRED_SCROLLS=1`): Rogue Wind reads `.896` to `.993`, Rogue Thunder `.888` to
`.951`, Genocidal Cannon `.9736` to `.9734` with no frame changed from identical, and the forty
other films whose states carry a seeded rect do not move. A harness seat.

A gate film (`--physical`) opens on the capture's gate, not on the first pass in the state, and
a state saved partway into its action state reaches that gate many passes later. Genocidal
Cannon's (`battle_noaru_songi_genocidal_cannon_mid_cast`) is saved `40` vsyncs into `0x70`,
and its sphere (node `0x80081F1C`, word `0xE9000000`, mode `0x300`) samples the scroller
`(512, 0, 128, 256)` (`dy 1`). The sphere's own packets are retail's: against the state's
record-0 table (`ot-soft`, `848` `GT3`s on page `0xA8`, CLUT `0x7A00`) the census of the
engine's first frame gives every corner, `UV` and depth-cued colour (the record's colours are
one level step older). Landed on the engine's first pass in `0x70`, the page rolled `23` rows
before the gate and stood `20` rows on from retail's through arm 3 (each frame's texel phase
read off its stars: `180` against `200` at vsync `305`, the gap the same from `201` to `541`).
So a gate film's child holds the seed to the gate and lands it there
(`LEGAIA_SEAT_VRAM_RECTS_ON_OPENING`, `World::land_vram_rect_seed_at_opening`), taken back by
nothing (`LEGAIA_RC_SCROLL_LAG=0`): the gate frame shows the state's own instant, and a phase
sweep of the landed page peaks there (`17`, `20`, `23` rows of take-back read `.9734`,
`.9839`, `.9733`). A retired rect that overlaps a live scroller's is that page's older rect,
and the seed leaves it out: written after the live rect, Genocidal Cannon's
`(512, 0, 64, 255)` stood the sphere's left half on the state's untaken-back texels, three
rows on from its right. The film reads `.9735` to `.9839` (frame `305` `.9397` to `.9792`);
no other film of the seru and enemy sets moves, the Cort, Rogue and Evil Seru Magic films
among them (none is a gate film, and no other state holds an overlapping retired rect). A
harness seat.
