# HexaPlay

Games to play together, each on their own screen, for Windows, Android phones, Android TV and the browser, written in Rust.

## How to play

1. On one device, start HexaPlay and choose **Be the server**. That can be a computer, an Android phone or tablet, or an Android TV. Allow it for private networks if Windows asks.
   A browser cannot be the server, and so neither can an iPhone; they can join.
2. Choose **New room**. The room has four letters and a code for the camera of a phone.
3. The others join, in the same network:
   - **Phone, tablet, Mac, anything with a browser:** scan the code, or open the address that is shown.
   - **Android app, Android TV, Windows app:** start HexaPlay. It finds the server by itself; type the four letters.
4. Whoever leads the room chooses a game. A TV only shows the game, until its **I play** is switched on.

## 101 games

### Drift race, for 1 to 32 players

The race from HexaGames, against each other: 24 tracks from 900 m to 7 km, in meadows, deserts, snow, at night and on the red planet.
Whoever leads the room chooses the track, the laps (1 to 10), and whether there are drifting, boost strips, obstacles, crashes and rain,
or the track the other way round. Robots fill the free places.

The gas is always on, and a car gets faster each second until it turns. Before the start, left and right choose one of four cars.

| | Steer | Drift | Brake |
|---|---|---|---|
| Computer | left and right, or A and D | hold space in a curve, let go for a boost | down, or S |
| Phone, arrows | the two arrows on the screen | **Drift** | **Brake** |
| Phone, turning | turn the phone like a steering wheel | **Drift** | **Brake** |
| TV | left and right on the remote | hold OK | down |

*Crash = out*: who crashes is out of the race, and the last one on the road wins. *Only slide*: crashed cars spin and slide
instead of turning over, and take every car they hit with them.

On a phone, two buttons under the card before the start (and two boxes in the menu) choose the way to steer, and whether the gas
is always on or has its own button. Turning needs the Android app: browsers only give the sensor to pages with `https`, and the
page from a server at home has none.

**New map** opens the map builder: drag the points of the road, make them higher or lower, tap the road for more points, ramps (five
sizes) and boosters (strip, gate and jump pad, five speeds), as many as you like, and choose the land, the
hills, the width and the size, up to 2.4 km across. Everybody in the room gets the map when the race starts. It works with a
remote control, too. The device that made a map keeps it.

Who is faster can knock others aside, with a boost even off their wheels. Once the first player is through, the others have 40 seconds.

**Party:** 5 or 10 of the 3D games by lot. Places give 10, 7, 5, 3, 2 or 1 points, and the most points win. With more
than six in a game, the points go down evenly from 13 for the first place to 0 for the last.

### 78 in 3D, for 1 to 32 players

Everybody plays at the same time. **Players and robots** in the room sets how many people play at the most and how many robots
join, up to 32 together; people who find no place watch. On *Automatic*, robots fill the places up to four (six if there are more
than four). A robot goes on for somebody who leaves.
The robots are *easy*, *normal*, *hard*, *extreme*, *insane* or *mixed*. Insane ones also run and drive faster than people. Every game explains itself before it starts. They need only a stick and one button:

| | Stick | Button |
|---|---|---|
| Computer | arrow keys or WASD | space, Enter or a click |
| Phone | left thumb, anywhere | right thumb, anywhere |
| TV | arrows of the remote | OK |

In 18 games where the button had nothing to do, it punches whoever stands in front: off the edge, into the traffic, away from the
coins. Hits shake the picture (and the phone), and there are sounds and music, all computed by the program itself. *Sounds* and
*Music* can be turned off at the start and in the menu. With "less motion" set in the system, nothing shakes.

- **The last one wins:** Ball bash, Ice sumo, Falling floor, Colour call, Sweeping bar, Jump rope, Meteor shower, Cannon alley, Pass the bomb, Hole in the wall, Tipping plate, Rising lava, Angry bull, Falling chairs, Ghost tag, Laser grid, Rolling log, Storm, Snowball fight, Bomb maze, Tank battle, Six goals, Unlucky plate.
- **The most points:** Coin rain, Paint the floor, Keep the crown, Moving spotlight, Sheep herding, Gem thieves, Whack the mole, Only your colour, Treasure hunt, Football, Pop the balloons, Shooting gallery, Space rocks, Bumper cars, Snowball rolling, Hungry frogs, Dot maze, Duck parade, Skydive, Steal the tail, Cross the road.
- **Races:** Button sprint, Hurdles, Obstacle run, Tower climb, Downhill slalom, Kart race, Rowing, Red light, green light, Flap, Invisible bridge, Which door?, Maze race, River crossing, High wire, Moon landing, Coconut climb, One or two?.
- **Skill, timing and memory:** Stop the clock, High striker, One more breath, Copy the dance, High noon, Arrow beat, Block tower, Hoops, Gone fishing, How many?, Three cups, Bowling, Archery, Long jump, Curling, Tug of war, Odd one out.

### 22 board and puzzle games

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

In board games for two, the others watch. If somebody leaves a board game of three or more, their turns are skipped after a moment.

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
- The 3D games run at the speed of the leader's device: let a fast one lead. On a slow device they are drawn less sharply.

## Build and test

    bash web/build.sh       # first: the server hands out this website
    cargo run --release
    cargo test              # several players on a real server, off-screen; pictures in target/tmp/shots

`..\release.ps1 HexaPlay -For web` and then the other systems make the releases. The rules of chess, four in a row, blocks,
mines and sudoku come from HexaGames.

## Licence

HexaPlay is free and open source under the [BSD Zero Clause License](LICENSE): use it, change it, share it or sell it, for any
purpose. Naming the author is welcome, but not needed. Libraries and fonts by other people keep their own licences, which are
in [THIRD-PARTY.txt](THIRD-PARTY.txt); pass that file on with the app.
