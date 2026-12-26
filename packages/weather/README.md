# Weather packages (slot `weather`)

What falls over the desktop and how a pile of it looks. A package is **data only**: numbers, colours and small
pictures. The KWin effect `kwin/snow` draws them inside KWin, so no code of a package is ever run; a package needs no
permissions. `kvarts/` is the example: copy it to `~/.local/share/kvarts/weather/<id>/`, change `id`, edit.

```
my-petals/
  kvarts.toml      manifest with a [weather] table
  flakes/*.png     the pictures
  preview.svg      the card in Settings → Look → Snow (or preview.png)
```

```toml
id = "my-petals"
version = "1.0.0"
api = 1
slot = "weather"
name = "Petals"

[weather]
flakes = ["flakes/a.png", "flakes/b.png"]
size = [5, 12]
top = "#ffd9e6"
```

| key | range | default | |
|---|---|---|---|
| `flakes` | up to 16 files | none | `.png` with transparency, at most 128×128 and 256 KB, 64×64 is enough. None: soft white dots |
| `size` | 1…64 | `[3, 9]` | smallest and largest flake, px |
| `fall` | 5…600 | `[30, 80]` | slowest and fastest fall, px per second |
| `sway` | 0…80 | `14` | how far a flake swings to the sides, px |
| `weight` | 0.1…10 | `1.0` | a lighter one flies further from the pointer |
| `stick` | 0…3 | `1.0` | how much a landed flake adds to the pile |
| `slope` | 0.1…3 | `0.7` | how steep a pile can be before it slides |
| `top`, `bottom`, `edge` | `#rrggbb` | `#ffffff`, `#cfe0f2`, `#8fa9c4` | colours of piles, snowballs and snowmen, and their outline |
| `opacity` | 0.1…1 | `0.95` | of the whole |

A value of the wrong type or out of range makes the package broken: it is not installed, and the default one is used
in its place. Paths are relative and stay inside the package; a picture that is too large, does not open or is a link
out of the folder is left out, with a line in `journalctl --user -u kvarts-wmd`. How much, how fast and how high is
the user's choice (`settings/78-weather.toml`) and multiplies what the package says.
