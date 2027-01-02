<!-- Mindfrei user guide (English). Structure: see README.md in this folder. -->

# Welcome to Mindfrei {#start}

Mindfrei is a mind-map program: you arrange thoughts, plans, projects and knowledge as a tree of **topics** around a **central topic**. You can use the same map as a mind map, an outline, a Gantt plan, a Kanban board, for brainstorming and as a presentation. Mindfrei runs without an account and without internet on macOS, Windows and Linux and saves in the open `.mm` format, which Freeplane and FreeMind read as well.

## Your first mind map in five minutes

1. Start Mindfrei. You see an empty map with a central topic. Use **File › New** to start from a template instead.
2. Just start typing: the text replaces the title of the central topic. Press `Enter` to confirm it.
3. Press `Tab` to add a **subtopic** and type its text.
4. Press `Enter` to add a **sibling topic** on the same level. This is how your map grows, topic by topic.
5. Use the arrow keys to move between topics; `F2` or a double-click changes the text.
6. Pick a design you like on the **Layout** tab.
7. Save with `⌘S`. The first time, Mindfrei asks for a location and a name.

> Tip: `Alt+Q` opens the command search. Type what you want to do (for example “note” or “PDF”) and Mindfrei shows the matching command. That way you find every feature without searching the ribbon.

## Using this guide

- All chapters are listed on the left. A click opens a chapter; at the bottom of each chapter you can go to the previous or next one.
- The search box at the top left searches the whole guide. With several words, all of them must appear. Click a result to jump there.
- `F1` opens the guide at any time, at the chapter that fits the ribbon tab or view you are using.
- The guide window stays open while you keep working, so you can try every step right away.
- Keyboard shortcuts have a grey background. On the Mac `⌘` means the Command key, on Windows and Linux it means Ctrl.

## Terms

- **Map:** a mind-map file with one or more pages.
- **Central topic:** the topic in the middle that everything starts from.
- **Main branch:** a topic attached directly to the central topic.
- **Subtopic:** a topic below another topic (its parent).
- **Sibling topic:** a topic with the same parent.
- **Floating topic:** a topic without a connection that sits anywhere on the canvas.
- **Branch:** a topic together with all its subtopics.

# The interface {#oberflaeche}

Mindfrei is laid out like an office program: title bar and ribbon at the top, the canvas in the middle, the status bar at the bottom.

## Title bar

- **AutoSave:** when the switch is on, Mindfrei writes every change to the open file right away. It only works for maps that already have a file.
- **Quick access:** the commands you need most, always one click away. The small arrow next to Undo shows the history; clicking an entry undoes every step up to it.
- **Customize quick access:** the **⋯** menu switches common commands on and off. **More commands …** lists every function with its icon by group, including single designs, colours, shapes, icons and margins as well as the menus of the ribbon: add, remove, reorder, insert separators, reset, import and export as a file with the extension `.mfs`. There you also choose whether the toolbar sits above or below the ribbon. A quicker way is to right-click a button, box or tile in the ribbon: **Add to Quick Access Toolbar**.
- **Title:** the file name. A dot after the name means there are unsaved changes. Maps without a file show the central topic here.
- **Share:** export or save a copy.

## Ribbon and tabs

The ribbon groups all commands into tabs. Each tab has groups, for example “Clipboard” or “Font”. When the window gets narrow, groups collapse into a button with an arrow; nothing gets lost. Tabs that no longer fit in the row are behind the arrow at the end of the tab row. The small arrow at the bottom right of some groups (such as “Font”, “Paragraph” and “Zoom”) opens what goes beyond the buttons: a window or pane with all settings of the group. You also find it at “Spelling” (dictionary and AutoCorrect), “Page setup” in the **Paper size** tab (everything about the page with a preview), “Line” in the **Line Format** tab and “Adjust” in the **Picture Format** tab.

- **File:** New, Open, Info, Save As, Export, Print, Settings (chapter “Files, saving, export and printing”).
- **Home:** Undo, Clipboard, Font, Paragraph, Styles and Editing.
- **Insert:** topics, connections, content such as notes, tasks or formulas, table, illustrations (picture, clip art, icons), header and footer.
- **Layout:** design themes, colors, map font, page and paper, page background.
- **Arrange:** arrangement of the branches, spacing, shape and line style. The shape applies to all topics except the central one; give a single topic its own shape on the **Format** tab.
- **Data:** filter, saved views, appearance rules, rolling up numbers, continuing series, duplicate topics, links to a topic and sources (chapter “Working with data”).
- **Review:** spelling, synonyms, word count, reading aloud, accessibility, comments, tracked changes, versions, comparison and protection.
- **View:** mind map, outline, Gantt, brainstorming, Kanban, focus, light and dark, show settings, zoom, collapse and expand and macros.
- **Slides:** create, arrange and present slides.
- **Help:** this user guide, keyboard shortcuts, updates and information about the program.
- **Format:** shape fill, outline and effects, shape, size and line of the selected topics, branch color, highlight and symbols. The tab appears in the accent color after the others while topics are selected; it disappears after a click on empty space or when a relationship is selected.
- **Line Format:** shape, color, weight and arrows of the selected relationship, plus front and back. The tab appears after the others while a relationship is selected.
- **Picture Format:** picture editing for the picture on the selected topic: corrections, color, effects, styles, border, position, rotation, cropping and size. The tab appears at the very end while a topic with a picture is selected.
- **Title block:** appears only while you edit a title block.

Double-click a tab or press `⌘F1` to hide and show the ribbon. When the mouse rests on a button, a tip explains what it does and names its shortcut.

## When a function is not available

Gray buttons are not available at the moment. Their tooltip names the reason, and a click on one shows a notice at the top of the canvas, for example “Nothing is selected. Click a topic first.” Mindfrei also tells you when a topic is locked, when a command changes nothing here or when it worked for only some of the selected topics. The same goes for keyboard shortcuts and context menus.

The notice disappears by itself; the cross closes it at once, the gear opens the settings. Under **General › Notices** you turn the notices off or choose how long they stay. The status bar shows the reason in any case.

## KeyTips: everything from the keyboard

Press and release `Alt` (or `F10`). Letters appear above the tabs. A letter opens its tab, and then every button shows its own letter. `Esc` goes back one level.

## Command search

`Alt+Q` or the magnifier in the title bar opens the command search. It finds every command by its name, including commands that are not on the ribbon, for example “Select all callouts” or “Export as OPML”. Choose with the arrow keys and run with `Enter`.

## Canvas

- The map lies on a canvas that you move with the right mouse button, by holding the space bar or with the scroll bars.
- `⌘` plus the mouse wheel zooms; on a trackpad you can also pinch with two fingers.
- Dragging on empty space draws a selection box (you can switch this to moving the canvas in the settings).
- Right-clicking a topic or empty space opens a context menu with the matching commands. For a topic, cut, copy and paste come first, followed by text, **Add** (link, comment, note …), **Font …** and **Paragraph …**; if it has a picture, also **Change picture …** and **Save picture …**. On a Mac, holding Ctrl while clicking does the same. On the keyboard, the Menu key or `Shift+F10` opens it at the selection, also in Outline, Gantt, Brainstorming and Kanban; `↑` and `↓` then move through the entries.
- A mini toolbar with font, size, bold and color appears above the selected topic. Drag it by the dots at its left edge to a fixed place; double-click the dots to bring it back to the topic. The button on the right collapses it to a circle, and a click on the circle expands it again. Turn it on or off under **View › Mini toolbar**, by right-clicking the empty canvas (**Mini toolbar on/off**) or in the settings under **General**.

## Status bar and side panel

- Messages appear at the bottom left, for example how many topics are selected. Next to them are the page tabs.
- At the bottom right you find **Focus**, the five views (mind map, outline, Gantt, brainstorming, Kanban) and the zoom slider with the percentage. In the Gantt view the slider changes the time scale; views without zoom show it greyed out.
- Right-click the status bar to choose what it shows, for example the search results or the words of the map.
- When several topics are selected, the status bar shows how many there are and the sum of their numbers, as in Excel. A click copies the value.
- **View › Properties** opens a side panel on the right where you edit the text, note, link, task and other details of the selected topic. Click a heading to fold or unfold its section; this is remembered for all topics. If it is closed, it appears by itself as soon as you click a topic, a relationship or the title block. Click an empty spot of the map and it disappears again. You can turn each of these off under **File › Settings › Display**.
- **Format Topic** in the right-click and Mac menus or **Format Pane** on the **Format** tab opens the format pane on the right, laid out as in Word and Excel. **Content** holds text, note, link and task; **Shape Options** holds fill and line, effects, and size and properties, plus picture corrections for a topic with a picture; **Text Options** holds font, text fill and text box. Every change applies at once to all selected topics.
- **View › Overview map** shows a small overview at the bottom right; a click there jumps to that spot.

# Creating and editing topics {#bearbeiten}

## New topics

- `Tab` adds a **subtopic**, `Enter` a **sibling topic** after it, `Shift+Enter` a sibling topic before it.
- `⌘Enter` inserts a **parent topic**: the new topic goes between the selected topic and its current parent.
- **Insert › Main branch** adds a new branch directly to the central topic.
- Double-clicking empty space adds a **floating topic** that sits on the canvas without a connection. In the options you can choose “Fit the map” or “Do nothing” instead.
- **Insert › More › Multiple topics** (`⌘⌥Enter`) adds many topics at once: every line becomes a topic, indented lines become subtopics.

## Editing text

