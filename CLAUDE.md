# HexaPlay

HexaPlay is 22 games for several people over a relay server, for Windows, Android, Android TV and the browser, written in Rust with egui/eframe.
It is one of fourteen Hexa apps that look and work alike. `README.md` says what it can do.

## Code
- `relay.rs`: the server. `Hub` knows rooms and people but no games; the rest is the network and the website it hands out.
- `net.rs`: the player's side, with reconnecting. `PORT` and `VERSION` are here.
- `games.rs`: the list of games, and the first six on the screen. `rules/`: the rules; `snakes.rs` and `party.rs` are from here,
  the others are copies from HexaGames.
- `party.rs`: the board that the other games share, and their looks. A new game of turns needs `Play` (rules), `Look` (size, cells,
  drawing), a line in `make`, `sign` and `games::ALL`, and its name in the `party_` tests. Keys, touch and TV then work by themselves.
- `ui.rs`: finding a server, the room, the frame around a game. `web.rs` with `web/bridge.js`: the browser and Android.

## Rules
- Every step of a game goes through the relay and comes back to all in one order. Only `apply` changes a game, and it must do
  the same on every device: no clock, no own random numbers, only the seed. Check who sent a step and whether it is allowed.
- Raise `VERSION` in `net.rs` when messages or rules change; relay and players of different versions refuse each other.
- The relay is open to a network: keep its limits (sizes, rates, rooms), and never let it read files.
- Everything must work with arrows, Enter and Back (`Device::tv`), by touch at 390 x 844, and with a mouse.
- Build the website before the Windows program: `build.rs` packs `dist/web` into it. So `release.ps1 -For web` comes first.
- The Android app is its website in a small shell (`Software\Shared\android`) with `Online` in `release.ps1`, which gives it the
  network and Android TV. The TV picture is `assets/phone/banner.png`.
- The look comes from `vendor/hexa-ui`, a copy of the shared `Software\Shared\hexa-ui`. Never edit the copy: change the
  shared one and run `Software\Shared\sync.ps1`. Without that folder, leave the shared look as it is and say so.
- For colours use `hexa_ui::Palette` or this app's own theme constants. Dark is the default and greys stay neutral.

## Checks
- Run `cargo test` before every commit and, after touching `#[cfg]` lines or web code, build the website.
- `tests/ui.rs` plays with several windows on a real relay and leaves pictures in `target/tmp/shots`.

## Releases
- Releases and the website are made only with `Software\release.ps1`. Raise the version in `Cargo.toml` first.
- Commit every finished change once its tests pass. Push and publish only when asked.
- The `target` folder holds only build output.
