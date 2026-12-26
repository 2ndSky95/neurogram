<p align="center">
  <img src="app/icons/quelle/icon-1024.png" width="96" alt="Neurogram">
</p>

<h1 align="center">Neurogram</h1>

<p align="center">
  <b>Long-term memory for AI coding tools.</b><br>
  Finds the matching passages in your notes and past conversations and hands the AI only those.
</p>

<p align="center">
  <a href="https://github.com/2ndSky95/neurogram/releases/latest"><img src="https://img.shields.io/github/v/release/2ndSky95/neurogram?label=version&color=6f42c1" alt="Latest version"></a>
  <a href="https://github.com/2ndSky95/neurogram/actions/workflows/bau.yml"><img src="https://github.com/2ndSky95/neurogram/actions/workflows/bau.yml/badge.svg" alt="Build"></a>
  <img src="https://img.shields.io/badge/app-Windows%20%7C%20Linux%20%7C%20macOS-0078d4" alt="Windows, Linux, macOS">
  <img src="https://img.shields.io/badge/server-Windows%20%7C%20Linux%20%7C%20macOS%20%7C%20Docker-e95420" alt="Server: Windows, Linux, macOS, Docker">
  <img src="https://img.shields.io/badge/languages-27-1f9d8a" alt="27 languages">
  <img src="https://img.shields.io/badge/license-MIT-2ea44f" alt="MIT license">
</p>

<p align="center">
  <b>English</b> · <a href="README.de.md">Deutsch</a>
</p>

<p align="center">
  <a href="#download"><b>Download</b></a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#features">Features</a> ·
  <a href="#search-models">Search models</a> ·
  <a href="#ai-tools">AI tools</a> ·
  <a href="#server">Server</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#privacy">Privacy</a>
</p>

<p align="center">
  <img src="docs/bilder/en/overview.png" width="900" alt="Neurogram: overview with the history of the last 30 days">
</p>

<table>
  <tr>
    <td align="center" width="25%"><b>350–750 tokens</b><br><sub>per search instead of 7,000–45,000 for reading whole notes</sub></td>
    <td align="center" width="25%"><b>Under 1 second</b><br><sub>until the matching passages reach the AI</sub></td>
    <td align="center" width="25%"><b>One memory for all</b><br><sub>Claude Code, Codex, Gemini CLI, Cursor and any tool that speaks MCP</sub></td>
    <td align="center" width="25%"><b>Local</b><br><sub>Without a server or an online model, nothing leaves your machine</sub></td>
  </tr>
</table>

<sub>The figures and how they were measured are under <a href="#performance">Performance</a>.</sub>

## Overview

Neurogram gives AI tools the knowledge that already exists: Markdown notes (an Obsidian vault, for example), earlier conversations and claude.ai exports. For every message it adds the matching sections instead of letting the AI read whole files. That saves tokens and time and makes old conversations findable again. All connected tools share the same memory.

| Part | Runs on | Purpose |
|---|---|---|
| **Neurogram** (app) | Windows 10 and 11, Linux, macOS (Apple Silicon) | Your own memory, settings, reader, graph, connection to the AI tools |
| **Server** (optional) | Linux, macOS, Docker, Raspberry Pi 5, Windows | One memory on the network: for your own devices or as shared knowledge for a team |

> [!NOTE]
> The interface is available in 27 languages. The names of tools and commands are English in every language. Up to version 0.6.6 they were German (`ngr verbinden`, `ngr zugang neu`, …); those still work.

## A look inside

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/bilder/en/reader.png" alt="Reader"><br><b>Reader</b><br><sub>All your knowledge to read: folder tree, tabs, search, links and the surroundings of every note as a small graph.</sub></td>
    <td width="50%" valign="top"><img src="docs/bilder/en/graph.png" alt="Graph"><br><b>Graph</b><br><sub>The memory as a network, in a window or as a live wallpaper. Shape, forces and colours are adjustable.</sub></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/bilder/en/retrieval.png" alt="Retrieval"><br><b>Retrieval</b><br><sub>Four levels from Economical to Maximum, each with its token ceiling. Everything finer is under "Advanced".</sub></td>
    <td valign="top"><img src="docs/bilder/en/search-model.png" alt="Search models"><br><b>Search models</b><br><sub>A catalogue for weak and strong machines. Neurogram shows what fits your device.</sub></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/bilder/en/ai-tools.png" alt="AI tools"><br><b>AI tools</b><br><sub>Connect the tools it finds with one switch. They all share the same knowledge.</sub></td>
    <td valign="top"><img src="docs/bilder/en/light.png" alt="Light mode"><br><b>Light or dark</b><br><sub>Dark mode, light mode or follow the system, in every window.</sub></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/bilder/japanisch.png" alt="Neurogram in Japanese"><br><b>27 languages</b><br><sub>The windows follow the system language, here Japanese.</sub></td>
    <td valign="top"><img src="docs/bilder/arabisch.png" alt="Neurogram in Arabic"><br><b>Right to left</b><br><sub>Arabic mirrors the whole interface.</sub></td>
  </tr>
