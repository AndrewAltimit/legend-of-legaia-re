# Site shell

The pages under `site/` share one chrome, injected at runtime by
`site/js/layout.js` and styled by `site/css/styles.css`. This page describes that chrome at each viewport width, the navigation that the
narrow layout has to keep, and the gates for mistakes that leave a feature in the
source but stop it from working, such as a breakpoint that a later CSS rule
overrides.

## The four chrome pieces

| Piece | Class | What it navigates |
|---|---|---|
| Top bar | `.topbar` | Brand, zone tabs (Explore / Guides / Technical docs), search, disc chip, theme toggle, GitHub. |
| Icon rail | `.rail` | The six top-level areas: Home, Play, Mods, Browse, Guides, Docs. |
| Sidebar | `.sidebar` | The page list *within* the current zone. |
| TOC rail | `.toc-rail`, `.toc-inline` | Headings of the current docs page: a rail on a wide window, a closed box under the page header below 1400px. |

The rail and the sidebar are **different destination sets**. The rail crosses
zones; the sidebar lists pages inside one. Neither is a subset of the other, so
hiding one and keeping the other is not a safe simplification on its own.

## The three zones

| Zone | Holds | Landing page |
|---|---|---|
| Explore | The interactive pages: the port, the viewers, the patcher, the game tables. | `index.html` |
| Guides | Using the tools, mods, expansion packs, the game's glitches and secrets, and the porting method for a general reader. | `guides/index.html` |
| Technical docs | The reverse engineering and the port's internals: subsystems, formats, instruments, reference. | `architecture.html` |

A page's zone is the `NAV` section that lists it (`READING_ZONES`), never its
URL, so a page can change zone without its address changing. `tooling/` serves
both reading zones: the how-to pages (extraction, the randomizer, language
packs) and the "Porting other games" method pages are guides, the instruments are
technical docs. Place a new page by its reader: someone using a tool or curious
about the game gets a guide; someone asking how the bytes or the code work gets
a technical doc. Both reading zones share one page layout, `.zone-docs`.

## Pages that were merged

A page that is merged into another one keeps its address. Its row leaves `PAGES`
and `NAV`, and the `REDIRECTS` table in `_gen.py` gets one: the old path, the
page that took the content, and the new place of each old section id. `_gen.py`
writes a small `noindex` page at the old address. Its script leads to the new
place of the section in the link, and a refresh inside `<noscript>` and a
visible link lead to the default place. The page is not in the sidebar, the
search index or the sitemap.

`check-site-links.py` checks every place a redirect leads to, and fails when a
page of the site still links to an old address. A section that moves while its
page stays uses the *Moved headings* component instead.

## The sidebar's page list

`NAV` in `layout.js` is the single source of truth for page order, the reading
zones' sidebars, prev / next and the explore sidebar's groups. A page exists for the
shell only when it has a `NAV` entry, and exists at all only when `_gen.py`
writes it - a new page needs both. `check-site-links.py` holds the two tables
to each other: a `PAGES` row with no `NAV` key is an orphan (the sidebar,
prev / next and search never list it), and a `NAV` href the generator never
writes is a dead sidebar row. Neither appears as an href in the generated
HTML, so the page-link scan alone cannot see them.

Three fields shape what a reader sees:

- **`label` is a key, `title` is the text.** `label` keys `READING_ZONES`, the
  persisted collapse state and the search index, so it never changes; `title`
  is the reader-facing name (`subsystems` reads "How the game works").
- **`{ heading: '...' }` rows open a group.** They render as a
  `.sidebar-subhead` button inside a long section and are not pages: every walker of
  `NAV` items skips a row with no `key`, so they do not appear in prev / next or the
  explore groups. The sidebar wraps each title and the
  items up to the next one in a `.sidebar-group`: the title folds and opens the
  items, which hang off a guide rail (`.sidebar-group-items`). The fold is kept
  between pages, and the group of the current page is always open.
- **Every row of the sidebar does something when clicked.** A plain text label
  in a list of links reads as a link that is broken, so the sidebar has none.
- **Long sections open collapsed.** `COLLAPSED_BY_DEFAULT` names the reference
  sections; one opens when it holds the current page or the reader opened it
  before. All of them expanded at once is a list that buries the short section a
  newcomer wants. The guides' sections are short and open.

Every long section is grouped, and the groups are not the sidebar's alone: a
section's index page (`site/_content/<section>/index.html`) presents its pages
under the same subjects in the same order, after a reading order for a newcomer
and a table of where to look something up, and for the formats section so do
`docs/formats/overview.md`. Moving a page between groups means moving it in
each. Items inside a group run from overview to detail.

A **companion page** is indented under the page it extends and carries a `kind`
that says how it is meant to be used:

| `kind` | In the series box | For |
|---|---|---|
| `more` | In depth | Explains one part of the subject; read after the main page. |
| `ref` | Reference | Tables to look something up in. |
| `notes` | Case notes | Measurements and findings about single cases. |

List companions in that order. The shell does two things with them:

- **The sidebar folds them.** The parent's row gets a button with the number of
  companions (`openFamily()`), and the list opens when the reader is on one of
  the subject's pages. Rows with `indent` and no `kind` stay visible; the guides use these.
- **Each page gets a series box** (`buildSeriesBox()`, `.series-box`): under the
  header of a companion, at the foot of the subject's main page. It lists the
  subject's pages by kind, so a page does not carry its own table of siblings.
  A list of more than six pages is closed up to 700px wide.

A companion's label is `<subject>: <topic>`. The full label shows wherever it
stands alone (search, prev / next, breadcrumb); the fold and the series box drop
the prefix. Name the topic by what the page holds, not by "internals" or "part 2",
unless the page really is a mixed reference.

A subject with more than about ten companions gets a second level. A row with
`sub: true` belongs to the companion above it (its hub) and is folded under it,
in the sidebar and in the index page's list; the series box shows the hub with a
count, and lists the whole group only on the group's own pages. Make the hub a
page a reader can start from: *Cast modules: spell by spell* holds the index of
all spells, *Packs: maps* the outline of a map file.

The index page of each technical section links every page the sidebar lists in
it, companions included; `check-site-links.py` checks that. All of them use
`ul.subject-list`.

The explore sidebar is built from `EXPLORE_GROUPS` rather than from `NAV`
sections. A `'#Name'` entry in a group's `keys` opens a group there, the
explore counterpart of a `{ heading }` row.

Two things the shell derives from `NAV` instead of trusting the page:

- **The breadcrumb.** Each page's hand-written `.breadcrumb` is the no-JS
  fallback; `syncBreadcrumb()` rewrites it as Home, the zone, the section
  (linked to its index when it has one), any series index or indented parent
  above the page, then the page's own sidebar label. Hand-written trails had
  drifted - some linked their section, some did not, and leaves kept the
  wording of a page's first draft.
- **The drawer's scroll position.** `revealActiveRow()` scrolls the current
  page's row into view after the saved scroll position is restored and every
  time the phone drawer opens. Without it the drawer opened on the two
  always-expanded sections, with the reader's own page below its fold. On a
  phone the scroller is the drawer's `.sidebar-list`, not the drawer, so the
  scroll position never takes the zone strip away; `sidebarScroller()` picks
  whichever of the two scrolls at the current width, and the saved position is
  the list's.

## Themes

Dark is the default; light is opt-in through the top-bar toggle
(`buildThemeToggle`), which stores `site-theme` and sets `data-theme="light"`
on the root element. The page template's head carries a one-line script that
applies a stored choice before the stylesheet loads, so a light-theme reader never sees a dark first paint.

The whole light palette is one block, `:root[data-theme="light"]`, restating
the custom properties declared on `:root`. That only works while components
take every colour from a property: a literal colour in a shared rule, a page
`<style>` block or a doc SVG is a spot the light theme cannot reach. The game
palette chips (element colours, art cards) are the deliberate exception - they
keep a dark ground in both themes rather than being re-picked.

## Shared components

Content pages are built from a fixed vocabulary, indexed in the comment block
at the top of `site/css/styles.css` with a longer note beside each rule.