- With a topic selected, just start typing to replace its text. `F2` or a double-click edits the existing text; the double-click also selects the word under the pointer.
- `Shift+Enter` while editing starts a new line inside the topic.
- `Enter` or `Esc` finishes typing and keeps the text. `⌘Z` takes it back.
- While typing, `⌘↑` and `⌘↓` jump to the start of the paragraph and to the next one. On Windows and Linux as in Word: `Ctrl` with the arrow keys jumps word by word, `Ctrl+Alt+R` types ®, `Ctrl+Alt+T` ™, `Ctrl+Alt+.` … and `Ctrl+Shift+Space` a non-breaking space. `⇧⌘-` types a non-breaking hyphen, where the line does not wrap. A `⌘`-click in the text selects the whole sentence. `⇧F3` changes the case of the word or the selection.
- `⌥X` (`⌃X` on a Mac) turns a character number such as `20AC` into its character, here €, and a character into its number.
- While typing, `⌘B` (bold), `⌘I` (italic) and `⌘U` (underline) change the whole topic without ending the edit. `⌘K` keeps the text and takes you to the link.

## Selecting

- A click selects a topic. `⌘`-click or Shift-click adds more topics to the selection.
- Dragging on empty space draws a selection box. Drag past the edge and the canvas scrolls along, just as when dragging topics.
- `⌘A` selects everything, `⇧⌘A` all topics on the same level, `⌘⌥A` the next level, `⌥A` all topics of the same type.
- `⇧` plus the arrow keys extends the selection topic by topic; one step back removes the last one again. `⌘Home` goes to the central topic, `⌘End` to the last topic.
- **Home › Select** also offers: select branch, invert selection, all floating topics, all topics with a boundary, summary, callout, note and more.
- Whatever you do with several selected topics (font, color, delete …) applies to all of them at once. This includes dates, assignee, progress and tags in the **Properties** pane: values that differ show as “varies”, and what you enter applies to all. Text, note and link belong to each topic on its own. **Format topic** and the menus for color, line, effects and size show only what all of them share; whatever differs stays empty until you choose something there.

## Moving and re-attaching

- `⌘↑` and `⌘↓` move a topic up or down among its siblings.
- `⇧⌘Home` and `⇧⌘End` move it to the start or the end.
- As in Word’s outline: `Alt+Shift+arrow keys` change level and order, `Alt+Shift+1` to `9` show that many levels, `Alt+Shift+A` expands and collapses everything. On the Mac, use `⌃⇧` instead of `Alt+Shift`.
- `Shift+Tab` (or `⌘←`) moves a topic one level up, `⌘→` makes it a subtopic of its previous sibling.
- **Insert › To main branch** (also by right-click) turns the selected topic and its subtopics into a main branch of the central topic. **Insert › Main branch**, by contrast, adds a new, empty main branch.
- With the mouse: drag the topic. When **Arrange › Free position** is on (the default), you move it freely together with its subtopics; hold `Alt` when you release it to attach it to the topic under the mouse. When “Free position” is off, dragging re-attaches the topic, and `Shift` + drag moves it freely.
- Hold `Shift` while moving freely and the topic stays exactly horizontal or vertical to where it was.
- When several topics are selected and you drag one of them, the whole selection moves along and keeps its spacing. This also applies to re-attaching. Locked topics stay where they are.
- The central topic: dragging moves only this topic; branches, sheet and canvas stay where they are. Hold `Shift` to drag the whole map. In the settings under **Edit** you choose what applies without a key, including moving the canvas as before. When “Free position” is off, it stays fixed; then only `Shift` + drag moves it.
- Drag with `Ctrl` (Mac: `⌥`) to make a copy; the original stays where it is. If free positioning is off, drop it on another topic.
- `⌘⌥` plus the arrow keys nudges a topic freely in small steps.
- **Arrange › Reset position** removes the free position again (with `Shift`: for the whole map).

## Copy, paste, duplicate

- `⌘C`, `⌘X` and `⌘V` copy, cut and paste, always with all subtopics. In Gantt, Kanban and Brainstorming, pasted topics go behind the selected task or card. Copied topics also go to the clipboard as indented text, so you can paste them into other programs. Word processors such as Word turn it into a real bulleted list with levels and keep the text format of the topics. The other way round, lists from Word, LibreOffice or the browser keep their levels when pasted. Bold, italic, underline, color, font and size come along when a whole line is formatted that way; you can turn this off in the options.
- Text from other programs becomes an outline when pasted: every line a topic, indentation makes subtopics. In the options you can choose “As one topic” or “Ask every time” instead. Cells copied from Excel become a table in a new topic. Tables from Word, Excel or the browser bring along font format, shading, borders, alignment and merged cells. The same goes for pasting cells into an existing table or copying them from there to another program; **Text only** keeps the format at the destination. A pasted web address becomes a link right away.
- **Paste special** (Home › Paste) asks how to paste: as an outline, as a table, as a single topic or as plain text. `⇧⌥⌘V` pastes just the text right away.
- **Copy as** and **Paste as** (right-click the topic, or Home › Clipboard, arrow beside the button): copy only the text, only the topic without subtopics, or a single item such as note, link, image or table. When pasting, keep everything, use the destination formatting, insert only the text or leave out the subtopics. You set what `⌘C` and `⌘V` do in the settings.
- After pasting, a small button appears at the new topic. Use it to change your mind, for example to “Text only”. You can turn it off under **Settings › Edit**.
- `⌘V` pastes images from the clipboard, such as a screenshot, into the selected topic. If it already has an image, a new subtopic is created. Image files copied in Finder, Explorer or a file manager are pasted as images too; with several files, each gets its own subtopic.
- `⇧⌘D` duplicates the topic with its branch.
- `⌘D` or `⇧⌘F` opens the **Font** window, as in Word. On Windows and Linux `Ctrl+M` moves the topic one level down and `Ctrl+Shift+M` one level up; on the Mac `⌘M` minimizes the window to the Dock.
- **Format painter** (Home › Clipboard, `⇧⌘C` and `⇧⌘V`): pick up the format of one topic and apply it to others. Double-click the brush to keep it active for several targets. Both also work across the pages of the map. **Set as default format** (right-click the topic) gives this format to all new topics, in this map and in new maps.

## Delete, undo, lock

- `Delete` removes the topic with all its subtopics.
- `⌘Z` undoes, `⇧⌘Z` redoes. Both take you to the place that changes and select it. The history covers every step since the map was opened. The maximum number of steps (200 by default) is set in the options under “Edit”.
- `F4` repeats the last step on the selected topic, for example a color or a new subtopic. `⌘Y` does the same when there is nothing to redo.
- **Review › Protect › Lock topic** protects a topic against editing, moving and deleting.

## More tools for topics

- **Insert › More** contains multiple topics, sticky notes and detach/attach. **Insert › Content › More** contains link to topic, two-way links, attachment, reminder and manage tags. Paste special is under **Home › Paste** (arrow next to the icon).
- In the command search you also find: **Split topic** (at line breaks), **Merge topics**, **Align floating topics** and distribute them, **Sort A–Z** for the subtopics and **Show levels** to expand the map down to a certain depth. Sorting follows normal counting: 2 comes before 10, and Ä is sorted with A. If several sibling topics are selected that have nothing to sort themselves, the command sorts these topics.

# Navigation, zoom and display {#ansicht}

## Moving with the keyboard

- The arrow keys jump to the neighbor in that direction.
- `Home` jumps to the central topic. In Gantt, Kanban and Brainstorming it jumps to the first row or column.
- `⌘⌥Z` jumps back to your last edit; press it again for the places before that.
- The `space bar` collapses or expands the branch of the selected topic. Collapsed topics show a small plus with the number of hidden topics.
- **View › Collapse all** and **Expand all** work on the whole map; **Collapse branch** next to them affects only the selected topic.

With a screen reader (VoiceOver, Windows Narrator, NVDA, Orca) you hear the selected topic with its level and number of subtopics as you move with the arrow keys, and every notice. Fields and buttons say their names. When you change the font, size or alignment, you hear the new format, for example “Bold on”.

## Zoom

- `⌘0` shows 100 %, `⌘⌥0` (**Fit**) the whole map in the window.
- **Page Up** and **Page Down** move by one screen. `F6` takes the keyboard to the next area of the window, such as the ribbon or the status bar, `⇧F6` goes back. On Windows and Linux the mouse wheel over the ribbon switches tabs.
- **Zoom** opens a window with fixed levels, whole map, selection or your own value; so does a click on the percentage in the status bar. **100 %** shows the map at its original size, **Show selection** zooms to the selected topics.
- **Zoom in** and **Zoom out** on the View tab, the slider in the status bar, or `⌘` plus the mouse wheel. They all move in steps of ten: from 87 % to 90 %, then to 100 %.
- Set the **scroll speed** for mouse and trackpad and **Pan with one finger on the touchscreen** under **File › Settings › Edit**. Two fingers zoom on the touchscreen.
- In the settings you decide whether a map is fitted to the window when it opens. This only ever reduces the zoom: small maps appear at 100 %, so font sizes look as large as in a word processor. `⌘⌥0` can enlarge small maps beyond that.

## Focus and Zen mode

- **Focus** (`⌘⌥F`) shows only the selected branch. Another click shows everything again.
- **Zen mode** (`F11`) hides everything except the map. `Esc` ends it.
- **Ribbon** shows only the tab names.

## Light and dark

The interface and the canvas can be set separately:

- **View › Switch Modes** switches the program between light and dark. The icon shows the current state: a sun for light, a moon for dark.
- The buttons next to it set the paper: **Light paper** (as printed, even with a dark interface), **Dark paper** or **Like the interface**. The **Paper** icon shows a light sheet with a sun or a dark sheet with a moon.

## Show

- **Grid:** grid in the background. Switching it on opens the **Grid** tab with all settings; if the grid is already on, the small arrow at the bottom right of the group opens it (chapter “Design, colors and page”).
- **Overview map:** small overview at the bottom right. Grid and overview map exist only in the Mind map view; in the other views both check boxes are grayed out.
- **Mini toolbar:** shows the mini toolbar at the selected topic or hides it completely, even when it is collapsed to a circle. It also exists only in the Mind map view.
- **Properties:** side panel with all details of the selected topic.

