# RustyClock

An ultra-lightweight (~280 KB), pure Win32 + GDI+ native Rust desktop clock widget for Windows with Per-Monitor DPI v2 crisp rendering and instant logon startup.

## Features
- **Crisp anti-aliased rendering:** Pure transparent layered window (`UpdateLayeredWindow` + GDI+) at native physical DPI
- **Live Settings UI:** Double-click the tray icon (or right-click → *Impostazioni...*) to customize in real time:
  - 11 system fonts (`Segoe UI`, `Segoe UI Variable Display`, `Bahnschrift`, `Calibri`, `Cascadia Mono`, `Consolas`, `Arial`, `Verdana`, `Trebuchet MS`, `Impact`, `Georgia`)
  - Font size (`-` / `+` in 8 px steps)
  - Auto horizontal centering (`Centra orizzontalmente (Auto)`)
  - Precision vertical positioning (`Su` / `Giù` with configurable 5 / 10 / 20 / 50 px steps)
  - Optional seconds display & click-through lock (`Blocca posizione`)
- **Instant startup:** Registers an `AtLogOn` Task Scheduler entry
- **Portable:** Single executable + `config.json`

## Build
```powershell
cargo build --release
```