| Component | Classes | Use it for |
|---|---|---|
| Callout | `.callout` + `.callout-tip` / `-warn` / `-trap` / `-provenance` / `-limit`, optional `.callout-title` | A statement of a different kind from the prose around it: a trap, a caveat, how a claim is known, what an instrument cannot see. |
| Status badge | `.status-badge` + `.sb-confirmed` / `-inferred` / `-unknown` / `-works` / `-mostly` / `-partial` / `-rough` / `-planned` | A confidence level or a port status, inline. |
| Status list | `ul.status-list` (+ `.cols-2`) | Badge, name and one line per feature. |
| Subject index | `ul.subject-list`, companions tagged with `.subject-kind` | A section index whose subjects have companion pages: the main page stands out and its companions sit under it. |
| Card index | `.card-grid` (+ `.cols-2..4`, `.compact`) of `a.card` | A section index; a card is the link. |
| Spec list | `dl.kv` | A fact sheet at the top of a page (key, value). |
| Terms box | `dl.kv.terms` | The words a page uses, defined once before the page uses them. |
| Stacked list | `dl.kv.stack` (with `.terms`) | A catalogue of named things (scripts, probes, files): the name on its own line, the description under it, at every width. |
| Retail / port / evidence | `dl.rpe` with `dt.rpe-retail` / `.rpe-port` / `.rpe-evidence` | A point where the game and the port have to be told apart. |
| Sequence | `ol.seq` | Numbered steps that need sentences; an item may hold paragraphs. |
| Pipeline | `ol.steps` (+ `.steps-vertical`) | A linear sequence of short labelled stages. |
| Lists | `ul.bullets`, `ol.bullets`, or a class-less list | Parallel items. An item may hold paragraphs, and either kind may nest in the other. |
| Link columns | `ul.bullets.cols-2` | A list of short links (a tour's list into its reference pages); two columns from 760px, one below. |
| Sub-heading | `h4` inside a section | A third level under an `h3`. |
| Provenance line | `p.provenance` | The routine, address range or dump a claim rests on, under the block it sources. |
| Formula | `pre.formula`, `figure.formula` | One formula, stated once, with the line that reads it out as the caption. |
| Tables | `table.byte-layout`, `table.compact`, `table.narrow`, `td.num`, `td.hex` | Attribute-by-item data with short cells. |
| Register cards | `table.reg-table` | Emitted by `site/_registers.py`; not hand-written. |
| Byte map | `.byte-map` of `.bm-cell` (+ `.bm-var`) | A record or sector layout, one cell per field; `.bm-var` marks a field of no fixed length. |
| Key table | `table.keys` (+ `.wrap`), middle cells with `data-label` | The keys of a text format; each row stacks on a phone. |
| Command table | `table.cmd` (added by `layout.js`) | A two-column table of a command and what it does; each row stacks on a phone. |
| Stack table | `table.stack` (+ `.fields`) | A table of words; each row becomes a card on a phone. `layout.js` adds the class to a table that does not fit a phone ([rules](#figures-and-tables-too-wide-for-the-column)); `data-no-stack` opts out. |
| Case | `p.case-line`, `dl.case` (`dt` the question, `dd` its answer in any blocks), then one `details.disclosure` | One glitch of the write-ups: what you see, how to make it happen, why, useful or harmful, the port; the evidence in the fold. The questions are `dt`, so they stay out of the page rail and the search index. |
| Setting entry | `details.knob` (`summary` with `h4`, `.knob-what`, `.knob-facts`; `.knob-body`, `.knob-code`), `.knob-find` with `js/knob-filter.js` | A list of settings, or of findings, a reader scans by name and one line; an entry too short to fold is a `div.knob`; opening one shows the text, then the code names. |
| Row filter | `.knob-find[data-rows]` with `js/table-filter.js` | A box that filters the rows of the tables below it. With `data-regions` it also names the region of a typed address (RAM map). |
| Moved headings | `[data-moved="page.html"]` around empty `<span id>`s, with `js/moved-ids.js` | Old anchors of a section that is on another page now; leads there. The script also opens the closed `<details>` an anchor of the same page is in. |
| Diagram | `figure.diagram` / `figure.pipeline` with the `dg-*` SVG classes | A flow or structure words strain to carry. |
| Flow figure | in a `figure.diagram`: `ol.fig-flow` of `li` (`b`, `span`, optional `.fig-tag`; `.is-accent` / `.is-ok` / `.is-warn`), with `.fig-split` > `.fig-sides` for parallel boxes, `.fig-ring`, `.fig-apart`, `p.fig-back`; `ul.fig-rows` for several chains under one header; `ol.fig-levels` for bars | Any drawing that is only boxes and arrows. HTML, so the text keeps its size and the figure stacks on a phone; it needs no phone alternate and no `aria-label`. |
| Figure table | `table.fig-table` in a `figure.diagram`, each `td` with a `data-label`, tints as above; `--first` sets the first column | A small comparison drawn as cells; each row is a card on a phone. |
| Figure key | `ol.fig-key` under an SVG with numbered marks | Labels of a graph that has to shrink on a phone. |
| Two picture scores | `figure.two-scores` with `js/two-scores.js` | The slider on the page about checking a port; the one-pixel state is in the HTML, so it reads without script. |
| Large diagram | `figure.diagram.dg-lg` (+ `.dg-code` on a label) | A diagram drawn on a viewBox about 880 units wide: its labels read at 11px or more in the article column. |
| Stage strip | `figure.diagram.stage-strip` > `ol` > `li` (picture, `b`, `span`) | The stages of a process, each with a picture of the screen at that moment. |
| Phone alternate | `figure.diagram.dg-has-alt` or `table.dg-has-alt`, followed by `.dg-alt-narrow` | A stacked HTML restatement of a figure or a table too wide for a phone. |
| Shared figure | `<!--SHARED:<name>:<step>-->` in a fragment, the figure in `site/_content/_shared/<name>.html` | One figure on several pages, each page's own step marked. |
| Timing strip | `figure.diagram.timing-strip` of `.ts-axis` and `.ts-lane`; `.ts-bar` (`--at`, `--len`) and `.ts-mark` | What happens on which vsync, beat or pass, one lane per thing that runs. HTML, so labels keep their size on a phone; add `.ts-wide` when the bars hold words: a tick then keeps the width `--ts-tick` (4rem by default) there and the strip scrolls. |
| Screen map | `figure.diagram.screen-map` of one `<div>` per moment (an SVG with `.sm-screen`, and a `<p>`); numbered dots are `<a>` around `.sm-dot` + `.sm-num` | A game screen as a schematic whose numbers lead to the sections on its elements. |
| Wipe slider | `figure.screenshot.wipe-compare` > `.wipe-stage`, with `js/wipe-compare.js` | A before / after divider over one video; the widescreen comparison. |

The wipe slider masks one picture rather than syncing two: left of the
divider `.wipe-before` blacks the sides down to the centre `--wipe-col`
column, right of it `.wipe-guides` dash that column's edges. The widescreen
footage is one 16:9 run, and because the widening is horizontal-plus its
centre three quarters is the 4:3 picture, so both views are the same frames
and cannot drift apart. The handle is a keyboard slider, a sideways drag
anywhere on the picture moves it (vertical touch still scrolls the page),
the video plays only while on screen and never under reduced motion, where
the still poster takes its place and the divider still works.
`scripts/site-media/site-media.py` shoots and encodes the footage (its
`[wipe]` table), along with the README's animated cut of it.

`.notice`, `.hint` and `.tag-*` are older names for the callout and the badge
and render through the same rules. A card is itself the link, so it never
contains one: a link nested in a link is closed early by the HTML parser and
the card's remaining content lands outside it.

Four of these carry a rule their class name does not state:

- **A `dl.kv` key is an uppercase label, but a `<code>` in it is not.** The
  list uppercases its `dt`, which is right for `TOOL` or `OUTPUT` and wrong
  for a test name or a flag, where case is part of the name. The transform
  stops at the code span. In a `dl.kv.stack` a `<code>` in the name is also
  an inline block, so a path moves to the next line whole; one longer than
  the line still breaks.
- **A figure's label size is set by its width.** An SVG scales with the column,
  so draw it 760 to 860 units wide and leave the text at the `.dg-label` /
  `.dg-sub` sizes: the column is about 860px at a 1280px window, and the labels
  come out at 12px or more. A smaller inline `font-size` or a 1000-unit
  `viewBox` puts them under 11px. Labels are in the body font; `.dg-code` marks
  one that is a byte string and has to line up.
- **A phone alternate is a list.** The figure or table shows from 700px up
  and the `.dg-alt-narrow` block below it. Write the alternate as a `ul`,
  an `ol` or a `dl.kv.stack`: a four-column table as the alternate clips at
  390px, the width the alternate exists for. A table takes the class on the
  `<table>` itself, and the rule hides the `.table-wrap` the shell puts
  around it.
- **The breadcrumb follows the sidebar, not the path.** `syncBreadcrumb()`
  rebuilds each reading page's trail from `NAV`. A directory can serve two
  zones, so a trail built from the URL would lead a reader out of the zone they
  are in; the fragment's own no-JS breadcrumb still names the directory.

A **shared figure** is written once and expanded by `_gen.py`'s
`expand_shared`. In the file under `_content/_shared/`, the parts between
`<!--[step]-->` and `<!--[/]-->` are kept on the page whose marker names that
step and dropped on the others; a marker whose step the file does not hold
stops the build. `disc-path.html` (from a disc sector to a decoded asset) is on
the `prot`, `cdname`, `disc` and `lzs` format pages. Its links are written for
a page in `formats/`, and its arrowhead id is unique only once per page.

### What the generator and the shell add to a doc page

Six things happen to a docs fragment without its author writing them, and
each has a way to steer it.

- **Unbreakable inline code.** A line may break after any hyphen, so
  `_gen.py`'s `mark_unbreakable_code` puts `class="nb"` on an inline `<code>`
  that is one hyphenated token of at most 32 characters (a CLI flag, a crate
  name, a file name). Longer spans keep their break opportunities, so they do not run
  wider than a phone's screen. Write the class by hand on a span
  the rule misses.
- **Glossary links.** `autolink_glossary` links the first prose use per page
  of each term in `GLOSSARY_AUTOLINK` to its entry on the glossary page, as
  `a.gl` (a dotted underline in the text colour). The list is an allowlist of
  terms with one sense across the site; shorthand whose word has an ordinary
  second sense on the same pages (arm, seat, pass, gate, cue, host, overlay)
  is left to hand-made links. The pass skips links, code, headings, tables,
  figures, a page's own `dl.kv.terms` box, the page a term's entry points at,
  and any term the page already links by hand. `data-no-glossary` on an
  element opts its text out.
- **Table column kinds.** `classifyTableColumns()` in `layout.js` classes
  every cell of a docs table by the longest text in its column: `.tc-prose`
  for sentences, `.tc-text` for a phrase, `.tc-long` on a first column that
  holds more than an offset. The stylesheet gives the first two a minimum
  width, so a table that cannot fit scrolls inside its `.table-wrap` instead
  of setting its prose one word per line.
- **Command tables.** The same pass classes a two-column table `.cmd` when
  its first column holds a lone `<code>` of 24 characters or more. Such a
  cell is held on one line, which on a phone left the description a ribbon
  or pushed it off the screen; under 560px a `.cmd` table's rows become
  blocks, the command first and free to wrap, the description beneath, and
  the header row is kept for assistive technology but takes no space.
  `class="cmd"` written by hand stacks a table the rule misses, and
  `data-no-stack` on a table keeps its columns.
- **Stack-table labels.** A `table.stack` is for a table of words where a
  sideways scroll on a phone hides the column the row exists for.
  Under 560px each row is a block: the first cell is its title, and each
  other cell sits beneath under its column's header, which the same pass
  copies into `data-label` (a hand-written `data-label` wins, and an empty
  one prints none). The label of a cell of 20 characters or fewer stands beside
  it. A two-column table gets no labels. A table a reader compares down a
  column takes `data-no-stack`.
- **Search and the page rail.** The search index holds a page's `h2` and `h3`
  headings, and an `h4` only when it carries an `id`. The "On this page" rail
  lists `h2` and `h3`. A page is named in the results as it is in the sidebar,
  and its `h1` is searched too.

### How the search box ranks

`rankSearch()` in `main.js` scores every entry against the words of the query.
Words that carry no subject ("how", "the", "won't") are dropped, a word matches
its other forms ("translate", "translating") and the start of a longer word, and
`SEARCH_ALIASES` holds the words a player uses where the pages say another
("infinite" for "endless"). A match in the title counts most, then the page's
name, then the first 200 characters of the section. An entry needs six tenths of
the words. The entries of the pages a player opens also carry `more`, the words of
the section past those characters, which count half as much. Among equals, the page comes before its sections, a page a player
opens before a technical one, and a companion page after its subject; the last
two are the entry's `rank`, set by `_gen.py` from `NAV`. A query about something
that does not work prefers the troubleshooting page and the FAQ.

Words a reader would type that a heading does not have go in `data-search` on the
`h1` to `h4`, comma-separated: `<h3 id="casts" data-search="fast forward, turbo">`.
They are searched as part of the title, and a query equal to one of them counts as
the title itself. They are not shown, so the text under the heading must answer them.

A query that is a RAM address in any spelling (`0x801E295C`, `FUN_801e295c`,
`801E295C`) lists every section that names it, from `address-index.json`, which
`_gen.py` builds from the whole text of the sections and the box loads on the
first such query. The function directory and the memory map come first.

### Figures and tables too wide for the column

[`js/doc-figures.js`](../../site/js/doc-figures.js) runs on the pages of the doc
sections. At 720px and below it takes each drawing whose labels would fall under
11px and tries, in this order:

1. **Parts.** Where empty vertical gaps split the drawing, the slices are set
   one under another.
2. **A list.** Boxes joined by arrows, and rows of boxes, are read out of the SVG
   and written as an ordered list, with each arrow as a line under the box it
   leaves.
3. **Parts whose arrows cross the cut.** The arrow stops at the edge of one part
   and goes on in the next.
4. **Scrolling**, for scales, byte rulers and drawings that none of these fit.

A folded figure keeps a button that shows the whole drawing. `data-fold` on the
`<figure>` overrides the choice: `none` scrolls, `list` or `parts` asks for that
form, and `data-fold="290 575"` cuts at those x positions of the viewBox. Look at
the result at 390px after drawing a new figure: a list that reads wrongly wants
`data-fold="none"` or a phone alternate.

Tables go through `fitTables()` in `layout.js`:

- On a phone, a table of up to ten columns with a column of phrases gets
  `.stack`, and so does a byte layout of up to seven columns. A byte layout that
  ends in its meaning gets `.stack.fields`: offset, size and type on one line,
  the meaning below.
- At any width, a table that still does not fit gets `.squeeze`: closer cells,
  and code longer than 18 characters may break.
- A table of numbers scrolls, with its first column held in place where that
  column is narrow.

What scrolls fades at the edge that has more, carries the line "Scroll sideways
for the rest" when it is a figure, and takes the focus, so the arrow keys move
it. `data-no-stack` keeps a table's columns.

[`doc-overflow.mjs`](../../scripts/ci/doc-overflow.mjs) lists every figure and
table that is wider than its column, per page and per width, grouped by kind.
`--labels` adds the SVG labels under 11px, overlapping or outside the drawing.
It needs playwright and a Chromium, which the doc gates' CI job does not have, so
it is run by hand; `--max 390:140:35` makes it fail above those counts.

### Looking at a doc page

[`doc-capture.mjs`](../../scripts/ci/doc-capture.mjs) takes the screenshots a
review needs: full pages or named sections, at several widths, in both
themes. It makes the top bar and the sticky table headers static from the
script side, since a tall capture otherwise paints them over the text.
`--clip` takes a capture as viewport-sized tiles, which is the way to take a
whole page or a long section: one tall screenshot times out, or comes back
with its top repeated past the browser's texture limit. Requests that leave
the served site are refused unless `--allow-offhost` is given, so a capture
does not wait on the web fonts and reads the same offline.
[`doc-paragraph-report.py`](../../scripts/ci/doc-paragraph-report.py) ranks
pages by the prose they hold in long blocks; a block is an element's own
text, so a list item that holds several paragraphs counts as that many.
[`doc-mirror-subheadings.py`](../../scripts/ci/doc-mirror-subheadings.py)
lists the `###` headings of a mirrored doc that have no counterpart on the
site page.
[`doc-anchor-report.py`](../../scripts/ci/doc-anchor-report.py) lists the
cross-page links whose doc source names a heading while the site page links
the bare page; a target heading is found by its `id`, or by a `data-doc-sub`
attribute naming the doc heading's slug on the element that carries the `id`.
All three are reports and never fail a build. The anchor report pairs a doc
link with a site link only by count (the site page holds more bare links to
that page than the doc does), so a breadcrumb, a *See also* row or a *Used by*
entry reads as a finding as readily as a restated sentence: read each one
against the site sentence before adding a fragment.

## Breakpoints

Three widths, each dropping one piece:

- **<1400px** - the TOC rail goes. Docs pages become sidebar + article, and the
  same list appears as a closed "On this page" box under the header. With the
  rail in place a 1280px window left the article 640px, and a figure drawn 860
  units wide showed its labels at 8px.
- **≤880px** - the icon rail goes and the sidebar becomes an off-canvas
  drawer. Content takes the full width. A hamburger appears in the top bar,
  `.sidebar-overlay` scrims the page, and the drawer opens on `.sidebar.open`.
- **≤800px / ≤620px / ≤420px** - the top bar sheds the zone tabs, then the
  GitHub link (both live in the drawer), then collapses the disc chip to its status dot.

<a id="the-rails-destinations-do-not-disappear-with-the-rail"></a>

### Navigation on narrow screens

`buildZoneShortcuts()` renders the rail's six entries a second time as
`.sidebar-zones` at the top of the drawer. The strip is built on every page and
hidden by CSS wherever the rail itself is visible, so exactly one of the two is
on screen at any width. Without it, a phone on a docs page could reach Home
only through the brand mark and could not reach Play, Mods or Browse at all -
the reading sidebars deliberately omit them (`READING_ZONES` excludes the explore
section, and the `home` key is skipped from the tree).

The strip sits outside the drawer's scroller. Everything below it is wrapped in
`.sidebar-list`, which is `display: contents` on a desktop (the sidebar scrolls,
as before) and the scroller in the phone drawer, whose own box does not scroll.
The drawer opens at its saved or revealed scroll position, and a strip that
scrolls with the list is carried up behind the top bar. The pin is structural: the strip is a row of the drawer, not a sticky child of
a scroller, so the check for it is the strip's rectangle at a non-zero list
`scrollTop`.

<a id="the-drawer-is-sized-by-its-insets-never-by-a-height"></a>

### Drawer size

On Chrome and Firefox for Android the strip went up under the top bar while
every desktop engine and every emulated phone showed it in place. The strip was
not moving inside the drawer; the whole drawer was moving up, by the height of
the browser's address bar.

The drawer is `position: fixed` with `top` (the bar) and `bottom: 0`, and it
used to inherit the desktop sidebar's `height: calc(100vh - top bar)`. On a
phone `100vh` is the screen with the address bar hidden, while fixed boxes are
laid out against what is on screen, which is shorter by the bar while it
shows. A box with both insets and a height too tall for the space between them
used to overflow at the bottom. Current Blink and Gecko instead keep such a box
inside its containing block when it fits there: it is moved back by the
overflow, which here is exactly the address bar, so the drawer's top lands at
the top of the screen and its first 56px - the zone tabs - sit under the top
bar. An emulated phone has no address bar, so `100vh` is the window and nothing
overflows.

Two declarations in the drawer rule close it. `height: auto` leaves the insets
to size the drawer. `align-self: stretch` goes with it, because the same
engines read `align-self` on a fixed box: the sidebar is a grid item with
`align-self: start` on a desktop, and with that value an auto-height drawer is
sized to its whole page list and moved up the same way.

`check-pages.mjs` models the bar in three of its shell states (`bar: 56`): it
serves the site with every `vh` length in the CSS, the pages and the scripts
grown by its share of the bar, and leaves the window - so `svh`, `dvh` and the
fixed containing block - at the visible height. Against the inherited height
those states fail on every page with the zone tabs 42px above their visible
area.

The other viewport heights in the stylesheet are declared twice, `vh` then
`svh` or `dvh`: the sticky sidebar and contents rail, the page's minimum
height, the search results, and on their own pages the play canvas's height
cap, the NPC conversation pane and the two workbenches' panes. A browser
without the newer units keeps the first declaration. The drawer and the top bar
also pad by `env(safe-area-inset-*)`, which is zero unless a page opts into
drawing under a notch.

<a id="a-fixed-box-that-does-not-fit-has-to-scroll"></a>

### Fixed boxes that scroll

The rail and the drawer are `position: fixed`, so nothing the page does brings
back a part of them that falls outside the screen. Each therefore scrolls what
it holds: the drawer through `.sidebar-list`, the rail through its own
`overflow-y: auto`. The rail's six entries need 320px under the bar, and a
phone on its side is wide enough to get the rail (a 915px viewport is above the
drawer breakpoint) without being that tall; a rail that does not scroll leaves
Docs below the screen there, with no way to reach it.

The same holds for the drawer's own box, which never scrolls: its `overflow` is
`hidden`, and a hidden-overflow box still moves under `scrollIntoView()` or a
focus change if its content ever overflows it. The strip is a `flex: none` row
and the list a `min-height: 0` one so that it cannot.

### Reading the shell off a phone

A phone browser has what no desktop emulation reproduces: an address bar that
collapses (so `100vh`, the visual viewport and the fixed containing block are
three different heights; the gate models that one, [above](#the-drawer-is-sized-by-its-insets-never-by-a-height)), restored tabs that still run the page a previous
deploy served, and a text scale of the owner's choosing. Adding `?shell-probe`
to any page URL pins a readout to the bottom of the screen: the stylesheet and
`layout.js` build hashes, the inner, client and visual viewports, `vh` / `svh`
/ `lvh` / `dvh` in pixels, the page scroll, the rectangles of the top bar, the
drawer, the zone strip and the list with their scroll positions, what a tap on
the first zone tab would hit, and any ancestor that would capture the drawer as
its fixed containing block. It follows the tab from page to page;
`?shell-probe=off` ends it, and without the parameter none of it runs
(`wireShellProbe()` in `layout.js`). A report of chrome that is cut off on a
phone is a screenshot of that readout with the drawer open, or its `copy`
button's text.

The hamburger lives *inside* the top bar rather than floating over the page.
A floating button needs the content column to reserve a strip for it; an in-bar
button needs nothing, and can never sit on top of a paragraph.

## What makes a page wider than the phone

Three shapes, all of which size the *document* rather than only their own box,
because the page is laid out to its widest min-content:

- **A bare `<table>`.** It is `display: table`, and `overflow` does not make a
  scroll container out of a table box. `.table-wrap` is the scroller;
  `wrapWideTables()` in `layout.js` puts one around every prose table at layout
  time, before any page script builds tables of its own. A wrapped table keeps
  its words whole below the breakpoint (`overflow-wrap: break-word`; a header
  breaks between words) and scrolls inside its frame - left to the `anywhere`
  rule below, a five-column table shrinks to five columns of single letters
  instead. Whole words are not enough when one column cannot break at all: an
  offset column takes its width and the prose beside it drops to a word per
  line, so prose columns carry a minimum width (`.tc-prose`, above).
- **An unbreakable token** - `overlay_0897_801ef2b0`, `PTR_DAT_8007436C[id*3]`,
  a bare `ghidra/scripts/funcs/...` path in running text. `.content` takes
  `overflow-wrap: anywhere` below the breakpoint; it is inherited, so it
  reaches inline code, links, list items and table cells alike. `anywhere`
  rather than `break-word` on purpose - only `anywhere` lowers min-content
  width, which is the quantity being sized to. Scoped to the breakpoint so
  desktop column widths, computed from the same min-content, do not move.
  `pre` is unaffected: `white-space: pre` never wraps. A table inside a
  `.table-wrap` opts back out, as above; a table a page script builds is not
  wrapped and keeps `anywhere`.
- **A canvas sized by its HTML attributes.** `<canvas width="600">` with no CSS
  cap lays out at 600px. Cap it with `max-width: 100%` - hit-testing that
  already scales by `canvas.width / rect.width` costs nothing.

<a id="a-sticky-header-needs-a-wrapper-that-is-not-a-scroller"></a>

### Sticky table headers

A table header can stick to the page only if no ancestor of the table is a
scroll container, and `.table-wrap` is one by design. `fitTables()` resolves
it per table: where the table fits its column the wrapper takes `.fits`, which
drops the scroller and turns on `position: sticky` under the top bar; where it
is too wide the wrapper keeps the horizontal scroller and a static header. It
runs in the docs zone only, on load, on resize and once fonts settle.

<a id="a-touch-target-clears-44px-a-mouse-target-need-not"></a>

### Touch target size

Below the drawer breakpoint every top-bar control and every drawer row is a
44px target: the hamburger, the brand mark, search, the disc chip, the theme
toggle and the GitHub link, in a 56px bar. Content
controls keep their desktop size for a mouse and grow to 44px under
`@media (pointer: coarse)`: disclosure summaries, the registers' *why* rows,
the search box's close button (its keyboard hints go), file fields, sliders,
the patcher's and the workbenches' `?` badges, which keep their drawn size and
take a 15px wider hit area, and the dense lists on the crate map, disc map, shops and world overview,
each in its own page's stylesheet. A width breakpoint is the wrong test for
these: a narrow desktop window has a mouse, and a tablet in landscape is wide.

The phone column sets `overflow-wrap: anywhere` (above), which a control's
label inherits too: a segmented control of three equal thirds broke
*Randomize* in two at 360px. A control row whose words must stay whole sets
`overflow-wrap: normal` and sizes its segments to their words.

## One right edge per column

On the docs column (1030px at a 1920px window, following the window above that)
the title, text, figures, tables and code all share one width, so `--measure` is
`none`. The property still matters elsewhere: a cap is wrong on a wider column: a narrow paragraph or callout sitting among 1400px grids, tiles
and tables stops at half the page and reads as a section that failed to load.
Nothing errors, and it is invisible below about 1300px of viewport, where the
column is not yet wider than the measure.

Three column shapes, each with one rule for where text ends:

| Column | Pages | Text ends at |
|---|---|---|
| Docs (1030px at 1920) | every docs page not listed below | the column: `--measure` is `none` |
| App (1400 / 1480px) | home, `.wide-page` (`WIDE_PAGES` in `_gen.py`) | the column: `--measure` is `none` |
| Prose with a breakout | `.wide-page.prose-page` (`PROSE_WIDE_PAGES`) | the docs column; the named exhibit alone is wide |

A `.prose-page` is a long-form page that is wide for one exhibit, such as a
many-column table. Its header and sections keep the docs column, and a
`section.doc-section.breakout` takes the full width and lifts the measure
inside itself, so the exhibit's own caption follows the exhibit.

A breakout spans its grid cell, and in the docs zone that cell sits between
the sidebar and the TOC rail: at a 1440px viewport it is no wider than the
docs column, so widening the page's `max-width` alone gives the exhibit
nothing. A `.prose-page` therefore drops the TOC rail's column until the
viewport is wide enough to hold both (the `Responsive shell` block, 1400px to 1679px),
so a ten-column table fits on a 1440px desktop without scrolling.

The policy is one custom property, so it holds only while every prose cap is
spelled `max-width: var(--measure)`. A literal `72ch` on a new component is
exactly how the home page's port-status caption stayed at half width after the
status list beside it had been exempted by hand. Width caps that are not prose
measures - the hero copy beside its video, a card in a grid track - are sized
by their own layout and keep literal values.

Checking it needs a browser. Load each page at 1440 and 1920 wide and, for
every block container in `.content`, report a child narrower than 70% of the
container while a sibling spans it; then look at the flagged pages, since a
`.prose-page` section beside its breakout is flagged by design.

<a id="the-cascade-order-trap"></a>

## CSS cascade order

A `@media` block contributes **nothing** to specificity. These two rules are
both specificity `(0,1,0)`, and the shipped stylesheet had them 2500 lines
apart in this order:

```css
@media (max-width: 880px) { .rail { display: none; } }
.rail { display: flex; }
```

The later one wins, at every viewport width. The breakpoint is dead code that
still reads like a working feature - and the failure is worse than "no mobile
layout", because the *other* half of the same block does apply: `.app`'s
`margin-left: 0` is the last `margin-left` for `.app`, so the content column
loses its offset while the fixed 76px rail keeps painting over it. Content laid
out full-width, rendered underneath the rail.

The second instance in that same block had the shorthand form: a
`.content { padding-top }` swallowed by a later `padding`. Both came from one
cause - the shell is declared in three places in a single long stylesheet, and
the responsive block sat above two of them.

**The convention:** `site/css/styles.css` ends with a `Responsive shell`
section holding every shell breakpoint, after all three shell declarations.
Adding a shell breakpoint anywhere else is how this comes back.

## Gate: `check-css-cascade-order.py`

```bash
python3 scripts/ci/check-css-cascade-order.py            # scan site/
python3 scripts/ci/check-css-cascade-order.py --selftest # controls only
python3 scripts/ci/check-css-cascade-order.py a.css      # explicit paths
```

It parses every stylesheet under `site/` plus the `<style>` blocks in
`site/_content/**/*.html`, and reports a media declaration only when a later
**unconditional** rule with the same normalised selector, a colliding property
(shorthands expanded), and specificity no lower would win. It runs on the
linked stylesheet and each page's own blocks in cascade order, so a page rule
shadowing a stylesheet breakpoint is caught too.

Shapes it stays silent on, because the later rule legitimately wins: a more
specific later selector, a later media block overriding an earlier one, a
generalisation of the media selector (lower specificity, so it loses anyway),
and an `!important` media declaration.

Ten positive/negative controls ship inside the file, and the positive ones run
on **every** invocation - a "clean" verdict from a detector that never matches
is the exact failure the gate exists to prevent. Wired into CI and into the
pre-commit hook when staged changes touch `site/`.

<a id="one-disc-one-delivery"></a>

## Loading the disc

`site/js/rom-cache.js` holds the user's picked disc in IndexedDB so one pick
serves the whole site. `RomCache.attach(input, { onLoad })` therefore has **two
mouths** - the cached-disc auto-load on page init, and the input's own `change`
event - and they are not mutually exclusive. A returning visitor whose disc is
already cached, who then picks that same file anyway, gets both.

Every page rebuilds its whole engine per delivery (`new LegaiaRuntime()` +
`load_disc`), so the second delivery lands on top of whatever the first one
started. On the play page that is fatal, and it does not look like a double
load: the title card comes up normally, and a few seconds later the status
snaps back to `Disc loaded (…)` over a dead canvas, because
the runtime the live title session was stepping has been replaced under it. The
same shape can strand a scene entered from the picker.

`attach` therefore keys deliveries by `(name, size)` and sequences them: the
same disc is never handed to `onLoad` twice, and a genuinely different disc
waits for the delivery in flight, so *last picked* wins rather than *last to
finish*. A failed delivery clears the key so a retry still gets through.

The top-bar disc chip (`wireDiscChip` in `layout.js`) reads the cache once, at
page load, so on its own it misses a disc cached later through a page's own
input and keeps offering to insert one. `RomCache.put` and `clear` therefore
fire `legaia-disc-cache` on `window` once they commit, with the new
`{name, size, savedAt}` (or `null`), and the chip re-renders from it. Forget
also empties the page's input: a browser fires no `change` for the file an
input already holds, so re-picking the same disc after Forget used to cache
nothing.

A picked file is checked before it is cached or handed to the page:
`RomCache.problem(file)` asks the wasm export `disc_image_problem` about its
first sectors and its length. A file that is no disc is refused with one line
under the input, and the disc that was in stays in, on the page and in the cache.
A page that shows its own message passes `onRefused(file, why)`. The play page
passes `check: false`, because it also takes a bare `PROT.DAT` and runs its own
check. The asset viewer names its `.tim` and `.tmd` files `uncached`: they open
without becoming the site's disc. When a page's `onLoad` refuses a disc that
passed the check, the previous one goes back into the cache.

Storing a disc of several hundred megabytes takes a moment, and a page opened in
a frame reads the cache. `LegaiaUtil.frameGo(frame, url)` waits for
`RomCache.whenStored()` before it sends the frame there. It replaces the frame's
address instead of adding to the history, so the browser's Back leaves the page
however many games were opened in it.

The reproduction of a double delivery is a control pair, not a screenshot: with a warm cache, pick
the file again, start New Game from the title the load boots, and read
the HUD ten seconds later. Re-picking leaves the HUD's Scene at `-` (the engine
never ticked); skipping the re-pick, same profile and same timing, boots to `opdeene`.

<a id="one-audiocontext-per-page-opened-by-the-first-gesture"></a>

## AudioContext

The cached-disc auto-load above runs with no user input at all, so anything a
page builds at disc load runs before the visitor's first gesture. A browser
creates an `AudioContext` made then `suspended` and logs an autoplay warning,
and it refuses a `resume()` until a gesture. Only a later resume brings it up,
and nothing guarantees one comes. The minigames page used to make one context
per sound path at disc load (the live SPU's `WebAudioOut`, the `MgBgm` loop, the
dance's BGM, the cue renderer). Each path then resumed its own context only from
the inputs it happened to hook. The slot machine's Spin click and its Space key
resumed the BGM's context and never the SPU's, so the music played over silent
reel and payout cues.

`site/js/audio-toggle.js` therefore owns the page's one context, beside the
sound switch it already held. `LegaiaSound.context()` answers `null` until the
page has had a user activation, then builds the context once and resumes it on
every call. A capture-phase listener on `window` (pointerdown, mousedown,
touchend, keydown, click) resumes it on every gesture, ahead of the page's own
handler, and runs the `addResumer` hooks. The live SPU's open waits on that hook
rather than going ahead suspended. Every source sits on this one context: the
WASM outputs take it through `minigame_audio_open_on` / `audio_init_on`
(`WebAudioOut::on_context`, which leaves the page's context open when the output
drops), and the JS paths call `LegaiaSound.context()`. A pre-render needs no
context, since an `AudioBuffer` belongs to none (`LegaiaSound.buffer`). A
gamepad press is not a user activation in any browser, so a pad alone cannot
unlock audio.

The check is a warm-cache reload with no input, in a browser that enforces the
policy. Playwright launches Chromium with `--autoplay-policy=no-user-gesture-required`
unless told not to (`ignoreDefaultArgs`), and every `page.evaluate` runs as a user
gesture, so the pre-gesture state has to be read from a page-side console report.

<a id="the-3d-pages-are-webgl2-only-and-they-now-say-so"></a>

## WebGL2 requirement

Every 3D surface on the site takes a `webgl2` context and there has never been
a WebGL1 path. Three entry points ask for one: `webgl-tmd.js` (the shared
`TmdRenderer`, twelve construction sites - viewer, all five minigames, the play
page, world overview, characters, NPCs, world, mesh/field views),
`webgl-prim-replay.js`, and `monsters.html`, which carries its own renderer.

A null context used to raise a bare `Error('WebGL2 not available')`, and what a
user saw depended entirely on whether their page caught it:

| Page | Before | What it looked like |
|---|---|---|
| Asset viewer | caught; drops to its 2D-canvas flat-shaded loop | every model **untextured** |
| Minigames | uncaught | stage gone, floating HUD boxes and 2D faces on black - **scrambled art** |
| Play page | caught by `enter()`, status set to `<scene>: WebGL2 not available` | black canvas, no scene, no new game |

All three read as a broken site rather than a browser that cannot draw, which
is the most expensive way to be wrong: it sends people into the renderer after
a bug that is not there. It has already cost that once - a graphics-driver
update left a browser without hardware acceleration until it was restarted, and
these pages answered with untextured geometry instead of naming the cause.

So `window.legaiaWebgl2Failure()` (in `site/js/main.js`, loaded on every page)
raises a sticky banner naming the real condition and returns the `Error` for
the caller to throw. Control flow is unchanged - the viewer's fallback still
runs - the failure just explains itself first. The banner is `position: sticky`
under the top bar on purpose: the canvas that failed is usually well below the
fold, so a banner pinned to the top of the document scrolls out of sight
exactly when the user reaches the blank area it explains. Its text leads with
**restart the browser after a graphics-driver update**, because that is the
case that actually happened and the one nobody guesses.

**A WebGL1 fallback is not worth building.** Every shader is `#version 300 es`,
and the renderer leans on WebGL2-only constructs throughout - `usampler2D` and
`texelFetch` against the `R16UI` VRAM texture *are* the PSX CLUT decode, plus
vertex-array objects and instanced draws. That is a renderer rewrite, not a
fallback. The viewer's flat-shaded path is not a reusable one either: it is a
2D-canvas software rasteriser wired to that page's own wasm API, and it is what
made a missing context look like a texturing bug in the first place.

Reproduce it without touching a driver - override the context request, which is
exactly the observable condition:

```js
await ctx.addInitScript(() => {
  const orig = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (type, attrs) {
    return type === 'webgl2' ? null : orig.call(this, type, attrs);
  };
});
```

<a id="script-cache-busting-is-content-addressed"></a>

## Script cache-busting

`site/_gen.py` rewrites every `js/*.js` reference and every linked `css/*.css`
stylesheet in every generated page to carry `?v=<content hash>`, discarding
whatever marker the `_content` source had. Do not hand-write a version marker
in `_content` - it is overwritten, and maintaining one is maintaining a lie.

The stylesheet was the last unstamped file, and it shows what an unstamped
asset beside stamped ones does. `python3 -m http.server` sends `Last-Modified`
and no `Cache-Control`, so Firefox treats a cached `styles.css` as
heuristically fresh for a tenth of its age and reuses it after it has changed,
while the `layout.js` beside it is current. New chrome then renders against old
rules: a page served over the LAN came up partly styled. GitHub Pages sends
`max-age=600` and never showed it.

The web fonts are linked from the page head (`FONT_LINKS` in `_gen.py`), not
`@import`ed from `styles.css`. An `@import` holds the stylesheet's load until a
second, third-party fetch completes, and a parser-blocking stylesheet holds the
page's scripts with it - so a client with a slow route to the font origin got a
blank or half-built page for as long as that request took. The font sheet loads
as `media="print"` and switches itself to `all` on load, which keeps it off
the render-blocking path; text paints on the fallback stack until it arrives,
as `display=swap` already does.

Hand-written markers were the previous scheme and they fail silently: they only
bust when someone remembers to bump them, and a forgotten bump is
indistinguishable from a correct deploy in a diff, in `git log`, and in a fresh
browser. `webgl-tmd.js` and `webgl-math.js` both changed content while still
shipping `?v=zfight-1`; `layout.js` carried no marker at all. A content hash
cannot be forgotten - it changes exactly when the bytes change, and only then.

`site/wasm/` is versioned the same way, through one loader, which also picks the
bundle: `_gen.py` reads [`page-bundles.toml`](../../scripts/ci/page-bundles.toml) and
sets `window.LEGAIA_WASM_BUNDLE` on a page it lists, whose `LEGAIA_WASM_V` is then the
play bundle's. A call site never names a bundle. The expansion workbench's validation
worker is the one other holder of the module's URLs, and takes the tool bundle's.
[`site/js/wasm-loader.js`](../../site/js/wasm-loader.js) is a classic script the
page template puts in every `<head>`; `LegaiaWasm.load()` imports the glue and
passes the binary URL into the wasm-bindgen `init` explicitly, both carrying
`?v=` from `window.LEGAIA_WASM_V` (a hash of that bundle's glue and binary, written by
`_gen.py`). Both halves matter: the glue fetches its binary through
`import.meta.url`, which drops any query on the glue, so busting the glue alone
can pair new glue with a cached binary. The loader is also the only import site,
because a dynamic import is keyed by its URL - two call sites on one page that
spell it differently instantiate the bundle twice. Never `import()` the glue
directly from a page or script.

Helpers every page shares sit in one classic head script the same way:
[`site/js/site-util.js`](../../site/js/site-util.js) defines `window.escapeHtml`
(the five HTML entities; `null` renders empty) and `window.LegaiaUtil`:
`rgbaCanvas` (an RGBA8 export wrapped in an offscreen canvas, `null` on a
missing or mis-sized buffer), `downloadFile` (a Blob or byte array handed to
the viewer as a file) and `poseClipInto` (the minigame posers' per-object
`Rz.Ry.Rx . v + T` plus world yaw and floor offset). Inline page scripts,
classic scripts and modules call these instead of carrying a copy each, and
`scripts/ci/check-site-shared-helpers.py` (pre-commit and CI) fails on a new
definition under one of those names - or the local names the old copies wore
(`triggerDownload`, `escHtml`) - anywhere else in the site sources; a
`// shared-helper-ok: <reason>` comment on the line waives one.

<a id="a-case-fold-binds-to-one-operand-not-to-the-concatenation"></a>

## Case folds on concatenated strings

A filter box has two halves that must agree on case: the query, and the
haystack it is matched against. JavaScript makes it easy to write a fold that
covers only part of the second one, because `.toLowerCase()` binds to the
operand it is written on:

```js
// Wrong: only the SECOND literal is folded.
return `${t.tier} ${t.label} ` +
  `${t.block} ${t.replaceable}`.toLowerCase();

// Right: fold the finished string.
return (`${t.tier} ${t.label} ` +
  `${t.block} ${t.replaceable}`).toLowerCase();
```

The ROM patcher's texture grid shipped the first form. Its query was
lowercased, its haystack's label half kept the disc's own capitals, and so
every capitalised word in a label was unsearchable: typing `ra-seru` returned
nothing while `Gala - Ra-Seru Ozma $1` sat in the grid, and the label preset
chips - whose text is a label's lead segment - filtered to zero when clicked.

Nothing else catches this. The page loads, the scan runs, the grid fills and
the filter filters; the only symptom is that a search misses rows that are
present, which is indistinguishable from "the disc does not have that
texture". The row data was correct the whole time - the defect lived entirely
in the join between query and haystack.

## Gate: `check-js-case-fold-chains.py`

```bash
python3 scripts/ci/check-js-case-fold-chains.py            # scan site/
python3 scripts/ci/check-js-case-fold-chains.py --selftest # controls only
python3 scripts/ci/check-js-case-fold-chains.py a.js       # explicit paths
```

It reports a `.toLowerCase()` / `.toUpperCase()` whose receiver is a string or
template **literal** that is an operand of a `+` - `FOLD_TAIL_ONLY` when the
`+` precedes it, `FOLD_HEAD_ONLY` when it follows. A fold on an identifier, on
a call result, or on a parenthesised expression is not reported: those fold
what they say they fold. Waive in place with `// case-fold-ok: <reason>`; a
reason-less waiver is itself a finding.

Ten positive/negative controls ship inside the file and the positive ones run
on every invocation. Wired into CI and into the pre-commit hook when staged
changes touch `site/`.

<a id="module-only-syntax-kills-a-classic-script-whole"></a>

## Module syntax in classic scripts

`import.meta`, static `import ... from` and `export` declarations are legal
only inside `<script type="module">`. In a classic `<script src=...>` any one
of them is a **parse error for the entire file**: no line of it runs, and the
page silently degrades to whatever its static HTML shows - controls present,
nothing wired. The world-overview viewer shipped dead exactly this way: its
wasm loader gained one `import.meta.url` (pasted from the module-loaded ROM
patcher app, where the same line is correct), and the one syntax error took
out the whole 1400-line app with every other gate green. Only a browser
parses these files, so nothing but a browser - or a checker - sees it.

The legal classic-script forms, used by `arts-viewer.js` / `summon-view.js`:
dynamic `import()` (an expression, allowed anywhere), and URL resolution
against the *page* via `new URL('wasm/...', document.baseURI)` instead of
against the script via `import.meta.url`.

## Gate: `check-js-classic-module-syntax.py`

```bash
python3 scripts/ci/check-js-classic-module-syntax.py            # audit site/
python3 scripts/ci/check-js-classic-module-syntax.py --selftest # controls only
```

It joins two facts no single file carries: which `.js` files the committed
page sources (`site/_content/**/*.html` + `_gen.py`'s shell template) load
without `type="module"`, and which files use module-only syntax outside
comments and strings (`IMPORT_META_IN_CLASSIC` / `STATIC_IMPORT_IN_CLASSIC` /
`EXPORT_IN_CLASSIC`). A file referenced by no scanned source is skipped - a
dynamically-`import()`ed module is entitled to module syntax. Waive in place
with `// classic-script-ok: <reason>`; a reason-less waiver is itself a
finding. It also parses each classic file with `node --check` when node is
installed, since a plain syntax error kills the file the same way. Controls ship
inside the file and the positive ones run on every invocation. Wired into CI and into the pre-commit hook when staged changes
touch `site/`.

<a id="a-_content-mirror-of-a-docs-page-rots-silently"></a>

## Site mirrors of docs pages

Several `site/_content/` fragments are *mirrors*: a page under `docs/` is the
source of record and the fragment restates it for the public site. Nothing
relates the two. The generator's page table maps `_content/<x>.html` to
`<x>.html` and, for an ordinary page, never opens `docs/` at all, so the only
thing keeping a mirror current is somebody remembering it exists. (The register
pages are the exception, rendered from `docs/` at build time; see
[below](#the-registers-are-rendered-not-mirrored).)

The failure mode is not a broken page. A stale mirror builds, renders, passes
`check-site-links.py`, and reads as finished - it has simply stopped mentioning
whole areas of its source, and a reader has no way to tell. The open-RE-threads
mirror shipped with **no battle section at all** while its source had one, and
went on describing a thread as open after the doc closed it by capture. Both
halves matter: an absent area is invisible, and a present-but-stale area is
worse, because it is confidently wrong.

`scripts/ci/check-site-doc-mirrors.py` makes the relation explicit and
mechanical. Every `##` heading of the source doc must be claimed by a section
of the mirror through a `data-doc` attribute carrying that heading's GitHub
anchor slug:

```html
<section class="doc-section" id="battle-rendering" data-doc="battle--rendering">
```

One section may claim several headings (comma-separated) where the mirror
deliberately merges them; a section that exists only on the site claims
`data-doc="-"`. A slug naming no heading in the source is an error too - that
is what a *renamed* heading looks like, and it is the half a "did you cover
everything" check on its own would miss.

<a id="a-section-is-the-wrong-unit-for-a-page-made-of-rows"></a>

### Mirrors of pages made of rows

Heading coverage is necessary and not sufficient, and the same mirror proved it
a second time with every `##` area claimed. `open-rev-eng-threads.md` is a page
whose *content* is table rows - one row per live hunt - and the mirror was
showing two of the source's twelve. Three of its area tables were present and
**empty**, its battle table carried a thread that had closed, and its field
table carried one row where the source carries five. Nothing was missing at the
level the gate measured; the live-hunt list a reader saw was a sixth of the
real one, and one entry of it was an invitation to work that was finished.

So the gate runs a row half as well. A **live row** is a row of a
`| Thread | Status | ... |` table - identified by the header's own first cell,
because the three reference pages disagree on every column after it - whose
status cell opens `open`, `partial` or `mostly resolved`. Each is claimed by a
`data-row` attribute carrying the slug of its first cell:

```html
<tr data-row="where-does-prot-0896-link"><td>Where does PROT 0896 link?</td>
```

The rule scopes itself rather than needing an exemption list: those three
statuses are `open-rev-eng-threads.md`'s own vocabulary, so the settled and
falsified registers - several hundred thread rows between them, every one
`resolved` or `falsified` - contribute nothing, while a live row appearing on
one of *them* is a finding. As with `data-doc`, a `data-row` naming no live row
is an error: that is precisely what a closed hunt still advertised as open
looks like.

The mirror is also where a second copy of the list becomes a liability. A
"live threads at a glance" digest restating the area tables is another place a
closed thread can keep looking open, and the gate cannot tell a digest row from
an area row - both are claims. One place per row; the digest is jump links.

What the gate deliberately does not check, on a hand-written mirror: prose,
wording, or whether the mirror says the same thing about an area or a row it
claims. Either can be present and wrong. It answers exactly two questions - is
a whole area, or a live hunt, missing from the public page - because those are
the failures that survived review.

<a id="the-registers-are-rendered-not-mirrored"></a>

### Generated register pages

The settled and falsified registers showed that "present and wrong" is not
hypothetical. Both hand mirrors claimed every area and still stated verdicts
their docs had overturned: a routine with six `jal` callers listed as
link-time dead code, a census floor listed as a total. A page whose content is
hundreds of rows that change on every correction cannot be kept in step by
hand, so the three register pages are no longer copied.

Each register fragment keeps its framing - header, lede, the page's own intro
sections, the filter box and its script - and marks where the register goes:

```html
<!--REGISTER-NAV:settled-->   the "Jump to" area list
<!--REGISTER:settled-->       every area, row and write-up
```

The open-threads fragment carries a third marker, `<!--REGISTER-SUMMARY:open-->`,
which renders its at-a-glance table: the live hunts of each area, split by
status, with a jump link per area. The counts are taken from the same parse as
the rows, so they cannot disagree with the tables under them. A thread counts
once whether it is a table row or a `###` write-up whose first line states its
status; a write-up a row links to is that row's long form. An area whose table
has a header and no rows renders as "No open threads in this area" rather than
as an empty table.

`site/_gen.py` expands the markers through `site/_registers.py` on every build,
from the current `docs/` (the settled register reads its index page and the
nine area pages under `re-settled-threads/`). A settled row renders its
verdict from the status parenthetical, the answer under *Why*, and the evidence
cell as grade tags; a falsified row renders the same way from `Thread | Verdict
| Why`; each `###` write-up becomes a collapsed entry under *Long write-ups in
this area*, and a `[details ↓]` link points at it on the same page. The
renderer counts the thread rows of every table it was handed and fails the
build when the page it produced carries a different number, so a row shape it
does not know is an error, not a silent drop. Links into a register doc
resolve to the rendered anchor on the site; other relative links go to the
site page when one exists and to the file on GitHub otherwise.

`check-site-doc-mirrors.py` covers the generated pages three ways: the marker
must be present (a fragment without it is a hand copy coming back), the
section and row checks run over the *expanded* fragment, and each expansion
opens with a `<!--register:<kind> sha=...-->` stamp of the source bytes it was
rendered from, which must match the current docs whenever a local build of the
page exists. CI builds on deploy, so there the stamp check has nothing to read;
locally it is what tells a stale preview from a fresh one.

## Verifying a shell change

Static reading is not enough - the trap above is invisible in a diff and
invisible in a single-width screenshot. Render it:

1. `python3 site/_gen.py`, then serve `site/` over HTTP.
2. Drive headless Chromium (see [`.claude/skills/verify`](../../.claude/skills/verify/SKILL.md))
   at 360 / 390 / 768 / 880 / 881 / 1280 px.
3. Assert, per page: `document.documentElement.scrollWidth` never exceeds
   `clientWidth`; the content column's box does not intersect a visible
   `.rail`; the hamburger is displayed below the breakpoint and hidden above
   it; and the set of `.rail` hrefs is a subset of the hrefs reachable from
   the top bar plus the drawer.

The last assertion is the one that catches a "tidy" mobile layout that has
quietly dropped a destination.

The first is gated: [`check-pages.mjs`](../../scripts/ci/check-pages.mjs)'s
`phone` pass loads every generated page on a 360px touch phone and fails a
page whose document is wider than the screen, naming the outermost elements
past the edge that no scroller, closed `<details>` or fixed layer holds. The
same pass opens the drawer with its list scrolled and fails a zone strip that
sits under the top bar or does not take a tap.

It then walks the left-hand chrome through `SHELL_STATES` on one page per zone
(`--only shell` runs this part alone): an upright phone with the page at the
top, scrolled, and loaded at a heading; a short phone; a phone on its side
below the drawer breakpoint and one above it; a short desktop window. A drawer
is opened by a touch on the hamburger and measured as opened, after a finger
has dragged the list both ways, and after the window has lost 56px of height
(what a returning address bar does). Each time every zone tab must lie inside
the visual viewport, below the top bar, and be what `elementFromPoint` returns
at its centre; the first and last rows must come into view by the list's own
scrolling; the drawer's own box must not have scrolled. A visible rail must
bring each entry into view by its own scrolling.

What this pass cannot say is how a phone's browser behaves around its address
bar: headless Chromium has none, so `100vh`, `innerHeight` and the visual
viewport agree in every state above. A defect that needs them to differ is
found with the shell probe on the device, not here.

Two shortcuts make that check blind, and both pass a page that is broken. A
mobile viewport widens its layout viewport to the widest content and zooms
the page out, so `innerWidth` grows with the defect and the screen's width has
to be the constant the page is measured against. And the body's
`overflow-x: hidden` is not a scroller: it holds nothing, it only cuts the
overflow off where nobody can scroll to it, so an ancestor walk that counts it
as one excuses every element on the page.

Shoot both themes: set `localStorage['site-theme'] = 'light'` in an init
script before navigation. A component that reads a literal colour looks
correct in the dark screenshot and only shows in the light one.

### Reaching the play page's battle screen headlessly

The battle screen is the play page's least-reachable surface, and for a long
time it was not reachable at all from a driver: a battle needs a step roll, the
retail towns are all rate-0 by design so they never produce one, and the
native-only `debug_start_test_battle` is `#[cfg(not(target_arch = "wasm32"))]`
and never crossed into the bundle. Anything shipped to the battle screen was
therefore verified on the native window alone.

`LegaiaRuntime::debug_force_battle(row)` is the wasm-side twin of the native
`--battle <ROW|first>`: it resolves a formation row against the scene's own MAN
formation table, turns the live loop on (the transition is drained by the field
tick, so an armed fight cannot open without it) and hands the row to
`World::force_encounter` - the same entry an organic encounter takes, so the
intro, the BGM swap and the battle load are the ordinary ones.
`debug_formation_rows()` returns the rows the current scene registered, so a
driver picks one that exists instead of guessing.

```js
await page.evaluate(() => window.__playRuntime.debug_formation_rows());  // "[0,1,...]"
await page.evaluate(() => window.__playRuntime.debug_force_battle(4));   // -1 = "first"
```

Both are on the ordinary `#[wasm_bindgen]` surface rather than behind a
feature, because a debug entry point that is not in the shipped bundle is
exactly the thing that left this screen unverified.

Two driver notes. Give the fight ~150 sim ticks before expecting
`SceneMode::Battle` - the encounter transition runs first. And a popup-lifetime
surface (the floating damage numeral) needs the sim paused on the frame you
found it, or the screenshot lands after it expires: poll
`play_overlay_draws_json`, then `window.__playView.setPaused(true)`, then
shoot.

<a id="the-play-pages-minigame-status-rows-sit-under-the-canvas"></a>

### Minigame status rows on the play page

The engine's minigame status rows (`engine-minigame-scenes::minigame_status`) are the
port's own readout of the rules state plus the key hints - not retail chrome.
They are data, not a draw list: `minigame_status::caption` returns the live
game and its rows, and no builder emits them as glyph quads. The play page
draws a game's own chrome (screen primitives) over its text layer, as the
native window does, so a row in the frame would be covered by whatever the
game draws there - the Baka Fighter title logo sat on the prompt line - and a
long row ran off the frame's right edge.

The page reads the rows through one export, `play_mg_caption_json`:

```json
{ "game": "baka", "rows": [
    { "kind": "readout", "clauses": ["BAKA", "you 3200hp (wins 0)", "round 1"] },
    { "kind": "hint", "clauses": ["choose your attack", "Start = quit"] } ] }
```

| Field | Meaning |
|---|---|
| `game` | `slot` / `baka` / `muscle` / `dance` / `fishing`, or `null` outside a minigame |
| `rows` | reading order; may be empty while a game is live (a phase with nothing to say) |
| `kind` | `readout` (the rules state) or `hint` (what to press) |
| `clauses` | one statement each; the page separates them with a middle dot |

`captionSync` in `play-minigames.js` writes them into `#play-mg-caption`, the
strip under the canvas, where they wrap. It hides the strip when `game` is
`null` and keeps its two-line seat while a game is live, so the controls under
it do not jump between phases. The page holds no pen, ink or glyph constant:
what the strip shows is whatever the export says.

Two rows are decided in Rust, where they are authored. The dance beat track is
not a caption row - it is the game's own beat bar, which the HUD frame draws.
The slot machine's rows are a fallback for a machine that is not on screen:
the caption stays live and empty once the cabinet draws itself.

#### Fullscreen

The Fullscreen button presents `#play-screen`, which holds the canvas wrap and
the strip, so the rows come along. The strip takes its height out of the
picture's letterbox and is never drawn over the picture.

The element that goes fullscreen cannot itself be the 4:3 box. A browser's own
sheet sizes a fullscreen element to the whole screen with `!important`
(`width` / `height: 100%`, `inset: 0`, `margin: 0`), which no author rule
overrides. A wrap asked to be `min(100vw, 100vh * 4/3)` wide therefore comes
out the screen's full width, its 4:3 canvas runs taller than the screen, and
the bottom of the picture is cut off. `.play-screen:fullscreen` is a flex
column that centres the wrap, and the wrap takes its width from the height
left after the strip.

To reach a minigame from a driver, enter any scene and call
`window.__playRuntime.play_mg_debug_warp(n)`: 0 fishing, 3 slot machine,
4 Baka Fighter, 5 Muscle Dome, 6 dance. Use the GPU backend
(`--use-angle=vulkan --enable-gpu --ignore-gpu-blocklist`); software rendering
drops key presses at these frame rates.