# Content on topics {#inhalte}

A topic carries more than its text. You find everything below on the **Insert** tab.

## Note

**Note** opens a text box for longer text about the topic, with bullet lists. Topics with a note show a small note icon; a click on it opens the note. Notes are included in Word, HTML, Markdown and other exports.

## Link and attachment

- **Link** stores a web address or a file. Click the chain symbol behind the text (or `Alt`-click the topic) to open it, or choose **Open link** in the context menu. **Edit link**, **Copy link** and **Remove link** are there too; removing applies to all selected topics. `www.example.com` is enough, Mindfrei adds `https://`. `⌘K` inserts a link. If a link leads to a program instead of a document, Mindfrei asks before starting it.
- **Link to topic** (under Content › More) points to another topic of the map: then click the target topic. Clicking the link jumps there. The target can also be on another page: just switch pages in between.
- **Two-way links** (under Content › More) connects two topics with each other.
- **Back** (Data tab, `Alt+←`) returns to where you were after following a link. **Links to here** lists all links and relationships that point to the selected topic.
- **Attachment** (under Content › More) puts a file right into the map file, so it travels with the map.

## Picture and clip art

- **Picture** inserts a picture into the topic. You can also simply drag an image file onto the topic. Several pictures or other files dropped at once each get a subtopic of their own.
- When a topic has an image, the button offers more tools: rotate, flip, crop, size and position of the image relative to the text.
- While a topic with a picture is selected, the **Picture Format** tab appears at the end of the tabs; double-clicking the picture opens it. It holds brightness, contrast and saturation, color, effects and transparency, ready-made picture styles, shape, border and shadow, the alt text, the position relative to the text, rotating, flipping, cropping and the exact size in centimeters.
- Corrections, styles and borders do not change the inserted picture: **Reset** restores it. Rotating, cropping and **Compress** change the picture data and can be undone with `⌘Z`.
- **Clip art** offers built-in pictures in groups, for example idea, star, rocket or team.
- **Picture › Screenshot** captures part of the screen and puts it into the selected topic. Mindfrei steps aside for a moment. On the Mac, the system asks for permission to record the screen the first time.
- **Embed images** (File › Info, shown when there are linked images) copies linked image files into the map file so they show up on other computers too.

## Symbols

**Format › Icons** shows the most common symbols directly. **More** there and **Insert › Icons** open the symbol library with more than 150 symbols: priority, progress, arrows, traffic lights, ratings, flags, industry, workplace safety and more, with a search box. In scales such as priority, progress, traffic light or rating, a topic carries only one symbol; another one from the same scale replaces it (for example priority 1 with priority 2). Clicking a symbol the topic already has removes it again. **Remove** takes all symbols off the topic. The icons you used last are at the very top. If several topics have checkboxes, drag across them with the mouse button held down to tick them all.

**Pictures on topics:** The designs with pictures (Farmyard, Football, Japan and many more) show a different motif in front of every main branch. Choose which one under **Format › Icons › Motif** or with a right-click under **Motif**: the first motifs match the design (at least 30 per design), followed by the whole library of more than 830 motifs with a search box. This works on every level, also for several selected topics at once. **As in the design** leaves the choice to the design again, **No picture** removes the picture.

## Tags

**Tags** are keywords on the topic. They appear below the text and help with searching and selecting; tags can be organized in groups. Use the command search to select all topics with a certain tag.

## Task

**Task** turns the topic into a task with start, end, owner, priority and progress. Type a date as 2026-12-30, 20261230 or 30.12.2026; it is saved as soon as it is complete. You can leave out the year: for 30.12 or 3012 the matching year appears in grey behind it and applies when you press Tab or Enter or click elsewhere. For the end it is the next time after the start; otherwise the date is at most three months in the past. The calendar button next to the field lets you click a day; use the arrows or the mouse wheel to move through the months. Tasks appear as bars in the Gantt view, as events in the calendar export (.ics) and in the task export (.csv).

## Reminder

Under **Insert › Content › More › Reminder** you set a point in time. When it is reached, Mindfrei shows the “Due reminders” window, as long as the map is open. The year is optional here too: 30.12 14:00 means the next time.

## Comment

**Comment** (`⌘⌥M`) opens the comments pane on the right with a box for the selected topic. **Comment** or `⌘Enter` posts it with your name, the date and the time; until then it is marked **Draft**. You set the name in the settings.

- **Read:** Topics with comments carry a speech bubble. Click it to see the comments right beside the topic. On the **Review** tab, **Show all** lists all comments in the map on the right; **Previous** and **Next** go from one to another.
- **Match:** While the pane is open, a line leads from every open comment to its topic. For the selected comment and the one under the pointer the line is solid and the topic is framed. The other way round, clicking the topic highlights its comment.
- **Reply:** Click a comment and write in the **Reply** box.
- **Edit:** The pencil on a comment or reply changes its text.
- **Resolve:** **Resolve** on the **Review** tab, or the check mark on the comment, closes a finished conversation. It turns gray, and the speech bubble on the topic shows only a check mark. **Reopen** undoes this.
- **Filter:** The filter at the top of the pane shows all, only open or only resolved comments.
- **Delete:** The bin on the comment, or **Delete** on the **Review** tab, removes a comment with its replies, all of the topic, all resolved ones or all in the map.

## Track changes

**Review › Track changes** (`⇧⌘E`) records every change to topics with name, date and time until someone accepts or rejects it. While it is on, the status bar at the bottom says so; click there to turn it off. The name is the same one used for comments.

- **Marks:** New text is underlined, deleted text is struck through and stays until it is decided, each in the color of the person. A bar to the left of a topic shows that something has changed there, including moves, formatting, notes, dates and pictures. Point at the topic to read who changed what and when.
- **Display:** Under **Markup** choose **All markup**, **Simple markup** (the result with bars), **No markup** (the result) or **Original**. Click a bar to switch between simple and all markup. Gantt, Kanban, brainstorming and slides always show the result.
- **Revisions:** lists all changes on the left. Click one to go to its topic; the two icons on the right accept or reject it.
- **Accept and Reject:** apply to the change on the selected topic and then go to the next one; with several topics selected they apply to all of them. **Previous** and **Next** only move. Under **All changes** you decide everything at once and can stop tracking at the same time. Locked topics stay as they are.
- **Saving and sharing:** The mind map file keeps pending changes. Word, Excel, PowerPoint and text get the result. Printouts and pictures show what the mind map shows right now; the check box **Markup of changes** under **Include** leaves the marks out.

The position of topics, folding, relationships, comments and the design of the whole map are not recorded.

## Callout

A **callout** is a speech bubble on the topic for short remarks. Callouts get their own space in the layout and never cover other topics. In Word, Excel, HTML and Markdown the text appears below the topic, in PowerPoint in the speaker notes; the same goes for the label of a summary. Relationships are listed there as well: below the topic they start from, with their target and label.

## Table

**Insert › Table** opens a grid: move over the boxes until the size is right (the map already previews the table), then click. The menu also offers **Insert table …** with exact numbers, **Draw table**, **Convert text to table …** and **Quick tables** such as a calendar or a cost breakdown.

- **Writing:** click a cell and type. `Tab` moves to the next cell and adds a row after the last one, `Shift+Tab` goes back, Enter starts a new paragraph in the cell.
- **Selecting:** drag over cells. A click to the left of a row or above a column selects all of it, the handle at the top left selects the whole table.
- **Resizing:** drag the lines between rows or columns. Double-click a column line to fit the width to the contents.
- **Inserting and deleting:** the ⊕ at the edge of the table, a right-click or the **Table layout** tab. Backspace deletes selected entire rows or columns, `Delete` only clears the cells.
- **Formatting:** while a table is selected, the **Table design** tab offers styles, shading and borders. Bold, italic, underline, font size, colour and alignment on the Home tab apply to the selected cells. Choosing the same entry in the **Border** menu again removes the line.
- **Moving rows:** `Alt+Shift+↑` and `Alt+Shift+↓` (Mac: `⌃⇧↑`, `⌃⇧↓`) move the current row or the selected rows up or down. `F4` repeats the last step on the cells you are in. `Shift+Page Down` selects to the end of the column, `Alt+Shift+End` to the end of the row. A misspelled word in a cell is underlined in red; right-click it or press `Shift+F10` for suggestions.
- **Calculating:** **Table layout › Formula**, for example `=SUM(ABOVE)` or `=B2*C2`. `F9` recalculates. Conditions work as in Word: `=IF(B2>100;5;0)` enters 5 if B2 is more than 100.

> `Esc` leaves the table and selects the topic again.

## Formula

**Formula** sets a mathematical formula in TeX notation, with a preview. Examples: `\frac{a}{b}` for a fraction, `x^2` for a power, `\sqrt{2}` for a square root, `\sum_{i=1}^{n}` for a sum. In Word it appears as an equation you can keep editing; equations from Word documents come back the same way.

## Superscript and subscript

**Home › Font › x²** and **x₂** raise or lower digits and the characters + − = ( ), for example for m² or H₂O. A second click undoes it. Both are also in the **Font** window.

In the **Font** window (small arrow in the **Font** group), **Underline** offers words only, double, thick, dotted, dashed, wavy and more besides the single line. **Character spacing** moves the characters further apart (“Expanded”) or closer together (“Condensed”). **Small caps** shows lowercase letters as small capitals, **All caps** shows every letter as a capital; the text itself stays the way you typed it. All of this also applies to export and print. Table cells only have the single line.

# Connections and groups {#verbindungen}

