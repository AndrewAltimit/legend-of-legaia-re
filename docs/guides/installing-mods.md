# Installing and using mods

A mod for the port is one of two things: an **expansion pack** (new content
the engine loads beside your disc) or a **disc patch** (a change to your disc's
own data, such as a randomizer seed, a translation or new textures). Both work
the same way on the desktop and in the browser: drop the file on the launcher
or on the play page, or pick it with a button. Neither ever contains game data,
so you always need your own Legend of Legaia (USA) disc image.

The site page `guides/installing-mods.html` mirrors this guide.

## The kinds of mod

| Kind | File | What it changes |
|---|---|---|
| Expansion pack | `.lxpack` (or a pack folder) | Adds maps, quests, fights, cards and game modes |
| Disc patch | `.ppf` | Changes the disc's own data: a randomizer seed, a translation, textures |
| Translation pack | `.yaml` | The game's text in another language; becomes a disc patch |
| Texture pack | `.pack.json` | Replacement images; becomes a disc patch |

A translation pack and a texture pack are the sources a disc patch is made
from: the ROM patcher page (or `legaia-patcher`) applies them to your disc and
gives back a patched disc and a `.ppf` patch. To play one in the port, make the
patch first ([translations](#translations-and-texture-packs)).

An expansion pack plays only in the port. A disc patch plays in the port and
in any emulator or on a console, since it is a changed copy of the disc.

## On the desktop

The launcher (the `Legend of Legaia` program, or `legaia-engine` with no
subcommand) takes every kind of mod the same way: **drop the file on its
window**, or pick it with a button. While a file is dragged over the window,
the help box says what dropping it will do.

### Expansion packs

- **Drop an `.lxpack`** on the launcher, or press *Expansion pack...*. The
  button steps through the packs already installed, then opens a file dialog.
- **It is checked** with the same validator the game runs. A pack with errors
  is refused, and the help box lists the first few. A good one shows on the
  button by its short name (*Pack: Sample*).
- **It is installed.** A bundle dropped from elsewhere (your Downloads folder)
  is copied into the **packs folder** as `<id>.lxpack`, so it keeps working
  after you tidy the download away. Dropping a newer version of the same pack
  replaces the older one. A pack *folder* is read where it is, so a creator's
  edits show the next time it loads.
- **Play.** New Game and Continue now play with the pack. The choice is
  remembered between runs.
- **Turn it off** with `Delete` or a right-click on the pack button.
  **Uninstall** it by deleting its file from the packs folder.

The packs folder is `packs/` inside the folder the *Saves folder* button opens:

| System | Saves folder |
|---|---|
| Linux | `~/.local/share/legaia-engine` |
| Windows | `%APPDATA%\legaia-engine` |
| macOS | `~/Library/Application Support/legaia-engine` |

Copying an `.lxpack` or a pack folder into `packs/` by hand works too, and
`legaia-engine packs` lists what is there. The release archive's own `packs/`
folder (the sample pack) is listed after yours.

While the game runs, dropping a pack on the game window switches to it in
place (not during a fight, a movie or an open menu), and the `F12` Tools page's
*Expansion pack* row does the same from the keyboard or a controller.

### Disc patches

- **Drop the `.ppf`** on the launcher, or press *Choose disc...* (*Change
  disc...*) and pick it: the dialog takes patches as well as disc images.
- **It is applied to a copy.** The launcher copies your disc into the
  `patched/` folder beside `packs/`, applies the patch there, checks the
  result like any disc you choose, and makes the copy the disc to play. Your
  own disc image is only read.
- **Go back** to your unpatched disc with a right-click on *Change disc...*:
  the original is the disc it offers back. A second patch is always applied to
  the original, never on top of an earlier patch's copy.
- **Clean up** by deleting the copies in `patched/`. Each one is a full disc,
  about 470 MB.

A patch that was made for another disc is refused before anything is written:
one that writes past the end of your image, carries a validation block that
does not match, or turns out not to start as a Legend of Legaia (USA) disc.

From a terminal, `legaia-patcher verify --input <your disc> --patch <file.ppf>
--output <copy.bin>` does the same thing and `legaia-engine play-window --disc
<copy.bin>` plays the copy.

## In the browser

On the [play page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html),
the **Mods** panel (its button is in the row above the picture) holds both
kinds of mod, with a line at the top naming every mod that is on. **Dropping a
file anywhere on the page** routes it the way the launcher does: an `.lxpack`
to the expansion packs, a `.ppf` to the disc patch, a save or memory card to
the saves, a disc image to the disc.

### Expansion packs

- Load your disc first: a pack plays over it.
- **Drop an `.lxpack`**, or pick one with *Install another pack*. It is checked,
  installed in this browser's pack library and turned on.
- The library keeps installed packs between visits, each with its cover,
  version and authors, and says under a pack's row when it needs a pack you
  have not installed or conflicts with one you have.
- Every visit starts with no pack on: a row's *Enable* turns one on, *Disable*
  turns it off, and *Remove* deletes it from the browser.

### Disc patches

- **Drop a `.ppf`**, or pick one with *Play a disc patch*, before or after
  loading the disc. The page lays the patch over your disc as it reads it:
  nothing is written, and no patched copy of the disc is made.
- Choosing or removing a patch while a game runs restarts on the disc (the page
  asks first; export a save to keep your place). An expansion pack that was on
  stays on.
- A patch is for this visit only: leaving the page forgets it, so the next
  visit plays the disc as it is until you choose the patch again.

### Opening a pack from a link

A link of the form `play.html?pack=<address of an .lxpack>` offers that pack
when the page opens. The page names the site the pack comes from and installs
it only if you agree. The site hosting the file must allow other pages to read
it; when it does not, the page says so, and downloading the file and dropping
it on the page works instead.

## Translations and texture packs

Both become a disc patch first:

1. Open the [ROM patcher](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html)
   page and pick your disc.
2. In *Language translation patch*, choose the language (a shipped pack, or *Import my own pack* for a `.yaml`),
   and import a texture pack (`.pack.json`) in the *Texture replacement* section. Randomizer
   options can be added in the same run.
3. Press *Patch & download*. The page downloads the patched `.bin` and `.cue`
   for an emulator; then press *Download the patch (.ppf) to share* for the
   patch itself.
4. Drop the `.ppf` on the launcher or the play page.

From a terminal, `legaia-patcher translate import --pack <file.yaml> --input
<disc> --patch <file.ppf>` makes the translation patch. A translation imported
with the relayout option grows the disc, which a `.ppf` cannot describe: play
that one from the patched `.bin` itself (choose it as the disc). The full
translation workflow is [translating.md](translating.md).

## Using several mods at once

- **One expansion pack and one disc patch** play together: a randomized or
  translated disc with a pack on top.
- **One expansion pack at a time.** A pack can name packs it builds on
  (`requires`) or cannot run with (`conflicts`); the play page's library and
  the validator report those, but the engine loads only the active pack
  ([one active pack](../formats/expansion-pack.md#one-active-pack)).
- **One disc patch at a time.** Patches are not stacked, because two patches
  made against the same disc can overwrite the same bytes. To combine a
  randomizer seed, a translation and textures, make them in **one** ROM
  patcher run (or one `legaia-patcher` run), which gives one patch holding all
  of them.

## Saves made with mods

- A save made with an expansion pack carries the pack's progress in a block of
  its own. Loading it without the pack still works: the game says the pack is
  not loaded and keeps that progress to write back on the next save
  ([saves and packs](playing-and-viewing.md)).
- A save made on a patched disc is an ordinary save, and does not record which
  patch was on. Load it with the same patch to carry on the same run; loaded
  on another disc, it plays on with that disc's data.
- Desktop saves live in the saves folder whatever mods are on; browser saves
  live in the browser.

## Desktop and browser side by side

| | Desktop launcher | Browser play page |
|---|---|---|
| Add a pack | Drop it, or *Expansion pack...* | Drop it anywhere, or *Install another pack* |
| Where packs are kept | `packs/` in the saves folder | The browser's pack library |
| Turn a pack off | `Delete` on the pack button | *Disable* |
| Add a disc patch | Drop it, or *Change disc...* | Drop it anywhere, or *Play a disc patch* |
| How a patch is applied | A patched copy in `patched/` | Laid over the disc as it is read |
| How long a patch stays | Until you change disc | This visit |
| Packs at once | One | One |
| Pack from a link | No | `?pack=<url>` |

## When something goes wrong

| What you see | Why | What to do |
|---|---|---|
| *... has N error(s) and was not loaded* | The pack fails the validator | Tell the pack's author; the listed errors are what to fix |
| *Needs id@version: not installed* | The pack builds on another pack | Install that pack too |
| *was made for a different disc* | The patch targets another disc or build | Use a patch made for the USA disc (`SCUS-94254`) |
| *Choose your own Legend of Legaia (USA) disc first* | No unpatched disc is known yet | Choose your disc, then drop the patch again |
| *The pack could not be fetched* | The site hosting it does not allow other pages to read it | Download the `.lxpack` and drop it on the page |
| The game looks unpatched in an emulator | It was started from a save state made on the original disc | Start from the title screen or a memory-card save |

## Related

- [contributing-mods.md](contributing-mods.md) - sharing a mod you made, and what it must never contain.
- [making-expansion-packs.md](making-expansion-packs.md) - making a pack in the workbench or a text editor.
- [modding-and-translation.md](modding-and-translation.md) - the patcher's randomizer, texture and translation tools.
- [translating.md](translating.md) - a language pack, step by step.
- [playing-and-viewing.md](playing-and-viewing.md) - the engine itself.
