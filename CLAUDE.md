# HexaPlay

HexaPlay is 101 games (79 of them in 3D) for several people over a relay server, for Windows, Android, Android TV and the browser, written in Rust with egui/eframe.
It is one of the Hexa apps, which look and work alike. `README.md` says what it can do.

## Code
- `relay.rs`: the server. `Hub` knows rooms and people but no games; the rest is the network and the website it hands out.
- `server/`: the same `relay.rs` as a library for the Android app, so that phones and TVs can be the server; its own crate with its own `Cargo.lock`. `build.ps1` there
  makes it, `release.ps1 -For android` calls that, and `Relay.java` with `RelayService.java` in `Software\Shared\android` runs it. Test it with `cargo test` in `server`.
- `net.rs`: the player's side, with reconnecting. `PORT` and `VERSION` are here.
- `games.rs`: the list of games, and the first six on the screen. `rules/`: the rules; `snakes.rs` and `party.rs` are from here,
  the others are copies from HexaGames.
- `arena/`: the 3D games. `world.rs`: heroes, things, floors, robots, one step of 1/30 s; `last.rs`, `most.rs`, `race.rs`,
  `skill.rs`: the games, each a `Mini` in `ALL` with `start`, `tick` and `bot`; `render.rs`: the 3D drawing with wgpu (must also
  run on WebGL2); `mod.rs`: what everything looks like, stick and button, the party. The leader sends `{"t":n}` steps, everybody
  sends the stick and button. A new game shows up in the list by itself; change the counts in its tests and here.
- `arena/feel.rs`: sparks, shaking, squashing, large words, and when which sound is played. It compares the world before and after
  a step and must never change it. `sound.rs` computes all sounds and tunes and plays them (cpal, or `web/bridge.js`); tests are silent.
- `hands.rs`: how phones steer (arrows or turning, gas button), the same file as in HexaGames: change both. The sensor is in `web/bridge.js`.
- `drift/`: the drift race from HexaGames, for several players. `rules.rs` and `tracks.rs` are changed copies of its `rules_race.rs` and
  `rules_tracks.rs`, `tools.rs`, `art.rs` and `view.rs` of its drawing; so a change there has to be made here too. Two steps of 1/60 s
  for each beat. Its choices are `Pick`, which goes along in `Start`, as does an own map: `make.rs` makes it (`OwnMap`, kept in `Save::maps`) and
  `Pack` is how it is sent, in whole numbers. A track number after those of `LEVELS` is an own map. Like in `arena/`, the rules use no sine of the system: `turned`,
  `angle` and `fade` stand in for it. It is not part of the parties. `assets/driftrace.rgb` is its picture in the list (252 x 150).
- `party.rs`: the board that the other games share, and their looks. A new game of turns needs `Play` (rules), `Look` (size, cells,
  drawing), a line in `make`, `sign` and `games::ALL`, and its name in the `party_` tests. Keys, touch and TV then work by themselves.
- `ui.rs`: finding a server, the room, the frame around a game. `web.rs` with `web/bridge.js`: the browser and Android.

## Rules
- Every step of a game goes through the relay and comes back to all in one order. Only `apply` changes a game, and it must do
  the same on every device: no clock, no own random numbers, only the seed. Check who sent a step and whether it is allowed.
- In `arena/` the rules may use only `+ - * /` and `sqrt` on numbers, and `sin`, `cos`, `dir` from its `math.rs`: those of the
  system differ between devices. Drawing may use anything.
- The robots must be able to finish each game, but not always the same one first: `every_game_can_be_won` prints what they do.
- A robot's `skill` goes from 0 to 1 (`Level` in `world.rs`), and more must always be better: `hard_ones_are_better` measures it.
  Insane ones also run faster and decide sooner, apart from the games in `CALM`: `insane_ones_are_the_best`.
- The games that need no button have the punch: `FISTS` in `world.rs`.
- Up to 32 (`theme::MOST`) play in every 3D game, so nothing may count on six: place heroes with `ring`, `crowd` or `squeeze`,
  let more things come with `often` and `more`, and use `wide` if everybody has a lane. The tests play all games with 4, 12 and 32.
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
- `tests/arena.rs` draws every 3D game; look at `target/tmp/shots/3d` after changing one.
- `tests/ui.rs` plays with several windows on a real relay and leaves pictures in `target/tmp/shots`.

## Releases
- Releases and the website are made only with `Software\release.ps1`. Raise the version in `Cargo.toml` first.
- Commit every finished change once its tests pass. Push and publish only when asked.
- The `target` folder holds only build output.
- The code is public, under 0BSD (`LICENSE`): commit no private data, addresses or keys. After changing a library or font, run
  `python -X utf8 Shared/licence/make.py <App>` in the `Software` folder, which renews `THIRD-PARTY.txt`.