## Relationship

**Insert › Relationship** draws an arrow from the selected topic to another one: then click the target topic. Relationships connect topics across branches. A relationship can carry a label that you can move. A click on the line selects it; then you change its color, dash style and arrowheads or delete it with `Delete`. If a line covers text, place it behind the topics with **Line Format › Send to back** or by right-clicking the line; **Bring to front** brings it back. If one end is collapsed, the line leads to the visible parent topic; it cannot be bent there. The label finds a free spot on the line by itself; once you move it, it stays there. Straight and angled relationships keep clear of topics by themselves. Double-click the line to edit its label in the pane on the right. With **Line Format › Routing** you fix the side where the line attaches, choose a jump for crossings (arc or gap) and set waypoints that you drag with the mouse; right-click the line to add or remove waypoints. In Word and Excel, relationships are listed at the topic they start from and lead to the other one with a click.

## Bending lines

Select a topic or a relationship. Round handles appear on the line; drag them to bend the line. The filled point in the middle pulls the whole curve; the two points at the ends change how it starts there. Double-click a handle to route the line automatically again. Otherwise Mindfrei routes lines automatically around other topics. **Arrange › Reset line shape** makes bent lines automatic again (with `Shift`: for the whole map).

## Boundary

**Boundary** draws a frame around the topic and its subtopics to show what belongs together. You can change the color of the boundary; another click removes it. The frame stays clear of everything that does not belong to it: neighboring branches move aside.

## Summary

**Summary** puts a bracket next to the subtopics of the selected topic, with a label that sums them up. Click the label to change it; `Enter` applies, `Esc` too. Set the font size, bold, italic and underline in the properties pane; the same goes for callouts and the label of a relationship. Another click on the button removes the summary.

# Formatting text and topics {#format}

## Font (Home tab)

- Font and font size for the selected topics. Mindfrei ships 100 fonts (sans serif, serif, monospace, handwriting, headings), so maps look the same on every computer; below them are the fonts installed on your computer. The search box also finds “Calibri” or “Arial” and shows a free font with the same widths. You can type any number from 1 to 400 into the size box, including 11.5. The same box with its list is on the mini toolbar above the selected topic, in the **Font** window and in the **Properties** pane on the right. The five fonts you chose last are at the top of the list. The arrow keys move through the list and Enter applies the choice; the map shows the font beforehand. If the selected topics have different fonts or sizes, the box stays empty until you choose something for all of them.
- `⇧⌘>` and `⇧⌘<` make the font one step bigger or smaller; `⌘9` and `⌘8` by 1 point, as do `⌘]` and `⌘[`.
- Bold `⌘B`, italic `⌘I`, underline `⌘U`, underline words only `⇧⌘W`, strikethrough; double strikethrough in the **Font** window.
- Font color and highlight (fill color of the topic, also “No color”).
- **Change case:** sentence case, lowercase, UPPERCASE, Capitalize Each Word, toggle case.
- **Clear all formatting** (`⌃Space` for character formatting) resets the topic to the design.
- **Styles** set font, size, colors and border with one click, for example **Heading**, **Highlight**, **Important** or **Done**. The arrow next to the tiles shows all ten; **Normal** returns the topic to the design.
- Paragraph: align left `⌘L`, center `⌘E`, align right `⌘R`, line spacing. **Decrease indent** and **Increase indent** move the topic one level up or down.

## Look of the topic (Format tab)

- **Shape:** a shape of its own for this topic, such as rectangle, rounded, ellipse, diamond, hexagon, cloud, note or underline only.
- **Shape Outline:** color, width and dash style of the line around the topic, including **No line**.
- **Shape Fill:** color, gradient and pattern.
- **Shape Effects:** shadow and glow.
- **Format Pane:** every setting in detail, plus transparency and the color, angle, distance and blur of the shadow.
- **Size:** fixed text width, minimum height and padding.
- **Branch line:** width, dash style and arrow of the line leading to this topic.
- **Branch color:** color of the whole branch; **Automatic** takes it from the design.
- **Marker:** colored background like a highlighter pen.

## Choosing colors and saving them as templates

Every color choice ends with the color wheel or **More colors …**. There you can set any RGB color: in the color field, as hue, saturation and brightness, as red, green and blue (0–255) or as a hex value.

- **Eyedropper** picks a color from anywhere on the screen, also from other programs. On Linux the portal of the desktop environment does this.
- **Save as a template:** set the color, enter a name under “Custom colors” and click **Save**. The color is then available in every color menu and in every map.
- **Rename, replace, delete:** click the custom color in the window, change its name or color and choose the matching button.

## Saving your own designs

If you like the styling of a map (design, colors, font, lines), open **Layout › All designs**, enter a name at the bottom and click **Save current design**. Under “Custom designs” a click applies it to any other map. The paper, grid, watermark and numbering of that map stay as they are.

To pass designs on or use them on another computer, save them as files with the extension `.mfdesign`:

- **Export:** **Export current design …** saves the styling of the open map. The small icon next to a custom design saves that one.
- **Import:** **Import design …** adds a file to your custom designs and applies it right away. Several files at once only go to the gallery. You can also drag design files into the window, next to the topics.

An embedded background picture is included. If the font is missing on the other computer, Mindfrei tells you.

# Arrangement and lines {#gestalten}

The **Arrange** tab decides how the branches are arranged.

## Arrangement

Mindfrei offers 31 arrangements, among them:

- **Mind map:** branches to both sides. **Right** or **Left:** all branches to one side.
- **Org chart** downwards or upwards, **Tree** and **Tree table**.
- **Timeline** horizontal, vertical, one-sided or in rows.
- **Fishbone** (cause and effect) with the head on the right, left, top or bottom (choose under **Direction**).
- **Bracket** right, left or on both sides.
- **Matrix** in rows or columns, **Grid**, **Four corners**, **Round**, **Sunburst** and **Bubbles**.

The arrangement applies to the whole map or, if you select a topic first, only to its branch.

- **Direction:** branches to the right, left, up, down or to both sides.
- **Balance:** spreads the main branches evenly to both sides.
- **Free position:** dragging moves topics freely instead of re-attaching them (see chapter “Creating and editing topics”).
- **Reset position** and **Reset line shape:** remove free positions or bent lines.

Switching to another arrangement removes free positions and bent branches so that nothing overlaps. **Undo** brings them back.

## Shape and line

- **Shape** of the subtopics: underline, rounded, rectangle, capsule or no frame.
- **Line:** line style curved, tapered, elbow, rounded elbow, arc or straight. In outlines, rows, grids and other guided lines the shape shows in the corners. If a layout only has axes, brackets or cells, the button is greyed out and says why.
- **Colored lines:** lines in the branch color instead of grey. **Rainbow:** every main branch in its own color. Both also apply with a design theme.
- **Spacing:** compact, normal or wide between topics.
- **Align floating topics:** select at least two floating topics and align them to an edge or center, or distribute them evenly.

# Design, colors and page {#design}

## Designs

The **Layout** tab offers 155 design themes, 90 of them in the **Creative**, **Food**, **Animals**, **Nature**, **Celebrations**, **Travel and places**, **Sport**, **Stage and tech**, **School** and **Business** groups: each carries a complete visual idea, such as a transit map, a constellation, a circuit board, stained glass or a pinboard, for food and nutrition Harvest time, Fresh citrus, Bistro board or Set table, with animals Henhouse, Lucky pig, Alpine pasture or Farmyard, as a dish Burger, Pizza, Fried egg or Watermelon, for the seasons Spring, Summer, Autumn or Winter, for celebrations, trips and places such as Easter, Christmas, Wedding, Concert, Hiking, Beach and sea, Sunset, Church, Mosque or City, for sports, stage, nature and countries such as Skiing, Football, Singing, Theater, Mixed forest, Palm trees, Azores or Japan, for school such as Lesson planning, Blackboard, School subjects or Learning, or for business an annual report, key figures, an org chart or milestones, with its own background, lines and a matching font. Ten more in the **Project management** group are deliberately plain, with few colors, fine lines and mostly an empty background, such as work breakdown, phase plan, plant engineering or mechanical engineering. Choose another pattern or none under **Page color › Fill effects**; **From the design** brings the original back. A design sets the shapes, lines, colors and fonts of the whole map. Move the mouse over a design to preview it; a click applies it. **All designs** shows the whole gallery. **Set as default** uses the design of this map for all new blank maps; you can reset it under **Settings › Fonts**.

## Favourites

**Layout › Design** shows three designs up front, and you choose which: in **All designs**, the **star** at the top right of a card makes the design a favourite, a second click removes it. **Right-click** a card to choose its position (1, 2 or 3); right-clicking the three cards in the ribbon works too. Your own designs can be favourites as well. Mindfrei fills free places as before, and the current design stays visible there as long as a place is free.

## Design groups

In **All designs**, click a heading to expand or collapse its group; the number next to it is the number of designs. The **plus** and **minus** next to **Choose groups** expand or collapse every group. Under **Choose groups** you decide which groups appear at all; the same choice is under **File › Settings › Display**. Mindfrei remembers both. Mind maps with a hidden design stay as they are, and **Custom designs** can only be collapsed.

## Colors

**Colors** changes only the color scheme (151 to choose from); shapes and lines stay. The window has the same groups as **All designs**. The **star** on a card puts a color scheme at the top, and under **Custom designs** a click applies only the colors of a saved design.

## Text of the whole map

- **Font of the whole map** sets one font for all topics.
- **Numbering** numbers main branches and subtopics (1., 1.1 …).
- **Enlarge all** and **Shrink all** change all font sizes by one step; the proportions stay.

## Page background

