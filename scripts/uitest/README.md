# UI tests (Chrome DevTools Protocol)

Drive the real app inside its WebView2 (clicks and keys are sent to the page, not to the OS mouse),
minimized, with a separate APPDATA. Screenshots go to `%TEMP%\nuitori-uitest`.

```sh
npx tauri build --no-bundle
node scripts/uitest/lettering.mjs     # or svg-sidebar-draw, photo, editing, dialogs, perf-rotate
```

`NUI_EXE=path\to\nuitori.exe` runs another build. Each script prints results and any page errors (`EXC …`).
