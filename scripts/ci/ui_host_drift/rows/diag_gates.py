"""Tier 6 rows: every `LEGAIA_DIAG_*` gate and the roots scanned for them.

Analysis: `ui_host_drift.tiers.diag_gates`.
"""

from ui_host_drift.roots import REPO

# --------------------------------------------------------------------------
# Paired diagnostic draw gates.
# --------------------------------------------------------------------------
#
# Every `LEGAIA_DIAG_*` env gate in the engine crates, declared by whether it
# changes what is DRAWN and, when it draws something retail does not, which
# browser-side toggle is its twin.
#
# `additive` is the field that matters. A *subtractive* gate (suppress a
# layer, blend off, draw only slots [a,b)) can only ever remove pixels, so a
# host missing it renders retail-correctly - it just cannot bisect. An
# *additive* gate paints something retail never paints, so a host missing it
# paints that thing unconditionally, in normal play, for every user.
#
# `web_toggle` names the `web-viewer` symbol carrying the twin. A WASM module
# has no process environment, so the browser twin is a module static a page or
# a devtools console flips - which is why this cannot be checked by looking for
# the env name on both sides.
DIAG_GATES: list[dict[str, object]] = [
    {
        "env": "LEGAIA_DIAG_FRESH_MAP",
        "additive": False,
        "note": "test only: the staged-edits test's child process builds the named map and pack from nothing, to compare with the edited one; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_STAGED_ROUNDS",
        "additive": False,
        "note": "test only: how many random edits the staged-edits test makes on each map; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_ALLOC_SITE_EVERY",
        "additive": False,
        "note": "bench-alloc builds: the allocation-site sampler keeps one stack in N (1 = all), eight frames deep; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_ALLOC_SITE_MIN_BYTES",
        "additive": False,
        "note": "bench-alloc builds: the allocation-site sampler keeps only allocations of N bytes or more; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_STALL_TRACE",
        "additive": False,
        "note": "scripts/ci/start-stall.py: the window writes one JSON line per redraw (when, how long, which screen); draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FIELD_RIPPLE",
        "additive": False,
        "note": "field ripple: logs each scene write of its three words; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_NO_FIELD_RIPPLE",
        "additive": False,
        "note": "field ripple A/B: the window draws the frame unwarped (subtractive)",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_PART_VM",
        "additive": False,
        "note": "battle-end films in the window: seats the field ambient parts a battle state parked in VRAM on the first field frame after the return (retail's own program words); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_PARTS",
        "additive": False,
        "note": "battle-end films in the window: stands up the field's live sheets a battle state parked in VRAM on the first field frame after the return (retail's own words); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_REGION_BOX",
        "additive": False,
        "note": "battle-end films in the window: seats the walk-region box the battle state's field had latched (retail's own scratchpad bytes) on the field the fight returns to",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_TITLE_ROW",
        "additive": False,
        "note": "battle-end films in the window: seats the title row counter a battle state holds, which the title after a party wipe opens on (retail's own word); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_VIEW_WINDOW",
        "additive": False,
        "note": "battle-end films in the window: seats the visible-tile window a battle state's field had on the first field frame after the return (retail's own scratchpad words); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_PART_KEYFRAMES",
        "additive": False,
        "note": "battle-end films in the window: seats the posed parts' blocks a battle state parked in VRAM on the first field frame after the return (retail's own words); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_STREAMS",
        "additive": False,
        "note": "battle-end films in the window: seats the placements' motion streams and seats a battle state parked in VRAM on the first field frame after the return (retail's own words); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_FIELD_CLIPS",
        "additive": False,
        "note": "battle-end films in the window: seats the placed objects' and placements' clip words a battle state parked in VRAM on the first field frame after the return (retail's own words); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_FIELD_MORPHS",
        "additive": False,
        "note": "battle-end films in the window: seats the armed morph lanes a battle state parked in VRAM on the first field frame after the return (retail's own words); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_FIELD_HEADING",
        "additive": False,
        "note": "battle-end films in the window: seats the player's heading a battle state parked in VRAM on the first field frame after the return (retail's own words); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_FIELD_PLAYER_CLIP",
        "additive": False,
        "note": "battle-end films in the window: seats the player's clip words a battle state parked in VRAM on the first field frame after the return (retail's own words); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_RETURN_STEP_COUNTER",
        "additive": False,
        "note": "battle films in the window: seats a battle state's encounter step counter, which the return to the field tops up with two rolls; draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_WALK_POKE",
        "additive": False,
        "note": "cutscene films in the window: stands the player on a tile on one tick (the film probe's poke); draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_WALK_PARTS",
        "additive": False,
        "note": "walk films: writes every move-VM part's counters per tick to engine.parts.csv; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_WALK_PORT_LOADS",
        "additive": False,
        "note": "walk films: the port's instant loads in place of the seeded retail holds; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_INFLIGHT_CATEGORY",
        "additive": False,
        "note": "cast-sequence oracle: the seeded action is an item, the Spirit turn or a run instead of a spell; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_S5_BOXLEAN",
        "additive": False,
        "note": "full-game ladder: prints each box-talk lean step of the pad hand; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_NO_POPUP_LAW",
        "additive": False,
        "note": "retail-compare parent: hands the image child the stepped-back numeral cells instead of the renderer-law seat; draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_S5_PROP",
        "additive": False,
        "note": "full-game ladder: prints an examined prop's colliders before the hand's approach; draws nothing",
    },
    # --- additive: draws something retail does not -------------------------
    {
        "env": "LEGAIA_DIAG_GPU_COST",
        "additive": False,
        "note": "writes the priced GPU cost of each drawn battle frame to a CSV; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_STAGE_EFFECTS",
        "additive": False,
        "note": "writes how many pixels of each captured battle frame the stage hides of the effects without the link rule, and the two pictures; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_PIPELINE_THREADS",
        "additive": False,
        "note": "sets how many threads build the render pipelines ahead (a measurement knob); every pipeline is the one it was, so nothing drawn changes",
    },
    {
        "env": "LEGAIA_DIAG_PIPELINE_SERIAL",
        "additive": False,
        "note": "0 or 1 overrides whether pipelines are created one thread at a time (on by default on NVIDIA); every pipeline is the one it was, so nothing drawn changes",
    },
    {
        "env": "LEGAIA_DIAG_PIPELINE_SALT",
        "additive": False,
        "note": "a number written into every shader, so no cache of the driver's holds it: a cold start on demand; the salt reaches no output, so nothing drawn changes",
    },
    {
        "env": "LEGAIA_DIAG_PIPELINE_CAREFUL",
        "additive": False,
        "note": "the start that follows one the driver took down: frames too take the driver one thread at a time; nothing drawn changes",
    },
    {
        "env": "LEGAIA_DIAG_SHADER_LOOKS",
        "additive": False,
        "note": "0 builds the scene shaders whole instead of once per picture mode (an A/B of the build time); the pictures are the same bytes",
    },
    {
        "env": "LEGAIA_DIAG_GPU_TIME",
        "additive": False,
        "note": "timestamps every render pass and prints the mean GPU time of each at the end of a profiled run; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FRAME_SIZE",
        "additive": False,
        "note": "draws the frame at a named size and magnifies it to the window, so a 4K frame can be timed on a smaller display; adds nothing to it",
    },
    {
        "env": "LEGAIA_DIAG_PIPELINE_CACHE_DIR",
        "additive": False,
        "note": "read only by a test: names a shader cache folder whose removable files it lists, removing nothing",
    },
    {
        "env": "LEGAIA_DIAG_SLOW_CARD",
        "additive": False,
        "note": "every present waits N ms longer, as on a slow graphics card, so Automatic quality acts on a scripted run; what it turns down is the player-facing feature itself",
    },
    {
        "env": "LEGAIA_DIAG_NO_STAGE_LINKS",
        "additive": False,
        "note": "depth-tests a clean battle frame's effects against the stage per pixel, the frame without the link rule; draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_KIND4_TRIS",
        "additive": False,
        "note": "writes the frame's draw-kind-4 and ground-shadow triangles in stage space to a file; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_GTE_DRAWS",
        "additive": False,
        "note": "writes each draw's clip matrix and its whole-register matrix to a file every frame, the host pair's per-draw diff against the page's play_gte_draw_matrix; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_ROOT_PICK",
        "additive": False,
        "note": "prints which walked-back camera root the retail-compare image child picked; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_CAST_VRAM_AT",
        "additive": False,
        "note": "writes the battle VRAM at one tick beside a cast recording; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_CAST_WASH",
        "additive": False,
        "note": "writes the cast module's colour-wash block, the stored ambient and the backdrop cue weight each tick beside a cast recording (`wash.csv`); draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_CAST_PAIRS",
        "additive": False,
        "note": "writes every seat's live pair, body pair, clip, cursor, facing and status word each tick beside a cast recording (`pairs.csv`); draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FILM_MAKE_WAY",
        "additive": False,
        "note": "stands the make-way step's countdown and headings a film's state held on the action context at the capture's gate; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_CAST_GHOSTS",
        "additive": False,
        "note": "writes each after-image ghost's ring pose beside a cast recording (`ghosts.csv`); draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FX",
        "additive": True,
        "web_toggle": "FX_OUTLINE",
        "note": "per-billboard wireframe outline strips + per-sprite log",
    },
    {
        "env": "LEGAIA_DIAG_HUD",
        "additive": True,
        "web_toggle": None,
        "waiver": (
            "the gate lives in the shared engine-ui leaf (`battle_hud::"
            "diag_hud_enabled`), so it is one implementation both hosts call "
            "rather than a per-host twin. `std::env::var` answers Err under "
            "wasm32, which makes the browser default-off by construction."
        ),
        "note": "battle-event log + pose/HP diagnostic text over the frame",
    },
    # --- subtractive / logging only ----------------------------------------
    {"env": "LEGAIA_DIAG_FLOAT_ACTORS", "additive": False, "note": "keep the f32 skin for the field's posed bodies under PSX mode instead of the GTE's integer placement (a probe); the page always draws the f32 skin"},
    {"env": "LEGAIA_DIAG_NO_ART_WASH", "additive": False, "note": "leave the tint pass's Super Art wash unarmed, so a Super Art's black-stage frames clear instead of building on the page before (a probe)"},
    {"env": "LEGAIA_DIAG_FLOAT_BATTLE", "additive": False, "note": "keep the f32 skin for battle bodies under PSX mode instead of the GTE's integer placement (a probe)"},
    {"env": "LEGAIA_DIAG_FX_PIXELS", "additive": False, "note": "put further PSX-mode effect kinds' corners on the pixels the GTE writes where they draw on the float read, a comma list (ring, ribbon, parts, shadows, fieldparts, ...; mid aims inside the eye unit instead of at the pixel's middle; a probe; native window only: in a battle it moves only a kind LEGAIA_DIAG_FX_EYE takes off the eye points)"},
    {"env": "LEGAIA_DIAG_FX_READBACK", "additive": False, "note": "log the stage read-back of GTE-placed battle effect corners against the pixel the GTE writes (a measuring probe; native window only, draws nothing)"},
    {"env": "LEGAIA_DIAG_FX_EYE", "additive": False, "note": "narrow which of a PSX-mode battle frame's GTE-placed effect kinds draw as eye points under the camera's projection alone, every kind by default (0 none, back on the float rows; a comma list only those; a measuring probe; native window only, the page draws every kind on the float rows)"},
    {"env": "LEGAIA_DIAG_FLOAT_DANCE", "additive": False, "note": "keep the f32 skin for the dance floor's bodies under PSX mode instead of the GTE's integer placement (a probe)"},
    {"env": "LEGAIA_DIAG_CENSUS_FATES", "additive": False, "note": "write the battle census's stage and body fates (linked, off-screen, culled, near) a refresh to a file; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_PRES", "additive": False, "note": "print one stderr line per cast-module arm that fires presentation calls; draws nothing"},
    {"env": "LEGAIA_DIAG_DRAWS", "additive": False, "note": "write the frame's draw census + CPU VRAM to a file; draws nothing"},
    {"env": "LEGAIA_DIAG_DAMAGE", "additive": False, "note": "print each strike roll's dealt word, inputs and both rolled sides to stderr; draws nothing"},
    {"env": "LEGAIA_DIAG_BATTLE_PRIMS", "additive": False, "note": "write the battle frame's primitives, one packet a line, to a file (keeps the meshes' CPU copies); draws nothing"},
    {"env": "LEGAIA_DIAG_BATTLE_PRIMS_TICKS", "additive": False, "note": "beside LEGAIA_DIAG_BATTLE_PRIMS, write the census only on these ticks (a `{tick}` in the path keeps one file a tick); draws nothing"},
    {"env": "LEGAIA_DIAG_PRIMS_ANY_MODE", "additive": False, "note": "beside LEGAIA_DIAG_BATTLE_PRIMS, write the census on field, overworld and minigame frames too, with each field layer's draw watermark; draws nothing"},
    {"env": "LEGAIA_DIAG_DRAW_TRIS", "additive": False, "note": "beside LEGAIA_DIAG_DRAWS, write one census family per triangle; draws nothing"},
    {"env": "LEGAIA_DIAG_CAPTURE_TICK", "additive": False, "note": "take a gated --screenshot capture at a chosen world tick instead of on its gate; draws nothing"},
    {"env": "LEGAIA_DIAG_ARRIVAL_CUE_UNSEATED", "additive": False, "note": "leave an arrival-gated --screenshot capture's columns on the engine's own cue level instead of the capture's; draws nothing"},
    {"env": "LEGAIA_DIAG_FOLLOW_KNOBS", "additive": False, "note": "pose the follow camera's orbit / tilt / zoom knobs as a mouse drag would, for screenshot runs; draws nothing retail-foreign"},
    {"env": "LEGAIA_DIAG_PSX_LOOK", "additive": False, "note": "switch the PlayStation pixel look on or off at chosen ticks of a scripted capture (TICK:on, TICK:off), through the settings panel's own call; the panel takes no input in a scripted run"},
    # --- lane B2 ---
    {"env": "LEGAIA_DIAG_INTRO_CAPTURE", "additive": False, "note": "write the field frame the battle intro captured as a PNG; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_PRES", "additive": False, "note": "print one stderr line per cast-module tick whose arm has presentation sites; draws nothing"},
    {"env": "LEGAIA_DIAG_CAPTURE_STATE", "additive": False, "note": "print the battle state on the --screenshot frame; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ", "additive": False, "note": "record a cast's frames + per-tick metadata for the cast-sequence oracle; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_PASS_LEFT", "additive": False, "note": "cast-sequence harness seat: start the recording on its frame phase (vsyncs left in the pass, step) at the gate; draws nothing"},
    {"env": "LEGAIA_DIAG_FILM_GHOST_RING", "additive": False, "note": "cast-film harness seat: the state's after-image history ring, which a physical film's first ghosts are drawn off; draws nothing of its own"},
    {"env": "LEGAIA_DIAG_FILM_GHOST_POSE", "additive": False, "note": "cast-film harness seat: the camera of retail's pass before the inject, which the first near-camera ghost pass tests; draws nothing of its own"},
    {"env": "LEGAIA_DIAG_RAND_CALLERS", "additive": False, "note": "cast-film diagnostic: log each world rand() draw with its call site to a file; moves no draw, draws nothing"},
    {"env": "LEGAIA_DIAG_FX_SPAWNS", "additive": False, "note": "cast-film diagnostic: log each effect the pool is asked to seat to a file; moves no draw, draws nothing"},
    {"env": "LEGAIA_DIAG_TICK_DIGEST", "additive": False, "note": "append one line per session tick (pad word, mode, digest) to the named file for host-trace / walk-film comparisons; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_ARRIVAL", "additive": False, "note": "retail-compare child: seat the player as one the scene has just taken in, so the walk-on trigger under the seat fires (npc-talks.py films from npc-casts states); draws nothing"},
    {"env": "LEGAIA_DIAG_NPC_CENSUS", "additive": False, "note": "retail-compare child: write both sides' placement rows of each field state to a CSV in the named directory (npc-casts.py); draws nothing"},
    {"env": "LEGAIA_DIAG_NPC_EVENTS", "additive": False, "note": "retail-compare child: for placements that differ, also write the rows left by each finished event that names them, run in the port (npc-casts.py); draws nothing"},
    {"env": "LEGAIA_DIAG_NO_PLACEMENT_SEATS", "additive": False, "note": "retail-compare child: leave the placement seats a finished cutscene wrote off the seed, so the scene entry's own seats are compared; harness seat, draws nothing"},
    {"env": "LEGAIA_DIAG_FRAME_STEP_PHASE_ENTRY", "additive": False, "note": "retail-compare child: a capture-band 0x70 step seed opens on the pass entering its arm; harness seat, draws nothing"},
    {"env": "LEGAIA_DIAG_LEADIN_BAND", "additive": False, "note": "retail-compare child: the lead-in's table pricing ends where the drive's acting seat enters the capture band (0x6E..=0x70), so the census prices the band's opening; harness seat, draws nothing"},
    {"env": "LEGAIA_DIAG_S5E_PAGER_KEEPS_CLIP", "additive": False, "note": "battle: the module pager's queue leaves a sounding CD-XA clip playing (the port before FUN_8003E800's stop at 0x8003E850); A/B seat, draws nothing"},
    {"env": "LEGAIA_DIAG_S5E_PAGER_LOG", "additive": False, "note": "append a line to the named file whenever the battle module pager stops a sounding clip; diagnostics, draws nothing"},
    {"env": "LEGAIA_DIAG_FRAME_STEP_SEED_ARM", "additive": False, "note": "retail-compare child: the capture arm a 0x70 step seed speaks for; past it the band's arm tables price the passes; harness seat, draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_STEP_ARM", "additive": False, "note": "audio-pcm cast_steps: open the retail step track on the state's own instant (state,phase,band word) instead of cast begin; harness seat, draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_RING_AT_FRAME_END", "additive": False, "note": "audio-pcm cast_steps: key battle ring cues at the end of their frame step, as retail's frame driver does; sound timing of a harness channel, draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_RING_AT_FRAME_COST", "additive": False, "note": "audio-pcm cast_steps: key a held ring cue floor(cost / 263) vsyncs into its frame off the step track's frame time; sound timing of a harness channel, draws nothing"},
    {"env": "LEGAIA_DIAG_RING_DRAIN_ROUND_UP", "additive": False, "note": "audio-pcm cast channels: key a drained battle ring cue on the first vblank after the drain (the CPU price over 263 rounded up, retail's sound-tick flush) instead of rounded down; sound timing, draws nothing"},
    {"env": "LEGAIA_DIAG_AUDIO_WAV_FROM_TICK", "additive": False, "note": "start the engine's audio recording on a chosen tick for a field state with no capture gate; records sound, draws nothing"},
    {"env": "LEGAIA_DIAG_CONTROL_FROZEN", "additive": False, "note": "a desktop build with the test-control feature starts with its clock stopped, so two machines count ticks alike; draws nothing"},
    {"env": "LEGAIA_DIAG_CONTROL_SOCKET", "additive": False, "note": "names the local socket a desktop build with the test-control feature listens on for scripts/android/phone.py; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_BEGIN", "additive": False, "note": "start the LEGAIA_DIAG_CAST_SEQ recording on the capture's own gate instead of on cast begin; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_SEAT_POSE", "additive": False, "note": "the LEGAIA_DIAG_CAST_SEQ child stands on retail's pose at cast begin; capture seating, draws nothing of its own"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_VOICES", "additive": False, "note": "LEGAIA_DIAG_CAST_SEQ: logs every voice key-on and the score's volume and tempo; pulls the device-less mix; draws nothing"},
    {"env": "LEGAIA_DIAG_RC_SEED_ONLY", "additive": False, "note": "retail-compare for a film's seed: write the child's command and skip the re-run that takes the still; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_EVERY", "additive": False, "note": "LEGAIA_DIAG_CAST_SEQ frame cadence, 0 for the rows alone; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_AMBIENT", "additive": False, "note": "the LEGAIA_* names a film's child inherited from the shell, written to its config.txt for the strict score's configuration check; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_OVERRIDES", "additive": False, "note": "the --engine-env settings a film's child ran with, written to its config.txt for the strict score's configuration check; draws nothing"},
    {"env": "LEGAIA_DIAG_FILM_WINDOW", "additive": False, "note": "run a walk or minigame film's replay as the window's session, one tick a frame, for its displayed frames (motion-films.py); draws nothing of its own"},
    {"env": "LEGAIA_DIAG_FILM_WINDOW_OUT", "additive": False, "note": "LEGAIA_DIAG_FILM_WINDOW: the directory its frames and pass table go to; draws nothing"},
    {"env": "LEGAIA_DIAG_FILM_WINDOW_SCENARIOS", "additive": False, "note": "LEGAIA_DIAG_FILM_WINDOW: the scenario manifest the film's state is looked up in; draws nothing"},
    {"env": "LEGAIA_DIAG_FILM_WINDOW_FOG", "additive": False, "note": "LEGAIA_DIAG_FILM_WINDOW: also write the emitters' live quads a pass; draws nothing"},
    {"env": "LEGAIA_DIAG_FISHING_SWELL", "additive": False, "note": "retail-compare minigame child: stand the pond swell's angle on the state's frame clock; draws nothing of its own"},
    {"env": "LEGAIA_DIAG_FISHING_PARTY", "additive": False, "note": "retail-compare minigame child: stand the shore party's clip cursors on the state's displayed frame; draws nothing of its own"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_MAX", "additive": False, "note": "LEGAIA_DIAG_CAST_SEQ frame cap; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_BODIES", "additive": False, "note": "beside LEGAIA_DIAG_CAST_SEQ, write every battle body a tick (drawn, triangles, position) to bodies.csv; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_PARTS", "additive": False, "note": "beside LEGAIA_DIAG_CAST_SEQ, write every live part of the cast scene to parts.csv; draws nothing"},
    {"env": "LEGAIA_DIAG_CLEAR_RGB", "additive": False, "note": "the frame's clear colour as rrggbb, so a capture shows which pixels nothing draws to (widescreen-sweep.py's gap test); changes no geometry"},
    {"env": "LEGAIA_DIAG_CAST_HIDE", "additive": False, "note": "leave the cast scene's parts seated from these record VAs out of the draw lists, to name the part a film frame shows; draws less, never more"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR", "additive": False, "note": "cast film: seat the caster's clip and cursor on the cast begin; draws nothing"},
    {"env": "LEGAIA_DIAG_BATTLE_SPECIAL_WORD", "additive": False, "note": "retail-compare image child, a Muscle Dome leg's state: stamp the special-battle word the arena session holds, so the fight's spoils gates read it; draws less (no result window), never more"},
    {"env": "LEGAIA_DIAG_SLOT_MARQUEE", "additive": False, "note": "retail-compare minigame child: stand the slot marquee's blink, legend scroll and legend id on the capture's words at one tick; draws nothing of its own"},
    {"env": "LEGAIA_DIAG_SLOT_SEAT", "additive": False, "note": "minigame film's picture child: stand the slot machine on the capture's generators and animation counter at one tick; draws nothing of its own"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS", "additive": False, "note": "cast film: seat every other body's loop clip and cursor (a gate film off the state's RAM on the gate, a spell film off retail's begin row on the begin); draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_SEAT", "additive": False, "note": "LEGAIA_DIAG_CAST_SEQ caster seat filter; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_PRE", "additive": False, "note": "beside a gate-started LEGAIA_DIAG_CAST_SEQ, print the acting seat's walk-in line per tick before the gate (the engine half of the probe's pre.csv); draws nothing"},
    {"env": "LEGAIA_DIAG_BLOCKS", "additive": False, "note": "print each strike's block-roll inputs and verdict, the engine half of the probe's blocks.csv; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_TAIL", "additive": False, "note": "LEGAIA_DIAG_CAST_SEQ ticks past the Done band; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_END", "additive": False, "note": "end film: keep the LEGAIA_DIAG_CAST_SEQ recording through the battle's end and this many ticks of the field or title behind it; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_END_PRESSES", "additive": False, "note": "end film: scripted pad presses counted from the film's anchors; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_END_RAND", "additive": False, "note": "end film harness seat: stand retail's rand() word of the end signal on the stream the tick after the engine's signal; draws nothing"},
    {"env": "LEGAIA_DIAG_DOOR_AUDIT_SCENE", "additive": False, "note": "door audit test: walk only the named scene's doorways; draws nothing"},
    {"env": "LEGAIA_DIAG_HAND_BACK_SCENE", "additive": False, "note": "hand-back sweep test: play only the named scenes' beats; draws nothing"},
    {"env": "LEGAIA_DIAG_CAMERA_STEP_SCENE", "additive": False, "note": "camera settings test: play only the named scenes' shots; draws nothing"},
    {"env": "LEGAIA_DIAG_DOOR_AUDIT_MAP", "additive": False, "note": "door audit test: print the wall sub-cells round x,z; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_END_ROUND", "additive": False, "note": "end film harness seat: stand the recording's round counter on the fight at the Done band; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_SEQ_END_XP", "additive": False, "note": "end film harness seat: stand roster slots one experience point short of a level at the Done band; draws nothing"},
    {"env": "LEGAIA_DIAG_AUDIO_WAV", "additive": False, "note": "record the capture child's mix from its gate on to a WAV for the real-PCM cast channel (and the applied audio level beside it); draws nothing"},
    {"env": "LEGAIA_DIAG_AUDIO_WAV_ARM", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: `state,phase,word` the summon band instant the recording opens on; draws nothing"},
    {"env": "LEGAIA_DIAG_AUDIO_WAV_LAG", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: vsyncs from the still's gate (the displayed frame) to the state's own pass; draws nothing"},
    {"env": "LEGAIA_DIAG_AUDIO_WAV_PHASE", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: the vsync of its game frame the state stands on; draws nothing"},
    {"env": "LEGAIA_DIAG_GATE_FRAME_STEP", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: the frame step the state's own frame runs on, seated at the gate; draws nothing"},
    {"env": "LEGAIA_DIAG_GATE_COST_RING", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: the state's frame-cost history, seated at the gate; draws nothing"},
    {"env": "LEGAIA_DIAG_AUDIO_WAV_BUS", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: `all` keeps the music bus (default silent); draws nothing"},
    {"env": "LEGAIA_DIAG_SEAT_GATE_SFX_CURSOR", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: the state's cue drainer one-shot cursor gp+0x4BC, seated at the gate; draws nothing"},
    {"env": "LEGAIA_DIAG_SEAT_GATE_RING_CURSOR", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: the state's battle cue ring cursor ctx[+0x9], seated at the gate; draws nothing"},
    {"env": "LEGAIA_DIAG_AUDIO_WAV_FRESH", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: `1` moves the cue voices sounding at the gate to the silent music bus, for the cast_core channel; draws nothing"},
    {"env": "LEGAIA_DIAG_GATE_SEEK_LEFT", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV: vsyncs the state's CD controller has left of the summon seek in flight, seated at the gate; draws nothing"},
    {"env": "LEGAIA_DIAG_FILM_SCORE_STATE", "additive": False, "note": "LEGAIA_DIAG_CAST_SEQ / LEGAIA_DIAG_AUDIO_WAV: the state whose score position seats the blanks' calcs from the recording's first tick (the battle frame cost's score term); draws nothing"},
    {"env": "LEGAIA_DIAG_FILM_SCORE_SHIFT", "additive": False, "note": "LEGAIA_DIAG_FILM_SCORE_STATE: whole vblanks the score seat is moved by, a probe; draws nothing"},
    {"env": "LEGAIA_DIAG_AUDIO_WAV_DONE_TAIL", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV ticks past the Done band before it stops; draws nothing"},
    {"env": "LEGAIA_DIAG_AUDIO_WAV_SECONDS", "additive": False, "note": "LEGAIA_DIAG_AUDIO_WAV length cap; draws nothing"},
    {"env": "LEGAIA_DIAG_SFX_LOG", "additive": False, "note": "lane C: write every cue the audio director was handed (`tick,id,kind,mode,menu`), any scene, for filming menu blips against retail's cue ring; draws nothing"},
    {"env": "LEGAIA_DIAG_CAPTURE_VRAM", "additive": False, "note": "write the battle VRAM on the --screenshot frame; draws nothing"},
    {"env": "LEGAIA_DIAG_FX_ALL", "additive": False, "note": "log every effect sprite's projected centre each frame; draws nothing"},
    {"env": "LEGAIA_DIAG_NOFX", "additive": False, "note": "suppress the effect layer"},
    {"env": "LEGAIA_DIAG_NO_SUMMON_EYE", "additive": False, "note": "retail-compare parent: withholds the summon close-up eye read off the walker tasks from the image child (A/B attribution; draws nothing of its own)"},
    {"env": "LEGAIA_DIAG_NO_MODULE_GROUND", "additive": False, "note": "retail-compare parent: withholds a summon module's victims' displayed-frame ground from the image child (A/B attribution; draws nothing of its own)"},
    {"env": "LEGAIA_DIAG_NO_PARTY_DISPLAYED_CLIP", "additive": False, "note": "retail-compare parent: seats the party on the live clip instead of the displayed one from the clip table (A/B attribution; draws nothing of its own)"},
    {"env": "LEGAIA_DIAG_NO_DIM_COMMIT_DATE", "additive": False, "note": "retail-compare RAM read: dates the battle dim by the live state instead of the acting clip's commit (A/B attribution; draws nothing of its own)"},
    {"env": "LEGAIA_DIAG_NO_AFTER_FLIP_CLIPS", "additive": False, "note": "retail-compare RAM read: reads an after-flip state's bodies two ring slots back instead of one (A/B attribution; draws nothing of its own)"},
    {"env": "LEGAIA_DIAG_NO_GHOSTS", "additive": False, "note": "suppress the battle after-image ghost pass (A/B attribution)"},
    {"env": "LEGAIA_DIAG_TABLE_CLIP_SHADER", "additive": False, "note": "clip a raised battle body by the fragment discard instead of the table renderer's CPU clip under PSX mode (A/B attribution)"},
    {"env": "LEGAIA_DIAG_NO_BODY_UNTEXTURED", "additive": False, "note": "draw battle bodies textured-only, without their untextured half (A/B attribution)"},
    {"env": "LEGAIA_DIAG_NO_PRIM_NEAR", "additive": False, "note": "disarm the per-primitive near reject (A/B attribution; the browser never disarms it)"},
    {"env": "LEGAIA_DIAG_NO_GROUND_DROP", "additive": False, "note": "keep the field ground's retail buckets off retail's vantage (A/B attribution; the browser always drops)"},
    {"env": "LEGAIA_DIAG_NO_PRIM_ORDER", "additive": False, "note": "draw the field per pixel instead of at each primitive's link in PSX mode (A/B attribution; the browser always links)"},
    {"env": "LEGAIA_DIAG_NO_LINK_ENTRIES", "additive": False, "note": "sort a battle's primitives by exact mean instead of by ordering-table entry and link order in PSX mode (A/B attribution; the browser always draws by entry)"},
    {"env": "LEGAIA_DIAG_NOSEMI", "additive": False, "note": "semi-transparent blend off"},
    {"env": "LEGAIA_DIAG_NO_LIT_ROWS", "additive": False, "note": "leave the light-source rows at the neutral texel (A/B attribution; the browser always shades them)"},
    {"env": "LEGAIA_DIAG_IMMEDIATE_PAD", "additive": False, "note": "lane W: the pad reaches the game on its tick under --retail, for one-tick harness press scripts; draws nothing"},
    {"env": "LEGAIA_DIAG_CAST_PACE", "additive": False, "note": "a --screenshot run takes the cast speed controls off its pad script, for filming them; the page has them on by its option and reads no environment"},
    {"env": "LEGAIA_DIAG_INFLIGHT_ART", "additive": False, "note": "a scripted capture's fight plays one Tactical Art at its first command prompt, through the real builder (the page's `debug_seed_inflight_art`); draws nothing"},
    {"env": "LEGAIA_DIAG_BATTLE_STEP_AT", "additive": False, "note": "lane O: run the fight on frames of a step from a tick, for filming a battle prompt on a retail state's frame grid; draws nothing"},
    {"env": "LEGAIA_DIAG_IMMEDIATE_PAD_UNTIL", "additive": False, "note": "lane C: LEGAIA_DIAG_IMMEDIATE_PAD until this tick, then the retail pad pipeline, for filming a screen a one-tick drive reached (a battle drive lets go there, lane O); draws nothing"},
    {"env": "LEGAIA_DIAG_NO_DECO_CUE", "additive": False, "note": "drop the overworld decoration depth cue (before/after frames)"},
    {"env": "LEGAIA_DIAG_LAYERS", "additive": False, "note": "draw only the named layers"},
    {"env": "LEGAIA_DIAG_PLACE_RANGE", "additive": False, "note": "draw only placements [a,b)"},
    {"env": "LEGAIA_DIAG_MESHTEX", "additive": False, "note": "mesh/texture bind log"},
    {"env": "LEGAIA_DIAG_PLACE", "additive": False, "note": "placement-resolve log"},
    {"env": "LEGAIA_DIAG_POSE", "additive": False, "note": "per-actor pose/AABB log"},
    {"env": "LEGAIA_DIAG_HUD_GLIDE", "additive": False, "note": "sweep: the command HUD step and glide clock per frame, a text file"},
    {"env": "LEGAIA_DIAG_POSE_CSV", "additive": False, "note": "per-redraw drawn battle body + field player pose CSV (clip, cursor, smooth carry, every part, live pose); draws nothing"},
    {"env": "LEGAIA_DIAG_CREATURE_ANIM", "additive": False, "note": "per-tick summon creature clip / rate / keyframe log; draws nothing"},
    {"env": "LEGAIA_DIAG_CAMERA", "additive": False, "note": "camera-solve log"},
    {"env": "LEGAIA_DIAG_CUTCAM", "additive": False, "note": "cutscene-camera log"},
    {"env": "LEGAIA_DIAG_CUTCAM_EYE", "additive": False, "note": "cutscene shot drawn from a given eye X / Y (a pixel-reason correction run)"},
    {"env": "LEGAIA_DIAG_GROUND_CYCLE", "additive": False, "note": "battle ground diagnostic cycle (no fade / one texel / flat floor / real depth), or one test held by number"},
    {"env": "LEGAIA_DIAG_AFFINE", "additive": False, "note": "affine emulation (screen-linear interpolants rebuilt from perspective ones) forced off / on; on by default on Android"},
    {"env": "LEGAIA_DIAG_INVARIANT", "additive": False, "note": "build-time: an Android build whose depth-tested vertex stages write an @invariant position (a diagnostic APK)"},
    {"env": "LEGAIA_DIAG_PIPELINE_PROBE", "additive": False, "note": "build-time: an Android build that runs the VRAM-mesh pipeline probe at start (a diagnostic APK; renderer/pipeline_probe.rs)"},
    {"env": "LEGAIA_DIAG_GPU_GUARD", "additive": False, "note": "the GPU-driver guard level (0..2) forced on any host: the desktop picture check of each level (renderer/gpu_guard.rs)"},
    {"env": "LEGAIA_DIAG_PANIC_AFTER_SECS", "additive": False, "note": "a launcher-started desktop game panics after N seconds (walks the crash copy and the launcher's offer)"},
    {"env": "LEGAIA_DIAG_BATCAM", "additive": False, "note": "battle-camera log"},
    {"env": "LEGAIA_DIAG_BATDRAW", "additive": False, "note": "battle draw-list log"},
    {"env": "LEGAIA_DIAG_TIMELINE", "additive": False, "note": "narration-timeline log"},
    {"env": "LEGAIA_DIAG_MEI", "additive": False, "note": "test-only NPC-entry log"},
    {
        "env": "LEGAIA_DIAG_S17_NO_RING_SEAT",
        "additive": False,
        "note": "retail-compare A/B: hold the acting party seat off the ring's displayed pair unless a swing recommitted; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_S17_NO_PASS_TO_COME",
        "additive": False,
        "note": "retail-compare A/B: count a pass-to-come history entry in the replay's step run; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FILM_APPROACH",
        "additive": False,
        "note": "cast-sequence oracle: stands a --physical film's block-roll approach terms ctx[+0x6D2]/[+0x6D4] on the battle at the capture's gate; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FILM_TURN_KEYS",
        "additive": False,
        "note": "cast-sequence oracle: stands the initiative keys +0x16C a --physical film's state held on the seats at the capture's gate; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FILM_TURNS",
        "additive": False,
        "note": "cast-sequence oracle: stands the round counter, each seat's AGL and the party's unplayed commands a --physical film's state held on the battle at the capture's gate, for a film of several actions; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FILM_CUE_RING",
        "additive": False,
        "note": "cast-sequence oracle: stands the sound cue ring a --physical film's state held on the host's ring at the capture's gate; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FILM_MONSTERS",
        "additive": False,
        "note": "cast-sequence oracle: stands the element and stolen item a --physical film's state held on each monster seat at the capture's gate; draws nothing itself",
    },
    {
        "env": "LEGAIA_DIAG_FILM_TARGET_RING",
        "additive": False,
        "note": "cast-sequence oracle: stands the monster picker's recent-target ring 0x8007BDBC a --physical film's state held on the battle at the capture's gate; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_S12_NO_WALKER_TASKS",
        "additive": False,
        "note": "retail-compare A/B: the camera read skips the walker-task displayed-pose chain and falls back to the ease law; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_S4_NO_OPEN_WORD_ENDPOINT",
        "additive": False,
        "note": "retail-compare A/B: the walker-task chain leaves open eye words on the walk back instead of the displayed task's endpoint; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_DANCE_TRIS",
        "additive": False,
        "note": "writes the dance hall's and its props' kept textured triangles (screen corners, texels, colours, CLUT / page words) to a file each frame; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_BATTLE_EYE",
        "additive": False,
        "note": "appends each placed battle body's textured triangles with their GTE eye-space corners, texels, colours and tint to a file each redraw; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_S4_NO_SEAT_LANES",
        "additive": False,
        "note": "leaves the battle stage load's seat colour words unwritten (bodies ease up from black), for before/after frames",
    },
    {
        "env": "LEGAIA_DIAG_DANCE_NO_SHADE",
        "additive": False,
        "note": "bakes the dance hall with its TMD colour words alone: no light-source row shading, no raised cue (before/after frames)",
    },
    {
        "env": "LEGAIA_DIAG_S4_NO_MID_RANGE",
        "additive": False,
        "note": "retail-compare A/B: a walker word the live task landed keeps the walk back's value instead of the middle of its admitted run; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_S4_NO_DIM_LANES",
        "additive": False,
        "note": "retail-compare A/B: the image child seats no bystander dim lanes from the capture; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_S4_NO_RING_STALE",
        "additive": False,
        "note": "retail-compare A/B: a body saved inside its own anim tick reads the cursor ring's displayed slot instead of the slot nearer; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_S2C_NO_FLOOR_PIN",
        "additive": False,
        "note": "retail-compare A/B: the camera words a pass landed keep the laws' guess instead of the older ordering table's floor; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_NO_SIDECAR",
        "additive": False,
        "note": "retail-compare A/B: a state is seated on its RAM alone, its displayed-frame sidecar unread; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_NO_WALKER_CLIP",
        "additive": False,
        "note": "retail-compare A/B: a capture's ambient walker keeps the clip the engine's own stream holds instead of the state's; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_S2C_NO_LOOP_HEADING",
        "additive": False,
        "note": "retail-compare A/B: a strike-loop attacker keeps the RAM's heading instead of the one the camera tasks name; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_BATTLE_CAM_NUDGE",
        "additive": False,
        "note": "harness probe (still-camera-fit.py): moves a battle capture's drawn pose by whole units and prints it; a capture child alone reads it",
    },
    {
        "env": "LEGAIA_DIAG_UPDATE_SERVER",
        "additive": False,
        "note": "the launcher's update check reads releases from this server instead of GitHub (the Android update test's fake release; the app takes it from debug.legaia.update_server); draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_DISPLAYED_LATCH_DOWN",
        "additive": False,
        "note": "retail-compare: the tint pass reads ctx[+0x243] down on a still whose displayed frame predates the latch; a harness seat, draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_TINT_SET",
        "additive": False,
        "note": "battle tint pass: stand a seat's far colour and IR0 weight, to test which body's cue moves a frame; recolours a body retail draws, draws nothing new",
    },
    {
        "env": "LEGAIA_DIAG_FILM_TINT",
        "additive": False,
        "note": "cast-sequence oracle: the flash blends a physical film's state held, stood on the seats at the capture gate; a harness seat, draws nothing of its own",
    },
    {
        "env": "LEGAIA_DIAG_X11_STARTUP_RETRY",
        "additive": False,
        "note": "set by each desktop program (engine, Explorer, asset viewer) across its restart when the event loop's creation dies in libXi (legaia_app_theme::startup_guard): the fresh starts spent; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_X11_STARTUP_GUARD_TEST",
        "additive": False,
        "note": "startup_guard's unit tests: the child that faults inside the guard; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_FRAME_LATENCY",
        "additive": False,
        "note": "pictures queued ahead of a desktop window's display, to measure input delay against missed refreshes; the browser queues its own; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_DISPLAY_HZ",
        "additive": False,
        "note": "the refresh rate the desktop window takes its display to have, for the imitated display of scripts/profile/input-delay; the browser counts its own; draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_INPUT_TIMES",
        "additive": False,
        "note": "prints when the desktop window read a button and when a tick had it (scripts/profile/input-delay); draws nothing",
    },
    {
        "env": "LEGAIA_DIAG_PAD_FAULT",
        "additive": False,
        "note": "makes the desktop's controller library fail, to test that it is opened again; draws nothing, and the browser has no such library",
    },
]


# Roots swept for gate *declarations*. Tests are included deliberately: a gate
# introduced in a test still has to be declared, because the next wave will
# reach for it from the engine.
DIAG_ROOTS = [
    REPO / "crates" / "engine-shell",
    REPO / "crates" / "engine-render",
    REPO / "crates" / "engine-controllers",
    REPO / "crates" / "engine-core",
    REPO / "crates" / "engine-menu-runtime",
    REPO / "crates" / "engine-scene-host",
    REPO / "crates" / "engine-world-views",
    REPO / "crates" / "engine-minigames",
    REPO / "crates" / "engine-fishing",
    REPO / "crates" / "engine-effects",
    REPO / "crates" / "engine-field",
    REPO / "crates" / "engine-scene",
    REPO / "crates" / "engine-menus",
    REPO / "crates" / "engine-title",
    REPO / "crates" / "engine-battle-menus",
    REPO / "crates" / "engine-dialog",
    REPO / "crates" / "engine-system",
    REPO / "crates" / "engine-ui",
    REPO / "crates" / "render-kernels",
    REPO / "crates" / "engine-vm",
    REPO / "crates" / "engine-battle-vm",
    REPO / "crates" / "engine-cast",
    REPO / "crates" / "engine-motion-vm",
    REPO / "crates" / "engine-session",
    REPO / "crates" / "web-play",
    REPO / "crates" / "web-minigames",
    REPO / "crates" / "web-viewer",
    REPO / "crates" / "web-patcher",
    REPO / "crates" / "parity",
    REPO / "crates" / "updater",
    # The desktop programs' shared crate: the X11 start-up guard's retry count.
    REPO / "crates" / "app-theme",
    REPO / "crates" / "android",
]
