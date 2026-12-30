<p align="center">
  <img src="assets/app-icon/mindfrei-1024.png" width="128" alt="Mindfrei app icon">
</p>

<h1 align="center">Mindfrei</h1>

<p align="center">
A fast, native mind-map editor written in Rust: one program, no Electron, no account.<br>
Runs on macOS, Windows and Linux and opens Freeplane and FreeMind <code>.mm</code> files directly.<br>
Interface in English, German, Spanish, Portuguese and French (<a href="assets/i18n/README.md">add a language</a>).
</p>

![Mindfrei in light mode: the mind map "Mindfrei 1.0 Launch" with ribbon, tasks, callout, summary, boundary and relationship](docs/screenshots/mindmap-light.png)

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/mindmap-dark.png" alt="The same map in dark mode"></td>
    <td width="50%"><img src="docs/screenshots/gantt-light.png" alt="Gantt view with tasks, owners and progress"></td>
  </tr>
  <tr>
    <td align="center"><b>Dark mode</b> for the interface and the canvas, set separately</td>
    <td align="center"><b>Gantt</b> with milestones, working days and Excel export</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/kanban-dark.png" alt="Kanban board in dark mode"></td>
    <td width="50%"><img src="docs/screenshots/outline-light.png" alt="Outline view with symbols, tasks and tags"></td>
  </tr>
  <tr>
    <td align="center"><b>Kanban</b>: main branches become columns, drag the cards</td>
    <td align="center"><b>Outline</b>: tasks, symbols and tags at a glance</td>
  </tr>
</table>

One map, many views: mind map, outline, Gantt, Kanban, brainstorming and presentation.

## Features

- **Office-style interface:** title bar with AutoSave, quick access and undo history, ribbon
  (Home, Insert, Layout, Arrange, Data, Review, View, Slides, Help, plus Format for the selected topics and Gantt in the Gantt view), backstage under "File", KeyTips
  (Alt or F10), command search (Alt+Q), status bar with zoom, light and dark mode
- **31 layouts:** mind map, right, left, org chart, tree, timeline, fishbone, matrix in rows or
  columns, tree table, four corners, sunburst, bubbles and more
- **Several windows:** every mind map in its own window, the same map twice with different views, or two
  maps side by side that scroll together
- **Working together:** put the file in a shared cloud folder; changes from others appear in the open map,
  and Mindfrei merges both versions, including conflicted copies, instead of overwriting one
- **Free positioning:** drag any topic with its branch, nudge with Ctrl+Alt+arrows, reset the
  position; double-click empty space for a floating topic; floating topics move out of the way
- **155 design themes and 151 color schemes** (90 of them complete visual ideas, from a transit map or stained glass to football, a blackboard or an annual report, plus 10 restrained ones for project management) with more than 830 pictures to choose from for any topic, which look the same on screen, in print and in exports, in light and in dark mode, rainbow branches, numbering, backgrounds with
  patterns
- **Grid:** dots, lines or crosses with adjustable spacing, major lines and color, snapping while
  dragging, optionally printed
- **100 bundled fonts** (sans, serif, monospace, handwriting, headings) plus the fonts installed on the computer, per topic or for the whole map
- **Content:** notes with bullet lists, links (also to topics), images with crop, rotate and flip,
  a symbol library with more than 150 symbols (priority, progress, arrows, traffic lights,
  industry, workplace safety, ratings …), cliparts, tags, tasks with start, end, owner and
  progress, comment threads with replies, callouts, boundaries, summaries, relationships with movable labels,
  attachments stored in the file, sticky notes, superscript and subscript
- **Topic tools:** select by level, type or branch, invert selection, move to start or end, copy
  into a subtopic, split, merge, lock, align and distribute floating topics, paste as outline,
  table, one topic or text
- **Look of each topic:** shapes (ellipse, diamond, hexagon, cloud, note …), border, fill with
  gradient, pattern, transparency or hand-drawn style, shadow, glow, fixed text width, minimum height, padding, branch
  line with width, dash and arrow; save your own designs and share them as files
- **Tables in topics:** insert and delete rows and columns, merge and split cells, swap rows and
  columns, calculate (sum, average, count, max, min), cell color, column width
- **Slides:** create slides from topics or automatically, reorder them in the slide panel;
  presentation (F5, from the current slide Shift+F5) with laser pointer, pen, highlighter and
  eraser, or branch by branch with a timer; PowerPoint export follows the slides
