# Translating the game

How to translate the game's text from your own USA disc and play the result.
You edit one text file and need no programming. You can work in the browser or
on the command line. The [translation
reference](../tooling/translation/index.md) has the technical details.

## What you need

- A disc image of your own **USA** copy (`SCUS-94254`): a `.bin` file (Mode
  2/2352) or its `.cue` sheet. A translation does not apply to the European or
  Japanese discs, but you can *export* those to read their text beside yours.
  A Japanese export gives the original dialog as readable text.
- The [ROM patcher
  page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html),
  which runs in your browser and uploads nothing, or the `legaia-patcher`
  program from a release ([getting started](getting-started.md)).
- For editing outside the browser, a text editor that saves UTF-8, such as
  Notepad++, VS Code, Kate, or TextEdit in plain-text mode.
- Something to play it in: the port (desktop or browser), which takes the pack
  file itself, or an emulator, which needs a patched disc.

## How a translation works

The game's text is in many places on the disc: names in the game's program,
dialog in each scene's data, and menu labels in the menu code. The tools
collect it into one YAML file, called a **language pack**, with one entry for
each piece of text:

```
  - key: 'scus:str:0x80012260'    # where the text lives on the disc
    context: 'item 0x79'          # a hint for you
    source: 'Healing Berry'       # the English text
    translation: ''               # you write here
    budget: 13                    # how many bytes fit here
```

Edit only `translation:`, and leave `key`, `source` and `budget` as they are.
An empty entry stays in English, so you can play an unfinished pack.

