# Nuitori

Desktop embroidery editor: turns photos and SVG files into machine embroidery (PES).
*Nuitori* (縫い取り) is an old Japanese word for embroidery.

- Photo → stitches: color regions with an editable original (lasso, magic wand, brush)
- SVG import, drawing tools, layers
- Fill types: tatami, contour, gradient, fur, cross-stitch, satin, running stitch
- Density map, thread palettes (Madeira Polyneon), cost estimate, 1:1 screen calibration
- Project files: `.nui` (older `.sfg` / `.haft` projects still open)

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

## License

GPL-3.0-or-later, see [LICENSE](LICENSE). Third-party licenses: `src-tauri/THIRD_PARTY_LICENSES.txt`
(regenerate with `python scripts/licenses.py`).