- **43 templates** in 7 categories, each worked out with its own layout, design and content
- **Data:** filter by tag, icon, assignee or progress, rules that color topics automatically, totals of costs
  or hours on every branch, saved views, continued series, duplicate topics, sources and bibliography (also from Zotero)
- **Review:** tracked changes to accept or reject, comments with replies, comparison of two maps, synonyms,
  accessibility check, reading aloud, a list of all search matches, word count
- **Spell check** (F7) with the Hunspell dictionaries installed on the system (on macOS otherwise the
  system spell checker), a personal dictionary and AutoCorrect with your own entries
- **Versions:** a backup on every save, view and restore earlier versions; merge files, export a
  single branch, batch export to any format; password for opening or only for changing, removal of personal information
- **Pages:** A0–A5, B0–B5, Letter, Legal, Tabloid, Executive, ANSI C–E or custom, portrait or
  landscape, with header and footer
- **Screen readers:** works with VoiceOver, Windows Narrator, NVDA and Orca
- **Custom keyboard shortcuts** for every command (Help › Keyboard shortcuts)
- **Macros:** record commands, texts and formats, then repeat them on every selected topic; one undo
  takes a whole run back (View › Macros)
- **Printing:** straight to a printer with copies, two-sided printing and paper size, or through the
  system's PDF viewer; drawing frame, title block and scaling for every view
- **Export:** PNG, JPG, BMP, TIFF, WebP, GIF, PDF, SVG, EPS, PS, HTML, Word, Excel, PowerPoint,
  XMind, MindManager, Freeplane, Markdown, OPML, text, JSON, KityMinder (.km), calendar (.ics),
  tasks (.csv), Evernote (.enex); choose view (mind map, Gantt chart, outline, Kanban), branches,
  levels, pages and parts with a preview, also for printing
- **Import:** EdrawMind (.emmx), XMind (new and old), MindManager, Freeplane/FreeMind, iThoughts,
  SimpleMind, MindNode, MindMup, KityMinder (.km), OPML, Markdown, text, Word (.docx), HTML, JSON,
  PDF bookmarks, folder structures
- **Safe:** atomic saving, crash recovery per window, crash report; Freeplane content Mindfrei
  does not know (styles, unknown elements) is kept when saving
- **Updates:** Help › Check for updates (GitHub releases), automatically at every start; when
  and how often is up to you (start, closing a window, quitting, while working). Every download is compared with its published SHA-256 checksum before it is installed

## Engine, command line and MCP

Every action is a named command (`node.addChild`, `edit.paste`, `format.bold`, `file.export` …)
with JSON parameters. The ribbon, keyboard shortcuts, KeyTips, command search, the command line and
the MCP server all call the same engine.

```sh
mindfrei-cli commands                                   # list all commands
mindfrei-cli new plan.mm "Project" 1                    # new map from template 1
mindfrei-cli run plan.mm node.addChild '{"path":"1","text":"Gap analysis"}'
mindfrei-cli run plan.mm edit.paste '{"path":"4","text":"Supply chain\n  Remote maintenance"}'
mindfrei-cli run plan.mm macro.run '{"name":"Macro1","path":"1"}'  # play a recorded macro
mindfrei-cli show plan.mm                               # print the outline
mindfrei-cli export plan.mm md plan.md
mindfrei-cli export plan.mm pdf gantt.pdf --view gantt  # Gantt chart instead of the mind map
mindfrei-cli export plan.mm pdf all.pdf --view all      # every view of every page in one PDF
mindfrei-cli export plan.mm pdf critical.pdf --view gantt --options '{"gantt":{"critical":true,"summary":"bold"}}'
mindfrei-cli mcp plan.mm                                # MCP server over stdio
```

Topics are addressed by `id`, `path` (`"2/0"` = 3rd main branch, its 1st subtopic) or `find`
(exact text). Password-protected files take the password from the `MINDFREI_PASSWORD`
environment variable. Configuration for MCP clients:

```json
{ "mcpServers": { "mindfrei": { "command": "mindfrei-cli", "args": ["mcp", "/path/to/map.mm"] } } }
```