- **Page color:** theme colors, standard colors, paper tones and your own colors. **As in the design** uses the color of the design theme, **No color** exports images without a background area.
- **Page color › Fill effects:** gradient, texture, pattern, picture or hand-drawn style, with a preview.
- **Watermark:** text such as “Draft” or “Confidential” in large letters behind the map, once on every sheet, also in export and print. **Custom watermark** sets your own text, size, color and layout (diagonal, horizontal or tiled).

## Light and dark paper

**View › Dark Mode** offers **Light paper**, **Dark paper** or **Like the interface**, whether the program itself is light or dark. This applies to mind maps without a design theme. Design themes and color themes always look the same in light and dark mode, exactly as they are printed and exported.

## Page and paper

Clicking **Paper** (Layout › Page) opens the **Paper size** tab with all settings of the sheet. It stays open until you click a topic, press Esc or choose **Close paper size**. Mindfrei knows ISO A0 to A5, B0 to B5, Letter, Legal, Tabloid, Executive, ANSI C to E and custom sizes, each in portrait or landscape.

- **Size:** a paper size from the list, or **Unlimited** without a sheet. **Width** and **Height** set a custom size.
- **Page margins:** presets from narrow to wide or custom values for each side.
- **Page color:** the same menu as on the Layout tab. **Print color** includes it in print and PDF.
- **Guides:** page margin, page breaks and sheet info on the canvas. They are not printed.
- **Fix the sheet in place** (default) keeps the sheet where it is: when you move a branch, the sheet with its frame and title block stays put. If the map grows past it, sheets are added at the edge. **Realign the sheet to the map** centers it on the map again; choosing another paper or orientation does the same. Under **Sheet position** and under File › Print you choose what happens when the map extends past the sheet (**Add sheets at the edge**, **Sheet stays, map extends past it** or **Center the sheet on the map again**) and for another paper, orientation or scale (**Center on the map again** or **Keep the center of the sheet**).
- **Scale** and **Fit to one page** and **Fit to page width** decide how large the map is printed. If it is larger than one sheet, Mindfrei spreads it over several sheets. If no sheet is shown on the canvas, the map is always printed on a single sheet.
- **Header** (Insert › Header & Footer): text on the left, center and right of every sheet, also in print and PDF.
- **Footer** (same place): the same at the bottom edge.
- **Page number** (same place): at the top or bottom of the page, left, center or right, with the total number if you like.
- **Title block:** a box with title, project, author, date and more (chapter “Title block and drawing sheet”).

## Grid

The small arrow at the bottom right of the **Show** group (**View** tab) opens the **Grid** tab. It also appears as soon as you switch the grid on and stays open until you press Esc or choose **Close grid**. **Templates** such as squared or graph paper set type, spacing and major lines in one go. In the other views the tab is hidden; back in the Mind map view it is there again.

- **Spacing** and **Major lines:** grid width in millimeters and which lines are stronger. The grid keeps exactly this spacing at every zoom level; when you zoom out very far, lines and dots that would be too dense fade out.
- **Color** and **Opacity:** match the paper or use a custom color. If you like, the grid also appears in print, PDF and images.
- **Snap to grid:** topics you move freely snap to the grid while dragging. Ctrl or ⌘ while dragging suspends it.
- **Align now:** places the selected topics or the whole map on the grid. **Set as default** uses this grid for all new maps, **Reset** restores the original values.

# Views: outline, Gantt, brainstorming, Kanban {#ansichten}

On the **View** tab you switch between views. All of them show the same map; what you change in one view shows in all of them.

## Mind map

The familiar drawing of the map. You get back here from any view with **View › Mind map**.

## Outline

The map as an indented list, like in a word processor. `Tab` and `Shift+Tab` change the level, `Enter` adds a new topic. Drag rows with the mouse, including several selected ones: the line shows the new place, and dropping in the middle of a row makes a subtopic. Below the last subtopic the pointer picks the level, further left means higher. `Esc` cancels. Symbols, tasks and tags appear next to the text. Bold, italic, lines and capitals look as in the mind map; font, size and color stay uniform. The outline can be switched between narrow and wide. Ideal for capturing a lot of text quickly or checking the structure.

## Gantt

All topics with a start and end as bars on a timeline, with owner and progress. With this view, the **Gantt** tab opens in the ribbon. It holds everything for the chart: **Tasks**, **Time scale**, **Timeline**, **Bars**, **Plan vs. actual** and **Export**.

- You create tasks with **Insert › Task**. Or right here: **New task** in the **Gantt** tab or `Enter` adds a task after the selected one, `F2` changes its name, `Delete` removes it. The arrow keys move from row to row and fold or unfold; a right-click shows the task’s menu. Hold `⌘` or `Shift` to select several.
- **Milestone:** In the **Properties** pane, section **Task**, set **Type** to **Milestone** and enter its date. It appears as a diamond in the schedule. A task that starts and ends on the same day becomes a milestone by itself; choose **Task** to keep it as a bar. The **Milestone** button in the **Gantt** tab switches as well.
- Drag a bar with the mouse to move the task; drag its left or right end to change only **Start** or **End**. The new date is shown while you drag, `Esc` cancels.
- **Link tasks:** move over a row and drag the small circle to the right of the bar onto another task. That task then starts only after the first one. Without dragging, use **Link**: select a task, press the button, click the second task.
- If a task gets longer or moves, the linked tasks after it move along automatically. Their working days stay the same, and gaps remain as buffer.
- To remove a link, click the arrow and press `Delete`.
- **Critical path** highlights in red the tasks that determine the end of the plan.
- Topics that have tasks below them show a **summary bar** from the first start to the last end. The triangle in front of the name hides and shows the tasks below. You can set the shape, color and progress of the summary bars or hide them altogether.
- Set the time scale to **Whole plan**, **Days**, **Weeks** or **Months**, or steplessly with `⌘` and the mouse wheel. **Today** scrolls to today. Names and header stay in place while scrolling.
- Change the **progress** by dragging the small arrow below the bar.
- **Plan vs. actual › Keep plan** remembers all dates. A thin grey bar then shows the original plan, and the hint on the bar states the difference in working days. The **Baseline** checkbox next to it hides and shows the grey bars; printing and export follow this.
- Tasks whose end has passed and that are not yet at 100 % appear in red (can be turned off with **Bars › Overdue in red**).
- “WD” stands for working days (Monday to Friday).
- **Export › As table** saves the tasks with a timeline as an Excel workbook. In Excel the bars follow when you change dates. Linked tasks move back when a predecessor ends later; to move them there, change **Frühestens ab** (earliest start) or **Dauer** (duration). The line for today and the timeline keep up as well. CSV for other spreadsheet programs is also available.
- **Export › As PDF or image** opens **File › Export** with the Gantt chart as PDF or image. Long plans run over several sheets, with the timeline on each of them.
- In the **Timeline** group, checkboxes turn the **Today line** (red, at today’s date), the **Year** row and the **Calendar weeks** row (ISO 8601) on and off. The arrow next to it sets whether “W” stands before the week number (“W52” or just “52”); export and print follow this.
- **Set up the timeline and bars:** double-click the timeline at the top (year, month, calendar week or day) or click the small arrow at the bottom right of the **Timeline** or **Bars** group. **Bars** holds the critical path, baseline and overdue tasks as well as the shape, color and progress of the summary bars. The chart shows every change at once, **Cancel** takes it back. The same fields are under **File › Settings › Gantt** and also apply to printing and export.
- The small arrow at **Tasks** shows all details of the selected task on the right; the one at **Time scale** sets the zoom to an exact value.

## Brainstorming

Collect ideas quickly: type an idea into the **New idea** box and press `Enter`. Then drag ideas into groups. The groups are the main branches, the ideas their subtopics. For timed rounds, set the minutes and click **Start timer**; when time is up, Mindfrei shows “Time is up”.

## Kanban

Main branches become columns, their subtopics become cards. Drag cards between columns to change their status. The gap shows where the card will land; Esc cancels. Cards marked with `⌘`-click or `Shift`-click move together. **Filter cards** shows only matching cards, **Sort** orders them. The arrow keys move from card to card, `Enter` adds a new one below, `F2` changes the text, `Delete` removes the card. Right-click a column heading to rename or move the column.

# Slides and presentation {#folien}

The **Slides** tab turns the map into a presentation.

## Creating slides

- Without slides of your own, the **automatic sequence** applies: first an overview, then one slide per main branch.
- **Slide from topic** creates a slide with the selected topic and its subtopics.
- **Create automatically** rebuilds the slides (overview, then one per main branch).
- **Delete all slides** goes back to the automatic sequence.

## Slide overview

**Slide overview** opens the slide panel on the left with a preview of every slide. A click shows the slide’s topic, a double-click renames it, dragging reorders the slides. Below the selected slide you choose its depth, move it forward or back, start the presentation from it or delete it. Right-click a slide for a menu with rename, move, present from here and delete. After you click a slide, the keys apply to it: arrows, `Page Up`/`Page Down`, `Home` and `End` move between slides, `Delete` removes the slide (the topic stays), `F2` renames it, `⌘↑`/`⌘↓` move it.

## Presenting

- **From beginning** (`F5`) or **From current slide** (`Shift+F5`).
- Next with `→`, `space bar`, `Enter` or Page Down, back with `←` or Page Up. `Esc` ends the show. `Home` and `End` jump to the first and last slide. A slide number and `Enter` go to that slide, the mouse wheel turns the slides. `B` turns the screen black, `W` white; the next key brings the slide back. A black closing slide follows the last one.
- Tools during the presentation: `L` laser pointer, `P` pen, `M` highlighter, `R` eraser, `0` no tool, `C` clears the drawings on the slide. The toolbar appears at the top when the mouse moves there.
- **Branch by branch:** the map grows topic by topic in reading order, with a timer.

## PowerPoint

