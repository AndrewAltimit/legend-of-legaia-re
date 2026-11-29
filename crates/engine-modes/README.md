# legaia-engine-modes

Rules engines for the port's own game modes - content retail never had:
poker, golf, racing, trading-card battles and prop hunt. Each is a
deterministic, `World`-free session ticked once per frame from pad input,
the contract `engine-minigames` keeps for the retail minigames, so a mode
replays bit-identically and can run in lockstep between networked players.
Rules, the session contract and the lockstep rationale are in
[`expansion-modes.md`](../../docs/subsystems/expansion-modes.md).

## What lives here

| Module | Covers |
|---|---|
| `session` | The `ModeSession` trait, seats and AI tiers, results and rewards, pad press edges, the session RNG and the state hasher. |
| `fixed` | 20.12 fixed point, 12-bit angles, table sine and cosine, integer `atan2` and square root. |
| `poker` | Texas Hold'em: table session, hand evaluator (`hand`), side pots (`pots`), AI tiers (`ai`). |
| `cards` | Card book, collection, boosters, reward rolls, selling and trades; `cards::duel` is the Grid Duel card game, `cards::economy` the player's card progress and shop operations, `cards::screen` the binder / booster / dealer / deck screen state machine, `cards::trade` the authority-run trade table and its wire messages. |
| `golf` | Mini-golf: tile courses and ball physics (`course`), stroke and turn session. |
| `racing` | Checkpoint racing on a circuit or a sprint course, with field power-ups (boost, hop, shield, slow). |
| `map_frame` | `MapFrame`: where a golf hole or race track laid on a pack map (or a race run across a kingdom overworld) sits on the field (origin and world units per mode unit). |
| `prop_hunt` | Prop-hunt round rules over a minimal 2D arena. |
| `active` | `ActiveMode`, any one session behind one surface (build by instance id, tick, view, settle with the mode reward rules), the instance list and the built-in practice set (`builtin/`). |
| `party` | Party night: `PartyNight`, a points-based playlist of short rounds of the other modes with a scoreboard between them, catch-up rules and prizes; a host ticks it and plays each round. |

Every mode builds its config from the matching expansion-pack instance
(`PokerConfig::from_table`, `DuelConfig::from_duel`,
`GolfConfig::from_course`, `RaceConfig::from_def`,
`PropHuntConfig::from_arena`), parsed by `legaia-expansion-format`.

Both play hosts run them through the mode seat on the `World`
(`legaia-engine-expansion`'s `modes`) and draw them with
`legaia-engine-ui`'s `expansion_modes` screens; see the Hosts section of
the subsystem page.
