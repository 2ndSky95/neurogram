# The lists of models and games

Neurogram carries these two files in every version and fetches the newest ones from here once a day, together with the look for updates (setting *Check for updates*). A change on `main` therefore reaches everybody within a day, without a new version. Neurograms up to 0.7.0 do not know the lists yet.

With every change set `stand` to the date of today (`20261223`). A list older than the one a Neurogram carries is ignored.

## `spiele.json`: games

Games are recognised on Windows by the program in front. Steam, Epic, GOG, Riot, Xbox, EA, Ubisoft, Rockstar, Amazon, HoYoPlay and itch.io need no entry: their folders are known.

| Field | Content |
|---|---|
| `programme` | A game that lies elsewhere: its program without `.exe` and the name to show. If the program's name says too little, put folders in front: `"java-runtime-delta/bin/javaw": "Minecraft"`. |
| `ordner` | Folders of a shop; the folder after them carries the game's name. |
| `kein_spiel` | Folders in there that are no games. |
| `kein_programm` | Programs that Discord's list takes for games. |

Thousands of further games come from the list Discord uses itself. It is not ours to pass on: do not copy it here. Every Neurogram fetches it from Discord (setting *Recognize more games*).

## `modelle.json`: models

`suche` holds the models for searching and reranking, `lernen` the ones that learn from conversations. A new entry looks like the ones that are there. Neurogram takes it only if it is complete:

- `revision` is the full commit of the repository on Hugging Face, never `main`.
- Every file has its SHA-256 (`summe`, `summen`). Hugging Face shows it on the page of the file.
- `name` is new. What a Neurogram already carries can not be changed from here: that needs a new version.
- `text_en` says the same as `text` in English. The other languages follow with the next version.
- `ab` (optional) is the first version of Neurogram that can use the model, for example `"0.9"`.

Try a model before it goes in: `ngr model <name> --cpu --download` for `suche`, `werkzeug/lernmodell/pruefen.sh` for `lernen`.

## Check

```
cargo test -p neurogram-kern --no-default-features --lib listen:: -- --include-ignored
```

This reads both lists as Neurogram does and asks Hugging Face whether every file is there with its checksum. GitHub does the same for every change here.