Each piece of text has a limited amount of room, its **budget**. How strict
the limit is depends on the kind of text ([text length](#text-length)).

## Working pack and shareable pack

| Pack | Contains | Share it? |
|---|---|---|
| **Working pack** | The English text from your disc (`source:`) and your translations. This is the one you edit. | **No**, because it contains the game's text |
| **Shareable pack** | Only your translations, each with its place on the disc (`key`) | Yes. Anyone who owns the disc can apply it. |

To make a shareable pack from a working pack, use *Make a shareable pack* on
the ROM patcher page, or `translate strip` on the command line.

<a id="path-a-in-your-browser"></a>

## Translating in the browser

Use the [ROM patcher
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html)
to export, check and apply the pack.

1. Choose your disc under *Disc image*, and open the *Language* section at the
   top of the form.
2. With *Language* set to *None*, press *Export a starter pack from my disc*.
   This downloads `legaia_en.working.yaml` with every `translation:` empty. To
   continue an existing translation, choose that language or *Import my own
   pack* first, and the button becomes *Export a working copy of this pack*.
3. Edit the file. Set `language:` to your language code (`fr`, `pt-BR` and so
   on), add your name under `contributors:`, and fill in the `translation:`
   fields. The [markup table](#text-codes) shows which codes to keep.
4. Set *Language* to *Import my own pack (.yaml)* and choose your file.
5. Press *Check pack against my disc*. The page tries the import without
   writing anything, and reports for each section how many lines fit and why
   the others do not.
6. If lines were skipped, *Download skipped lines (.csv)* lists each one with
   its `key`, a `reason` and the full `message`. Correct them and check again
   ([messages](#lines-that-stay-in-english)).
7. Play it. In the port, drop the `.yaml` on the launcher or on the play page
   ([testing](#testing-your-translation)). For an emulator, press *Patch &
   download* to make a patched disc for your own use. You can add randomizer
   options, and *Give translated dialog more room* if scenes are too full
   ([details](#giving-dialog-more-room)).
8. To share your work, press *Make a shareable pack (.yaml, no English)*.

<a id="editing-in-the-workbench"></a>

### The translation workbench

![The translation workbench with the published French pack loaded: on the left the top of the line list, 98.3% translated, each row an English item name over its French one with its byte count; on the right the picked line, Platinum Card, its translation Carte Platine, 13 of 15 bytes, fits in place, 74 of 104 pixels on the item list, and the accent picker](../../site/img/guides/translation-workbench.jpg)

The workbench with the published French pack. The selected line is on the
right, with its size in bytes and in pixels.

Instead of a text editor, you can use the [translation
workbench](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/translation-workbench.html)
for steps 2 to 6. Choose your disc there, and load a published pack, your own
`.yaml` or a new one. The list on the left shows the lines, which you can
search and filter. The editor on the right shows the selected line in English,
the other rows of its dialog box and your translation. As you type, it shows:

- the size in bytes and the room available, and any character that the game
  cannot draw, with buttons to correct it;
- the width on the screen in the game's own font, and a picture of the dialog
  box;
- whether the scene still fits, a moment after you stop typing.

Other parts of the page:

- The palettes under the text insert special characters for each language, and
  in *Symbols* every [button and icon](#buttons-and-icons) the game can draw.
- *Accents* sets how [accented letters](#accents) are written to the disc.
- `Ctrl+Enter` or `Alt+Down` goes to the next line, and `Alt+Up` to the
  previous one.
- *Space and budgets* shows the room left in each section, name table, menu
  and scene. Click a row to list its lines.
- *Check against my disc* runs the full check.

The browser saves your edits as you type, and the page offers to continue them
next time. Download the working pack to keep a copy. To try it in the port, drop
that file on the launcher or the play page; to make a patched disc, load it on
the ROM patcher page.

<a id="path-b-on-the-command-line"></a>

## Translating on the command line

The commands take a `.bin` or its `.cue`.

1. Export the disc's text to a working pack:

   ```bash
   legaia-patcher translate export --input "Legend of Legaia (USA).bin" -o legaia_en.yaml
   ```
2. Make an empty pack for your language. Add `--resume site/lang/fr.yaml` to
   start from a published one:

   ```bash
   legaia-patcher translate init --lang fr --from legaia_en.yaml --contributor "Your Name" -o legaia_fr.yaml
   ```
3. Translate it in your editor. For a team, `init --chunk 500` splits the pack
   into parts, and `merge` joins them:

   ```bash
   legaia-patcher translate merge --base legaia_fr.yaml --pack legaia_fr.001.yaml --pack legaia_fr.002.yaml -o legaia_fr.yaml
   ```
4. Check it against your disc. Nothing is written:

   ```bash
   legaia-patcher translate stats --pack legaia_fr.yaml --input "Legend of Legaia (USA).bin"
   ```
5. Apply it to a copy of your disc, and write a PPF patch:

   ```bash
   legaia-patcher translate import --input "Legend of Legaia (USA).bin" --pack legaia_fr.yaml --output legaia_fr.bin --patch legaia_fr.ppf
   ```
6. Make the shareable pack:

   ```bash
   legaia-patcher translate strip --pack legaia_fr.yaml -o fr.yaml
   ```

`stats` and `import` group the skipped lines by reason, and `--verbose` lists
each one with its key. Your original image is never changed. You can share the
PPF, but not the patched image. The [CLI
reference](../tooling/translation/index.md#cli-reference) has every option.

<a id="how-much-room-does-a-line-have"></a>

## Text length

The `budget:` field is the number of **bytes** available. A plain letter is
one byte, and a code such as `{c1:00}` is two. Longer text is often possible,
depending on its kind.

### Names

Names and descriptions of items, item types, spells, arts and accessories are
stored one after another, each in a slot rounded up to a multiple of 4 bytes.
The spare room therefore depends on the English name: `Potion` has one spare
byte, `Antidote` three, and `Medicine` none.

If a name is longer than its slot, the tools move it automatically to free
space in the same table, which includes the bytes saved by shorter
translations. If the table has no room left (`no free run`), shorten that name
or others in the same table.

Monster names can be up to 15 bytes, the longest the game uses. Party names (9
bytes) and place names on the world map (31 bytes) have fixed sizes.

### Menu and battle labels

Menu commands, battle messages and system prompts that are longer than their
slot are also moved automatically, and the tools change the game code to point
to the new place. The room comes from labels that your translation made
shorter and, for the pause, shop and save menus, from spare bytes kept for
translations.

A few labels cannot be moved, so you have to abbreviate them. *Room per
category* on the workbench and `legaia-patcher translate space` show how much
room each category has left.

### Dialog

For dialog, the limit applies to a whole scene, and the budget of a line is
only a guide. Each scene's dialog is compressed, and on the USA disc it fills
its space completely. A line that is longer than the English usually fits,
because the tools move the rest of the scene. The scene as a whole cannot
grow. Translated text compresses a little less well than English, so a scene
can become too large even if no line got longer.

When that happens, the tools put some of the scene's lines back in English,
starting with the ones that take the most room, and report each one. Shorten
those lines, or others in the same scene, and check again.

### Giving dialog more room

*Give translated dialog more room* on the site, `--allow-relayout` on the
command line, removes the limit for dialog. A scene that is too large gets
extra 2048-byte sectors, and the rest of the disc moves to make room. The
official European discs were made in the same way. It has three consequences:

- The disc image becomes larger, usually by a few KB.
- You get only the patched image and no PPF, because a PPF cannot describe a
  change of size. The command line refuses `--patch` with `--allow-relayout`.
- Emulator save states made with another version of the disc no longer work.
  Start the game from the beginning or from a memory-card save.

<a id="room-on-screen"></a>

### Width on the screen

The game does not wrap text. A row of dialog ends only where you put a `|` or
where a new line starts, and a row that is too wide runs past the edge of the
box. A very long item name runs into the quantity column of the item list.

Approximate widths in the game's font: a dialog row holds about 244 pixels
(three rows per box), an item name in the pause menu or a shop about 104.
Narrow letters (`i`, `l`) take far less room than wide ones (`M`, `W`), so the
number of characters is only a guide. The full table is in [line width and
wrapping](../formats/dialog-font.md#line-width-and-wrapping).

The [workbench](#the-translation-workbench) measures each line as you type and
draws it in the game's font. From the command line, `legaia-patcher translate
space --input DISC.bin --pack my_pack.yaml` reports a whole pack's room.

The reference has the rules for each section under
[budgets](../tooling/translation/space-and-budgets.md).

<a id="why-did-my-line-stay-english"></a>

## Lines that stay in English

A line stays in English if its `translation:` is empty or if the import
skipped it. The messages for skipped lines are below, grouped as in the report
and in the `reason` column of the CSV file. `N` and `M` stand for numbers.

| Message | What it means | What to do |
|---|---|---|
| **Over budget** |  |  |
| `translation needs N bytes but the in-place budget is M (shorten the text)` | a label, fixed field or line cannot grow | shorten to M bytes or fewer |
| `... and the scene MAN could not be grown to fit it` | no room could be made in this scene | shorten, or give dialog more room |
| `... and the script walk does not reach this line, so it cannot be relocated` | this line can only be replaced in place | keep it at or under its English length |
| **Scene dialog does not recompress into its footprint** |  |  |
| `scene N: rolled back - the scene's dialog no longer recompresses into its N byte footprint` | the scene was full, so this line went back to English | shorten it or other lines of the scene, or give dialog more room |
| **Name longer than the name tables have room for** |  |  |
| `... the name tables have no free run that long to move it into` | every free byte of the table is used | shorten this name or others in the same section |
| **Monster name longer than 15 bytes** |  |  |
| `monster N: name needs N bytes but a monster name holds at most 15` | the game's limit for enemy names | shorten to 15 bytes |
| **Not encodable in the retail glyph set** |  |  |
| `translation not encodable: 'é' is not in the retail NTSC font - fold it to 'e', or turn on the accent font` | the pack is in the default accent mode | set `accents: font` (the letter draws) or `accents: fold` (it becomes `e`); see [accents](#accents) |
| `translation not encodable: 'Ж' (U+0416) is not in the retail glyph set and has no fold` | no font here can draw it | write it with Latin letters |
| `translation not encodable: malformed escape` / `stray '}'` | a brace that is not a valid token | fix the token; write literal braces as `{7b}` / `{7d}` |
| `translation not encodable: 0xNN is not a 2-byte opcode` | a `{xx:yy}` token with the wrong first byte | copy the token exactly from `source:` |
| `pack source doesn't encode (corrupted pack?)` | the `source:` field was changed | restore it, or re-export |
| **Not on this disc (wrong image or conflicting patch)** |  |  |
| `disc bytes don't match the pack source` | the disc does not hold the expected text | use a clean, unpatched USA disc |
| `this disc's text is N bytes but the pack expects M - the pack was not built for this image` | the same, for a shareable pack | use a clean, unpatched USA disc |
| **Other** |  |  |
| `PROT entry N: M other line(s) of this scene no longer sit where the pack expects them` | the disc was already patched, so the scene moved | import onto a fresh copy of the original disc |
| `segment framing not found at the keyed offset` | the line is not where the key says | import onto a fresh copy; do not edit keys |
| `the text framing at this offset is a coincidence inside a decoded instruction's operands` | the entry was never real dialog | leave it empty |
| `PROT entry N is not a dialog carrier on this disc` | the entry was never real dialog | leave it empty, or re-export |
| `party name must fit 9 bytes` | the party-name field is fixed | shorten to 9 bytes |
| `a monster name takes printable glyphs only` | enemy names take plain characters, apart from their badge | use plain letters; keep the `{5e:xx}` badge and ` $N` suffix as in `source:` |
| `growing the record for a N-byte name would make it larger than any retail record` | this enemy's record cannot grow that far | shorten the name |
| `unrecognized key shape` | the `key:` was edited | restore the key |
| `no NUL-terminated string at this VA`, `no named monster record at this id`, `scene MAN not found`, ... | the key does not match this disc | use the USA disc and unedited keys |

<a id="text-markup-quick-reference"></a>

## Text codes

Some codes in the text control its formatting:

| Write | Means | Rule |
|---|---|---|
| `\|` | a new line inside the text box | move it to where your sentence should break |
| `{c1:00}` | a character's name | keep it; it may move within the sentence |
| `{c2:..}` `{c3:..}` `{c5:..}` | an item / magic / art name | keep it |
| `{cf:..}` | a colour change | keep it, around the same words |
| `{ce:..}` | a button, icon or number, such as `{ce:00}` = the X button | keep it, or add one; see [buttons and icons](#buttons-and-icons) |
| other `{xx:yy}` | spacing and control codes | keep it |
| `{xx}` | one special byte (`{01}` = item icon) | keep it |
| `{7b}` / `{7d}` | a literal `{` / `}` | use these instead of typing braces |

The names that replace these codes come from the tables you also translate, so
write sentences that are correct with any of them.

### Buttons and icons

`{ce:NN}` draws a picture inside the text: a controller button (`{ce:00}` is
the X button), a gold or target badge, an equipment-slot icon, an element
icon, or a number.

You can type a name instead, which gives the same result: `{btn:x}`,
`{btn:circle}`, `{icon:gold}`, `{icon:legs}`, `{icon:fire}`, `{icon:fire2}`,
and so on.

The *Symbols* palette on the workbench shows and inserts them all. The full
list of names is in the [pack format
reference](../tooling/translation/pack-format.md#symbols).

### Accents

The game's font has only plain English letters. Type accents as usual, and
choose for the whole pack what happens to them:

- `accents: font` (*Draw them* on the workbench) adds accented letters to the
  game's font, made from the letters on your disc. It covers the Western
  European accents (`é è ê ë à â ä á ã å ç ñ í ì î ï ó ò ô ö õ ú ù û ü ÿ ß æ œ
  ¿ ¡ °` and their capitals).
- `accents: fold` replaces them with plain letters, so `Épée` becomes `Epee`.
- By default, the tools report every accent so that you can choose.

Letters outside that set (Polish `ł`, Czech `č`) become plain letters in both
modes. Cyrillic, Greek, Chinese, Japanese and Korean cannot be drawn at all.
The command-line import takes `--accents font` (or `fold`) to override the
pack. Details: [markup and
encoding](../tooling/translation/pack-format.md#text-markup-and-encoding).

Some characters that word processors insert are replaced automatically: curly
quotes become `'` and `"`, en and em dashes and the minus sign become `-`, the
ellipsis becomes `...`, and a non-breaking space becomes a plain space. Other
characters that the font does not have are reported.

## Testing your translation

- The quickest way is the port. Drop the pack's `.yaml` on the desktop launcher
  or on the [play page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html).
  It takes a working pack, finished or not, and says how many lines stay in
  English. The F12 panel's *Scenes* page then goes straight to the scene you are
  working on. After an edit, drop the file again.
- The port applies a pack without *Give translated dialog more room*. To test
  with that option, choose the patched `.bin` as your disc.
- In an emulator, start the patched disc from the beginning or from a memory-card save. An
  emulator save state contains the text of the disc it was made on, so it
  shows the old text, or fails if the disc's layout changed.
- Read the lines of a scene together. A text box shows up to three lines, and
  consecutive entries in the pack are consecutive rows of the same box.
- Look at lists and menus, where long names can run into the next column.
- Keep your original image. The tools never change it.

## Glossary

- Language pack: the YAML file holding the text and your translations
- Working pack: a pack with the English `source:` text; for your own use only
- Shareable pack: only your translations and keys; safe to share (also called
  a distributable pack)
- Key: where a piece of text lives on the disc, such as `man:4:0x210`
- Budget: how many bytes a translation may take in place
- Byte: one letter, digit or punctuation mark; a `{xx:yy}` token is two
- Scene / footprint: one area of the game, and the fixed space its compressed
  dialog occupies on the disc
- Relayout: growing a scene by whole sectors, shifting the rest of the disc
- PPF: a small patch file that turns a clean disc into the patched one
- Token: a `{...}` code standing for a name, colour, icon or special byte

<a id="faq"></a>

## Other questions

- Letting names grow: No option is needed (there is no `--relocate-names`).
  Names that are too long for their slot are moved automatically.
- Sharing: You can share the shareable pack and a PPF patch. Do not share a
  working pack, a pack lifted from another disc, or a patched disc image,
  because they contain the game's own text and data.
- Russian, Greek, Japanese, Chinese and Korean: These are not supported,
  because they need more letters than the game's font has room for.
- Starting from an existing pack: Choose it and press *Export a working copy
  of this pack*, or pass `--resume their-pack.yaml` to `translate init`.
- Using the randomizer as well: Choose a language and any randomizer options,
  and patch once. Dialog is applied before the randomizer and names after it,
  so they do not conflict.
- A short line that is still reported: Dialog is limited for each scene, so
  another line of the same scene may have used the room.
- European discs: If you own a European or fan-translated disc, *Translation
  from another disc I own* turns its text into a pack for the USA disc
  ([translations from another
  disc](../tooling/translation/pack-format.md#packs-from-other-builds)).
- The title-screen logo: Text that is part of a picture needs replacement
  artwork ([text baked into
  textures](../tooling/translation/textures-and-fonts.md)).

<a id="where-to-go-next"></a>

## See also

- [Translation reference](../tooling/translation/index.md) - pack shapes, the
  workflow, what may be committed, and every CLI flag.
- [Pack format](../tooling/translation/pack-format.md) - the YAML schema,
  every section and key shape, markup.
- [Space and budgets](../tooling/translation/space-and-budgets.md) - how much
  room every kind of text has, and why.
- [Dialog import](../tooling/translation/dialog-import.md) - how scenes are
  rewritten, rolled back and relaid out.
- [UI strings](../tooling/translation/ui-strings.md) - menu and battle labels.
- [Textures and fonts](../tooling/translation/textures-and-fonts.md) - text in
  pictures, and the font.
- [pal-localizations.md](../tooling/pal-localizations.md) - lifting text from
  an official European or fan-translated disc.
- [modding-and-translation.md](modding-and-translation.md) - the rest of the
  patcher: randomizer, monster edits, textures.
