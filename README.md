# OpenHL LAN-Launcher

A lightweight, native Rust GUI (`eframe` / `egui`) for playing and hosting **[OpenHL](https://github.com/bobbyswhip/OpenHL)** on a private local network (**LAN**) — **without `openhl.app`, without Coinbase/wallet sign-in, and completely offline**.

Ships as a single standalone binary for **Linux (x64, Wayland/X11)** and **Windows (x64, no extra DLLs)**.

---

## Features

- **Direct LAN play without login:** Launches `openhl play --world --connect <IP:Port> --name <Name>` directly into the game world. Characters and progress persist per player name in the server's `openhl.db`.
- **Live server status:** Automatically checks whether the configured LAN server is reachable and displays its ping.
- **Built-in LAN server host panel:**
  - 1-click start & graceful shutdown (`/quit`) using `--auth dev` bound directly to your local LAN IP (required so `lightyear_netcode` accepts LAN connect tokens).
  - Quick commands for `/list`, `/save`, `/backup`, time of day, weather, and seasons.
  - Interactive live server console & scrollable server log.
  - Automatically stops the server cleanly when closing the launcher.
- **Helpful tools & auto-detection:**
  - Automatically detects `openhl`, `openhl-server`, your *Hogwarts Legacy* installation, `OPENHL_HOME`, and your local LAN IP.
  - Quick buttons for Character Creator (`openhl create`), first-run cache preparation (`openhl prepare`), and system diagnostics (`openhl doctor`).
  - Quality (`low` / `medium` / `high` / `ultra`) and voice chat (`Push-to-Talk` / `VAD` / `Off`) selectors.

---

## Quick Start

### Prerequisites
- An installed copy of **Hogwarts Legacy** (same version on host and players).
- **OpenHL** (`openhl` / `openhl-server`) — Windows builds are available on [OpenHL Releases](https://github.com/bobbyswhip/OpenHL/releases); Linux builds can be compiled from the OpenHL source.

### Download & Run
1. Download the binary for your OS from the [Releases](https://github.com/Gamecard/OpenHL-LAN-Launcher/releases/latest) page:
   - **Linux x64:** `OpenHL-LAN-Launcher-linux-x64`
   - **Windows x64:** `OpenHL-LAN-Launcher-windows-x64.exe`
2. Place it beside your OpenHL binaries (or anywhere on Windows if OpenHL was installed via `OpenHL-Setup.exe` into `%LOCALAPPDATA%\Programs\OpenHL`).
3. **Host PC:** Open the **LAN-Server** tab → click **LAN-Server starten (ohne Login)** → copy your LAN IP (`<LAN-IP>:5000`).
4. **Players (Linux / Windows):** Open the **Spielen** tab → enter your player name and the host's `<LAN-IP>:5000` → on first run click **Cache vorbereiten (Erststart)** once → click **Ins Spiel verbinden (ohne Login)**.

> **Security note:** `--auth dev` allows any player name without account verification. Use this launcher **only on a trusted local network (LAN)** and never forward port `5000` to the public internet while running `--auth dev`.

---

## Build from Source

### Linux (native)
```bash
cargo build --release
```

### Windows x64 (cross-compile from Linux with `mingw-w64`)
```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

---

## License

MIT — see [LICENSE](LICENSE).

Not affiliated with OpenHL, Warner Bros. Games, or Avalanche Software.
