# Web loader

- `index.html` — page that loads `islet.wasm`.
- `mq_js_bundle.js` — macroquad's JavaScript glue, copied unmodified from the
  `macroquad-0.4.16` crate (`js/mq_js_bundle.js`, MIT/Apache-2.0). It is
  vendored so the page never depends on a CDN. **When upgrading macroquad,
  replace this file with the one from the new crate version** — a mismatch
  makes the page fail to load.

`cargo xtask web` copies these files plus the release `.wasm` into `dist/web/`.
