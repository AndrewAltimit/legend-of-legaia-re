# legaia-engine-controllers

The desktop's controllers. The game window, the launcher, the asset viewer and
Legaia Explorer all read them through this crate, so a controller works the
same in each. It wraps gilrs and hands out button presses and held buttons as
the indices `legaia_engine_system::gamepad` folds. The caller applies its own
button table.

| Module | Scope |
|---|---|
| `browser` | The same indices from a browser's Gamepad API, for the site's pages: the d-pad and the triggers of a pad the browser does not know, and the triggers Firefox on Linux leaves on axes. It needs no gilrs and shares `watch`'s table of triggers on one axis. |
| `watch` | What each controller is, and which of its buttons mean what: the database row, the driver's own names, or a guess for a pad nobody names. It also corrects d-pads and triggers that share an axis, and the X and Y of unlisted Linux pads. What it finds goes to the log, without serial numbers or addresses. |
| `fault` | Tells a panic inside gilrs from one of ours, and turns it into an error. |
| `reopen` | When the library is opened again: three times after faults, with growing pauses, and at most twice per connect for a Microsoft pad that Windows offers as a plain joystick. |

`Reader` is the open library. `Reader::poll` returns the presses, the
controllers that came and went, and any trouble the player should hear about.
`Reader::wait` does the same after sleeping until something happens.

## Faults

gilrs unwraps the answers of system calls on its own thread, and indexes its
controller list by events that can arrive before the controller does. A panic
there does not end the program: `fault::contain` recognises it by the thread's
name or by the call it happened in, and the reader opens the library again. A
program whose panic hook ends the process has to ask `fault::contain` first,
as `legaia-engine`'s does. Every build profile of the workspace unwinds, which
this needs.

`LEGAIA_DIAG_PAD_FAULT` tests this. `thread` and `call` make the library fail
on its thread or in a call, eight seconds after it opens; `start` makes its
thread fail while it opens. `class` makes a controller look wrongly classed. `:N` after the word repeats it N times.

## Features

`read` (on by default) reads real controllers. Without it, and on Android, the
crate is only `browser` and the types a host shows controllers with.
