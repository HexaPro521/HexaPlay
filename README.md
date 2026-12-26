# HexaPlay

Games to play together, each on their own screen, for Windows, Android phones, Android TV and the browser, written in Rust.

## How to play

1. On one computer, start HexaPlay and choose **Be the server**. Allow it for private networks if Windows asks.
2. Choose **New room**. The room has four letters and a code for the camera of a phone.
3. The others join, in the same network:
   - **Phone, tablet, Mac, anything with a browser:** scan the code, or open the address that is shown.
   - **Android app, Android TV, Windows app:** start HexaPlay. It finds the server by itself; type the four letters.
4. Whoever leads the room chooses a game. A TV only shows the game, until its **I play** is switched on.

| Game | Players | |
|---|---|---|
| Snakes | 2 to 6 | The last one alive wins |
| Blocks battle | 2 to 6 | Two or more rows at once land on the next player |
| Mine hunt | 1 to 6 | One field for everybody: free field 1 point, marked mine 2, a mistake costs 3 |
| Sudoku together | 1 to 6 | A right number gives 1 point, a wrong one costs 1 |
| Chess | 2 | The others watch |
| Four in a row | 2 | The others watch |

Everything works with the arrows and the middle button of a remote control. Back opens the menu.

If somebody drops out, their place is kept: they join with the same name. If the leader drops out, somebody else leads.

## Over the internet

The server only has to be reachable. The safe way is a tunnel, which gives it a secure address, for example with
[cloudflared](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/do-more-with-tunnels/trycloudflare/):

    cloudflared tunnel --url http://localhost:47800

Everybody then opens the `https://...` address it prints, or types it into HexaPlay. Anyone who has the address can use the
server; to enter a room, they also need its letters.

`hexaplay --server [port]` runs only the server, without a window. The normal port is 47800 (TCP, and UDP to be found).

## Limits

- The public website can only connect to servers with a secure `https` address. At home, open the address of the server instead.
- The server knows no accounts and keeps nothing: when it closes, the rooms are gone.
- All players need the same version.

## Build and test

    bash web/build.sh       # first: the server hands out this website
    cargo run --release
    cargo test              # several players on a real server, off-screen; pictures in target/tmp/shots

`..\release.ps1 HexaPlay -For web` and then the other systems make the releases. The rules of chess, four in a row, blocks,
mines and sudoku come from HexaGames.