**Slides › PowerPoint** saves the slides as a PowerPoint presentation (.pptx). Notes become speaker notes below the slide, links are clickable (also to other topics), and comments with their replies are attached to the slide. Every table gets its own slides and stays editable in PowerPoint.

# Pages {#seiten}

A map file can contain several **pages**, each with its own map, similar to the sheets of a spreadsheet. The page tabs sit at the bottom in the status bar. When you switch pages, each one stays as you left it: zoom, position and selected topic.

- Click a tab to show the page, double-click to rename it. Drag a tab with the mouse to move the page.
- The plus adds a new page.
- A right-click offers: rename, copy page, move left or right, delete page.
- When exporting and printing you choose the **current** page, **all** or single pages under **Pages**. Images and SVG give one file per page; PDF, Word, Excel, PowerPoint, XMind and text formats put the pages into one file.

# Title block and drawing sheet {#schriftkopf}

For technical documents, every sheet can carry a **title block** and a **drawing frame**.

## Turning on the title block

**Insert › Header & Footer › Title block** shows it. To edit it, double-click the title block; the **Title block** tab appears. `Esc` or a click next to the title block takes you back to the map.

If the canvas has no sheet yet and the map does not fit on one, it is scaled down to a single sheet. For several sheets at original size, turn off **Fit to one page** in the scale menu of the paper tab. While you work, only the mind map shows the sheet, not Gantt, outline or Kanban.

## Fields

- **Add field** puts a new field after the selected one and lets you label it right away.
- **Edit** (or double-click the field), **Remove**, **Move forward**, **Move back**.
- **Placeholder** inserts automatic content: title, date, page and more. It is filled in fresh every time you print.
- **Width** and **Large** decide how much room a field takes. The first field is the title.
- **Automatic** rearranges all fields: title across the full width, below it columns of equal width.
- **All fields** shows every field as a table with label, content, width, size and order.
- **Rows** in the properties pane or under **All fields** makes a field up to four rows tall, for example for the title, a number or a signature. Long titles then use two lines.
- **Size** makes the whole title block smaller or larger, text included. The default is 80%; 100% is the standard size of ISO 7200 (180 mm wide). Any value from 60% to 200% can be set in the properties pane on the right, as can the **Width** on its own.

## Drawing frame

**Insert › Header & Footer › Border** offers **Simple frame**, **Standard frame (ISO 5457)** or **No frame**. You do not need to choose a paper size before adding a frame or title block: the sheet is added automatically.

- **Filing margin:** 20 mm left margin for filing (otherwise 10 mm).
- **Grid reference:** digits and letters along the border to name places on the sheet.

## Templates (drawing sheets)

- **All templates** shows 20 included drawing sheets and your own, for example for ISO 7200, construction plans, schedules, approval with signatures, inspection reports or as a strip across the whole sheet.
- **Save** stores the title block and frame as your own template.
- **Manage** shows all templates: apply, rename, delete, set as default for new maps, import and export (file extension .normblatt).

# Files, saving, export and printing {#dateien}

The **File** area (top left) brings together everything about files. `Esc` returns to the map.

## New and templates

**New** (`⌘N` for an empty map) shows 43 templates in seven groups with previews: Basics, Learning, Meeting, Project, Analysis, IT and Personal. Each comes with its own layout, a matching design and worked-out content, for example dates from next Monday, tables or boxes to check off. A note on the central topic explains how it is meant to be used.

**Info › Save as template** keeps the open mind map with its content and look as your own template. It then appears under **New** in **Custom templates**; a right-click deletes it.

## Opening and importing

**Open** (`⌘O`) opens a file. **File › Home** and **File › Open** show the recent mind maps; right-click to remove an entry, clear the list, open the file location or copy the path. If a file in the list no longer exists, a window tells you and offers **Remove from list**. The star next to a file adds it to the **Favorites** tab, where it stays even after you clear the list. On the Mac it is also in the **File** menu, and **⋯** adds it to the Quick Access Toolbar. A small image of the mind map appears to the left of each file, enlarged when you hover over it. Mindfrei reads directly: Mindfrei opens every file at the place and with the zoom where you left off; you can turn this off under **Settings › General**. A search box above the list shows only the files whose name or folder matches. The entries are grouped into **Today**, **Yesterday**, **This week** and **Older**.

- Freeplane and FreeMind (.mm), EdrawMind (.emmx), XMind (new and old), MindManager, iThoughts, SimpleMind, MindNode, MindMup, KityMinder (.km). With XMind and MindManager, bold, italic, lines, colors, font and size of the topics come along.
- OPML, Markdown, text, Word (.docx), HTML, JSON and bookmarks from PDF files
- folder structures (**Info › Import folder structure**)

When you open a Word file, headings and lists become topics, and normal paragraphs become the note of the topic above. Tables, pictures and links are kept. If a whole paragraph is bold, italic, underlined, colored or in another font or size, the topic looks that way too; single words and the styles of Word do not count. Tables keep the font format, shading and alignment of their cells, including the colors of the table style; custom borders and column widths are not carried over.

You can also drag files onto the window.

## Several mind maps at once

Every mind map has its own window: **New** and **Open** keep the current one open. If a file is already open, its window comes to the front.

- **View › Switch Windows** lists all open mind maps and opens a **new window**. `⌘F6` brings the next window to the front, `⇧⌘F6` the previous one.
- Settings apply to all windows immediately. You show and hide the ribbon and the side pane in each window separately.
- **View › Switch Windows › New Window for This Mind Map** shows the same mind map a second time, with its own zoom, selection and view, for example the mind map on the left and the Gantt chart on the right. Changes appear in both windows at once.
- **View Side by Side** in the same menu splits the screen between two windows. Both scroll and zoom together until you turn off **Synchronous Scrolling**. On Linux with Wayland, arrange the windows yourself.
- Closing one window leaves the others open. On a Mac, Mindfrei keeps running without any window: click its Dock icon to see the start page, press `⌘Q` to quit. On Windows and Linux, double-clicking a file opens it in the running Mindfrei. After a crash, Mindfrei offers each unsaved mind map separately. If something is unsaved when you quit from the Dock, sign out or shut down, Mindfrei stops that and asks first (Mac and Windows).
- **Right-click the icon:** On a Mac, the Dock menu lists the open windows, **Recent mind maps** with **More …** for the whole list, **New mind map** and **Open …**, as in Word. On Windows, the taskbar menu shows your recent mind maps (not in the portable version). On Linux, it offers **New Window**.
- If you would rather have a new or opened mind map replace the current one, turn off **Show new and opened mind maps in their own window** under **Settings › General**.

## Saving

- `⌘S` saves, `⇧⌘S` (or **Save As**) saves under a new name or in another format.
- **File › Save as** shows the locations on the left (recent folders, Documents, Desktop, cloud folders) and the file name, file type and contents of the folder on the right. **New folder** creates a folder, **Browse …** opens the system's file dialog. Any file type other than mind map creates a copy; the mind map stays open.
- Mindfrei saves new mind maps in **Documents**. You can choose another folder under **Settings › Save**.
- Mindfrei saves safely: first into a temporary file, which then replaces the old one. A crash while saving never destroys the file. If a network drive does not allow replacing, Mindfrei writes directly into the file and keeps the old version on your computer in the meantime.
- With **AutoSave** in the title bar every change is saved immediately. If the file has since been moved, renamed or deleted, Mindfrei asks instead of creating it again in the old place.
- **Crash recovery** keeps a backup every few seconds (the interval is in the settings). After a crash, Mindfrei offers to restore your work the next time it starts.

**Info** shows the name, location and properties of the file. **Open file location** shows it in the file manager, **Copy path** puts its path on the clipboard. **Remove personal information** finds names, comments, notes, file paths, where photos were taken and hidden details on all pages before you share the file. You tick what is to be deleted.

**Document properties** (File › Info) holds title, author, subject, keywords, category, company and comments. The details are also written to exported Word, Excel, PowerPoint, PDF and HTML files.

## Versions

Every time you save, Mindfrei keeps the previous version (up to 50 per file). **File › Info › Versions** lists them with their date; you can view and restore each one. **Review › Compare** shows on the left what is new, changed, moved and deleted in the open mind map compared with another file; a click takes you to the topic.

## Password

**Info › Protect with password** encrypts the file when it is saved. It can then only be opened with the password. While a password is set, Mindfrei keeps no new versions; older versions stay unencrypted, so delete them if needed.

> Caution: nobody can recover a forgotten password, not even Mindfrei.

**Password for changes only** lets everyone open the file, but read-only. Anyone who knows the password clicks **Read-only** in the status bar and enters it. The content is not encrypted; this guards against accidental changes, not against prying eyes.

## Merging

**Several people working on one mind map:** Put the file in a shared cloud folder (such as iCloud, OneDrive, Dropbox or Nextcloud). If someone else has saved it in the meantime, Mindfrei asks when you save. **Merge** keeps the changes from both of you. If you both changed the same text, yours applies and the other one is listed as a change under **Review**. A deleted branch stays if someone else was working in it. `⌘Z` then undoes only your own steps.

While the mind map is open, changes that others save arrive by themselves within a few seconds. A frame in the person’s color briefly shows what is new, and the status bar gives their name. In cloud folders you also see who has the mind map open and what they are working on: a frame with their name surrounds the topic, and **is typing …** means they are writing in it. Click the name in the status bar to go there.

**How fast this is** depends on the cloud service: it transfers the file to the other computer, in seconds or minutes depending on the service. Mindfrei picks it up as soon as it is there. Everyone should turn on **AutoSave**, otherwise others see your changes only after you save.

If others changed something while the mind map was open or closed on your computer, the status bar shows, for example, **5 new from others**. Click it to open the list **Changes by others** on the left, and click an entry to go to the topic.

