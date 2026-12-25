# Lakeline — Lake Orin

Original desktop racing game for WebGL 2 browsers. The 3.75 km sprint follows a lake, forest, cliffs and a cable bridge. Solo driving and racing run on the client. Online rooms use an authoritative Rust simulation with client prediction and input replay.

## Play the existing Windows build

From the project directory, run `.\target\debug\server.exe` and open http://localhost:3000. If the server is already running, just open the link. Press Ctrl+C in the server terminal to stop a foreground server.

Pick Free drive or Solo race (medium). For multiplayer, enter a nickname and create a room. Copy the invite URL and have friends open it and enter their own nicknames. The first connected driver controls the race and traffic. Joining resets the room to free drive. When a driver leaves during a race a bot fills the seat. Reload to leave or switch modes.

| Key | Action |
|---|---|
| W / S or Up / Down | Accelerate, brake or reverse |
| A / D or Left / Right | Steer |
| 1 / 2 / 3 | Start or restart a race at Easy / Medium / Hard |
| R | Return to free drive |
| T | Cycle Light, Heavy and Off |
| C | Chase or hood camera |
| Tab | Design. Up/down selects a row, left/right changes its value |
| Esc | Close design or pause. Online simulation continues |
| M | Mute engine |

## Rebuild

Install stable Rust and the MSVC C++ build tools on Windows. Stop the local server before rebuilding its executable.

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
.\build-web.ps1
.\target\debug\server.exe
```

The script also accepts the matching CLI in target/webtools. It packages client/dist and precompresses the WebAssembly module. For a native preview run `cargo run -p client`. Run `cargo test --workspace --locked` for simulation and headless scene checks. With Node 22+ and the local server running, `node tools/rooms.mjs` verifies the website and six simultaneous WebSocket clients.

## Deployment

The Render web service runs `tools/render-build.sh` on main. It unpacks the prebuilt client and builds the Rust server. After changing the Rust browser code or shared simulation, rebuild with `build-web.ps1`, run `node tools/package-web.mjs` with Node 22+, and commit both updated files in `web/` together with the source. HTML changes are picked up directly from client/index.html.

Deploy one instance of the server with the client/dist directory under its working directory. Build the server for the target OS with `cargo build --release --locked -p server`. Set PORT (default 3000). Route HTTPS and WebSocket upgrades at /ws/ to the same process. Rooms are in memory and disappear on restart. A localhost invite works only on the host computer. For other devices, open the site through a reachable LAN address or public hostname before copying a link.

## Source

- shared/src holds vehicle handling, track sampling, bots, traffic, contact resolution, race standings and the wire protocol. Physics uses a fixed 120 Hz arcade model with paired collision circles.
- client/src holds Bevy rendering, valley geometry, driving, HUD, customization and prediction. The browser menu and speed-dependent peripheral blur are in client/index.html.
- server/src owns room membership and sends authoritative updates at 30 Hz.
- config/game.ron controls route geometry, car tuning, difficulty and traffic spacing. Rebuild both ends after changing it.
- tools/asphalt.cpp produces the included texture. Regenerate from the project root using a C++17 compiler, e.g. `g++ -std=c++17 tools/asphalt.cpp -o target/asphalt.exe` then `.\target\asphalt.exe`.

