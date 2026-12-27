# Settled threads: Battle / arts / level-up

One area of the [settled reverse-engineering threads](../re-settled-threads.md) register.
The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../re-settled-threads.md#the-evidence-column).

This area covers the battle runtime: how a fight's actors and flags are set up, the command ring and its
refusals, the action state machine, damage / status / spoils rules, the cast and summon modules, the
Muscle Dome hub, and the Arts and level-up bookkeeping. In these pages a *seat* is one
of the battle's actor positions. Each row states one answered question with the instruction addresses that prove it. A reader can check the claim against the disc and follow the link to the page with the full description.

## Pages

The area's threads, by topic. The site's register page renders them as one area.

- [The action state machine and clips](battle/actions.md) - the action state machine's states and arms, the battle context bytes, and how a body's clips commit, blend and end.
- [Damage, status, the AI and spoils](battle/damage-status.md) - damage wrappers and clamps, status bits and cures, the AI's picks, wipes and escapes, drops and the victory pose.
- [Arts, commands and AP](battle/arts.md) - the command ring and commit log, Arts and the Super / Miracle chain, AP costs and Spirit.
- [Records, tables and loading](battle/records.md) - character, monster, spell and item records, the battle loader and its packs.
- [HUD, banners and minigame screens](battle/hud.md) - the battle HUD and its chrome, banners, badges and captions, the Muscle Dome and slot-machine screens.
- [Camera, stage, effects and sound](battle/camera-stage.md) - the battle camera's framings and orbits, the stage and intro, hit tints and ghosts, cues, voices and music.
- [Frame timing, passes and `rand()`](battle/timing.md) - what a battle frame costs and how its vsyncs are used, the opening's `rand()` order, and the step and pass questions the frame-step model answers.
- [Cast modules and the slot-B band](battle/casts.md) - how a cast or summon reaches its slot-B module, the band's identity, entry tables and trampolines, tick bodies, damage clamps, seats and spawn records.
- [Summon films, arm by arm](battle/casts-films.md) - questions from comparing recordings of summons with retail, module by module: creature positions, arm timing, parts, flashes and the effects each arm draws.
- [Art and enemy-cast films](battle/casts-films-arts.md) - questions from comparing recordings of Arts and enemy signature casts with retail: their arms, parts, flashes, cues and damage.
- [Encounters, scripted fights and story flags](battle/scripts.md) - how a fight is set up from the field: encounter records, scripted fights and tutorials, the story flags around them, and field-script threads filed in this area.
