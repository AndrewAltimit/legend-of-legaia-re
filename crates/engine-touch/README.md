# legaia-engine-touch

The on-screen controls of a host with a touch screen, with no window,
renderer or platform in it: a host feeds finger events in and reads a PSX pad
word and a list of textured quads out. The Android app draws them
(`legaia-engine-shell`'s `touch_host`); the arrangement and the labels are the
browser play page's touch pad (`site/js/touch-pad.js`).

| Module | Scope |
|---|---|
| `layout` | Where each control sits for a window of any size and density, clear of a camera cut-out: the d-pad, the four face buttons, the shoulders, Select, Start and the menu button, the small ones beside the 4:3 stage where a window has columns there. A small window shrinks the clusters together. |
| `pad` | Which buttons the fingers hold. The d-pad is one surface read by angle with a resting centre; a thumb rolls between face buttons; a finger that lands beside the controls never presses one. `Recovery` is the three-finger hold that opens the settings when the controls are switched off. |
| `visibility` | When the controls are on the screen: *Auto* (shown while no controller is in use), *Always* or *Never*, and the two *Auto* switches - a touch brings them back, a controller hides them. Losing the last controller brings them back whatever the switches say. |
| `art` | The controls' picture: one atlas drawn by distance at the size each control is shown, and the quads that show it, the held buttons lit. |

The settings that drive it are `OptionsState::touch_*`
(`legaia-engine-menus`), listed under *Touch controls* on a touch host only.
