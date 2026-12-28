# Rusty Game Console

A DIY handheld gaming console powered by **ESP32** and written entirely in **Rust**.

snake
<img width="800" height="600" alt="snake" src="https://github.com/user-attachments/assets/4e8eb406-1036-4b60-ba0d-ee84c8cd8637" />

chess
<img width="800" height="600" alt="chess" src="https://github.com/user-attachments/assets/c95ba22a-eb0a-4d20-840b-b1bb9e9190a2" />

## Hardware

- **MCU:** ESP32
- **Display:** ILI9341 TFT
- **Controls:** Joystick and physical buttons
- **Connectivity:** Wi-Fi

## Software & Features

- Written in Rust using `no_std`-oriented embedded technologies.
- Built on top of `esp-hal` and the Embassy async ecosystem.
- Custom game logic and rendering optimized for limited hardware resources.
- Wi-Fi networking for multiplayer functionality.
- Efficient memory usage with iterator-based processing.
- Optimized rendering with no unnecessary full-screen redraws, resulting in smooth visuals without noticeable flickering.

## Currently Implemented

- **Snake** — a classic Snake game.
- **Online Chess** — multiplayer chess over a local Wi-Fi network, using a separate custom-built server.

The chess networking system uses a dedicated server developed as a separate project. Rendering is carefully optimized to avoid unnecessary redraws, keeping RAM usage low and gameplay visually smooth.

## Project layout

- `src/` — ESP32 firmware (also exposed as the `rusty_game_console` workspace).
- `crates/console-api` — the host ABI plus a small ergonomic SDK shared by the
  firmware and the games.
- `games/` — a **separate Cargo workspace** containing all WASM games.

Splitting the workspaces is deliberate: the firmware builds for
`xtensa-esp32-none-elf`, while games build for `wasm32-unknown-unknown`. Each
side now has its own build target, so `cargo build` in one place can no longer
try to compile the other side's crates.

## Building

### Firmware

From the repository root:

```sh
cargo build --release
cargo run --release      # flashes and monitors via espflash
```

### Games

Games are built from the `games/` directory. The config in
`games/.cargo/config.toml` selects `wasm32-unknown-unknown` automatically, so no
`--target` flag is needed:

```sh
cd games
cargo build --workspace --release   # build every game
# or, to build and stage an SD-card tree:
./build.sh
```

`./build.sh` writes ready-to-copy directories to `games/dist/`:

```text
games/dist/
  chess/
    manifest.json
    chess.wasm
  snake/
    manifest.json
    snake.wasm
```

Copy those directories to the root of the SD card. The firmware checks that each
module is at most 64 KiB, and the script reports the size of every game.

## WASM game pipeline

Games are no longer compiled into the firmware. The console discovers them on the
SD card at boot, reads each game's `manifest.json`, loads the referenced `.wasm`
module, and runs it through `wasmi`. A game imports the host API (`crates/console-api`)
for drawing, input and time; the firmware implements those imports under the `env`
module.

SD card layout:

```text
/snake/manifest.json
/snake/snake.wasm
/chess/manifest.json
/chess/chess.wasm
```

`manifest.json`:

```json
{ "id": "snake", "title": "Snake", "wasm": "snake.wasm" }
```

### Writing a game

The shared API now ships a small `Game` trait and a `game!` macro, so a game is
just a struct plus three methods. Drawing/input helpers are available on every
target (they become no-ops outside WASM), which keeps rust-analyzer and the IDE
happy:

```rust
#![no_std]

use console_api::{Button, Control, Game, Rect};

struct Pong {
    x: i32,
}

impl Game for Pong {
    fn update(&mut self) -> Control {
        let input = console_api::Input::read();
        if input.held(Button::Left) {
            self.x -= 4;
        }
        if input.held(Button::Right) {
            self.x += 4;
        }
        if input.just_pressed(Button::Back) {
            return Control::Exit;
        }
        Control::Continue
    }

    fn render(&mut self) {
        console_api::clear(console_api::color::BLACK);
        Rect::new(self.x, 100, 16, 16).fill(console_api::color::WHITE);
    }
}

console_api::game!(Pong = Pong { x: 100 });
console_api::panic_handler!();
```

`console_api::color::rgb(r, g, b)` builds arbitrary RGB565 colors, `Rect` has
`fill`/`stroke`, and `Input::navigation` handles edge-triggered menu repeats.

To add a game, create `games/<name>/` with a `Cargo.toml` (`crate-type = ["cdylib"]`,
`console-api` as a path dependency), a `manifest.json`, and `src/lib.rs`. Then add
`"<name>"` to the `members` list in `games/Cargo.toml`. The chess/host split is
unchanged: a WASM game cannot block on async embassy I/O, so chess networking
lives in `src/bin/host/chess_net.rs` and the game only reads state through
`chess_*` host functions.

## Work in Progress

Development is still ongoing. Current priorities include:

- Further optimizing memory usage and rendering performance.
- Adding more games and porting them to WASM, and execute them with wasmi interpretor
- Generic host-side networking API (the `net_*` ABI is declared in `console-api` but not implemented yet).
- Soldering all together

## Project Goal

The ultimate goal is to turn this into a fully-fledged DIY gaming console — with expandable storage, multiple games, physical controls, and wireless multiplayer capabilities.

_This project is actively being developed. More features, games, and optimizations are coming._