`mindfrei-cli` ships next to the app (on macOS in `/Applications/Mindfrei.app/Contents/MacOS/`); if it is not
on your `PATH`, use its full path as `command`. The AppImage runs it with `cli` as the first argument. File › Settings › Advanced shows the setup with the right path.
The server works on the saved file. If another program (or the open app) has changed that file in the meantime,
saving fails instead of overwriting it, unless you pass `"merge": true` or `"overwrite": true`; the app asks in the same situation.
It can hold several mind maps at once: `open_map` and `new_map` with `"keep": true`, then `list_maps`, `switch_map` and `close_map`.

## Download

Pick one package from the latest [release](../../releases):

| Package | System |
|---|---|
| `mindfrei-macos-arm64-app.zip` | macOS on Apple Silicon (`Mindfrei.app`) |
| `mindfrei-macos-x86_64-app.zip` | macOS on Intel (`Mindfrei.app`) |
| `mindfrei-windows-x86_64.msi` | Windows x64, installer: start menu entry, "Open with" for mind map files |
| `mindfrei-windows-x86_64-portable.zip` | Windows x64, portable: unzip and run, settings stay in the `Data` folder next to the program |
| `mindfrei-windows-x86_64.zip` | Windows x64, only the programs, settings in the user profile; Mindfrei updates itself from this package |
| `mindfrei-linux-x86_64.deb` | Debian 12, Ubuntu 22.04 and later |
| `mindfrei-linux-x86_64.rpm` | Fedora, openSUSE |
| `mindfrei-linux-x86_64.AppImage` | other Linux systems with glibc 2.35 or later, a single file without installation |
| `mindfrei-linux-x86_64.zip` | Linux x64, portable (`mindfrei`, `mindfrei-cli`, desktop file and icons) |

Releases up to 0.6.0 contain only the zip files.

On Windows, Mindfrei also runs in virtual machines, over Remote Desktop and without a graphics driver: if OpenGL
is missing, it draws with Direct3D 12, which is part of Windows. If you bring it into a virtual machine through a
shared folder, copy the zip and unpack it inside the machine; Windows refuses files over 50 MB from WebDAV shares.

Neither the Windows installer nor the portable version needs administrator rights. The installer does not change which program opens your files.
Mindfrei can update itself, except as a deb or rpm package: there it tells you about the new version, and you
install the new package. `SHA256SUMS.txt` lists the checksums of all packages.

The macOS app is signed ad hoc, not notarized. If macOS blocks the first launch, allow it under
System Settings › Privacy & Security › "Open Anyway". The Windows installer is not signed; if Windows
warns about it, choose "More info" › "Run anyway".

## Building

```sh
cargo run --release              # sample project as start map
cargo run --release -- file.mm   # open a file directly
```

On Linux, `libxkbcommon-dev` and `libgtk-3-dev` are required.

## Project layout

Built like the Crafting Apps (GridCraft): a Cargo workspace with a core without UI, its own MCP
crate, an egui interface and thin programs.

| Path | Contents |
|---|---|
| `crates/core` | data model, layout, command engine (`engine.rs` and `engine/`), file formats (`mm`, `import`, `export`, `office`), pages, themes, templates, fonts |
| `crates/mcp` | MCP server (JSON-RPC over stdio) on top of the engine |
| `crates/ui-egui` | interface: ribbon, title bar, backstage, KeyTips, canvas, views, updates |
| `apps/mindfrei` | the program (window, app icon) |
| `apps/mindfrei-cli` | command line and MCP entry point |
| `assets/app-icon` | app icons light and dark (SVG, ICO, ICNS, hicolor), made by `packaging/icons.py` |
| `assets/fonts` | bundled fonts with their licenses |
| `assets/i18n` | translations of the interface |
| `packaging` | Windows installer, Linux packages, generators for icons and templates |

```sh
cargo test                                   # all tests
cargo clippy --all-targets -- -D warnings    # as in CI
python3 packaging/icons.py                   # regenerate the app icons
```

## Development

Mindfrei is developed with the help of Claude and Codex.

## License

Code: MIT or Apache-2.0, at your option.
The interface, engine structure, KeyTips, MCP server and color palette follow
[GridCraft](https://github.com/storytold/gridcraft) by ArtCraft (MIT/Apache-2.0); adopted parts
are marked in the source.
Interface icons: own drawings.
Fonts: SIL Open Font License 1.1 or Apache License 2.0 (`assets/fonts/licenses`), see `ATTRIBUTION.md`.
App icon: original design following the icon rules of the Crafting Apps.
