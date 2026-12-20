# Cast-sequence oracle: the player's timing

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): how the battle pacing a player gets
is measured, and what it reads.

The other films pair PCSX-Redux recordings with the port on PCSX-Redux's timing. A play session
runs on [a console's](../../subsystems/battle-stage-camera/frame-cost-console.md#what-a-play-session-prices-on),
so those films do not test it. `scripts/ci/play-clock-films.py` holds the port to Mednafen, the
nearest machine that can be recorded.

## Running it

```bash
scripts/mednafen/frame-cost-film.py zora_glare_petrify_pre --frames 560 --out DIR/zora_glare_petrify_pre.csv
scripts/ci/play-clock-films.py --retail DIR --out WORK                    # console timing, the default
scripts/ci/play-clock-films.py --retail DIR --out WORK --timing mednafen
scripts/ci/play-clock-films.py --retail DIR --out WORK --on-steps         # the port on the recording's steps
```

The recorder steps a library state a vsync at a time and logs the frame step, the frame-cost words,
the camera, the cue ring and the `rand()` word; `--ram-out` also keeps each frame's RAM, which
[the retail interpreter](../retail-frame-cost.md#a-mednafen-frame-in-the-interpreter) can price. The
engine side is `audio-pcm.py`'s cast child with the still's frame-step pins taken off, its score
seated on the state's bar. It is a report and not a gate, and it skips with no recordings.

## Reading it

Both sides are put on the vsync the state leaves the one it opens on, and paired by action state
(a module's band by its arms).

The replay reaches the state on its own lead-in, so the gate stands three things on the state's:

- The frame step of the frame it stands in (`LEGAIA_DIAG_GATE_FRAME_STEP`). A gate frame a vsync too
  long puts one pass fewer ahead of the action's seed pass. The `rand()` stream is then a draw
  behind where the action shot is rolled, and the fight plays under another camera.
- The live camera, for a state that waits in `0x0A`.
- The summon close-up, once. A still holds its gate's accumulator for as long as the gate is met,
  which is the whole of `0x33`, so the close-up stood still there and the flash opened about a dozen
  passes behind the recording's.

A pass costs what its view links, so under the wrong view a price cannot be held to the recording's.

- `--timing console` is what a player gets. Mednafen's polls take `.21` of a voiced frame where a
  console's take about `.11`, and Mednafen waits on its GPU, which the play hosts do not price. A gap
  on a voiced frame is therefore not an error by itself.
- `--timing mednafen` puts both of those on Mednafen's side, so it tests the prices themselves.
- `--on-steps` takes the pacing out: each pass holds retail's pose, and its price stands against the
  recording's. On it the party and string films read `.93` to `1.000` of steps with the camera within
  `3` of retail's at the median, so what is left on the other two is the price of a frame.

## Scores

Share of vsyncs on the recording's step, then the cues' median offset and the camera's median yaw
error (4096ths) on console timing. Grade `capture`, on an emulator and not on hardware.

| Film | Class | Console | Mednafen | Cues | Yaw |
|---|---|---:|---:|---:|---:|
| `party_battle_noa_string_pre` | party strike | `.837` | `.892` | `+1` | `4` |
| `party_battle_vahn_string_pre` | party strike, battle end | `.753` | `.840` | `-6` | `38` |
| `party_battle_vahn_hyper_elbow_pre` | art, voiced | `.569` | `.835` | `+1` | `256` |
| `evil_medallion_rage_battle` | five-strike string | `.936` | `.936` | `-1` | `4` |
| `player_steal_skeleton_pre` | string, voiced | `.719` | `1.000` | `0` | `5` |
| `party_battle_vahn_healing_leaf_pre` | item, voiced | `.087` | `.990` | - | `25` |
| `zora_glare_petrify_pre` | enemy cast, voiced | `.941` | `.936` | - | `0` |
| `theeder_summon_mid_cast` | Seru summon | `.660` | `.637` | `0` | `0` |
| `nighto_summon_mid_cast` | Seru summon | `.896` | `.896` | - | `0` |

Hyper Elbow's camera error is one `rand()` draw. Both sides enter `0x1E` on the recording's draw `29`;
the port then runs `22` passes there where Mednafen runs `21`, because its ring reaches step `3` a pass
late, and the strike shot at `0x1F` is rolled off the next word. The approach before it stands on the
recording's pitch and yaw.

Most of a film's score is the gate, not the price. With the gate seated as above, the prices this
clock had before its [quiet-blank, pacer and sink
corrections](../../subsystems/battle-stage-camera/frame-cost-console.md#level-of-a-quiet-blank) score
within `.01` of the corrected ones on every film but two: Zora's Glare (`.345` and `.412` on its arm
table) and Noa's string on console timing (`.903`).

The strings' own-clock sound follows the pacing. `audio-pcm.py` reads Vahn's string at `.470` (cast)
and `.223` (core), whose cues key about six vsyncs early, and the Rage string at `.796` and `.986`. Those rows price the notes on [the
state's own bar](../../subsystems/battle-stage-camera/frame-cost-case-notes.md#the-scores-notes-on-the-rage-string),
and a few frames near a rung decide them. A still pinned to its capture's step
(`LEGAIA_BATTLE_PARTY_STEP=0`, Noa's string among them) runs that step in those rows whatever its
frames cost; `--own-step` drops the pin, and Noa's string then reads `.827` and `.867`.

Zora's Glare runs on [its own frames'
cost](../../subsystems/battle-stage-camera/frame-cost-console.md#capture-casts-on-their-own-frames). Its
arm table, read off PCSX-Redux, held arm 1 at step `2` where Mednafen runs `3`.
