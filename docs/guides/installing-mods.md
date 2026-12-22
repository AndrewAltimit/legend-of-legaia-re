# Installing and using mods

To install a mod, drop its file on the desktop launcher or on the browser play
page. This guide covers the kinds of mod, the launcher's Mods page, the play
page's Mods panel, and using several mods together.

<a id="the-kinds-of-mod"></a>

## Kinds of mod

| Kind | File | What it changes | Where it plays |
|---|---|---|---|
| Expansion pack | `.lxpack` (or a pack folder) | Adds maps, quests, fights, trading cards and game modes; can change who the party is | The port, desktop and browser |
| Disc patch | `.ppf` | The disc's own data: a randomizer seed, a translation, textures | The port, emulators and consoles |
| Translation pack | `.yaml` | The game's text in another language | Make a disc patch from it first |
| Texture pack | `.pack.json` | Replacement images | Make a disc patch from it first |

Mods contain no game data, so you also need your own disc image. They are made
for the USA disc (`SCUS-94254`). The launcher does not apply a disc patch to
the French, German, Italian or Spanish disc, and expansion packs are untested
on those ([PAL builds](../reference/pal-builds.md#supported-features)).

You can make expansion packs with the [expansion
workbench](../tooling/expansion-workbench.md), and disc patches with the [ROM
patcher](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html)
or `legaia-patcher`.

## On the desktop

Start the launcher (*Legend of Legaia*, or `legaia-engine` without a
subcommand) and drop the mod's file on its window. While you drag, the help
box says what dropping the file will do.

### Expansion packs

1. Drop the `.lxpack` on the launcher, or choose *Mods...*, then *Add a
   pack...*.
2. The launcher checks the pack. If it has errors, the launcher refuses it and
   lists the first few. Otherwise it copies the pack into the packs folder and
   turns it on. The *Mods...* button then shows the pack's name, for example
   *Pack: Sample*, or *Pack: Sample +1* when a second pack is on.
3. Press *Play*. New Game and Continue use the pack, and the launcher
   remembers the choice.

To turn one pack off, use the Mods page below. To turn all packs off, press
`Delete` on the *Mods* button or right-click it.

The packs folder is `packs/` inside the folder that the *Saves folder* button
opens:

| System | Saves folder |
|---|---|
| Linux | `~/.local/share/legaia-engine` |
| Windows | `%APPDATA%\legaia-engine` |
| macOS | `~/Library/Application Support/legaia-engine` |
| [Portable mode](playing-and-viewing.md#portable-mode) | `portable-data/legaia-engine` in the game's folder |

An installed pack is stored there as `<id>.lxpack`, so you can delete the
downloaded file, and installing a newer version replaces the older one. You
can also copy an `.lxpack` or a pack folder into `packs/` yourself. A pack
folder that you drop on the launcher is not copied; it is read from where it
is, so later edits to it take effect. `legaia-engine packs` lists the packs
found. The packs included with the release are listed after yours.

To change packs while the game runs, drop one on the game window or use the
*Expansion pack* row on the `F12` Tools page; its *None* turns the pack off,
as the play page's *Disable* does. Start or continue a game first. A change is
refused:

- during a fight, a movie, an open menu or a scene change;
- while you stand on one of the pack's own maps, if you choose *None* or a pack
  without that map;
- when the two packs give the heroes different models
  ([packs that change the party](#packs-that-change-the-party)).

### The Mods page

*Mods...* on the launcher opens the Mods page:

![The launcher with its Mods page open in the right column: under Expansion packs on, Sample Expansion Pack 0.2.0 marked On 1 and Harder Climb 1.0.0 marked On 2; under Installed, off, a note that no other packs are installed, then the Add a pack and Open packs folder rows; under Disc patches, a note to drop a .ppf. The help box on the left says the pack Harder Climb was installed in the packs folder.](../../site/img/guides/launcher-mods-page.png)

The Mods page with two packs on: the sample pack, and an add-on that requires
it and so loads after it.

- *Expansion packs on* lists the active packs in load order (*On 1*, *On 2*).
  `Enter` turns a pack off. `Shift+Up` and `Shift+Down` (L2 and R2 on a
  controller) change the order.
- *Installed, off* lists the other packs. `Enter` turns one on, after the
  packs that are already on.
- *Add a pack...* opens a file dialog, and *Open packs folder* opens the
  folder, creating it if needed.
- *Disc patches* lists your own disc, each patched copy with its size, and
  *Remove N unused copies*.

`Delete` removes the selected pack or patched copy. The first press says what
will be removed and how much space it frees, and the second press removes it.
You cannot remove the disc in use, the packs that came with the game, or a
pack outside the packs folder.

### Disc patches

1. Drop the `.ppf` on the launcher, or pick it with *Choose disc...* (*Change
   disc...*).
2. The launcher makes a patched copy of your disc in the `patched/` folder
   beside `packs/`, checks it, and uses it as the disc to play. It does not
   change your own disc image.
3. To return to your own disc, right-click *Change disc...*.

A new patch is always applied to your original disc, not to an earlier patched
copy. Each copy takes about 470 MB, so after a new patch the launcher says how
many older copies there are. Remove them on the Mods page by pressing `Delete`
twice on a copy, or `Enter` twice on *Remove N unused copies*.

![The launcher's Mods page with two patched copies: under Disc patches, a Your own disc row marked Unpatched, the copy in use marked In use, another copy marked 445 MB, and a Remove 1 unused copy row marked 445 MB in orange.](../../site/img/guides/launcher-mods-patched.png)

Two patched copies: the one in use, and an older one that can be removed.

The launcher refuses a patch made for another disc before it writes anything.
It checks that the patch does not write past the end of your image, that its
validation block matches, and that the result is a Legend of Legaia (USA)
disc.

From a terminal, `legaia-patcher verify --input <your disc> --patch <file.ppf>
--output <copy.bin>` makes the same copy, and `legaia-engine play-window
--disc <copy.bin>` plays it.

## In the browser

On the [play
page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html), drop the
mod's file anywhere on the page, or open the *Mods* panel above the picture. A
line at the top of the panel names every mod that is on.

### Expansion packs

1. Load your disc.
2. Drop the `.lxpack` on the page, or choose it with *Install another pack*.
   The page checks it, adds it to this browser's pack library and turns it on.

The library keeps your packs between visits, but every visit starts with no
pack on. The panel shows each pack's cover, version and authors, says when a
pack needs or conflicts with another one, and gives the load order and any
settings that one pack overrides in another. Its buttons are:

- *Enable* turns a pack on, and *Disable* on its row turns it off.
- *Up* and *Down* change the load order.
- *Disable* below the list turns every pack off.
- *Remove* deletes a pack from the browser.

![The play page's Mods panel: the line Active: expansion pack Sample Expansion Pack + Harder Climb + disc patch seed-12345.ppf; a load-order line naming sample then harder and the two settings harder overrides; the pack library with the sample pack and Harder Climb on, each with Up, Down and Disable, and Clashing Lines off with Enable; and the Disc patch section saying the randomizer seed is laid over the disc.](../../site/img/guides/play-mods-panel.png)

The Mods panel with two packs on and a randomizer seed applied to the disc.

### Disc patches

Drop the `.ppf` on the page, or choose it with *Play a disc patch*, before or
after you load the disc. The page applies the patch as it reads your disc, so
it changes no file and makes no copy.

If a game is running, choosing or removing a patch restarts it. The page asks
first, so that you can export a save. Expansion packs stay on. The patch lasts
for this visit only, and you choose it again the next time.

### Opening a pack from a link

A link of the form `play.html?pack=<address of an .lxpack>` offers that pack
when the page opens. The page names the site the pack comes from and installs
it only if you agree. Some sites do not let other pages read their files. In
that case the page says so, and you can download the file and drop it on the
page instead.

## Translations and texture packs

To play a translation pack or a texture pack, make a disc patch from it:

1. Open the [ROM
   patcher](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html)
   and choose your disc.
2. For a translation, use *Language translation patch* and choose one of the
   included languages, or *Import my own pack* for a `.yaml`. For textures,
   import the `.pack.json` under *Texture replacement*. You can add randomizer
   options to the same patch.
3. Press *Patch & download*. This downloads the patched `.bin` and `.cue` for
   an emulator. *Download the patch (.ppf) to share* then gives you the patch.
4. Drop the `.ppf` on the launcher or the play page.

A translation imported with the relayout option makes the disc larger, which a
`.ppf` cannot describe. To play one, choose the patched `.bin` as the disc.

From a terminal, `legaia-patcher translate import --pack <file.yaml> --input
<disc> --patch <file.ppf>` makes the translation patch. [Translating the
game](translating.md) covers translations in full.

## Using several mods at once

You can use several expansion packs together with one disc patch.

Two disc patches cannot be combined, because both may change the same bytes.
To combine a randomizer seed, a translation and textures, choose all of them
in one ROM patcher run, which gives a single patch.

### Load order

Packs load in the order you set, except that a pack always loads after the
packs it needs (its `requires` list). If two packs change the same setting,
such as the XP curve or a multiplier, the later one applies, and the Mods page
and the play page name the setting.

### Packs that clash

Some packs cannot be used together, and the game does not start with them. The
launcher and the play page name the problem:

- Two packs define the same quest, dialog line, card or map.
- Two packs change the same part of the game: the encounters of one scene, an
  art on the same arrows for one hero, or an entrance on the same tiles.
- A pack needs another that is not on, or lists another in its `conflicts`.

![The launcher's Mods page with a third pack, Clashing Lines, turned on: all three show On 1 to On 3, a line under them reads Clash: sample and clash both define dialog.toml: lines.guide_intro, and the help box says These packs cannot play together, naming the same clash.](../../site/img/guides/launcher-mods-clash.png)

A pack that defines a line of the sample pack again. The launcher refuses the
set and names the clash.

The first two are allowed when the later pack lists the earlier one in
`requires`. Its content and encounters then replace the earlier pack's, and an
*Override:* line says so. Two entrances on the same tiles are both kept. Two
arts on the same arrows always clash. [How packs are
merged](../formats/expansion-pack.md#one-active-pack) has the full rules.

## Packs that change the party

A pack with a `party.toml` file, such as a play-as-Delilas pack, gives the
heroes other models. The Mods page and the play page show who you will play
as, for example *Plays as Gi (Vahn), Lu (Noa), Che (Gala)*. If several such
packs are on, the last one in load order sets the party.

The change is made from your own disc when the game starts:

- On the desktop, turn the pack on in the launcher before you press *Play*. If
  you load such a pack while the game runs, from the window or the `F12` Tools
  page, the game tells you to quit and start again.
- In the browser, turning the pack on or off restarts the disc, which ends the
  game in progress. The page asks first. A hot reload from the workbench that
  adds, changes or removes `party.toml` does the same.

[The modding SDK](modding-sdk.md#character-mods) describes how to make such a
pack.

## Saves made with mods

- Load a save with the same packs on as when you made it. The packs' progress
  is stored in the save under the first pack's id.
- If you load a save without its pack, the game tells you, and it keeps the
  pack's progress for the next save ([saves and
  packs](https://andrewaltimit.github.io/legend-of-legaia-re/guides/playing-expansion-packs.html#saves)).
- A save made on a patched disc is an ordinary save and does not record the
  patch. Use the same patch when you continue.
- Mods do not change where saves are kept: the saves folder on the desktop,
  and the browser's storage on the play page.

### The save editor

The [save
editor](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/save-editor.html)
opens a memory card or a single save and lets you change the money, the item
counts, and each party member's level, EXP, HP, MP and base stats. It runs in
the browser and uploads nothing.

![The save editor with a raw memory card open: Opened memcard1.mcr: 1 Legend of Legaia save; 251 item names read from the disc and kept in this browser; the save's block, Vahn - 0:00:00, selected; then Money (casino coins 0, gold 500), Vahn's level, EXP, HP, MP and base stats as fields, and the start of the item slots, Slot 0: Healing Leaf](../../site/img/guides/save-editor.jpg)

A memory card open in the save editor. Choose a save, then change the money,
each character's numbers and the items.

Values are limited to the game's own range, and a value that is already out of
range has a *Fix* button. The page lists every change before you download. An
edit changes only that value, the save's checksum, and the level, HP or MP
shown on the load screen.

The editor recognises files by their content:

- raw memory cards: `.mcr`, `.mcd`, `.mc`, `.srm`, `.ps`, `.ddf`, `.mem`;
- DexDrive `.gme`, VGS `.vgs` and PSP / Vita `.vmp` cards;
- single saves: `.mcs`, `.ps1`, `.psx`, `.mcb`, `.mcx`, `.pda`, PS3 `.psv` and
  raw blocks.

The download keeps the format you opened, or you can choose another, including
a card saved as a single save or the reverse. The console signs `.vmp` and
`.psv` files, so after an edit those are downloaded as a raw card or a `.mcs`
for an emulator.

Items are listed by number until the page can read their names from your disc.
Choose your `.bin` under *Item names*; if you already loaded the disc on
another page here, such as the [ROM
patcher](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html),
the editor uses it. It reads only the game's executable, and it keeps the
names in the browser until you press *Forget names*. A patched or translated
disc gives the names it uses.

<a id="coins-lost-to-an-older-delilas-challenge"></a>

### Casino coins and older Delilas Challenge patches

In an older version of the Delilas Challenge, clearing the course damaged the
casino coin count. The count should rise by 5000, but it went past the game's
limit and then showed as 0 or a negative number. To repair a save:

1. Patch your disc again with the current patcher.
2. Open the memory card in the [save
   editor](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/save-editor.html#delilas-coins)
   and press *Fix* beside the coin count. This restores the coins you had plus
   the 5000. If the count does not match this problem, it is set to the
   maximum of 9,999,999.
3. Download the card and copy it back to your emulator's memory-card folder.

<a id="desktop-and-browser-side-by-side"></a>

## Desktop and browser compared

|  | Desktop launcher | Browser play page |
|---|---|---|
| See and order mods | *Mods...* page | *Mods* panel |
| Add a pack | Drop it, or *Add a pack...* | Drop it anywhere, or *Install another pack* |
| Where packs are kept | `packs/` in the saves folder | The browser's pack library |
| Turn a pack off | `Enter` on its Mods row | *Disable* on its row |
| Reorder packs | `Shift+Up` / `Shift+Down`, or L2 / R2 | *Up* / *Down* |
| Remove a patched copy | `Delete` twice on its Mods row | No copy is made |
| Add a disc patch | Drop it, or *Change disc...* | Drop it anywhere, or *Play a disc patch* |
| How a patch is applied | A patched copy in `patched/` | Applied as the disc is read |
| How long a patch stays | Until you change disc | This visit |
| Packs at once | Several; the last party change applies | Several; the last party change applies |
| Pack from a link | No | `?pack=<url>` |

<a id="when-something-goes-wrong"></a>

## Troubleshooting

| Message or symptom | Cause | What to do |
|---|---|---|
| *... has N error(s) and was not loaded* | The pack fails the validator | Send the listed errors to the pack's author |
| *Needs id@version: not installed* | The pack builds on another pack | Install that pack too |
| *These packs cannot play together: a and b both define ...* | Two packs define the same thing | Turn one off, or ask an author to add the other to `requires` |
| *only one party applies: b's party.toml replaces a's* | Two packs change the party | Reorder them, or keep one on |
| *a (...) and b (...) both change the encounters of scene ...* | Two packs change the same game data under different names | Turn one off, or ask an author to add the other to `requires` |
| *the party changes (...); quit and start again* | A pack loaded into a running desktop game has another party | Quit to the launcher and start the game with that pack on |
| *was made for a different disc* | The patch targets another disc or build | Use a patch made for the USA disc (`SCUS-94254`) |
| *Choose your own Legend of Legaia (USA) disc first* | No unpatched disc is known yet | Choose your disc, then drop the patch again |
| *The pack could not be fetched* | The hosting site does not let other pages read it | Download the `.lxpack` and drop it on the page |
| The game looks unpatched in an emulator | Started from a save state made on the original disc | Start from the title screen or a memory-card save |

## Related

- [contributing-mods.md](contributing-mods.md) - sharing a mod you made, and what it must never contain.
- [making-expansion-packs.md](making-expansion-packs.md) - making a pack in the workbench or a text editor.
- [modding-sdk.md](modding-sdk.md) - building a pack from text files with `legaia-mod`.
- [modding-and-translation.md](modding-and-translation.md) - the patcher's randomizer, texture and translation tools.
- [translating.md](translating.md) - a language pack, step by step.
- [playing-and-viewing.md](playing-and-viewing.md) - the engine itself.
