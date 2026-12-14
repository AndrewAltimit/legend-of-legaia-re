# Installing and using mods

A mod for the port is one of two things: an **expansion pack** (new content
the engine loads beside your disc) or a **disc patch** (a change to your disc's
own data, such as a randomizer seed, a translation or new textures). Both work
the same way on the desktop and in the browser: drop the file on the launcher
or on the play page, or pick it with a button. Neither ever contains game data,
so you always need your own Legend of Legaia disc image - and mods are made
for the USA disc (`SCUS-94254`). The launcher does not lay a disc patch over
the French, German, Italian or Spanish disc, and expansion packs are untested
on one ([PAL builds](../reference/pal-builds.md#what-works)).

The site page `guides/installing-mods.html` mirrors this guide.

## The kinds of mod

| Kind | File | What it changes |
|---|---|---|
| Expansion pack | `.lxpack` (or a pack folder) | Adds maps, quests, fights, cards and game modes; can also change who the party is (`party.toml`) |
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

### The Mods page

*Mods...* on the launcher opens the **Mods page** in the right column. It
lists, top to bottom:

![The launcher with its Mods page open in the right column: under Expansion packs on, Sample Expansion Pack 0.2.0 marked On 1 and Harder Climb 1.0.0 marked On 2; under Installed, off, the Add a pack and Open packs folder rows; under Disc patches, a note to drop a .ppf](../../site/img/guides/launcher-mods-page.png)

- **Expansion packs on**, in your order, each with its place (*On 1*, *On 2*).
  `Enter` turns one off; `Shift+Up` / `Shift+Down` (L2 / R2 on a
  controller) moves it in the order.
- **Installed, off**: every other pack found. `Enter` turns one on, after the
  packs already on.
- **Add a pack...** (a file dialog) and **Open packs folder** (made if it is not
  there yet).
- **Disc patches**: your own disc when a patched copy is in use, every patched
  copy with its size, and *Remove N unused copies* when there are copies other
  than the one in use.

`Delete` removes the focused installed pack or patched copy, and only on a
second press: the first one says what would go and how much space it frees.
The disc in use, and a pack that came with the game or lives outside the
packs folder, are never removed here. When the packs on cannot play together,
the page and the help box name each clash.

![The launcher's Mods page with a third pack, Clashing Lines, turned on: a line under the packs reads Clash: sample and clash both define dialog.toml: lines.guide_intro, and the help box says these packs cannot play together](../../site/img/guides/launcher-mods-clash.png)

### Expansion packs

- **Drop an `.lxpack`** on the launcher, or use *Add a pack...* on the Mods
  page.
- **It is checked** with the same validator the game runs. A pack with errors
  is refused, and the help box lists the first few. A good one shows on the
  button by its short name (*Pack: Sample*).
- **It is installed.** A bundle dropped from elsewhere (your Downloads folder)
  is copied into the **packs folder** as `<id>.lxpack`, so it keeps working
  after you tidy the download away. Dropping a newer version of the same pack
  replaces the older one. A pack *folder* is read where it is, so a creator's
  edits show the next time it loads.
- **It is turned on**, after any packs already on. The button names the first
  pack and how many more are on (*Pack: Sample +1*).
- **Play.** New Game and Continue now play with the packs on. The choice is
  remembered between runs.
- **Turn one off** on the Mods page; `Delete` or a right-click on the *Mods*
  button turns them all off. **Uninstall** one with `Delete` (twice) on its
  row.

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
- **Clean up** on the Mods page: each copy is a full disc, about 470 MB, so
  after a new patch the help box says how many older copies there are and how
  much they hold. Nothing is deleted until you press `Delete` twice on a copy,
  or `Enter` twice on *Remove N unused copies*.

![The launcher's Mods page with two patched copies: under Disc patches, a Your own disc row marked Unpatched, the copy in use marked In use, another copy marked 445 MB, and a Remove 1 unused copy row](../../site/img/guides/launcher-mods-patched.png)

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

![The play page's Mods panel: the Active line naming two packs and a disc patch, the load order, the pack library with each pack's Up, Down and Disable, and the Disc patch section](../../site/img/guides/play-mods-panel.png)

### Expansion packs

- Load your disc first: a pack plays over it.
- **Drop an `.lxpack`**, or pick one with *Install another pack*. It is checked,
  installed in this browser's pack library and turned on, beside any packs
  already on.
- The library keeps installed packs between visits, each with its cover,
  version and authors, and says under a pack's row when it needs a pack you
  have not installed or conflicts with one you have.
- Every visit starts with no pack on: a row's *Enable* adds it to the packs on,
  an enabled row's *Up* / *Down* change the order and its *Disable* turns it
  off, the card's *Disable* turns them all off, and *Remove* deletes a pack
  from the browser. A line over the list gives the load order and any
  overrides.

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

- **Several expansion packs** play together, with one disc patch under them.
- **Load order.** A pack that another one `requires` always loads first;
  otherwise the packs load in the order you put them in. A later pack wins a
  setting both set (the XP curve, a multiplier), and the launcher's log and
  the play page's load-order line name each override.
- **Clashes.** Two packs that define the same thing - the same quest, dialog
  line, card or map - cannot play together unless the later one `requires`
  the earlier (then it replaces that thing on purpose). The set is refused
  before the game starts, and each clash is named: *sample and clash both
  define dialog.toml: lines.guide_intro*. A pack that `requires` a pack you
  have not turned on, or whose `conflicts` names one you have, is refused the
  same way. How sets are merged:
  [one active pack](../formats/expansion-pack.md#one-active-pack).
- **Clashes by what they change.** Two packs can also change the same part
  of the game under names of their own: both set the encounters of one
  scene, both put an art on the same arrows for one hero, or both put an
  entrance on the same tiles. That clashes the same way, and the message
  names the thing and both packs' entries: *a (battle.toml [[encounters]])
  and b (battle.toml [[encounters]]) both change the encounters of scene
  "town01"*. When the later pack `requires` the earlier, its encounters
  replace the earlier pack's and two entrances are both kept (with a note);
  two arts on one input always clash. On the play page the pack's row says
  which pack it clashes with; on the Mods page a *Clash:* line does, and an
  *Override:* line names what a pack replaces.
- **One party per set.** When several packs on change who the party is
  (`party.toml`), the last of them in load order gives the party and the
  others' are dropped; the Mods page and the play page say which
  ([below](#packs-that-change-the-party)).

## Packs that change the party

A pack with a `party.toml` (such as a play-as-Delilas pack) dresses the heroes
in other models. Its row on the Mods page and the play page says whom you will
play as (*Plays as Gi (Vahn), Lu (Noa), Che (Gala)*) before the game starts. The change is made to the game's boot files, from your own
disc, as the game starts with the pack:

- **Desktop:** it takes effect when the game starts with the pack on, and
  the launcher starts every game with the party of the packs on then (the
  original party when none has one). Inside a running game, a pack whose
  party differs from the one the game started with is not loaded in place
  (dropped on the window, or the `F12` Tools row): the notice says to quit
  and start again.
- **Browser:** enabling the pack asks first, then restarts the disc with the
  new party, ending the game in progress ("enter the game again"). Turning
  it off undoes it the same way: *Disable* (or a set without a party pack)
  asks, then loads the disc again with the original party. A workbench hot
  reload that adds, changes or drops `party.toml` does a full load the same
  way.

How a pack does it: the [modding SDK](modding-sdk.md#character-mods).

## Saves made with mods

- A save made with a set of expansion packs keeps the packs' progress under
  the first pack's id, so load it with the same packs on.
- A save made with an expansion pack carries the pack's progress in a block of
  its own. Loading it without the pack still works: the game says the pack is
  not loaded and keeps that progress to write back on the next save
  ([saves and packs](playing-and-viewing.md)).
- A save made on a patched disc is an ordinary save, and does not record which
  patch was on. Load it with the same patch to carry on the same run; loaded
  on another disc, it plays on with that disc's data.
- Desktop saves live in the saves folder whatever mods are on; browser saves
  live in the browser.

### The save editor

The site's [save editor](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/save-editor.html)
opens a memory card or a single save from any common emulator or card tool -
raw cards (`.mcr`, `.mcd`, `.mc`, `.srm`, `.ps`, `.ddf`, `.mem`), DexDrive
`.gme`, VGS `.vgs`, PSP / Vita `.vmp`, and single saves (`.mcs`, `.ps1`,
`.psx`, `.mcb`, `.mcx`, `.pda`, PS3 `.psv`, raw blocks) - recognised by
content, not extension. It runs in the browser; nothing is uploaded.

![The save editor with a raw memory card open: one Legend of Legaia save, item names read from the disc, the save's block selected, then the money, Vahn's level, EXP, HP, MP and base stats as fields, and the first item slot](../../site/img/guides/save-editor.jpg)

For each Legend of Legaia save it shows the money, each party member's level,
EXP, HP, MP and base stats, and the item counts, held to the game's own
limits. A value already out of range is flagged with a *Fix* button. An edit
changes that value and the save's checksum (plus the load screen's preview of
a level, HP or MP), and the page lists every change before the download. The
download keeps the format you opened; you can pick another, a card as one
save or a save as a card. `.vmp` and `.psv` files are signed by the console, so
an edited one is downloaded as a raw card or a `.mcs` for an emulator instead.

Items are listed by number until the page has your disc: the item names are
the game's text, so the site carries none and reads them from your own
image. Pick your `.bin` under *Item names*, or the page uses the disc this
browser already holds from the ROM patcher or another page. Only the game's
executable is read out of the image, and the names are kept in the browser
(*Forget names* deletes them). A patched or translated disc gives the names
it uses.

### Coins lost to an older Delilas Challenge

An older build of the Delilas Challenge broke the casino coin count when you
cleared the course: instead of gaining 5000 coins, the bank went past the
game's limit, read as 0 or negative, and stayed there, and winning more coins
never brought it back. Patch your disc again with a current patcher so it does
not happen again, then open the card in the [save editor](#the-save-editor).
The coin count is flagged, and *Fix* takes off exactly what the broken clear
added, leaving the coins you had plus the 5000 the clear was meant to pay; a
count that this does not explain is set to the 9,999,999 maximum instead.
Download the card and copy it back to where your emulator keeps its cards.

## Desktop and browser side by side

| | Desktop launcher | Browser play page |
|---|---|---|
| See and order mods | *Mods...* page | *Mods* panel |
| Add a pack | Drop it, or *Add a pack...* | Drop it anywhere, or *Install another pack* |
| Where packs are kept | `packs/` in the saves folder | The browser's pack library |
| Turn a pack off | `Enter` on its Mods row | *Disable* on its row |
| Reorder packs | `Shift+Up` / `Shift+Down`, or L2 / R2 | *Up* / *Down* |
| Remove a patched copy | `Delete` twice on its Mods row | No copy is made |
| Add a disc patch | Drop it, or *Change disc...* | Drop it anywhere, or *Play a disc patch* |
| How a patch is applied | A patched copy in `patched/` | Laid over the disc as it is read |
| How long a patch stays | Until you change disc | This visit |
| Packs at once | Several; the last party change applies | Several; the last party change applies |
| Pack from a link | No | `?pack=<url>` |

## When something goes wrong

| What you see | Why | What to do |
|---|---|---|
| *... has N error(s) and was not loaded* | The pack fails the validator | Tell the pack's author; the listed errors are what to fix |
| *Needs id@version: not installed* | The pack builds on another pack | Install that pack too |
| *These packs cannot play together: a and b both define ...* | Two packs define the same thing | Turn one off, or ask an author to `requires` the other |
| *only one party applies: b's party.toml replaces a's* | Two packs change the party | Reorder them, or keep one on |
| *a (...) and b (...) both change the encounters of scene ...* | Two packs change the same game data under different names | Turn one off, or ask an author to `requires` the other |
| *the party changes (...); quit and start again* | A pack loaded into a running desktop game has another party | Quit to the launcher and start the game with that pack on |
| *was made for a different disc* | The patch targets another disc or build | Use a patch made for the USA disc (`SCUS-94254`) |
| *Choose your own Legend of Legaia (USA) disc first* | No unpatched disc is known yet | Choose your disc, then drop the patch again |
| *The pack could not be fetched* | The site hosting it does not allow other pages to read it | Download the `.lxpack` and drop it on the page |
| The game looks unpatched in an emulator | It was started from a save state made on the original disc | Start from the title screen or a memory-card save |

## Related

- [contributing-mods.md](contributing-mods.md) - sharing a mod you made, and what it must never contain.
- [making-expansion-packs.md](making-expansion-packs.md) - making a pack in the workbench or a text editor.
- [modding-sdk.md](modding-sdk.md) - building a pack from text files with `legaia-mod`.
- [modding-and-translation.md](modding-and-translation.md) - the patcher's randomizer, texture and translation tools.
- [translating.md](translating.md) - a language pack, step by step.
- [playing-and-viewing.md](playing-and-viewing.md) - the engine itself.
