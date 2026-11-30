# Make your own helper figure

Audra's helper walks about the window, sits on the headings, naps, points at tips and talks. It's a cat unless you pick another figure. **You can draw your own**, a robot, a dog, a ghost, yourself, and Audra moves it about just as it moves the cat. You don't need any programming, and you don't need a Babyface either: the simulated unit works too (`audra --mock`).

![Bolt, the example figure, sitting](example/sit-1.png)

## What you make

You make a folder with some PNG pictures and a small `figure.json` that says which picture is which. [`example/`](example/) is a complete one, **Bolt** the robot: copy it and change it.

```
~/.config/audra/figures/
└── bolt/
    ├── figure.json
    ├── sit-1.png  sit-2.png
    ├── walk-1.png walk-2.png walk-3.png walk-4.png
    ├── jump.png   happy.png  sleep.png  point.png
    └── talk-1.png talk-2.png
```

## Try it

1. Open **Audra settings → App → Learning as you go**.
2. Press **Try Bolt the robot**. Bolt is built into Audra: he's copied into your figures folder (`~/.config/audra/figures/bolt/`) and walks out in place of the cat.
3. Press **Open folder**, and draw your own pictures over Bolt's in `bolt/`, keeping the same file names (or copy the folder and change its `name`).
4. To see your changes, open the App page again (close Audra settings and reopen it). Audra looks in the folder each time.

Made a figure somewhere else? **Add a figure…** picks its folder and copies it in.

## figure.json

```json
{
  "name": "Bolt",
  "author": "your name",
  "license": "CC-BY-4.0",
  "height": 120,
  "feet": [80, 194],
  "faces": "right",
  "poses": {
    "sit":   ["sit-1.png", "sit-2.png"],
    "walk":  ["walk-1.png", "walk-2.png", "walk-3.png", "walk-4.png"],
    "jump":  ["jump.png"],
    "pet":   ["happy.png"],
    "sleep": ["sleep.png"],
    "point": ["point.png"],
    "talk":  ["talk-1.png", "talk-2.png"]
  }
}
```

| Field | What it means |
|---|---|
| `name` | The name shown in **Which helper**, the menu ("Hide Bolt") and the switch. Required, at most 24 letters. |
| `author`, `license` | Shown under the picker as "Bolt by …". Pick a licence if you plan to share it (CC-BY-4.0 or CC0-1.0 are easy choices). At most 80 letters each. |
| `height` | How tall it's drawn. **120 is the cat's size**; 80 to 160 (it's caught and talks where the cat would). Your pictures are scaled to it and keep their shape. |
| `feet` | Required. The point in your pictures (in pixels from the top left) that stands on the floor, usually the middle of the bottom of its feet. It must be inside every picture. |
| `faces` | `"right"` or `"left"`: which way your pictures look. Audra mirrors them when it walks the other way. |
| `poses` | The pictures for each pose. Only `sit` is required; a missing pose shows `sit`. |

## The poses

| Pose | When Audra shows it |
|---|---|
| `sit` | Sitting or standing about (the usual). Two or more pictures play in turn, so a blink makes it feel alive. |
| `walk` | Walking along a floor. Its pictures play with its steps, one round of them a step cycle; four is a good number. |
| `jump` | In the air, hopping between headings. |
| `pet` | Just clicked on (petted). Audra floats a heart up too. |
| `sleep` | Napping, when nothing has been touched for a while. |
| `point` | Pointing at a control for a tip. Draw it pointing the way it faces. |
| `talk` | Saying something in its speech bubble. |

When more than one could apply, the first in this order wins: jump, walk, pet, point, talk, sleep, sit.

How the pictures play: `walk` with the steps. `sit` and `sleep` hold the first picture, and show the others briefly every four seconds (a blink, a twitch). `jump`, `pet`, `point` and `talk` play theirs four a second. With Animations off they all stay on the first.

## Tips for good pictures

- **Transparent background:** draw the figure on a see-through background (PNG with alpha). Anything not see-through shows as a box.
- **Same canvas for every picture:** draw every picture at the same size, with the feet in the same spot, so it doesn't jump between poses. Bolt's are 160 × 200.
- **Draw a bit big, Audra scales down:** about 2 to 3 times the size it's shown is plenty. At 100% zoom the cat is about 72 pixels tall.
- **A dark outline:** it keeps the figure clear on Audra's dark and light themes.
- **Simple shapes:** it's small on screen; details smaller than a few pixels disappear.

## Limits

These keep Audra quick and safe. A figure is pictures and a description, never code.

- PNG only, each picture at most 512 × 512, and at most three times as wide as it is tall (or as tall as wide).
- At most 64 pictures, and at most 8 million pixels all together (say, 32 pictures of 512 × 512).
- The pictures at most 16 MB together, and figure.json at most 64 KB.
- File names only, no folders: `"sit.png"`, not `"art/sit.png"` or `"../sit.png"`.

If something's wrong, the figure isn't offered: under the picker, Audra says what to fix (for example `bolt: "walk-5.png": No such file or directory (os error 2)`), and the cat stays until it's fixed. Your choice is kept, so the figure comes back as soon as it loads again.

## Share it

Made one you like? Share it with everyone:

1. Put its folder in `docs/figures/<its-name>/` (with your `author` and `license` filled in).
2. Open a pull request with a screenshot of it in Audra. See [CONTRIBUTING.md](../../CONTRIBUTING.md).

Not into pull requests? Open an issue with the **A helper figure** form and attach a zip of the folder; we'll add it and credit you. The same form takes ideas to make figures and their animation better. New to drawing sprites? The wiki's [Make Your Own Helper](https://github.com/Vyeche/Audra/wiki/Helper-Figures) starts from the beginning.

Bolt's pictures are drawn by [`tools/checks/totalMix-example-figure.py`](../../tools/checks/totalMix-example-figure.py) (CC0-1.0: use them however you like).
