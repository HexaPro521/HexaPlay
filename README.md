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
| Snakes | 2 to 6 | Arrow keys or swiping. Do not hit the walls or anybody. |
| Light trails | 2 to 6 | Arrow keys or swiping. Do not hit the walls or any trail. |
| Blocks battle | 2 to 6 | Arrows move and turn, Enter drops. On a phone: wipe, tap to turn, flick down. |
| Quick sums | 1 to 6 | Everybody at once. Choose the right answer first. |
| Guess the word | 1 to 6 | A right letter gives points and another turn. |
| Snakes and ladders | 2 to 6 | Roll the die. A six rolls again. |
| Five dice | 1 to 6 | Roll, choose dice to keep, roll again. Then choose a line for the points. |
| Lucky fifty | 2 to 6 | Add up your rolls, but a one loses them. 50 points win. |
| Pairs | 1 to 6 | Turn two cards. A pair gives another turn. |
| Dots and boxes | 2 to 4 | Draw a line. Who closes a box gets it, and draws again. |
| Mine hunt | 1 to 6 | Free field 1 point, marked mine 2, a mistake costs 3. |
| Sudoku together | 1 to 6 | A right number gives 1 point, a wrong one costs 1. |
| Chess | 2 | Choose a piece, then where it goes. |
| Checkers | 2 | Choose a piece, then where it goes. Who can take has to. |
| Battleships | 2 | Choose where to shoot. A hit shoots again. |
| Reversi | 2 | Enclose pieces to turn them. The most pieces win. |
| Four in a row | 2 | Choose a column. |
| Five in a row | 2 | Five of yours in a line win, also slanting. |
| Hex | 2 | Connect the two sides that have your colour. |
| Mancala | 2 | Choose one of your pits. End in your store to go again. |
| Colour flood | 2 | Choose a colour to take the fields next to yours. |
| Noughts and crosses | 2 | Three of yours in a line win. |

In games for two, the others watch. If somebody leaves a game of three or more, their turns are skipped after a moment.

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
