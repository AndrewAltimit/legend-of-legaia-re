# Playing online

Several players can walk around the same town, chat, and play poker, Grid
Duel, golf, a race or prop hunt together. One player hosts with the desktop
game, and the others join from the desktop or the browser. Online play is an
addition of the port; the original game has none.

## Hosting and joining

1. The host presses `Tab` in the desktop game, or **Play online** in the
   launcher, and chooses *Host a room*. The room screen shows the address and
   the room code.
2. Other desktop players open the same screen, enter the address, the room
   code and a name, and press *Join*.
3. Browser players open **Online** in the tools of the [play
   page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html), enter
   the address as a WebSocket URL (`ws://192.168.1.4:7462/`), the room code
   and a name, and press Join.

![The Multiplayer screen: a menu with Host on port 7462, Host a room focused, Address, Room code, Name, Join and Close, a help box saying to host a room and share its address and code, or to type the host's before joining, and a controls line](../../site/img/desktop/port-multiplayer.jpg)

Both versions remember the last address and your name. Every room has a new
code. The last line of the desktop screen shows the release you are running,
so that you can check that everyone has the same one. A browser can join a
room but cannot host one.

### Joining from the published site

A page served over `https://`, such as this site, can only connect to `wss://`
addresses, and the host's server does not support TLS. To let players join
from the published site, put the server behind a TLS reverse proxy that
forwards the WebSocket upgrade. A page served locally over `http://` can
connect to `ws://` directly.

### From a terminal

```bash
# Host: runs the room server inside the window, on port 7462 by default.
legaia-engine play-window --disc "$LEGAIA_DISC_BIN" --host --name Vahn
# Join from another machine on the network (address and room code from the
# host's room screen).
legaia-engine play-window --disc "$LEGAIA_DISC_BIN" --join 192.168.1.4:7462 --room K7QX2M --name Noa
```

`--name` replaces the remembered name. `legaia-relay --bind 0.0.0.0:7462`
hosts rooms without a game window. It comes with a source build, not with the
release.

## The room screen

`Tab` opens the room screen, and so does the backquote key in a room or the
Room button on the play page. It shows the room code, the address, and the
players with their seat colour and whether they are ready. Guests press Ready.
When every seated guest is ready, the host chooses a game and presses Start.
The screen also has emotes, quick chat, Leave and Close.

To chat on the desktop, press `T` on the room screen, type a line and press
Enter. On the play page, use the chat box in the Online panel. When the screen
is closed, a small panel shows the room, its players and the latest messages.

In the world, you see the other players as their party leaders, walking where
they walk. In a town, the host can start **Prop hunt here**: hiders turn into
one of the scene's props, and the hunter tags props with Cross. A wrong guess
costs health. If an expansion pack has trading cards, players can trade them
one for one.

## Games

The host chooses from the modes of the loaded expansion pack, or from the
built-in practice set without a pack. Your own place is marked "You". Start
during a game asks to leave, which ends the game for everyone. Online games
give no coins, gold or cards.

| Game | How it runs | Effect |
|---|---|---|
| Golf, racing, prop hunt | Lockstep | Every player's computer runs the game from everyone's button presses. If a player's connection stalls, the game waits and names them. If they disconnect, the computer plays for them. |
| Poker, Grid Duel | On the host | Only the host runs the table, so nobody receives another player's hole cards before the showdown. The game ends if the host leaves. |

[Netplay](../subsystems/netplay.md) describes both methods.

## Party night

A party night is a series of short rounds with one scoreboard: a golf hole, a
few poker hands, one lap, a Grid Duel ladder or a prop hunt round. The host
chooses it at the top of the Game row: **Practice Night** without a pack, or
**Tower Game Night** with the sample pack.

- Between rounds, a card shows the next round, the standings and the points
  from the last round.
- The last round counts double, a wager round puts part of everyone's points
  in a pot, and on some nights the player in last place chooses the next game.
  At the end, each player gets a prize in their own game (gold, boosters).
- A player who disconnects keeps their score, and the computer finishes the
  round. If a round goes out of sync, it does not count and the night
  continues.
- A player who joins during the night watches the rest.
- The number keys `1` to `5` send a reaction (wave, cheer, bow, dance, laugh),
  also during a round. A number that is assigned to a button keeps that
  function. With the default keys, `1` and `2` are L2 and R2, so the reactions
  are on `3`, `4` and `5`.

Alone, you can play Tower Game Night against three computer players at the
games-room table on the sample pack's fifth floor. See [expansion game
modes](../subsystems/expansion-modes.md) for the rules and
[netplay](../subsystems/netplay.md) for how it works online.

## Requirements and limits

- Everyone needs the same release of the port and the same expansion pack, or
  none. The room refuses a player who does not match and names both releases.
  A desktop release and the play page of the same release can play together. A
  build from source, or the site between releases, is a development build, and
  can join only other development builds.
- Use the USA disc. The room does not check which disc each player loaded, and
  mixing it with a French, German, Italian or Spanish disc is untested.
- Only the characters are shared while you walk around, and they do not block
  each other. Battles, doors, dialogue and story progress belong to each
  player.
- Play with people you trust. The room code is the only protection, the
  connection is not encrypted unless you use a TLS proxy, and the host
  controls the games that run on their computer.