</table>

<sub>All screenshots show sample data. The sample notes are German.</sub>

## Download

| System | Package |
|---|---|
| **Windows 10 and 11** | [Installer (.exe)](https://github.com/2ndSky95/neurogram/releases/latest) |
| **Linux x86_64** | [.deb](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-linux-x86_64.deb) · [.rpm](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-linux-x86_64.rpm) |
| **Linux ARM64** | [.deb](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-linux-aarch64.deb) · [.rpm](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-linux-aarch64.rpm) |
| **macOS (Apple Silicon)** | [.dmg](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-macos-arm64.dmg) |
| **Server** (one memory for several devices or a team) | Windows: [setup (.exe)](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-Server-Setup.exe) · Linux and Mac: [one line](#setting-up-the-server) · [Docker](#with-docker) |

Requirements, file locations and uninstalling are under [Installation](#installation). What changed is in the [changelog](CHANGELOG.md).

## Quick start

The easiest way is to let your AI set everything up. Open the matching prompt, copy it and paste it into Claude Code, Codex, Gemini CLI or another AI tool that may run commands on your computer.

<details>
<summary><b>Install the app on a Windows PC</b></summary>

```text
Install Neurogram, a long-term memory for AI tools, on this Windows PC.

1. Download the file Neurogram-Installer-<version>.exe from
   https://github.com/2ndSky95/neurogram/releases/latest into my Downloads folder.
2. Start the installer and wait until I have confirmed the Windows prompt.
3. Tell me what to choose in the setup assistant (notes folder, search model, AI programs).
   Recommend a search model that fits my graphics card and my RAM.
4. Check with "C:\Program Files\Neurogram\ngr.exe" status whether the service is running,
   and whether neurogram is listed among your own MCP servers after a restart.
5. Do not change my notes or my rule files (CLAUDE.md, AGENTS.md, GEMINI.md).
```

</details>

<details>
<summary><b>Set up the server on a Linux machine or a Mac</b></summary>

```text
Set up the Neurogram server on this machine (one memory for my devices or my team).

1. Read https://github.com/2ndSky95/neurogram/blob/main/server/installieren.sh and tell me briefly what it does.
2. Then give me this line so that I run it in the terminal myself
   (it asks for my password and shows the address and the key at the end):
   curl -fsSL https://raw.githubusercontent.com/2ndSky95/neurogram/main/server/installieren.sh | sudo bash
3. Afterwards check with "curl http://127.0.0.1:47800/gesund" whether the server is running.
4. Explain how I create a separate key for every device and every colleague
   with "sudo neurogram-server".
5. Point out that without https the server should only be reachable inside my own network.
```

</details>

## Features

**Search and recall**

- **Automatic recall:** A hook adds the matching passages to every message (75–190 tokens in the [measurement](#performance)). Weaker hits appear only as a title line, and nothing comes twice in one session.
- **Differently worded questions too:** If a passage fits by meaning but the search is not certain, Neurogram names it as "possibly matching": the best one with a short text when nothing else is certain, further ones as a title line. That costs only a few tokens.
- **Four levels instead of many sliders:** Economical, Balanced, Thorough, Maximum. Every level shows the most it can cost in tokens. If you want, set every value yourself under "Advanced".
- **Try it with a balance sheet:** A test question shows what the AI would get, how many tokens that is and what the whole notes would have cost.
- **Hybrid search:** Semantic search, keyword search (SQLite FTS5), index cards of whole notes, linked neighbours and reranking combined.
- **Keeps running:** If the graphics card loses the models (driver update, sleep), the service reloads them itself, on the processor if necessary.
- **Known values first:** If the message asks for the address, number or version of a known thing, the value is the first line.
- **Selectable search models:** A catalogue with models from several vendors for weak and strong machines, plus any OpenAI-compatible interface (Ollama, LM Studio, NVIDIA, Mistral, OpenAI and others). See [Search models](#search-models).
- **MCP tools:** `recall` (search), `read` (a hit or a whole note by its name, also just the outline of a long note), `remember`, `change`, `delete`, `facts` (what is known about a device or a value), `connections`, `reindex`. Up to 0.6.6 they had German names (`erinnern`, `lesen`, `merken`, `aendern`, `loeschen`, `bauteil`, `verbindungen`, `neu_einlesen`); calls with those still work.

**Knowledge**

- **One file:** All knowledge lives in one `.ng` file. A double-click opens it in the reader.
- **Use what you have:** Markdown folders with `[[wikilinks]]`, conversations from Claude Code and Codex, and claude.ai exports are indexed. New and changed files are there within a minute.
- **Database instead of Markdown:** If you want, the knowledge file becomes the original, and the AI writes straight into it. See [below](#knowledge-in-the-database-instead-of-markdown).
- **Learns by itself, without AI:** When you say in a conversation how something should be from now on, or correct the AI, Neurogram takes over your sentence word for word. That costs no tokens and needs no account.
- **A core that fills itself:** At the start of every session the AI gets what matters most: your fixed lines, your wishes and corrections, a map of the memory and what changed recently. Every part can be switched off, and the space is limited.
- **Learning with AI (optional):** A writer (Claude, Codex, or a model on your own computer) collects facts from conversations and condenses areas into overview cards. Strictness, amount, language, working hours and your own hints are adjustable. Off by default. Neurogram fetches the model on your computer (Qwen 3.5 with 4 or 9 billion parameters, 2.7 or 5.7 GB, Apache 2.0) and runs it itself with [llama.cpp](https://github.com/ggml-org/llama.cpp), only while it learns; it needs no tokens. With Claude or Codex it uses your quota there: before you switch it on it says about how much, afterwards every run is listed with its tokens.
- **History:** The overview shows per day or per month how often the memory was searched, how many tokens were delivered and saved compared with whole notes, and what was added.
- **Protection of sensitive data:** Passwords, keys and tokens are removed while indexing.
- **Everything can be undone:** Whatever the AI or Neurogram added, changed or deleted is listed under "Learned" and can be taken back.
- **One set of rules for every tool:** Your rule files are imported once, sorted into core and notes without any AI, and reach every connected tool. Tools with a session hook get the core through the hook, all others with the greeting of the MCP server (as far as the tool passes that greeting on to its model).

**Server**

- **My devices:** One memory for PC, laptop and server. What the AI remembers lands on your own server; the notes of a device can be uploaded with one click.
- **Team:** Shared knowledge for several people. Everyone keeps their own memory and queries the shared one as well. See [Server](#server).

**Windows**

| Window | Description |
|---|---|
| **Settings** | Setup assistant and all options. What everyone needs is up front; the rest is under "Advanced". |
| **Reader** | A window of its own with its own icon: folder tree, tabs, quick switcher, search with filters, outline, backlinks, neighbourhood as a graph, graph view. Side bars can be dragged and hidden. |
| **Graph** | The memory as a network. Reading, adding and deleting become visible. Shapes (Cloud, Circle, Wide, Brain), forces and colours are adjustable. |
| **Live wallpaper** | Windows only: the graph as a desktop background, also transparent and across several monitors. Shows no names. |

**Open a window from the command line**

```text
neurogram -settings    Settings
neurogram -graph       Graph
neurogram -reader      Reader
```

Two dashes work too. If Neurogram is already running, only the window appears; no second program starts. On Windows the command works in a terminal and in "Run" (Windows key + R) once Neurogram has been opened; reopen a terminal that was already open. On Linux it works right away. On a Mac: `/Applications/Neurogram.app/Contents/MacOS/neurogram -graph`.

- **27 languages:** The windows follow the system language, English otherwise, and can be switched. The translations are machine-made; corrections are welcome (`werkzeug/sprachen/`).
- **Light or dark:** Dark mode, light mode or follow the system.
- **Designs:** Neurogram, Northern lights, Paper, Neon, Cherry blossom and Contrast, each in dark and light.
- **Backup:** choose a folder under *General* and Neurogram writes a complete, checked copy of the knowledge file into it once a day, while it keeps running. The newest 1 to 7 copies are kept. Put the folder where your own backup picks it up.
- **Updates:** Every time you open the settings window, Neurogram asks GitHub for a new version and shows it at the top of *General*. On Windows one click downloads the installer, checks it against the checksum of the release and installs it. The newest [list of models and games](listen/README.md) comes along. Can be switched off.
- **Makes room:** Neurogram shows how much graphics memory it holds and frees it at a click. While a game (in a window too) or a full-screen program runs and the AI asks nothing, it makes room by itself. If an AI tool is still open when a game starts, a short note says so (can be turned off). The display, finding games and the note are for Windows. The search model loads at startup, with the coding tool or with the first question, as you choose.

## Search models

The search model turns text into numbers, so the search finds by meaning and not only by words. Neurogram downloads a model only when you choose it and shows for each one whether it fits your machine. Every model in the list is [downloaded and checked automatically](https://github.com/2ndSky95/neurogram/actions/workflows/modelle.yml).

| Model | Vendor | Size | Download | For | License |
|---|---|---|---|---|---|
| Arctic Embed L 2.0 (highest retrieval quality) | Snowflake | 568 M | 1.2 GB | graphics card with 4 GB or more | Apache 2.0 |
| **BGE-M3** (recommended) | BAAI | 568 M | 1.1 GB | graphics card with 4 GB or more, or a good processor | MIT |
| EmbeddingGemma 300M | Google | 308 M | 1.3 GB | graphics card or processor | Gemma |
| Arctic Embed M 2.0 | Snowflake | 305 M | 0.6 GB | graphics card or processor | Apache 2.0 |
| Granite Embedding 278M | IBM | 278 M | 1.1 GB | graphics card or processor | Apache 2.0 |
| Multilingual E5 Small | Microsoft | 118 M | 135–255 MB | weak machines, Raspberry Pi 5 | MIT |
| Granite Embedding 107M | IBM | 107 M | 440 MB | weak machines | Apache 2.0 |
| Potion (three sizes) | MinishLab | word table | 31–530 MB | any machine, very fast | MIT |
| No model | – | – | – | keyword search only | – |

Two models are available for reranking the best hits: **BGE Reranker v2 M3** (BAAI) and **GTE Reranker Base** (Alibaba). Reranking is by far the hardest work of a search, so it only runs with full power (see below).

**What fits which machine?**

| Machine | Recommendation |
|---|---|
| Raspberry Pi 5 with 4 GB | Potion Multilingual or Multilingual E5 Small |
| Raspberry Pi 5 with 8 GB | Multilingual E5 Small |
| PC without a graphics card | Multilingual E5 Small or Arctic Embed M 2.0 |
| Gaming PC with 8–12 GB of video memory | BGE-M3; with full power also the reranker (together about 2.2 GB, the rest stays free for other AI) |

**How hard may Neurogram work your computer?** One choice under *Quick settings* and in the setup:

| Step | What it does |
|---|---|
| Quiet (default) | One small calculation per question. New notes and chats are read in slowly, with pauses. |
| Brief | Searches as sparingly, and gives the memory back 20 seconds after the last question. The next question loads the model again, which takes a few seconds and costs more than the search itself. |
| Full | The reranker checks the best hits again, and new things are read in as fast as possible. The computer can get loud with every question. |

**Larger models and providers**

Even larger models (Qwen3 Embedding 0.6B to 8B, NVIDIA NV-Embed, E5-Mistral) do not run inside Neurogram itself but through an interface. Under *Search model → Advanced* you can enter any OpenAI-compatible address:

| Provider | Where | Note |
|---|---|---|
| Ollama, LM Studio | your own machine | Nothing leaves the PC. Suited to large models on a gaming PC. |
| NVIDIA (NIM) | cloud | Some models are released for non-commercial use only. Check the license of each model. |
| Mistral | cloud | `mistral-embed`, `codestral-embed` |
| OpenAI, Google, Jina, Voyage | cloud | |

With a cloud provider, all sections go there once to be converted, and after that every question. Neurogram says so before switching and asks first.

## AI tools

Under *Settings → AI tools* Neurogram shows which tools it finds on the machine and connects them with a switch. On Linux and macOS the same is done with `ngr connect`. In the tools' files Neurogram changes only its own entry and removes it again when you disconnect.

| Tool | Tools (MCP) | Automatic recall | Entry in |
|---|---|---|---|
| Claude Code | yes | yes | `~/.claude/settings.json`, `claude mcp` |
| OpenAI Codex | yes | yes (hooks) | `~/.codex/config.toml`, `~/.codex/hooks.json` |
| Gemini CLI | yes | yes (hooks) | `~/.gemini/settings.json` |
| Google Antigravity | yes | – | `~/.gemini/config/mcp_config.json` |
| Cursor (also Grok Build in the editor) | yes | – | `~/.cursor/mcp.json` |
| Grok Build (terminal) | yes | – | `~/.grok/config.toml` |
| GitHub Copilot (command line and agents in VS Code) | yes | – | `~/.copilot/mcp-config.json` |
| OpenCode | yes | – | `~/.config/opencode/opencode.json` (new and older format) |
| VS Code (own file), Windsurf, Devin, Kiro, Qwen Code, Claude Desktop | yes | – | the respective MCP file |
| Any other tool with MCP | yes | – | entry to copy in the app, or with `ngr connect` |

Without automatic recall the AI looks things up itself (`recall`). For Codex and Gemini CLI, Neurogram can add a short, marked hint to `AGENTS.md` or `GEMINI.md`.

The connection is tested with Claude Code. The other tools are connected according to their documentation (as of December 2026) and have not yet been tried on real installations; feedback is welcome.

## Installation

**Requirements**

| | Minimum | Recommended |
|---|---|---|
| Operating system | Windows 10 (64-bit), Linux with glibc 2.39 (Ubuntu 24.04, Debian 13), macOS 11 on Apple Silicon | Windows 11 |
| RAM | 4 GB (small model) | 16 GB |
| Graphics card | not needed | Windows: DirectML-capable (NVIDIA, AMD, Intel) with 4 GB |
| Disk space | 0.5–3 GB depending on the search model, plus the knowledge file | SSD |
| Software | an AI tool, for example Claude Code or Codex | – |

**Windows**

1. Download the installer `Neurogram-Installer-x.y.z.exe` from the [latest version](https://github.com/2ndSky95/neurogram/releases/latest) and run it.
2. The assistant first shows every component with its location and size and then guides you through the setup.
3. On the first start a tutorial explains in nine short steps what Neurogram does and what it takes from your computer, and sets it up on the way. Nothing is changed before you click *Set up*.

The installer itself is currently German only; the app that it installs follows your system language.

| Component | Location |
|---|---|
| App | `C:\Program Files\Neurogram` |
| Search models (shared by all users) | `%PROGRAMDATA%\Neurogram\modelle` |
| Knowledge file (per user) | `%LOCALAPPDATA%\Neurogram\neurogram.ng` |
| Claude Code connection (hook, MCP) | `~/.claude/settings.json`, `claude mcp` |
| Autostart (off by default) | Windows sign-in, icon in the notification area |

**Closing or quitting:** when you close the window, Neurogram asks. *Keep running* leaves the icon next to the clock and your AI can keep remembering. *Quit completely* ends everything in the background too, and it stays off, also after a restart of the computer, until you open Neurogram again. Your AI works on as usual meanwhile, without a memory. (With autostart on, signing in opens it.)

**Uninstalling:** through *Windows Settings → Apps*. The computer is then as it was before: running programs, hooks, notes in instruction files, the MCP entries and permissions of all connected tools, autostart and downloaded models are removed; what others wrote into the same files stays. Your notes and backups are never touched. The learned knowledge stays unless you tick its deletion in the uninstaller. Restart AI tools that were open. Other accounts on the computer are cleaned up too and keep their knowledge.

**Linux and macOS**

Every [version](https://github.com/2ndSky95/neurogram/releases) comes with packages: `.deb` and `.rpm` for Linux (x86_64 and ARM64) and a `.dmg` for macOS on Apple Silicon. They are built automatically for every commit; on Linux the build also checks that the app starts. On real machines these packages have seen little testing so far.

```bash
sudo apt install ./Neurogram-linux-x86_64.deb     # Fedora: sudo dnf install ./Neurogram-linux-x86_64.rpm
ngr connect                                     # lists the AI tools it found
ngr connect claude                              # or codex, gemini, cursor …
```

- The macOS package is not notarized by Apple. On first start: right-click the app → *Open*.
- On Linux and macOS the search runs on the processor. The live wallpaper is Windows only.
- If you only want the service (no windows), take `ngr-linux-….tar.gz` or `ngr-macos-arm64.tar.gz`.

## Server

The server is the same service as in the app, only reachable over the network and protected by access keys. It keeps its knowledge in a knowledge file of its own. In the app you choose what it is for:

| | My devices | Team |
|---|---|---|
| Meant for | one person's PC, laptop and server | several people |
| Search | queries the server with every search | queries the server with every search |
| Remembering | lands on the server and applies on all devices | stays with the member; sharing happens only on explicit request |
| Own notes | upload with one click (*Upload notes*) | are never uploaded |

Hits from the server are marked as such. If it is down, your own search keeps working, and what is remembered stays on the device.

### Setting up the server

The server runs on a machine that stays switched on: an office PC, a Mac mini, a Raspberry Pi or a real server. Everyone else only needs the normal app.

**Windows 10, 11 and Windows Server:** download [Neurogram-Server-Setup.exe](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-Server-Setup.exe) and double-click it. The setup is not signed; if Windows says "Windows protected your PC", click *More info → Run anyway*.

**Linux and Mac (Apple chip):** open a terminal, paste this line and enter the machine's password:

```bash
curl -fsSL https://raw.githubusercontent.com/2ndSky95/neurogram/main/server/installieren.sh | sudo bash
```

At the end you see the **address** and your **key**. Enter both in the app under *Settings → Advanced → Server*, done. From now on the server starts with the machine by itself.

**Adding colleagues and further devices:** everyone gets a key of their own. There is a small menu for that on the server:

| | Open the menu | Update | Remove |
|---|---|---|---|
| Windows | Start menu → *Neurogram-Server verwalten* | run the new setup | *Windows Settings → Apps* |
| Linux and Mac | `sudo neurogram-server` | in the menu | in the menu |

Knowledge and access keys stay when you update and when you remove the server.

<details>
<summary>What gets set up</summary>

| | Windows | Linux | macOS |
|---|---|---|---|
| Program | `C:\Program Files\Neurogram-Server` | `/usr/local/libexec/neurogram-server` | `/usr/local/libexec/neurogram-server` |
| Data (readable for administrators only) | `C:\ProgramData\Neurogram-Server` | `/var/lib/neurogram` | `/usr/local/var/neurogram` |
| Starts as | task `Neurogram-Server`, account LocalService | systemd service `neurogram-server`, own user | launchd service, own user |
| Firewall | open for private networks only | ufw and firewalld: open for private networks only | open for this program |

On Linux systems with glibc older than 2.39 (Ubuntu 22.04, Debian 12) the same line sets the server up in Docker. On the first run on Linux and Mac you can pass name, port and search model: `… | sudo NEUROGRAM_NAME=Office NEUROGRAM_PORT=47900 bash`.

</details>

### With Docker

```bash
git clone https://github.com/2ndSky95/neurogram
cd neurogram
docker compose up -d --build
docker compose logs neurogram      # shows the first access key once
```

Settings are in [`compose.yaml`](compose.yaml):

| Variable | Meaning | Default |
|---|---|---|
| `NEUROGRAM_NAME` | Name the apps display | `Team` |
| `NEUROGRAM_MODELL` | Search model from the catalogue; empty = keyword search only | `multilingual-e5-small` |
| `NEUROGRAM_PORT` | Port inside the container | `47800` |

All data lives in the volume `neurogram-daten` (knowledge file, access keys, search model, log).

### By hand

The files `ngr-….tar.gz` for Linux and macOS are attached to every [version](https://github.com/2ndSky95/neurogram/releases): unpack and start `NEUROGRAM_DATEN=<folder> ./ngr server --name Home`. On Windows the same works with the `ngr.exe` from the program folder.

### Access keys and roles

Every device and every person gets a key of their own. It is shown exactly once; the server stores only its fingerprint. The menu is the easiest way; on Linux and Mac it also works directly:

```bash
sudo neurogram-server add laptop write    # with Docker: docker compose exec neurogram ngr access add laptop write
sudo neurogram-server list
sudo neurogram-server remove laptop
```

| Role | May |
|---|---|
| `read` | search and read |
| `write` | also create, change and delete notes and upload from a device |
| `manage` | also set core rules, re-index and take entries back |

Who wrote something is decided by the server from the key, not by the request.

### Connecting the app

In the app under *Settings → Advanced → Server*, first choose *My devices* or *Team*, then enter address and key and click *Check connection*. After that you can set how many hits the server adds and whether the app writes there.

### https

The server speaks http. For access from outside your own network, put a reverse proxy with https in front of it, for example [Caddy](https://caddyserver.com):

```text
knowledge.example.com {
    reverse_proxy 127.0.0.1:47800
}
```

### Backup

Back up the data folder (see *What gets set up*; with Docker `/daten` in the container). For a clean copy, stop the server briefly first, with Docker for example `docker compose stop`, copy the folder, `docker compose start`.

## Knowledge in the database instead of Markdown

By default the notes folder is the original and Neurogram only reads. Under *Settings → Sources → Advanced* you can turn that around. A window explains every step beforehand.

| | Notes folder (default) | Database |
|---|---|---|
| Original | the Markdown files | the knowledge file `.ng` |
| The AI writes | only its own notes | every note, directly and precisely (`change`) |
| Tokens when writing | read and write the whole file | only the changed passage |
| Markdown files | are indexed continuously | stay untouched and are no longer read |

- **Going back works at any time:** When switching back, Neurogram writes all changed notes back into the folder if you want.
- **Export as Markdown:** The whole content can be written into a folder at any time, as a backup or for Obsidian.
- **Rule files (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`):** *Import rules* (under *Core* and *AI tools*) reads your instruction files completely: lists with sub-items, paragraphs, tables and code blocks. Short, general rules are suggested for the core, everything else becomes a note that shows up when the topic comes up; rules that appear in several files are merged. You can change every line before importing. Each file is then replaced by a short instruction on how the AI uses the memory, and the original is kept next to it as `.old`. *Restore* brings it back. The file of a tool that is not connected to Neurogram stays as it is.

<p align="center"><img src="docs/bilder/en/import-rules.png" width="820" alt="Import rules"></p>

## Command line

Up to version 0.6.6 the commands were German (`ngr verbinden`, `ngr zugang neu`, …). Those still work.

```text
ngr status                                       state of the service
ngr search "question"                            test the search
ngr index [--full]                               start indexing (--full: from scratch)
ngr set notes=D:\Notes                           change a setting
ngr set power=quiet                              how hard it may work: quiet, brief or full
ngr model <name> [--download]                    load and check a search model (--download: download it)
ngr catalog                                      names of all loadable models
ngr connect [tool] [--hooks] [--note]            list the AI tools or connect one
ngr disconnect <tool>                            remove the entry again
ngr claude on|off                                register or unregister the Claude Code connection
ngr server [--port 47800] [--name Home] [--data <folder>]     start the server
ngr access add <name> <role> | list | remove <name> access keys: new, list, remove
ngr stop                                         quit: service and windows, until Neurogram is opened again
ngr cleanup [--knowledge]                        before removing: undo everything (--knowledge: delete the knowledge file too)
```

## Performance

**Version 0.7.0: work per message.** Measured on 2026-12-22 under Linux on a processor with 4 cores, without a graphics card, with BGE-M3. Same made-up data as below (96,032 sections), 50 questions with an exact answer. *Before* is the development state right before this change; *Full* still works that way.

| Figure | Before | Quiet (new default) |
|---|---|---|
| Processor time per message | 3.1 s | 0.24 s |
| Cores busy during it | 3.9 of 4 | 1.9 of 4 |
| Response time per message | 0.8 s | 0.13 s |
| Exact answer recalled by itself | 42 / 50 | 40 / 50 |
| Exact answer with the tool `recall` | 48 / 50 | 48 / 50 |
| Recalled for matching / unrelated messages | 22 / 25, 0 / 20 | 20 / 25, 2 / 20 |

With the 156 notes alone it is 3.35 s before and 0.05 s now. How much quieter a graphics card gets has not been measured.

**Version 0.6.6 against 0.2, same test data.** Measured on 2026-12-21 under Linux on a processor with 4 cores, with BGE-M3 and the reranker. Data: 156 made-up notes and 1,833 made-up conversations (96,032 sections).

| Figure | 0.2 | 0.6.6 |
|---|---|---|
| Tokens per search with `recall` | 300 on average (166–416) | 521 on average (347–739) |
| Hits with text per search (default) | 3 | 5, plus up to 3 short ones |
| Exact answer in the text handed over, 20 questions | 14 / 20 | 19 / 20 |
| The same without a search model (keyword search only) | 13 / 20 | 14 / 20 |
| Tokens per message with automatic recall | 123 on average (54–180) | 126 on average (75–186) |
| Recalled for matching / unrelated messages | 11 / 15, 0 / 6 | 12 / 15, 0 / 6 |
| Response time per search (processor only) | 1.0 s | 0.94 s |

Tokens are characters divided by 4, as in the program. How many it is in daily use depends on the length of your own notes. To measure again: `python3 werkzeug/leistung/messen.py <path to ngr> --modelle <folder> --gespraeche 1833`.

**Older measurement with 0.1 and 0.2.** These values come from Windows 11 with an RTX 2080 Ti and real data (156 notes, 1,833 conversations, about 95,600 sections). They have not been measured again with 0.6.6 and cannot be compared directly with the table above.

| Figure | Value (0.1 / 0.2) |
|---|---|
| Response time per request (graphics card) | 0.74–1.19 s, mostly 0.85 s |
| Response time per request (processor only) | about 5.3 s |
| Accuracy, 20 real-world questions with an exact answer | 20 / 20 |
| Accuracy without a search model (keyword search only) | 11 / 20 |
| Recall only when needed: matching / unrelated messages | 14 / 15 recalled, 0 / 6 recalled |
| First indexing with all vectors | about 19 min, once |
| Video memory | about 2.2 GB |
| Letting the AI read the notes, for comparison | about 7,000–45,000 tokens, 17–19 s |

## Building from source

**App (Windows).** Requirements: Rust (stable), Visual Studio Build Tools with C++, Node.js and `cargo install tauri-cli`.

```text
cd app && cargo tauri build        # service, windows and NSIS installer
node setup-huelle/bauen.js         # installer interface
```

**Service and server (Linux, macOS).** Requirement: Rust (stable).

```bash
cargo build --release -p neurogram-kern --no-default-features --features rechnen
bash werkzeug/server-test.sh target/release/ngr     # end-to-end self-test
```

**App (Linux, macOS).** In addition the [Tauri prerequisites](https://tauri.app/start/prerequisites/) and `cargo install tauri-cli`.

```bash
sh werkzeug/ngr-bauen.sh           # builds the service and puts it in place for the package
cd app && cargo tauri build        # .deb and .rpm, on macOS .dmg
```

Every commit on `main` is built and tested automatically: the service for Linux (x86_64, ARM64) and macOS, the Docker image and the app for Linux and macOS ([build](https://github.com/2ndSky95/neurogram/actions/workflows/bau.yml)).

| Folder | Content |
|---|---|
| `kern/` | Service, search, indexing, server, connection of the AI tools (`ngr`) |
| `app/` | Windows (Tauri): settings, reader, graph, live wallpaper |
| `setup-huelle/` | Interface of the installer |
| `server/` | Setting up the server: script for Linux and macOS, setup for Windows |
| `werkzeug/` | Model export, server self-test, performance measurement, build helpers for Linux and macOS, translations |

The source code is written with German identifiers and English comments.

## Privacy

- Default: everything is processed locally. There is no account, and nothing of your knowledge goes to third parties.
- **Online search model** (only if chosen): texts and questions go to the chosen provider.
- **Server** (only if connected): questions go to your own server. As *Team*, your own knowledge is never uploaded, and the app writes there only on explicit request. As *My devices*, what is remembered lands there; notes only when you upload them.
- **AI tools:** Neurogram adds only its own entry to their settings and leaves a file untouched that it cannot read safely.
- **Learning:** Taking over wishes and corrections runs without AI on your machine. Learning with a writer (only if chosen) uses the user's Claude or Codex account, a model Neurogram runs on this machine, or an address of their choice.
- Access keys are stored encrypted with the Windows account on Windows, and in the app's own settings file on Linux and macOS.
- **Updates** (can be switched off under *General*): whenever the settings window opens, and once after a start without it, Neurogram asks `api.github.com` for the newest release. The request carries only the program's name and version; GitHub sees your IP address as with any download. Nothing is installed without a click. The newest list of models and games comes from `raw.githubusercontent.com` in the same way, once a day.
- **Recognizing games** (Windows, can be switched off under *Quick settings*): once a week Neurogram fetches the list of games Discord knows straight from `discord.com`. Discord sees your IP address; which games you have or play is not sent. No Discord account is needed.
- The desktop background shows no note names or content.

## License

Neurogram is released under the [MIT license](LICENSE).

The search models belong to their vendors and are downloaded from [Hugging Face](https://huggingface.co) only when you select them: BAAI (MIT, Apache 2.0), Alibaba (Apache 2.0), Snowflake (Apache 2.0), IBM (Apache 2.0), Microsoft (MIT), MinishLab (MIT), Google (Gemma terms of use).
