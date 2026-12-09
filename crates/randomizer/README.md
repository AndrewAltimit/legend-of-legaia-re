# legaia-randomizer

The randomizer's planning logic, shared by the disc patcher
([`legaia-patcher`](../patcher/README.md)) and the engine's run rules
([`legaia-engine-run-rules`](../engine-run-rules/README.md)). Every planner is
a pure function of its inputs and a seed; nothing here reads or writes a disc,
and the crate has no dependencies. The patcher applies a plan as same-size
disc edits, the engine applies its picks at the readers
([`docs/subsystems/run-rules.md`](../../docs/subsystems/run-rules.md)).

- `rng` - `SplitMix64`, the version-stable generator every seeded pass draws
  from, and `seed_from_str`, the one rule that turns a seed string into a
  number, so a published seed reproduces a run on any build and in both.
- `drops` - drop-table planning (`plan_drops`, `DropMode`: shuffle the
  existing drops or draw each from a pool); the steal pass reuses it.
- `monsters` - the monster-id safety lists: the tutorial enemies, the story
  bosses (every form), their union, and the scale-pinned sparring partner.
- `encounters` - the formation guards (`PROTECTED_FORMATION_IDS`,
  `MAX_DISTINCT_SPECIES`) and `reroll_formation`, a random formation's seats
  redrawn from a scene's pool under them.
- `items` - `ItemPools`: the sellable pool (priced items) and the kept set
  (named items priced zero - the quest and key items that never move).
- `sites` - order-independent picks keyed by the seed and a site (`site_rng`,
  `pick`, `reassign_item`), for a reader that meets its sites one at a time.
- `starting` - the New Game's bag: the convenience items' ids and default
  counts, the consumable pool and its seeded draw (`StartingSeedOptions`,
  `forced_items`, `plan_random_items_capped`).
- `tables` - `plan_column`: one column of a whole table shuffled or redrawn
  (spell costs, special-attack powers, affinity cells, casino prizes).
- `bands` - `band_stats`: a record's stats each moved inside a permille band,
  seeded per record, protected monsters untouched.
- `equip_bonus` - `plan_bonus_shuffle`: the equipment bonus table's stat
  tuples moved within a slot category, owner mask and passive left in place.
- `equip_mask` - `plan_mask_shuffle`: only the equip-character mask moved, so
  the pass composes with the stat pass.
- `equipment` - `redeal_rows` / `EquipRedeal`: the whole table redealt over the
  rows an equippable item reaches, the plan the patcher and the engine share.
- `weapon_specialty` - `plan_favored` and `cost_for`: the three weapon families
  permuted among Vahn, Noa and Gala, and the arm cost each weapon carries.