If the cloud created a conflicted copy, Mindfrei offers to merge it. If **AutoSave** is on and the name of the copy is unambiguous, this happens without asking. On a Mac, this also applies to versions that iCloud keeps hidden. The copy is then kept in the version history. To do it yourself, use **Info › Merge another version**.

**Info › Merge files** brings in another map as a main branch or as additional pages.

## Exporting

**File › Export** saves the map in other formats:

- **PDF:** vector PDF in the chosen paper size, with title block; layout, colors, fonts and images are kept. Headings, levels and alt texts stay readable for screen readers. Links stay clickable: they open the address or jump to the linked topic.
- **Images:** PNG (sharp, with transparency), JPEG, SVG (scales to any size), WebP, TIFF, BMP, GIF, EPS and PostScript.
- **Office:** Word (outline with headings, notes and tasks), Excel (list of all topics, every table on its own sheet, Gantt chart with bars that follow the dates, or Kanban board), PowerPoint (title slide, picture of the map, one slide per main branch or your own slides). Bold, italic, lines, colors, font and size that you gave a topic also appear in Word, PowerPoint, Excel and on the HTML page. Labels that Mindfrei adds itself (for example “Owner”) appear in Word, Excel and HTML in the language of the interface; the text is proofed in the language of the spell checker.
- **Other mind-map programs:** XMind, MindManager, Freeplane/FreeMind, KityMinder. With XMind and MindManager, bold, italic, lines, colors, font and size of the topics come along. Anything a format does not support, such as callouts, comments or tables, is placed in the note under “Weitere Angaben:”. When you open the file in Mindfrei, it goes back where it belongs.
- **More:** web page (HTML, collapsible), Markdown, OPML, text, JSON, calendar (.ics), tasks (.csv), Evernote (.enex).
- **Export branch:** only the selected topics with their subtopics (scope **Selected branch**).
- **Batch export:** several map files at once, with a choice of format and content.
- Under **Create image** and **Change file type**, only the chosen format stays visible once you pick it; click it (**Change**) to show all of them again.
- **Dragging out (Mac):** drag a topic well outside the window to drop its branch as a picture where you let go; the central topic gives the whole map.

Mindfrei never overwrites the open map when exporting. If the target file already exists, it asks first.

The PDF opens after it is created as long as **Open the PDF after creating it** is ticked. After every export, **Open file** and **Show in folder** appear below the button.

### What is exported

Under **What to export** (**What to print** when printing) you set the content. The preview shows exactly the result:

- **Content:** mind map, Gantt chart, outline, Kanban board, brainstorming, slides or **Notes and details**. The view you are looking at is preselected.
- **Everything (all views):** outputs all views one after another, with all pages, all levels and expanded branches. You can clear individual views; views without content are left out. PDF and printing give one document, images one file per page and view.
- **Notes and details:** the full text of notes, comments, links, attachments (names) and custom attributes. The map only shows symbols for them.
- **Scope** and **Levels:** everything or only selected branches, if you like only down to a certain level.
- **Period** and **Timeline:** only for the Gantt chart. It then shows the tasks that fall into the period.
- **Include:** leave out notes, comments, tasks, tags, links, images and more one by one.

### Page setup

For PDF, for printing and for images with **As a whole sheet with paper size, frame and title block**, the section **Page setup** follows below the content. It applies to every view alike: a frame, title block and paper size set in one place also appear with the Gantt chart, outline, Kanban board and brainstorming. On screen only the mind map shows the sheet.

- **Sheets:** all, odd only, even only or your own numbers such as `1-3, 5`.
- **Pages per sheet:** up to 16 pages scaled down onto one sheet.
- **Scaling:** **Fit to one page**, **Fit to page width** or a fixed scale.
- **Drawing frame** and **title block:** template, fields, position and sheets, as for the mind map.
- **The same for all pages of the file:** when cleared, each page of the file keeps its own setup.

Below the preview you can zoom in and out, show the page width or choose **Fit to window**. `⌘` and the mouse wheel zoom as well. With several sheets, turn the pages with the mouse wheel, with `Page Up` and `Page Down`, or type the page number.

## Printing

**File › Print** (`⌘P`) shows what is printed, along with paper size, orientation, margin, scale, background, title block and frame with a preview. **Print** sends the pages straight to the chosen printer; the number of **Copies** is next to it. Under **Print job** you set two-sided printing, collation, color or black and white, and the paper in the printer; **Printer properties** opens the system's settings. Under **Page size** you choose whether pages that are too large are scaled down, all pages are fitted to the paper, or everything is printed at actual size. After `⌘P`, `Enter` is enough to print.

**Open in the PDF viewer …** shows the pages in the system's program, where all settings of the printer are available. `⌘P` does the same when the print page is already open.

**Save as PDF** creates a PDF with the same settings.

**Quick print** in the **⋯** menu of the title bar prints one copy without the detour via the print page, on the printer you chose last.

# Find, replace, spelling {#suchen}

## Find and replace

- `⌘F` puts the cursor into the search box on the right of the ribbon. Matches are highlighted while you type; `Enter` jumps to the next one. The list on the left shows every match, including those in notes, tables and comments; a click takes you there. Straight quotes, `'` and spaces also find their typographic form, so `"so"` also finds “so”. If the file has several pages, Mindfrei searches all of them; the list names the page, and a click switches to it. Without the **All pages** checkbox it stays on the open page. The checkbox applies to replacing, spelling and word count as well.
- `⌘H` opens **Find and replace**. The window stays open while you work in the map. **Find next** shows the next match, **Replace** changes the selected topic and moves on. **Find whole words only** finds “art” but not “party”. Without **Match case**, a replacement typed in lower case follows the text it replaces: replacing “house” with “yard” turns “House” into “Yard” and “HOUSE” into “YARD”. `⇧F4` finds the next match without the window. With **Use search patterns (regular expressions)**, `\d+` finds any number, and `$1` in the replacement inserts what the first bracket found. The **Find** tab in the same window only searches, as in Word. **Replace all** also changes tables, callouts, summaries and relationship labels, and notes only with **Also in notes**.

## Spelling

- **Review › Spelling** (`F7`) checks all pages of the file and suggests corrections. In the window, correct the word yourself or pick a suggestion with `↑` and `↓`. **Change** applies to this place, **Change all** to all pages including notes. **Ignore once** skips only this place, **Ignore all** the word in this file.
- **Check as you type** underlines misspelled words in red while you edit. You can switch it on and off under **Settings › Spelling**, also with the small arrow at the corner of the group.
- **Right-click while typing** on an underlined word to see suggestions. Click one to replace the word. Below them are **Ignore all**, **Add to dictionary** and the clipboard.
- Mindfrei uses the dictionaries installed on the system (Hunspell, for example from LibreOffice). On a Mac it also works without them: the system itself then checks, as in Mail and Notes. You choose the dictionary under **Review › Language**. Words you add go into your personal dictionary.
- **Synonyms:** right-click a word while typing to see other words with the same meaning; click one to use it. **Review › Synonyms** (`⇧F7`) shows them all. If the thesaurus for your language is missing, download it there; after that Mindfrei only searches on your computer.
- **Word count** (`⇧⌘G`) gives the topics, words and characters of all pages or of the selected topics. Text marked while typing and marked table cells are counted on their own. **Read aloud** (`⌃⌥Space`) reads with the system voice: the whole map if the central topic is selected, otherwise the selected topics and their subtopics. Collapsed branches stay silent, the selection moves along, and `Esc` stops it. The language follows **Review › Language**. Linux needs the package speech-dispatcher or espeak-ng. Set the reading speed under **Reading speed**.
- **AutoCorrect:** While you type, `(c)` becomes ©, `-->` becomes → and “TWo” becomes “Two”. Straight quotes turn into those of your dictionary’s language, so `"so"` becomes “so”. `⌘Z` right afterwards restores what you typed. You can switch it off under **File › Settings › Spelling**. There you can also add abbreviations of your own, such as `brb` for “Be right back”, and spellings that are never corrected.
- **Check accessibility** (Review tab) lists on the left what others may find hard to read: pictures without alt text, colors that are too faint, very small text and empty topics. The list gets shorter as you fix things.

# Working with data {#daten}

The **Data** tab helps with large mind maps: finding, adding up, organizing and citing.

## Filtering

- **Filter** opens a pane on the right. Check tags, icons, assignees or progress, or search for text. Whatever does not match is dimmed but stays in place.
- Several choices of the same kind are alternatives; different kinds must all apply.
- **Select matches** selects all matching topics, **Clear filter** shows everything again. The status bar tells you the number of matches.

## Saving views

**Save view** keeps zoom, position, collapsed branches and the filter under a name. **Views** shows the list; one click restores everything. The views are stored in the file and travel with it.

## Appearance rules

**Rules** color matching topics automatically, for example overdue tasks red and completed ones gray. Choose ready-made rules under **New rule**, or build your own from a condition and a look. If several match, the top one applies. When a task changes, its look changes right away.

## Rolling up numbers

- **Enter value** gives the selected topics a number, such as cost or hours. A number at the end of the text counts too, for example “Rent $800”.
- **Roll up** shows on every branch what its subtopics add up to: sum, average, smallest or largest value, or count.

## Series and duplicate topics

- **Continue series** turns “Week 1, Week 2” into the next topics, and does the same with months, weekdays, dates and numbers. A preview shows what will be added.
- **Duplicate topics** lists topics with the same text. **Merge** keeps the first one and gives it the subtopics, tags, notes and links of the others.

## Sources and bibliography

- **Sources** collects books, articles and web pages. Click a source to cite it on the selected topic; you can add the location, such as “p. 12”.
- **From Zotero** imports sources from Zotero (version 7 or later) running on this computer. There, Settings › Advanced must allow other applications to communicate with Zotero. **From File** reads BibTeX, RIS and CSL JSON.
- **Citation style** switches between APA, Harvard, Chicago, MLA and IEEE.
- **Bibliography** creates a branch with all cited sources. It keeps itself up to date.

