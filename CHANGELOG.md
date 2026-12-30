# Changelog

All notable changes to Neurogram. The newest version comes first. Downloads for every version are on the [releases page](https://github.com/2ndSky95/neurogram/releases).

## [0.7.3](https://github.com/2ndSky95/neurogram/releases/tag/v0.7.3) – 2026-12-30

Learning with an AI works once after you did, not every minute, and the settings fit into small windows.

### Better
- Learning with an AI works in one go: once you have worked with your AI and it has been quiet for the chosen time, everything that waits is done, and then nothing until you work again. Starting the PC alone no longer starts it. Before, one step ran every minute.
- Overview cards use far fewer tokens: a card is written anew at most once in 24 hours, and only when something changed that it is made from.
- The core counts its headings too and no longer ends up slightly above its limit.
- The side bar of the settings no longer has to be scrolled in a window of the usual size, also with *Advanced* open: in a lower window its rows move closer together. *Live wallpaper* is gone from there, because it only opened the graph, which has its own button below. The wallpaper is set in the graph, with the gear at the bottom right.
- The settings are laid out for the smallest window too: more fits on the page, the rows under *AI tools* no longer run out of their card, and the fields under *Server* show their whole hint.

## [0.7.2](https://github.com/2ndSky95/neurogram/releases/tag/v0.7.2) – 2026-12-26

Updates have a place of their own at the top of *General*, and Neurogram looks for them at every opening.

### Better
- Updates have a bar of their own across the top of *General*, coloured by what is going on: up to date, new version, no connection. The buttons stay on the right, whether there is one or three.
- Neurogram looks for a new version every time the settings window opens, no longer once a day.

## [0.7.1](https://github.com/2ndSky95/neurogram/releases/tag/v0.7.1) – 2026-12-24

The options of the graph stay as you set them, the settings are sorted anew, and far more games are recognised.

**Not tried yet:** the live wallpaper after this fix on a real desktop, freeing the graphics memory with a real card and a real game, and the windows of this version on a Mac. If something is wrong there, please [open an issue](https://github.com/2ndSky95/neurogram/issues).

### New
- Models and games are now a [list in the repository](listen/README.md). Neurogram fetches the newest one once a day, together with the look for updates, so new models and games arrive without a new version. Without the internet it uses the list it came with.
- Many more games are recognised, also outside the folders of the shops (World of Warcraft, Minecraft, Roblox and thousands more). For that Neurogram fetches the list of games Discord knows straight from Discord, once a week. *Quick settings → Recognize more games* turns it off.

### Safer
- Search models are checked against a checksum after the download, like the learning models before. All models from Hugging Face are fetched at one fixed state, so a later change there reaches nobody unnoticed. A broken download goes on where it stopped.

### Better
- The settings window is laid out anew, for every width from a small window up to 4K. Options that belong together share one panel with a heading, neighbours are equally tall, and no row ends in a hole. *General* is sorted into start and window, updates and backup, and display; how many copies to keep now stands next to the backup.
- The overview fills its whole width: the numbers show their last 30 days, and on larger screens a card says how each part of Neurogram is doing. A click leads to its page.
- The side bar has a third group, *Settings*, below *Advanced* and always in sight. *General* moved there, next to the new page *Quick settings* with what is changed now and then: how hard Neurogram may work, the options for games, and quitting.
- The settings button of the graph sits at the bottom right, and the sign for settings is a real gear wheel everywhere. The old one looked like a sun.

### Fixed
- The options of the graph and the live wallpaper stay as they were set (Windows). If the Claude app had started Neurogram, for example after an installation, Windows kept them in a private place of that app, and the next normal start showed the old ones. Neurogram now always runs outside of it.

## [0.7.0](https://github.com/2ndSky95/neurogram/releases/tag/v0.7.0) – 2026-12-22

A calmer window, a quieter computer, a tutorial for the first start, learning with every AI, and a server that is set up with a double click.

**Not tried yet:** signing in and learning with a real Claude or Codex account, and the graphics memory with a real card and a real game. Both were only tried on test machines without them. If something is wrong there, please [open an issue](https://github.com/2ndSky95/neurogram/issues).

### New

**Windows from the command line**
- `neurogram -settings`, `neurogram -graph` and `neurogram -reader` open that window, with one or two dashes. If Neurogram is already running, only the window appears.

**For every AI, not only for Claude**
- *Learning* and the overview cards can use Codex as well as Claude. Neurogram offers the ones it finds on the computer, so whoever only has Codex sees Codex. A model on your computer or an address of your own work as before.
- Before one of them is switched on, a window says what happens, who gets the text and about how many tokens it takes, worked out from your own conversations. Afterwards every run is listed with the tokens that AI reports. Learning with AI stays off until you switch it on.
- When the quota of the AI is used up, nothing is lost: Neurogram remembers which chats are still to be learned from, says how many, and catches up once there is quota again. It never switches to a model on your computer by itself.
- Signing in is a window of its own that leads through three short steps, in the look of the AI it belongs to. The program of that AI does the sign-in in your browser; Neurogram never sees the password.
- Conversations with Codex are read like those with Claude Code. Existing installations switch it on under *Sources*, new ones find it in the tutorial.
- The tutorial connects every AI program found on the computer, not only Claude Code. Texts speak of your AI wherever it is not really about Claude.

**Graphics memory at a glance, and out of the way while you play** (Windows)
- The side bar shows on every page how much memory the graphics card has and how much of it Neurogram holds, with a button to free it at once. If an AI asked something in the last five minutes, Neurogram asks first: free it anyway, or let Neurogram do it once the AI is quiet.
- Games are found in a window and borderless too, by the folder they were installed to (Steam, Epic, GOG, Riot, Xbox, EA, Ubisoft, Rockstar) or by Windows' own list. Before, only a game in exclusive full screen counted; a borderless one waited ten minutes. The memory is freed once the AI has asked nothing for two minutes.
- A small note when a game starts while an AI tool is still open. Once per game, it leaves by itself and never takes the keyboard. While a game owns the screen it waits until you switch out. *General → Note while gaming* turns it off.

**The server is set up in one step**
- Windows and Windows Server: `Neurogram-Server-Setup.exe`, attached to every version from now on. Double-click it; the last page shows the address and the key to enter in the app. The server runs without anyone being signed in and starts with Windows.
- Linux and Mac (Apple chip): one line in the terminal does the same. Older Linux systems get the server in Docker by themselves.
- A small menu (`sudo neurogram-server`, on Windows in the start menu) adds colleagues and devices, shows who has access, and updates the server. Knowledge and access keys stay when updating and removing.

**The first start is a tutorial**
- Nine short steps in plain words, in all 27 languages: what Neurogram does, shown with an example to click through (the same question without and with Neurogram); what it may read; which search model suits this computer; what the AI gets; what runs in the background and what it takes; how to switch Neurogram off.
- *Your computer* shows how much memory the choice takes of what the computer has, and lets you choose whether the search model is always ready or only loaded when needed.
- After the setup a last page says what to try first, opens Reader and Graph, and shows how far the reading is.

**A learning model of your own, without tokens**
- *Learning* has a new choice, "On this computer": Neurogram fetches a language model once and runs it itself. No tokens, no account, no other program to set up, and the chats do not leave the computer. Two sizes of Qwen 3.5 (Apache 2.0) with 2.7 and 5.7 GB; the one that suits the computer is marked.
- It is in memory only while it learns. When a game starts it stops at once and goes on later with the same chat, the button that frees the memory stops it too, and the graphics memory gauge counts it.
- The model runs with llama.cpp, for graphics cards of every maker or on the processor. Both downloads are checked against fixed checksums, and a broken download continues where it stopped.
- Learning with AI stays off until you switch it on. The former choice "Own model" (Ollama, LM Studio or a provider) is now called "Custom address".

**Learning shows what it uses**
- Every run of learning and of the overview cards is logged with the tokens the AI reports for it (read, written, from the cache), the model, the time and the number of new entries. Runs that failed are logged too. *Learning* shows them one by one, with sums for today, the last 30 days and in total. A number that had to be estimated has "≈" in front. Runs before this version are not included.
- *Learning* and *Core* explain what each of them does and how they differ. *Core* shows how often it was handed over in the last 30 days and about how many tokens that was. "What you said" is now called "Remembered wishes and corrections".

**Designs to choose from**
- Under *General* there are five new designs next to the usual one: *Northern lights*, *Paper*, *Neon*, *Cherry blossom* and *Contrast*. They change colours, roundness and, for *Paper*, the lettering of the headings, in the settings, the reader and the graph. Each comes in dark and light and shows a small preview. Nothing changes until you pick one.

**A problem at the bottom left leads to its solution**
- When something is wrong (your AI not signed in, own language model, search model, server or background service not answering), the line at the bottom left says so. A click opens the right page, where a highlighted box explains it and offers the button that helps, such as *Sign in now*. The box goes away by itself once it works again.
- A used-up quota is shown in yellow, not red: it passes by itself.

### Changed

**Quit means quit**
- Closing the window asks: keep running, or quit completely? The answer can be kept (*General → When you close the window*). *Quit completely* is also under *General* and in the menu of the icon next to the clock.
- After quitting nothing runs in the background any more: service, search model, learning model and helpers end, also while they are loading or learning. Before, an open AI tool started the service again with the next question. Now it stays off until Neurogram is opened again, also after a restart of the computer. The AI works on without a memory and gets no errors.
- `ngr stop` does the same and closes the windows too.

**Uninstalling puts the computer back**
- All entries of Neurogram in the AI tools go (hooks, MCP servers, permissions, notes in `CLAUDE.md`, `AGENTS.md` and `GEMINI.md`), autostart, the downloaded models, caches and running programs. Other people's entries in the same files stay. On Windows for every account of the computer.
- Your notes and backups are never touched. The learned knowledge stays unless you choose to delete it; notes that exist only in the knowledge file are written to *Documents/Neurogram-Notizen* first.
- Linux: removing the package does the same for every user. Linux and Mac: *General → Advanced → Remove Neurogram* does it from the window; on a Mac use it before you drag the app to the Trash.
- An update changes none of this. The installer now suggests installing over the old version; before, its suggestion was to uninstall first, which disconnected the AI tools.

**A message to the AI no longer makes the computer loud**
- Before, every message made a second, large model (the reranker) read up to 20 passages (graphics card: 24) with all cores. That is about fifty times the work of the search itself. It now runs only when you ask for it. Measured on a processor with 4 cores: 3.1 s of processor time per message before, 0.24 s now (96,032 sections; with 156 notes alone 3.35 s and 0.05 s). The tool `recall` finds the exact answer as often as before (48 of 50 questions). Recalling by itself finds slightly less (40 instead of 42 of 50) and shows something for 2 of 20 unrelated messages instead of none.
- One new choice, *How hard may Neurogram work your computer?*, under *General* and in the setup: *Quiet* (default), *Brief* (also gives the memory back right after the search) and *Full* (reranker and all cores, as before). **Existing installations start with *Quiet* too**; choose *Full* to get the earlier behaviour back. Servers always work with full power. In the terminal: `ngr set power=quiet|brief|full`.
- *Quiet* and *Brief* read new notes and chats in slowly: one processor thread, a pause after every small portion, low priority, notes before chats and the newest first. With many chats the first run can take hours instead of minutes. What is done is searchable every few minutes, a note the AI writes meanwhile is found at once, and reading pauses while a game is running.
- A learning model on your own computer uses fewer cores and low priority, except with *Full*.
- The setup no longer downloads the reranker unless *Full* is chosen.
- The effect on a graphics card has not been measured yet, only on a processor.

**New installations free the memory while no AI tool is in use**
- The search model is loaded once a coding tool is open and leaves the memory 15 minutes after the last question when none is. Before, it stayed loaded all the time. Existing installations and servers keep their setting.
- *Make room for games* moved from *Search model* to *General*.

**The tools have English names**
- The MCP tools an assistant shows are now called `recall`, `read`, `remember`, `change`, `delete`, `facts`, `connections` and `reindex` (before: `erinnern`, `lesen`, `merken`, `aendern`, `loeschen`, `bauteil`, `verbindungen`, `neu_einlesen`). Their arguments and what they answer are English too. Calls with the earlier names and arguments still work.
- At the first start after the update Neurogram carries over once what you had allowed or forbidden for the earlier names: in Claude Code (your settings and the private `settings.local.json` of your projects), Codex, Gemini CLI, Cursor, Kiro and the other tools that keep such lists in a file. The earlier entries stay. Its own notes in `CLAUDE.md`, `AGENTS.md` and `GEMINI.md` name the new tools.
- Where an assistant keeps its permissions elsewhere (Claude Desktop, VS Code, "always allow" in Gemini CLI) or in a project's shared settings file, it asks once more.

**The commands have English names**
- `ngr connect`, `disconnect`, `index`, `search`, `set`, `model`, `catalog`, `access`, `claude on|off` and `stop` replace the German ones, with English switches and output. The roles of the server's access keys are shown as `read`, `write` and `manage`. The earlier commands, switches and roles still work, and every key that was handed out stays valid.
- The first access of a new server is called `admin` (before: `verwaltung`).

**The settings window shows less at once**
- The side bar has five pages (*Overview*, *Sources*, *Learned*, *AI tools*, *General*) instead of eleven. *Retrieval*, *Learning*, *Core*, *Search model*, *Server* and *Live wallpaper* are in the group "Advanced", folded until you open it.
- Every page starts with what most people need. The rest is in one fold, "Advanced", whose line names what is inside. Nothing was removed, and each fold remembers whether it is open.
- *Overview*: four tiles, the two charts and what was learned last. "Advanced" brings back every number.
- *Search model*: one suggestion per kind of computer and the model in use; the whole catalogue is in the fold.
- The switch "Expert values" is gone: these values are in the folds of *Retrieval* and *Learning*. Whoever had it switched on finds the folds open.

**Autostart is off for new installations**
- New installations no longer start with the computer by themselves. The switch is on the page *Your computer* of the setup and under *General*. Existing installations keep their setting. Without autostart the background service starts when Neurogram is opened or a connected AI tool first asks for it, so the first message after switching the computer on may come without memories.

**A click on the icon next to the clock opens the settings**
- Before, it opened the Reader. Choose settings, Reader or Graph in the setup (*Your computer*) or under *General*. On Linux a click opens the menu, as before.

**The setup asks less**
- The setup suggests three choices for the search instead of the whole catalogue, which is one click away. A computer too weak for BGE-M3 starts with a smaller model. The finer settings for the AI and for learning are only in the settings now, with the same defaults.
- If the setup fails (for example without internet), it says what to do and can be tried again or changed on the spot. Before, the window had to be reopened.

### Fixed

- Windows: installing a new version over a running Neurogram left the old service in place, without saying so, whenever it or an assistant's tool was in use. The files are now replaced while they run.
- Windows: when a message to the AI had to start the background service first, the AI could wait until its time limit for an answer that was long there.
- Some small spacings in the windows were ignored in the installed program.
- An update is only offered once the version has a file for your system. The files for the Mac can come a little later than the others.
- **"Service does not start" in the Claude desktop app on Windows, although it was running.** Windows keeps new files of everything the Claude app starts in a private copy. A service started from there left its address file in that copy, and after a restart the old copy hid the real one. The service now always starts outside the app, and an outdated copy is removed by itself. If the service runs but refuses the connection, the message says so.
- **The service stayed off after it was restarted twice within three minutes**, for example by changing two settings one after the other. The tools reported "service does not start" until the three minutes were over.
- **Learning reported "Claude Code is not signed in" although it was.** A service started from inside the Claude app inherited the app's own short-lived sign-in and used it for learning. It now uses only the sign-in of Claude Code on this computer.
- Learning with AI switched off and on again also read the conversations from the time in between, and reading everything in afresh made old conversations count as new. Both used tokens nobody expected. Now only conversations that went on after switching it on are read.
- The setup no longer starts over when its last button is pressed while the search model is still downloading.
- A notes folder chosen during the setup shows its number of notes in the overview.
- "Claude Code is not signed in" no longer appears for a used-up plan or a short network problem, and it goes away soon after signing in instead of after up to six hours (on a Mac: with *Try again*).
- An error of the search model or the server no longer stays on show after it is solved.
- On a Mac, Claude Code installed with Homebrew is found.
- Opening the settings window directly on *Search model* showed an empty page.
- Devin is a tool of its own under *AI tools*; before, its entry often went to an old Windsurf folder.
- Codex runs new hooks only after you approve them. Until then it gets the core with the tools, and both `ngr connect codex --hooks` and the page *AI tools* say that the approval is needed.
- Codex: `CODEX_HOME` is respected, and an existing entry `[mcp_servers."neurogram"]` is replaced instead of making the file unreadable.
- Gemini CLI called with `-p` gets memories again.
- `merken`, `aendern` and `loeschen` no longer report an error when the change was saved but the search model is missing.

## [0.6.6](https://github.com/2ndSky95/neurogram/releases/tag/v0.6.6) – 2026-12-21

### New

**What still needs you stands on top of the overview**
- *No backup yet*: a highlighted notice with the button "Choose folder". The folder is picked and the first copy written in one go. The notice also comes back when the folder cannot be reached, when it holds no copy yet, or when the last copy is more than three days old.
- *Your knowledge still lives in the notes folder*: a notice with the button "Switch to the database". Before, this switch was only found by those who looked for it on *Sources*.

### Changed

- Whoever starts with Neurogram alone, without a notes folder, works in the database from the start: the AI changes notes directly, and the switch is not offered at all.
- The sidebar button is easier to see: framed, centred above the icons in the slim sidebar, with an arrow that shows which way it folds, and a tooltip that says what it does.

## [0.6.5](https://github.com/2ndSky95/neurogram/releases/tag/v0.6.5) – 2026-12-21

### Changed

**More to go on from one search**
- The search tool now hands over 5 hits with text by default instead of 3 (preset "Standard"; a value set in the window stays).
- Further good hits no longer come as a bare title: each brings its first words (up to 180 characters) below its head line, so it is clear whether to fetch it with `lesen`.

### Fixed

- Sections that are mostly a list of links (like the generated "old chats" lists) no longer push the note they point to down the list. They match many questions but answer none, so they now come after real content.
- The automatic memories no longer run on messages the assistant's app sends by itself (a background task finished, another session reports, CI news). Those repeated hits that had just been shown and cost tokens for nothing.

## [0.6.4](https://github.com/2ndSky95/neurogram/releases/tag/v0.6.4) – 2026-12-20

### Fixed

**Nothing is squeezed or cut off in a small window any more**
- *Sources*: the two tiles "Notes folder" and "Database" stand below each other in a narrow window instead of pressing their text into a few words per line.
- *AI tools*: in the box "Any tool with MCP" the snippet moves below the text; before, the text could shrink to a column of single words.
- *Learned*: in a narrow window each entry takes two lines (title and source on top; tags, core choice, day and button below) instead of six squeezed columns; the last button no longer reaches past the edge.
- *Overview*: the number tiles keep equal widths in every language; in Greek, Spanish and Russian the last tile was pushed out of the window.
- *Learning* and every other page head: the controls on the right move below the description before they squeeze it.
- *Search model*: a long filter bar breaks into a second line.
- First setup: the source rows and the overview table stay readable at the smallest window size.
- *General*: the button "Start" beside the background service only shows while the service is off. The row "Backup" puts its buttons below the text in a two-column layout.
- Every page with option cards (*General*, *Search model*, *Find*, *Learning*, *Core*, *AI tools*, first setup): the cards flow in columns and each is only as tall as its content. Before, a card in a grid row was stretched to its tallest neighbour and stood there half empty, like "Version" next to "Backup".
- *Reader*: the note keeps a readable column of at least 400 px. In a narrow window the file tree gives way first, and the right panel opens over the note instead of squeezing it to a few words per line; a click on the note or Esc closes it again.
- Welcome page of the first setup: the three stations (your knowledge, Neurogram, your AI tools) lie in rows in a small window, so a long word never breaks into pieces, and the language choice no longer covers the heading.

### For developers

- `app/ui/anzeige-pruefen.js` is a layout check for the preview. `await anzeigeMatrix()` walks the settings, the first-setup assistant and the reader in all 27 languages and eight window sizes, each row in its fullest state (`?voll`), and lists every text that is squeezed, broken into one word per line, cut off or outside its page, and every card left half empty by a taller neighbour.

## [0.6.3](https://github.com/2ndSky95/neurogram/releases/tag/v0.6.3) – 2026-12-20

### New

**The connection to Claude Code repairs itself**
- While *Connect with Claude Code* is switched on, the service looks every two minutes whether its hooks and tools are still entered in Claude Code's settings, and puts them back if they got lost. A running Claude app can write an older copy of its settings over them; before, Neurogram then stayed silent in Claude Code until you connected it again by hand.
- Each repair is noted in the log. Other settings in the file are left alone, and a settings file that cannot be read is not written over.
- Disconnecting (`ngr trennen claude`, `ngr claude aus` or the switch in the window) also turns the repair off; `ngr verbinden claude` turns it on.

## [0.6.2](https://github.com/2ndSky95/neurogram/releases/tag/v0.6.2) – 2026-12-20

### Fixed

- Settings rows with several buttons (for example *New version* once an update is found, or *Backup*) squeezed their text into a narrow column in a small window. The buttons now move below the text.

## [0.6.1](https://github.com/2ndSky95/neurogram/releases/tag/v0.6.1) – 2026-12-20

Neurogram 0.6.1 backs up the knowledge file by itself and keeps long standing rules in the core.

### New

**Backup**
- Under *General* you choose a folder. Once a day Neurogram writes a complete, checked copy of the knowledge file into it (`neurogram-YYYY-MM-DD.ng`) while the service keeps running, and keeps the newest 1, 2, 3 or 7 copies. *Back up now* writes one at once.
- Put the folder where your own backup picks it up. Parts of the file that did not change stay the same from day to day, so a backup program that stores only differences adds little.
- Before switching to database mode, the window reminds you to set up the backup.

**Read a note by its name**
- The tool `lesen` now also takes the path or file name of a note (`Start.md`, `Rules/Workflow.md`) instead of a hit number. Rules that point to a note ("the workflow is in …") work in database mode without a search first.

### Changed

**Import rules**
- A line that says it always holds ("always", "never", "every …", in all 27 languages) is suggested for the core even when it is long or names a path. Before, such a rule became a note because of its length and reached the assistant only when the topic came up.
- The core is filled in order of certainty: rules that say "always" first, then prohibitions, then short general lines. Addresses, tables and code still become notes.

## [0.6.0](https://github.com/2ndSky95/neurogram/releases/tag/v0.6.0) – 2026-12-20

Neurogram 0.6.0 imports your rule files for every AI tool without losing a line, and updates itself from GitHub.

### New

**Import rules**
- One window for `CLAUDE.md`, `AGENTS.md` and `GEMINI.md`, under *Core* and *AI tools*.
- The files are read completely: lists with sub-items, numbered lists, paragraphs, tables and code blocks. Before, only top-level list items were recognised and the rest stayed in the `.old` file.
- Every piece gets a suggestion without any AI: short, general rules go into the core, everything specific (addresses, paths, tables, code) becomes a note that shows up when the topic comes up. Each line can be switched to *Core*, *Note* or *Skip*; a counter shows what the core will cost per session.
- Rules that appear in several files are merged, and rules that are already in the core are marked.
- Each file is replaced by a short instruction; the original stays next to it as `.old`. *Restore* brings it back. A missing file is never created, and the file of a tool that is not connected to Neurogram stays as it is (its rules are imported all the same).

**The core for every tool**
- Tools without a session hook now receive the core with the greeting of the MCP server, so the standing rules also reach tools that cannot run hooks. Whether a tool passes that greeting on to its model is up to the tool.

**Updates from GitHub**
- Neurogram asks GitHub once a day for a new version and shows it under *General* and in the tray tooltip.
- Windows: one click downloads the installer, checks it against the SHA-256 checksum of the release, installs it and starts Neurogram again. Linux and macOS: a link to the release page.
- The check can be switched off. It sends only the program's name and version.

### Changed

- Switching the knowledge to the database no longer touches `CLAUDE.md` itself; it offers the new import window afterwards. A `CLAUDE.md` written by Neurogram follows the place where the knowledge lives.
- Answer times of the search models and "from 60 %" on the retrieval page are now translated and use the number format of the language.

## [0.5.0](https://github.com/2ndSky95/neurogram/releases/tag/v0.5.0) – 2026-12-20

Neurogram 0.5.0 speaks 27 languages, gets a light mode, frees RAM and video memory for games and shows the memory in new shapes.

### New

**27 languages**
- Deutsch, English, Français, Español, Italiano, Português (Brasil), Nederlands, Polski, Čeština, Svenska, Dansk, Norsk bokmål, Suomi, Türkçe, Русский, Українська, Ελληνικά, Magyar, Română, 日本語, 한국어, 简体中文, 繁體中文, Bahasa Indonesia, Tiếng Việt, हिन्दी, العربية.
- The windows, the tray menu and the window titles follow the system language, English otherwise. Switch under *General*; open windows follow at once. Arabic runs right to left.
- What the AI receives stays in the language of your notes.

**Light mode**
- Dark, light or follow the system, for every window.

**Free memory and wake up smarter**
- *Make room for games:* While a game or a full-screen program is running and the AI is not asking anything, Neurogram frees RAM and video memory and is ready again by itself afterwards. Further programs can be added by name.
- The search model loads at start, together with the coding tool (Claude Code, Codex, Cursor and others) or with the first question, as you choose, and stays awake while a coding tool is open if you want.
- *Free now* in the settings and *Free memory* in the tray menu.

**Graph and live wallpaper**
- Shapes: Auto, Cloud, Circle, Wide, Brain. Plus sliders for forces (towards the centre, repulsion, cohesion, link length), brightness, line width, names and arrows.
- Colours: by area, the system accent colour, its complement, a colour of your own, silver.
- The wallpaper takes everything from the window or gets values of its own.
- Choose whether the network gets brighter, dimmer or stays the same while nobody is at the PC.

**Windows**
- Side bar with collapsible groups; in narrow windows only the icons remain.
- The overview fits the window without scrolling.
- A small network at the bottom left shows the state of service, search model, reranker and learning.
- Reader: folders, links and surroundings are subtly tinted, matching light and dark.

### Fixed
- The live wallpaper grew brighter and brighter after long use.
- The overview stayed empty when it was opened while the service was still starting.
- "Background service: off" was shown although it was running.

### Notes
- The translations are machine-made and have not been checked by native speakers. Corrections are welcome: one file per language under `werkzeug/sprachen/`.
- The installer is still German only.
- Coding tools that run as `node` (Gemini CLI, for example) are not recognised by their program name when waking up.
- The packages for Linux and macOS are built automatically and have seen little testing on real machines. The live wallpaper remains Windows only.

## [0.4.0](https://github.com/2ndSky95/neurogram/releases/tag/v0.4.0) – 2026-12-20

Neurogram 0.4.0 turns the memory for Claude Code into a memory for all common AI coding tools, brings the app to Linux and macOS and lets the memory grow by itself.

### New

**For all AI tools**
- New page *AI tools*: besides Claude Code it connects OpenAI Codex, Gemini CLI, Google Antigravity, Cursor, Grok Build, GitHub Copilot, VS Code, Windsurf / Devin, OpenCode, Kiro, Qwen Code and Claude Desktop with one switch. Any other tool with MCP gets an entry to copy.
- Automatic recall in Codex and Gemini CLI as well (through their hooks). On the command line: `ngr verbinden`, `ngr trennen`.
- In other tools' settings files Neurogram changes only its own entry, keeps the file's permissions and links, and leaves a file untouched that it cannot read safely.

**Linux and macOS**
- The app with its windows is now available as `.deb` and `.rpm` (x86_64, ARM64) and as a `.dmg` for macOS on Apple Silicon; the service additionally for macOS. The live wallpaper remains Windows only.

**Server instead of team server**
- A server can now be just for you: *My devices* keeps one memory for PC, laptop and server. What the AI remembers lands there; you upload the notes of a device with one click. *Team* stays as before.

**The memory fills itself**
- Neurogram takes over wishes and corrections from your conversations ("from now on …", "how many more times …") word for word, without AI, without an account and at no cost.
- The core assembles itself: your lines, what you said, a map of the memory and the latest changes. Every part can be switched off, with a preview and a token count.
- *Learned* shows for every entry whether it was taken literally from the source or inferred by an AI, and whether it belongs in the core.

**Search and recall**
- Better ranking: if a note as a whole fits the question, that counts too. Linked neighbours join as candidates.
- Differently worded questions no longer come up empty: if a passage fits by meaning but the search is not certain, Neurogram names it as "possibly matching": the best one with a short text when nothing certain is there, further ones as a title line (adjustable down to "not at all").
- Automatic recall now also works without a reranker and with keyword search only. Before, nothing arrived there.
- Four levels (Economical, Balanced, Thorough, Maximum) instead of many sliders, plus expert values. The test question shows how many tokens the AI gets and how many the whole notes would have cost.
- Measured with 103 test questions on a real memory of 97,000 sections: the right note arrives automatically for 96 instead of 79 questions (for 91 with text), at about 240 tokens per question. The whole notes would have cost about 4,700 tokens on average.
- Weaker hits appear as a title line, known values (address, number) as one line at the very top, and long notes can be read as an outline.

**Windows**
- Overview with history per day or per month: requests, delivered and saved tokens, newly learned entries.
- Reader rebuilt as a window of its own with its own icon: folder tree, tabs, quick switcher, backlinks, draggable side bars, graph view.
- Search models are sorted by quality, and the active one is marked.
- Graph window: a title bar that appears on hover and a close button next to the settings.

### Fixed
- When the graphics card loses the loaded models (driver update, sleep), the service reloads them itself. Before, every search failed afterwards until it was restarted.
- Learning with Claude: error messages now arrive, and after a failure the helper pauses instead of restarting every minute.
- An unreadable `settings.json` of Claude Code is no longer overwritten.
- The graph in the reader stayed black. It now shows the same network as the graph window.
- On the *Learned* page the title column was squeezed.
- If the same note exists on the device and on your own server, a search returns it only once.

### Notes
- The connection is proven with Claude Code. The other tools are connected according to their documentation and have not yet been tested on real installations.
- The packages for Linux and macOS are built automatically; on Linux the build checks that the app starts. They have seen little testing on real machines. The macOS package is not notarized by Apple (on first start: right-click → Open).

## [0.3.0](https://github.com/2ndSky95/neurogram/releases/tag/v0.3.0) – 2026-12-19

### New

- **More search models:** a catalogue with models from BAAI, Snowflake, Google, IBM, Microsoft and MinishLab, from weak machines (Raspberry Pi 5) up to a PC with a graphics card. Every row shows vendor, strength, size, language, license and whether the model fits your machine. Nothing is downloaded until you choose it.
- **Providers as search model:** any OpenAI-compatible interface, with templates for Ollama, LM Studio, NVIDIA, Mistral, OpenAI, Google, Jina and Voyage. That way very large models run too.
- **"Retrieval" page:** a test question and sliders for meaning versus wording, thoroughness, passages per note and preferring new content. Expert values can be shown and hidden.
- **Reader:** search with filters, further hits, outline, sorting, font size.
- **Database instead of Markdown:** if you want, the knowledge file becomes the original. Claude then changes notes directly (`aendern`, `loeschen`). Exporting as Markdown and switching back work at any time, and a window explains every step.
- **Team server:** shared knowledge for several people with access keys and three roles. Runs as a binary (Linux x86_64 and ARM64, Windows) or with Docker. The app queries it with every search.
- **Learning and overview cards:** strictness, amount, language, working hours and your own hints are adjustable.

### Notes
- The Linux files need glibc 2.39 or newer (Ubuntu 24.04, Debian 13). For everything else there is Docker.
- An update from 0.2 keeps the knowledge file and the settings. Nothing has to be indexed again.

## [0.2.0](https://github.com/2ndSky95/neurogram/releases/tag/v0.2.0) – 2026-12-17

### New

- Three windows, each with its own entry in the start menu: **Neurogram Settings** (with an assistant on first start), **Neurogram Reader** (read only, like Obsidian) and **Neurogram Graph** (growth and use as a network).
- Free choice of search model: BGE-M3, Potion Multilingual, no model, or a model of your own from a folder. Download and remove directly in the app.
- Core: the most important knowledge comes along automatically at the start of every chat.
- What is used often rises in rank.
- Learning from chats and overview cards, with Claude or a local model (Ollama, LM Studio). Runs only while Claude is idle, not at night. Off by default; every change can be undone.

Measured with 20 real questions: BGE-M3 20/20 in about 0.85 s, without a search model 11/20 in 0.1 s.

## [0.1.0](https://github.com/2ndSky95/neurogram/releases/tag/v0.1.0) – 2026-12-16

First version, built quickly, to be improved.

Installer for Windows (x64). Neurogram downloads the search models (about 2.3 GB) itself during setup.
