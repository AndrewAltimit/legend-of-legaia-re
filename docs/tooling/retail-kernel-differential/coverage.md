# Kernel differential: branch coverage and checked arms

Part of [the retail kernel differential](../retail-kernel-differential.md): how much of a routine the suite runs and which taken directions a comparison sees.

An *arm* is one of the two directions of a conditional branch. Both measurements on this
page count arms, and neither fails a commit:

| Measurement | Counts | Does not show |
|---|---|---|
| [Branch coverage](#branch-coverage) | arms that the retail routine took while the suite ran | whether a test compared what the arm did |
| [Checked arms](#checked-arms) | taken arms whose inversion makes a test fail | arms that no test takes |

## Branch coverage

The declared coverage shows that a routine ran. Branch coverage measures how much of it ran.
Built with the `branch-cov` feature and run with
`PSX_RETAIL_EXEC_BRANCHES` set, the interpreter
(`crates/retail-exec/src/branch_cov.rs`) walks each routine the ledger records
statically from its entry, over memory as the call found it, to enumerate its
conditional branches, then notes the direction each one takes while the suite
runs:

```bash
python3 scripts/ci/branch-coverage.py --record        # the suite, recording on (disc)
python3 scripts/ci/branch-coverage.py                 # summary over the PORT-tagged routines
python3 scripts/ci/branch-coverage.py --worst 30      # lowest-covered routines
python3 scripts/ci/branch-coverage.py --addr 801D0748 # one routine, branch by branch
python3 scripts/ci/branch-coverage.py --worksheet 801D0748  # with tag ranges and scope rows
python3 scripts/ci/branch-coverage.py --check-scope   # the scope file's rows
```

Each branch is both (taken and fell through), one (only one way) or
unreached, and direction coverage is `(2*both + one) / (2*branches)`.

### Extent of a routine

The walk follows fall-through and both arms of a branch, and does not follow calls,
so a routine's branches are its own. A `j` stays in the routine when it lands
inside the extent already reached, or further on with no other routine's frame
setup (`addiu sp,sp,-N`) between, because the compiler rotates loops to test at the
bottom and jumps forward to the test. A `j` behind the entry or past a frame
setup is a tail call. A `jr` through a register other than `ra` is a jump
table the walk cannot resolve. The compiler keeps tables in `.rdata` and the
case arms inside the routine ahead of its epilogue, so a routine holding one
takes every conditional branch from its entry to its epilogue (the first
`jr ra` whose delay slot reaches the furthest address reached), stopping early
at another routine's frame setup when the `jr` was a tail call through a
function pointer. Against the SCUS routines with a Ghidra dump, the counts
agree except where the dump itself is short of the routine.

### Scope rows

Not every unreached branch needs a test. The `scripts/ci/branch-coverage-scope/*.toml`
files take arms out of scope, one row per range with a verdict and a
disassembly-grounded reason: `unported` (no port implements the arm, by
decision), `unreachable` (no game state reaches it) or `cannot-drive` (the
interpreter cannot run it). The report gives coverage over all branches and over
the ported arms, which are the branches that no row covers. Ported arms below 100% are the
ones that still need a test. `--worksheet` lists a
routine's branches beside the address ranges its `PORT:` tags cite and the rows
that cover them. A slot-B VA holds different routines in different images, so a
row at a VA-aliased entry also gives `image`, the image hash `--worksheet`
prints; without it a row applies to every image at its entry. The rows are split
by area across the directory's files so that branches adding rows in parallel
touch different files; `--check-scope` flags a range two rows both claim.

### Priority

Arms that the game uses in play come first. The
[execution census](../execution-census.md) resumes the save-state corpus in the
interpreter and records which way play takes each branch, so its list (b) names
the directions that play takes and no test takes. A defect there would be
visible to a player, so work on that list first.

A branch counts once the retail routine takes it. The test also has to compare that arm's
output with the Rust that ports it, which [checked arms](#checked-arms) measures. The table holds addresses and hashes, no
instruction bytes, and stays under `target/branch-coverage/`.

## Checked arms

Branch coverage counts an arm once retail takes it, even if no test compares what the arm
did. Checked arms measures whether a comparison depends on the arm, by *mutation*: it inverts
one branch on the retail side and looks for a test that fails. Built with the `branch-flip` feature, the interpreter
(`crates/retail-exec/src/branch_flip.rs`) reads `PSX_RETAIL_EXEC_FLIP` and
inverts one conditional branch of one routine image:

```text
PSX_RETAIL_EXEC_FLIP=<entry>:<image-hash>:<branch-pc>:<taken|fell>:<n|all>
```

The entry and hash name the routine image as the branch table does, so a
slot-B VA flips only while its overlay is resident. Each execution of the
branch that would go the named way counts; the `n`-th one, or every one, goes
the other way instead. Registers, the delay slot and the link of
`bltzal` / `bgezal` are as the hardware leaves them; only the next PC changes.
The Rust side never runs in the interpreter, so nothing on it moves. Without
the feature the check compiles to nothing; with it and the variable unset it
is one test per conditional branch.

```bash
python3 scripts/ci/checked-arms.py --record                # flip binary + its branch table (disc)
python3 scripts/ci/checked-arms.py --sample 1200 --seed 58  # a seeded sample of the population
python3 scripts/ci/checked-arms.py --addr 801D0748          # every direction of one routine
python3 scripts/ci/checked-arms.py --recheck 12             # unchecked rows again, with more tests
python3 scripts/ci/checked-arms.py --cost                   # population size, the --all estimate
python3 scripts/ci/checked-arms.py                          # summary and per-routine worklist
```

### Verdicts

The population is the ported arms of [branch coverage](#branch-coverage):
directions taken in a `PORT:`-tagged routine and outside every scope row. The
branch table's per-test `B` lines name the tests that took each direction, and
its `T` lines their run times. A mutant reruns the cheapest few of those
tests, flipping first the direction's first execution and, when every test
survives that, every execution; a survivor of both then tries the next
cheapest few, since the cheapest tests are often not the one that compares
the arm (a step test runs the field VM's every op in seconds, and the test
that holds an op's globals is slower). Each direction gets one verdict:

- **checked**: a test fails, so a comparison covers the arm.
- **abnormal**: no test fails cleanly, but a flipped call stopped other than by
  returning (the step budget, a bad access, a divide by zero) or the run timed
  out. The run detected the mutant by aborting and not by the
  comparison, so it is reported separately.
- **unchecked**: every test that ran the flip passes. Either the arm's effect is
  outside what the tests compare, or the two directions compute the same thing
  for every input the tests reach.

A test that passes after a runaway call is unchecked too, and its row says
`survived-abnormal`, because the test tolerates the stop. The summary gives the checked share with a Wilson 95% interval for a
sample, and the worklist groups the unchecked directions by routine. Results
land in `target/checked-arms/results.tsv`, addresses and hashes only, and a
rerun skips the rows already there. A mutant costs about one run of its tests,
so a sample of a thousand or so directions runs inside an hour, and `--all`
over the whole population takes most of a day.

### Paired samples

The default `--sample` draws by index
(`random.Random(seed).sample`), so a population that gains or loses one
direction reshuffles about half the sample, and two trees' seed-N samples
share few directions. A change of less than about three points between two such samples is
noise (one sample's standard deviation near 87% is about 1.7). `--paired`
draws instead the `--sample` directions of lowest
`sha256("seed:entry:image:pc:dir")`, a rank that does not depend on the
population's size or order: two trees' samples share every direction both
populations hold, and a scope row added removes only its own. A paired run
writes `target/checked-arms/paired-<seed>.tsv` (or `--results`), whose first
line stamps the tree (`git rev-parse HEAD`, with `+dirty` and a diff hash for
a dirty tree) and the flags that shape a verdict (`--tests`, `--more`,
`--timeout`, `--sample`, `--seed`); it refuses to add rows to a file stamped
for another tree or other flags unless `--mix-trees` is given. Compare two
trees' paired files direction by direction, not their two percentages.

```bash
python3 scripts/ci/checked-arms.py --sample 400 --seed 63 --paired
```

### Causes of an unchecked direction

Read the disassembly to decide which of these applies:

- **Equivalent mutant.** Both directions compute the same result. The common
  forms: a guard a later one makes redundant (a digit loop's count exit behind
  its divisor table's zero sentinel), a clamp whose result the next test treats like
  the raw value, a ramp that a clamp right after it limits either way, a field
  cleared that was already zero, a distance `|a - b|` compared with
  `|b - a|`, and the compiler's divide-overflow guard (`bne` on `-1` ahead of
  `break 6`), where only a divisor of `-1` makes a difference.
- **Equivalent on the shipped data.** The arms differ only for a table entry
  the disc does not hold (a spell-0 guard ahead of a test of spell 0's
  description byte, which is zero).
- **Equivalent under the harness.** The arms differ only in a call the test
  stubs or hooks alike (two file loaders answered by one hook). The field
  VM's cross-context arms are the common case: the stub world's actor
  resolver answers with the running context, so an arm that skips the
  resolve when the header names the running context, or that parks the
  caller as well when the target is the player, writes one context either
  way. A test that distinguishes them needs a second context and an actor table behind
  the resolver, with the calls the arm reaches recorded with their
  arguments (`field_calls`): the port's side is then `step_with_caller` on
  two contexts, or the World's own field host with the same actors seated,
  and the test compares what the World did with the calls retail made.
- **Comparison gap.** The arm writes something the test does not compare: a
  global the field VM writes beside the context the test holds, a mode word a
  battle exit sets beside the seats it checks. Widen the
  comparison.
- **Weak inputs.** The arm is compared, but no generated input makes its two
  directions differ (arms that differ only for an operand the generator never
  makes negative, or never takes past a cap), or makes them differ too
  seldom: the fishing lure tick's strike arms (the bite divisor by line
  record, the rare-band kit gate) decide the hooked fish only on the few
  frames a random pad lands a strike.
- **Unported effect.** The arm's write has no counterpart in the port: the
  dialog border's tile rows where the port keeps only the footprint, a heap
  free in an engine with no PSX heap. The arm belongs in a scope row,
  `unported`, so the ported figure stops counting it.
- **Tolerated stop.** The test skips a round whose call stops abnormally, and
  the mutant's runaway lands in that skip. The row says `survived-abnormal`.
- **Tolerated difference.** The test sees the arm's effect and allows it:
  a field the port leaves to its host is counted rather than compared, so a
  store retail makes and the port makes nowhere lands in the count. The fix
  names the pairs the host owns and fails on any other (`field_ctx`'s
  `LEFT_TO_HOST`).

### The compiler's divide guards

Every `div` / `divu` the compiler emits
carries two guards: `bnez divisor` over `break 7`, and `bne divisor,-1`
then `bne dividend,0x80000000` over `break 6`. They are real conditional
branches, but no shipped game state takes the trap side of the first and
only a divisor of `-1` distinguishes the second's two directions. In branch
coverage they would always count as "one way", and in checked arms their taken side
is an equivalent mutant. The walk recognises them from the `break 6` /
`break 7` they guard and writes a `G` line for each, and
`branch-coverage.py` takes them out of the ported arms the way a scope row
would, so they leave both populations together (`--keep-divide-guards`
counts them again). They stay in the all-branches figure.