# Settings {#einstellungen}

**File › Settings** is divided into sections. Changes apply right away. The **Search settings** field above the list finds every setting, also by related words such as “backup” or “dark mode”; clicking a result shows its row.

- **General:** your name for comments; light, dark or system appearance; canvas; accent color; what appears at startup (the last opened file, the start page or a blank map); mini toolbar (on or off, toolbar or circle, position), animations and tooltips, separately for buttons with a label and for icons, plus the delay in seconds. If the system reduces motion, animations stay off here too. Under **Notices** you choose whether Mindfrei shows the reason when a function is not available, and how long the notice stays. When the pointer hovers over a font, a color or a design, the map already shows it; **Show live preview on the map** turns this off.
- **Display:** zoom when opening (fit to window or 100 %), side panel and overview map. Under **Recent mind maps** you turn the list on or off, set its length (1 to 50) and clear it. **Show preview images** turns off the small images next to it. Under **Design groups** you choose which groups **All designs** shows.
- **Edit:** what dragging and double-clicking an empty area do, what dragging a topic and the central topic moves, what copying includes and how topics, text from other programs and images are pasted. Also whether large images are shrunk when inserted (1600 pixels by default), whether clicking the link mark opens the link, and the undo steps (10 to 1000). While you are writing in a topic, Mindfrei adds a missing space after the end of a sentence when you paste; you can turn this off as well. This is also where you set whether copied cells become a table and pasted web addresses become links.
- **Spelling:** checking as you type, the dictionary and AutoCorrect.
- **Gantt:** what the timeline shows (year, calendar weeks with or without “W”, line at today’s date) and whether and how summary bars appear (shape, color, progress), plus baseline and overdue tasks.
- **Fonts:** interface font (ribbon, menus and dialogs) and default font for new maps, with samples. Also whether new maps start with your own design and new topics with your own format.
- **Save:** AutoSave and the crash recovery interval. Mindfrei backs up the settings themselves too: if their file is damaged, the next start uses the values from the last backup.
- **Language:** interface language (German, English, Spanish, Portuguese, French or as the system).
- **Quick Access Toolbar:** commands, position and labels of the toolbar.
- **Keyboard shortcuts:** your own shortcuts for every command, followed by all shortcuts by topic.
- **Updates:** when and how often Mindfrei checks for updates, check now, installed version.
- **Advanced:** the setting for MCP-capable AI assistants to copy. **Export settings** saves all settings with your own shortcuts, themes, colors, words and standard sheet templates to one file with the extension `.mfs`; **Import settings** applies them, also on another computer.
- **Developer:** **Developer mode** writes to a log file which button and which shortcut was pressed when, what it triggered, what it did not trigger and why, plus all error messages. Right-clicks, dragging and scrolling are recorded as well, and for typing the field but never the text. **Show log** opens the running log with filter and search; you can also set a marker there to find a spot again. Everything triggered by one click carries the same number (for example #12). Text from mind maps is included only if you turn it on, and the log stays on your computer until you send it yourself. Under **Log file**, **Browse …** lets you choose a different folder for it. Before an action, the log also notes the state (view, size of the map, selection, window), and at the top the version and build number. It also records how long the major steps take (layout, lines, drawing, opening, saving, export), background work such as AutoSave and the update check, and once a minute the speed, size of the mind map and memory use. **Send logs by email** packs all logs into a zip file and opens a ready-made email to info@pjlabs.dev in your email program; it is sent only when you click **Send** there. AI assistants read the log through MCP with `read_log`.

**All settings to default** sets everything back.

# Keyboard shortcuts {#tasten}

Here are all keyboard shortcuts. On the Mac `⌘` (Command) applies, on Windows and Linux Ctrl.

{{tastenkuerzel}}

## In dialog boxes

- `Tab` goes to the next field, the `space bar` switches a check box and opens a list, the arrow keys choose within a group.
- `Enter` confirms with the colored button, usually **OK**. If you are on another button, the key applies to that one. `Esc` cancels.
- `⌃Tab` and `⌃⇧Tab` switch the tab.

## Your own shortcuts

Under **Help › Keyboard shortcuts** (or in the settings under “Keyboard shortcuts”) you can give every command a shortcut of your own: choose the command, click **Record keys** and press the combination you want. Your own shortcuts take precedence over the built-in ones.

# Command line and automation {#kommandozeile}

Every action in Mindfrei is a named command, for example `node.addChild`, `edit.paste` or `file.export`. Ribbon, keyboard shortcuts, KeyTips and command search call the same commands as the command line.

## Macros

A macro records changes and repeats them on other topics, for example a certain formatting or a fixed set of subtopics.

1. Select a topic and choose **View › Macros › Record macro**.
2. Make the changes. The status bar shows how many steps have been recorded.
3. Click the indicator in the status bar, enter a name and save.

To play it back, select the topics and click the macro in the **Macros** menu. It runs for every selected topic, and a single undo takes everything back. If a step does not work on a topic, the map stays unchanged.

- Everything that changes the map is recorded: new topics, texts, formats and moved topics. Opening, saving and exporting are not.
- **View macros …** opens the list for running, renaming and deleting.
- On the command line: `mindfrei-cli run plan.mm macro.run '{"name":"Macro1","path":"1"}'`.

## mindfrei-cli

The `mindfrei-cli` program comes with every package: next to the program on Windows and Linux, in `/Applications/Mindfrei.app/Contents/MacOS/` on the Mac. The AppImage runs it with `cli` as the first word, for example `./mindfrei-linux-x86_64.AppImage cli commands`. Examples:

- `mindfrei-cli commands` lists all commands.
- `mindfrei-cli new plan.mm "Project" 1` creates a new map from template 1.
- `mindfrei-cli run plan.mm node.addChild '{"path":"1","text":"Analysis"}'` runs a command.
- `mindfrei-cli show plan.mm` prints the outline, `mindfrei-cli export plan.mm md plan.md` exports. With `--view gantt` it draws the Gantt chart.

Topics are addressed by `id`, `path` (`"2/0"` is the first subtopic of the third main branch) or `find` (exact text). Password-protected files take the password from the `MINDFREI_PASSWORD` environment variable.

## MCP server

`mindfrei-cli mcp plan.mm` starts an MCP server over standard input and output. AI assistants that support the Model Context Protocol can then read and edit maps.

The assistant sees all properties of the topics, the relationships and the design. If a command is not possible or changes nothing, the assistant is told why. The ready-made setup to copy is under **File › Settings › Advanced**. Newer features are open to it as well, such as the schedule, frame and title block, tables, spell check and macros. When it exports the Gantt chart, it can choose the time scale, critical path and summary bars itself. It can keep several mind maps open at once and switch between them.

Everything on the **Data** tab is open to the assistant too: filtering, rules, rolling up numbers, continuing series, merging duplicate topics, saving views and templates, document properties, entering and citing sources.

The assistant works on the saved file, not in the open window. If it or another program has changed the file while it is open here, Mindfrei asks when saving: **Save under another name** keeps both versions, **Overwrite** replaces the other one. Likewise, the assistant does not simply overwrite your changes.

# Tips and solutions {#tipps}

## Frequently asked questions

- **A button is gray or does nothing.** Click it: a notice names the reason. If none appears, turn notices on under **File › Settings › General**.
- **A topic cannot be edited or moved.** It is probably locked: choose **Review › Protect › Unlock topic**.
- **Dragging moves the topic instead of re-attaching it.** “Free position” is on. Hold `Alt` when you release, or turn off **Arrange › Free position**.
- **The map has disappeared.** `⌘⌥0` fits it back into the window. If **Focus** is on, another click on it shows everything again.
- **The ribbon is gone.** Double-click a tab or press `⌘F1`.
- **Text is hard to read with a dark interface.** Choose “Light paper” or “Like the interface” under **View › Dark Mode**.
- **Spell check finds no dictionary.** On a Mac, the system checks. On Windows and Linux, install a Hunspell dictionary for your language (for example through LibreOffice) and choose it in the settings.
- **macOS blocks the first start.** Choose “Open Anyway” under System Settings › Privacy & Security.
- **Windows warns about the installer.** It is not signed. Choose “More info” and then “Run anyway”.
- **You are not allowed to install programs on Windows.** Use the portable version (`mindfrei-windows-x86_64-portable.zip`): unzip it and start `mindfrei.exe`. Settings and recovery copies are kept in the `Data` folder next to the program and move with it, for example on a USB stick.
- **I cannot find a feature.** Press `Alt+Q` and type its name.

## Working safely

- Turn on **AutoSave** for important maps.
- **File › Info › Versions** gives you every earlier saved version.
- Content from Freeplane files that Mindfrei does not know (custom styles, unknown elements) is kept when saving.

## Updates

**Help › Check for updates** looks for a new version on GitHub and installs it. Mindfrei also checks by itself at every start and only speaks up when there is a new version. Right after a release, the package for your system may still be missing. Mindfrei then waits and offers the version as soon as the package is there.

Under **File › Settings › Updates** you choose when Mindfrei checks by itself:

- **When Mindfrei starts** (on), **When a window is closed**, **When Mindfrei quits**. When quitting, Mindfrei waits a few seconds at most for the answer; you can then install a new version right away.
- **How often:** every time, or at most once a day, a week or a month.
- **While you work:** every hour, every 4 hours or once a day, without restarting Mindfrei.

Before installing, Mindfrei compares the download with the published checksum. If it does not match, everything stays as it is. If you installed Mindfrei as a deb or rpm package on Linux, the window only announces the new version: download the package from the release page.
