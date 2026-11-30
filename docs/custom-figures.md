# Your own figure (design, 2026-11-30)

The owner: "another thing folks can do is add their own figure that moves around in Audra." The helper cat's behaviour (where it sits, when it walks and jumps, petting, napping, pointing at tips, its words) stays Audra's. A figure only supplies the **pictures**. So anyone who can draw can make one, with no programming, the way people make their own colour themes.

## What a figure is

A folder in `~/.config/audra/figures/<name>/` with PNG pictures and a `figure.json`:

```json
{
  "name": "Robo",
  "author": "your name",
  "license": "CC-BY-4.0",
  "height": 120,
  "feet": [64, 118],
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

- **`height`:** how tall the figure is drawn, in Audra's units at 100% zoom (the cat is about 120). Its pictures are scaled to it, keeping their shape.
- **`feet`:** the point in the pictures (in their pixels) that stands on the floor.
- **`faces`:** which way the pictures face; Audra mirrors them to face the other way.
- **`poses`:** only `sit` is needed. A pose that's missing uses `sit`. A pose with several pictures plays them in turn: walk at its step rate, the others about four a second.

## How Audra uses it

- Audra settings → App: **Which helper** lists the built-in cat and every figure found (a figure that fails to load says why, and the cat stays). **Try Bolt the robot** (no figures yet) writes the built-in example into the folder and shows it. **Add a figure…** picks a folder and copies in its figure.json and the pictures it names (nothing else), checked first; **Open folder** shows the figures folder; **How to make one** opens the guide. The App page looks in the folder again each time it opens, so a figure put there by hand shows without a restart.
- The owner, 2026-11-30: "it wont always be a cat ... the labels should change depending on cat or bolt etc." With a figure shown, the switch reads "The helper: Bolt", its note and the hide notice use its name, the menu says "Hide Bolt", and "Your cat" (boy, girl, neither) is hidden. A figure isn't a cat: no meow or purr (a chirp, and "nope" for "enough!").
- The behaviour engine is unchanged; the drawing picks the pose:
  - walking → `walk`; jumping → `jump`;
  - just petted → `pet`; napping or dozing → `sleep`;
  - pointing at a tip → `point`; saying something → `talk`;
  - otherwise `sit`.
- Its size follows the cat's rules (big where there's room, small on the top bar): `height` 120 is as tall as the cat, speaker and all (72 points at 100%). Clicks catch it where they catch the cat.
- Pictures are mirrored once at load (a canvas mirrored by a negative scale turns pictures upside down in iced 0.14).
- The built-in cat keeps everything that's drawn in code: its moods, the speaker, the scratch and so on. Figures show the poses they have.

## Limits (safety and speed)

- PNG only, each picture at most 512 x 512 (checked from its header before decoding), at most 64 pictures and 8 million pixels together, the pictures under 16 MB together (sizes checked before reading), figure.json under 64 KB. Only regular files are read, through a cap (a link to /dev/zero or a pipe is refused: Fable's review). Name at most 24 letters, author and licence 80; height 80 to 160 (the catch boxes and the bubble are the cat's); feet inside every picture; no picture more than 3:1. Folders are only checked (headers) to list them; just the chosen figure is decoded. A figure is pictures and a description, never code.
- Pictures are decoded once when the figure is picked, not every frame.
- A broken or missing file: the figure isn't offered, with a plain note in Settings, and the cat stays.

## For contributors

- `docs/figures/README.md` explains the format with an example figure, Bolt the robot, in `docs/figures/example/` (drawn by `tools/checks/totalMix-example-figure.py`, CC0). `tools/checks/totalMix-figure-shots.sh` captures it in each pose.
- A starter issue invites people to make one and share it (with a picture and its licence) in `docs/figures/`.
