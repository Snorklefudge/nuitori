# Nuitori

Free desktop embroidery editor: turn photos, logos and SVG files into machine embroidery, or draw your own.
*Nuitori* (縫い取り) is an old Japanese word for embroidery.

![Design, stitches and the stitch simulator](docs/screenshots/demo.gif)

**[Download for Windows](https://github.com/Snorklefudge/nuitori/releases/latest)** · free, no account, no subscription · updates itself

> Windows may show “Windows protected your PC” the first time — the installer isn't code-signed yet.
> Click **More info → Run anyway**.

Sample projects to open right away: [`samples/`](samples) (lucky cat as SVG and project, mountain badge).

![Nuitori editor](docs/screenshots/editor.png)

## What it does

### Photo and logo → stitches
- Open a PNG / JPG and convert it: number of colours, minimum detail, background removal
  (a plain background is detected and removed automatically).
- Thin parts become satin, wide parts tatami fill; colours are matched to real thread.
- Edit the original before converting: magic wand, lasso, eraser.

![Photo conversion](docs/screenshots/photo-conversion.png)

### SVG import and drawing
- SVG files come in as editable shapes; groups become layers, strokes become satin or running stitch.
- Drawing tools: running stitch, satin (variable width), satin with rails, pen, shapes (rectangle,
  ellipse, polygon, star), text with system fonts or the 100+ embroidery fonts of an installed
  [Ink/Stitch](https://inkstitch.org).
- Point editing like Blender / Illustrator: handles, booleans, snapping, G / R / S to move, rotate, scale.

![Colours view](docs/screenshots/colors-view.png)

### Stitch types
Tatami, contour, gradient, fur, cross-stitch, satin, running stitch (single, triple “bean”, quintuple),
appliqué. Per object: underlay, row spacing, pull compensation, stitch length.

### Layers and selection
- Layers work as groups: drag objects between them, ungroup, set opacity per group.
- **Select → Similar**: everything in the same thread, stitch type or layer — then change it in one go.

### Checks and optimisation
- Live design check: satin too wide or too narrow, fill too narrow, text too small, objects with many very
  short stitches. Each group has a **Select** button; too-narrow satins can become triple stitch in one click.
- **Fill textures and motifs**: brick, chevron, wave and diamond textures, bent rows, and light motif fills (scales, hearts, stars…).
- **Send to machine (Wi-Fi)** through Brother Design Database Transfer, when it is installed.
- **Autosave**: unsaved work is copied every minute and offered back after a crash.
- **Realistic picture export** (PNG), on the fabric colour or with a transparent background.
- **1:1 placement template**: a printable PDF with a crosshair, a cutting frame and a 50 mm scale check.
- **Fewer changes and trims**: groups objects of the same thread and sews the nearest one next, without changing what overlaps what.
- Satin lying on a fill automatically gets less pull compensation and a lighter underlay.
- Density map, stitch simulator (Space), thread order, sewing time and price estimate.

![Design checks](docs/screenshots/design-checks.png)

### Threads
- 72 thread catalogues (Madeira, Isacord, Sulky, Gunold, Robison-Anton, Brother, Mettler, Gütermann, Marathon…).
- **My threads**: tick the spools you own (from any brands) — colours are matched only from them.
- Import your own palette (`.gpl`); it lives next to your settings, not in the program.

![My threads](docs/screenshots/threads.png)

### Machines
The setup wizard (first start, or **Help → Setup wizard**) picks your machine and hoop; the export button
then writes the right file:

| Machine | Format |
|---|---|
| Brother / Baby Lock | PES |
| Janome / Elna | JEF |
| Bernina / Melco | EXP |
| Multi-needle (Tajima, Ricoma, SWF…) and most others | DST |

PES is tested on a real Brother machine. DST, JEF and EXP follow the format specs but haven't been sewn
on real machines yet — reports welcome. Husqvarna Viking / Pfaff (VP3) isn't supported yet.
PES and DST files can also be opened, moved, rotated and scaled.

![Setup wizard](docs/screenshots/setup.png)

## Shortcuts (Blender-style)

| Key | Action |
|---|---|
| G / R / S | move / rotate / scale (in point editing: S = satin width) |
| Tab | edit points |
| A / Alt+A | select all / none |
| Shift+L | select similar (thread, stitch type, layer) |
| Shift+D | duplicate |
| H / Alt+H | hide / show all |
| Space | stitch simulator |
| N | side panel |
| F5 | export for the machine |

All shortcuts can be changed in **Edit → Settings**.

## Feedback

**Help → Send feedback**: a short [form, no account needed](https://tally.so/r/Ger70e), or a GitHub issue with the app version and system filled in.
Bugs, ideas and “I don't understand how to…” are all useful.
If you like Nuitori, you can support it on [Ko-fi](https://ko-fi.com/snorklefudge).

Known limits: SVG clipping paths (`clipPath`) are ignored on import; Windows only for now.

## Build

Needs Node.js and Rust.

```sh
npm install
npx tauri build            # installer in src-tauri/target/release/bundle/nsis
npx tauri build --no-bundle  # exe only
npm run check              # TypeScript / Svelte check
cargo test --workspace --manifest-path src-tauri/Cargo.toml
```

`src-tauri/engine` is the stitch engine (crate `stitch-engine`, no UI).
`src-tauri/src` is the Tauri app; `src` is the Svelte 5 + TypeScript interface.
UI tests and screenshots: `scripts/uitest` (drives the app over the Chrome DevTools Protocol).

## License

GPL-3.0-or-later, see [LICENSE](LICENSE). Code derived from pyembroidery (MIT) and Ink/Stitch (GPL-3.0),
and the Ink/Stitch thread palettes: see [NOTICE](NOTICE).
Third-party licenses: `src-tauri/THIRD_PARTY_LICENSES.txt` (regenerate with `python scripts/licenses.py`).
