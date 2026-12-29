# Items, stats and equipment

This page describes oversights in how the game handles items, stat boosts and equipment, each traced
through the executable and overlays. Five were reported by players and three were found by this
project. Every claim is read from instructions or decoded from disc bytes. Three cases were also
observed in a running game, captured on a poked state as their sections describe: the Speed Elixir
case, the enemy-item case and the Equip preview. The others have not been run, and each section says
which parts are proven and which are predicted from the code. All sections read the USA build; the
Elixir and coin-vendor sections also read the Japanese and French builds.

Images and bases used on this page:

| Name | Image | Load base |
|---|---|---|
| SCUS | `SCUS_942.54` | `0x80010000` |
| field | PROT entry 0897 | `0x801CE818` |
| battle | PROT entry 0898 | `0x801CE818` |
| menu | PROT entry 0899 | `0x801CE818` |
| arena | PROT entry 0977 | `0x801CE818` |
| cast 0945 | PROT entry 0945 | `0x801F69D8` |
| Japanese executable | `SCPS_100.59` | `0x80010000` |
| Japanese PROT 0898 / 0899 | the same entries on the Japanese disc | `0x801D05C8` |
| French executable | `SCES_019.44` | `0x80010000` |
| French PROT 0898 / 0899 | the same entries on the French disc | `0x801CF0A8` |

The Japanese build is a separate compile, so its routines are at different code addresses and its
globals at different RAM addresses. For every routine cited here the French build is the USA code
relocated. An address with no build named is a USA address.

Addresses used in several sections:

- The game-state window starts at `0x80084140`. Character record `n` is `0x80084708 + n*0x414`, which is window
  `+0x5C8 + n*0x414`. A window displacement of `+0x6E4` is record `+0x11C`, `+0x75E` is record `+0x196`, `+0x6BC` is
  record `+0xF4`. Record layout: [`save-record.md`](../../formats/save-record.md).
- Battle actors are reached through the pointer table at `0x801C9370` (seats `0..2` party, `3..7` monsters). The battle
  context pointer is the word at `0x8007BD24`.
- A system flag `idx` is bit `0x80 >> (idx & 7)` of byte `0x80085758 + (idx >> 3)`. `FUN_8003CE08` sets, `FUN_8003CE34`
  clears, `FUN_8003CE64` tests.
- The bag is `(id, count)` byte pairs at `0x80085958` (window `+0x1818`).

## Speed Elixirs and void turns (stat boost overflow)

**Status:** explained
**Reported as:** stacking Speed Elixirs in battle makes the turn-order number go negative; the character stops getting
turns and "void turns" appear, where the camera swings to a spot where nobody stands and nothing happens. A dead enemy
can take a turn, and the game can freeze (community report).

This entry is about Elixirs used in battle, especially on Speed. A Speed Elixir or a Wonder Elixir
multiplies a character's battle Speed by 1.2, and nothing stops a second, tenth or twentieth one
from doing it again. On the USA disc the Speed stat does not overflow, because it stops at 65,535.
The overflow is in the number that the game rolls from Speed every round to decide who acts next.

That turn-order number is kept in 16 bits. The routine that picks the next fighter checks the seats
in order and remembers the best number so far, but it reads the remembered number as *signed* and
each new candidate as *unsigned*. A number of 32,768 or more therefore beats everything when it is
the candidate and then reads as negative when it is the remembered best, so the next seat replaces
it, even a seat whose number is zero.

This has two effects. The over-boosted character can never be picked, and neither can anyone seated
before them, because the big number replaced each of theirs. The round still has one turn per living
fighter, so the turns of those characters go to the later seats. Once those have all acted their
numbers are zero, every remaining seat ties at zero, and the game picks one of them at random
without checking whether anyone is there. An empty enemy slot gives the **void turn**: the camera
shows a spot with nobody in it and the turn ends at once. A fighter who has already acted gets a
second action. A defeated enemy's slot can be picked the same way.

The effect occurs only within a range. From an ordinary Speed it takes roughly 16 to 26 Elixirs on
one character to reach it, and a few more end it again. Once Speed is at its limit of 65,535 the sum
wraps round to an ordinary positive number and the character acts first.

The mechanism is read from the instructions and was then observed in a running game, captured on a
poked state: Speed or the turn-order number was written directly in an emulator, without using
Elixirs. The freeze was reproduced the same way: a defeated enemy that had attacked before it fell
gets a void turn, replays its old attack, and waits without end for a walk-in that never starts
([below](#the-freeze-a-fallen-enemys-replayed-attack)).

### Mechanism

1. **The boost.** Speed Elixir (`0x8D`, tier 1) and Wonder Elixir (`0x8E`, tier 4) are effect class
   7, case `0x80041464` of the item applier `FUN_800402F4`. Each does `x += x / 5` on both halfwords
   of the actor's Speed pair, `+0x164` (working) and `+0x166` (base), and stores `0xFFFF` when the
   sum is larger. There is no "already boosted" check, so `N` uses give `SPD * 1.2^N`, floored at
   each step. The round reset copies base to working, and both were boosted, so the value lasts the
   whole battle.

   ```text
   800414d8  lhu v1,0x164(a0)        ; SPD
   800414e4  multu v1,v0             ; * 0xCCCCCCCD, then srl 2: v1 / 5
   800414f8  addu s1,v1,v0
   800414fc  sltu v0,a2,s1           ; a2 = 0xFFFF
   80041500  bne v0,zero,0x80041510  ; over: store 0xFFFF
   ```

2. **The key.** Once per round `FUN_801DA780` in PROT entry 0898 rolls every fighter's turn-order
   key at actor `+0x16C`:

   ```text
   801da800  lhu a0,0x164(a1)        ; SPD
   801da840  addu a0,a0,v1           ; + rand() % (SPD/2 + 1)
   801da844  addiu a0,a0,1
   801da84c  sh a0,0x16c(a1)         ; 16-bit store, no ceiling
   ```

   `key = (SPD + rand() % (SPD/2 + 1) + 1) & 0xFFFF`. The adjustments that follow are 16-bit too (`lhu` / `sh`): the
   wounded bonus, the halving under Slow at `0x801DA908`, and `+0x1000` for Speed Chain at `0x801DAA08`.
3. **The picker.** `FUN_801DABA4` picks the next actor in the loop at `0x801DAC7C..0x801DAD60`. It
   starts with seat 0's key as the running maximum and goes through seats 1 to 6:

   ```text
   801daca4  sll v0,a1,0x10
   801daca8  lhu v1,0x16c(v1)        ; candidate key, zero-extended
   801dacac  sra v0,v0,0x10          ; running maximum, sign-extended
   801dacb0  slt v0,v0,v1            ; (signed) max < (unsigned) candidate?
   801dad60  sb v0,0x274(a1)         ; the chosen seat
   ```

   When the test passes the candidate becomes the maximum and the tie list restarts with that seat; when the two are
   equal (`0x801DACD8`) the seat joins the tie list; the result is a random member of the list (`jal rand` at
   `0x801DAD0C`).
4. **What a key of `0x8000` or more does.** As a candidate it is read as `32768..65535` and always
   passes the test, so every earlier seat loses the maximum to it. As the running maximum it is read
   as negative, so the next seat always replaces it, regardless of that seat's key, and the equality
   test never matches it. A seat with such a key is never the result unless it is seat 6, the last
   one checked.
5. **Who gets the freed turns.** The later seats act in key order as usual, and each key is zeroed
   as its turn starts. After that the maximum becomes 0 at the first seat behind the over-boosted
   one, every further seat with key 0 ties, and one of them is picked at random. The loop has no HP
   test, no "is this slot populated" test and no "key is not zero" test; the loop before it only
   zeroes the keys of fallen fighters.
6. **The void turn.** The turn-start code of the action state machine `FUN_801E295C`
   (`0x801E2C50..0x801E2D54`) takes the seat from `ctx[+0x274]` without a check: it loads the actor
   pointer from `0x801C9370[seat]`, zeroes its key and calls the camera framing routine
   (`jal 0x801d5854` with the seat in `a0`). The unused seats of a short enemy row still have
   allocated, zero-filled actor records, so the camera shows an empty seat and the turn ends
   immediately.
7. **The freeze.** A defeated enemy's record is not zero-filled: its queue still has the last action
   it took. The start state `0x0C` reads that category like any other, so a fallen enemy whose last
   action was an attack (`+0x1DE = 3`) enters the approach (`0x14`) and the short step (`0x19`),
   which waits for the range metric `FUN_8004E2F0` to read zero. The fallen body stages its walk
   clip (`+0x1DA = 1`) but never commits it: it stays on clip 0, invisible (colour word 0, tint
   `0xFF`), where it fell, so the distance does not get smaller and `0x19` never exits. A fallen
   enemy that never acted has category `0`, and its turn ends like that of an empty seat.

How Speed maps to the key, from the formula in step 2 (the wounded bonus and Speed Chain move the
limits slightly up, Slow halves the key):

| Battle Speed | Stored key | Result |
|---|---|---|
| below 21,845 | always below `0x8000` | normal turn order |
| 21,845 to 32,766 | `0x8000` or more on some rolls | locked out on those rounds |
| 32,767 to 43,689 (`0x7FFF..0xAAA9`) | always `0x8000` or more | locked out every round |
| 43,690 to 65,534 | `0x8000` or more unless the sum passes `0xFFFF` and wraps | locked out on fewer and fewer rounds |
| 65,535 (the USA ceiling) | `rand() % 0x8000`, always below `0x8000` | acts first |

Number of Speed or Wonder Elixirs used on one character (calculated from step 1):

| Battle Speed at the start | First use that can lock out | First use that always does | Use that reaches 65,535 |
|---|---|---|---|
| 200 | 26 | 29 | 32 |
| 331 | 24 | 26 | 30 |
| 500 | 21 | 23 | 27 |
| 999 | 17 | 20 | 23 |
| 1254 | 16 | 18 | 22 |

### The Japanese and French builds

The picker is the same in all three builds: the Japanese compare is at `0x801DE048..0x801DE080` and
the French one at `0x801DB524..0x801DB55C`, instruction for instruction the USA loop. The key roll
is the same code too (Japanese `0x801DDBFC` onward).

The Elixir code differs. The Japanese executable `SCPS_100.59` has no upper limit: its class-7 case
(`0x800425F0..0x8004295C`) ends every pair of every tier with a plain 16-bit store.

```text
80042608  lhu v0,0x164(a0)
8004261c  srl v0,v0,2             ; after the multiply: v0 / 5
80042620  addu v1,v1,v0
80042624  sh v1,0x164(a0)         ; no compare
```

On the Japanese disc the boosted stat wraps to a small number once it passes 65,535: an Attack of
300 becomes 59,077 on the twenty-ninth Power Elixir and 5,356 on the thirtieth. The USA code
(`0x800414D8` onward) and the French code (`0x80041E24` onward) both have the `0xFFFF` limit. The
localisation fixed the stat wrap but did not change the picker.

### Captures

Observed in PCSX-Redux on the unpatched USA disc, in a battle of three party members (seats 0 to 2,
Speed 331, 364 and 310) against one enemy in seat 3, with seats 4 to 6 empty. Every member queued a
plain attack through scripted pad presses. These are captures on a poked state: either Speed
(`+0x164` and `+0x166`) was written at the entry of `FUN_801DA780`, or the key was written at the
first command menu. No Elixir was used, so the Elixir code did not run in these captures.
Breakpoints logged the sum before the store at `0x801DA84C` and the tie list and result at
`0x801DAD60`.

| What was poked | Keys, seats 0 to 3 | Turns observed |
|---|---|---|
| nothing (control) | `01ED 0186 0140 0094` | seats 0, 1, 2, 3 |
| seat 0 Speed `0xFFFF` | sum `0x146A9` stored as `46A9` | seat 0 acts first; an ordinary round |
| seat 1 Speed `0x8000` | `01ED A9E5 0140 0094` | seat 2, seat 3, seat 5 (empty: a void turn), seat 2 a second time |
| seat 0 Speed `0xFFFF`, seat 1 Speed `0x8000` | `46A9 A9E5 0140 0094` | seat 2, seat 3, seat 5, seat 6 (both empty) |
| seat 0 key `0xA9E5`, written at the first menu | `A9E5 021C 0191 0095` | seat 1 (already chosen when the key was written), seat 2, seat 3, seat 5 (empty) |

In every run the round lasted four turns for four living fighters, regardless of who took them. In
the third and fourth runs seats 0 and 1 never acted, and in the fourth seat 0 got no turn although
it had the largest positive key in the battle. In the third run seat 2's second turn played its full
attack again. In the last run seat 0 never acted, and the draw that landed on seat 5 was logged with
a tie list of seats 1 to 6.

### Permanent stat items are not affected

The permanent stat items are Honey (`0x65`), Miracle Water (`0x6D`) and the six Waters
(`0x82..0x87`). They cannot cause an overflow. They are effect class 6, case `0x8004112C` of the
same applier, and every tier adds a small amount to a 16-bit stat in the character record and
immediately compares the result with an upper limit:

```text
800411e8  lhu v0,0x6ec(v1)      ; record +0x124, ATK
800411f0  addiu v0,v0,0x4
800411f4  sh v0,0x6ec(v1)
800411fc  sltiu v0,v0,0x3e8     ; below 1000?
80041200  bne v0,zero,<exit>
8004120c  _sh v0,0x6ec(v1)      ; otherwise store 999
```

The largest value that exists before the compare is `1003` (`10015` for HP). The item menu then
rebuilds the live stats (`jal 0x80042558` at `0x801D8540` in PROT entry 0899), which applies the
limits again at `0x80042C0C..0x80042CE0`, and the usability check `FUN_8003FB10` greys a Water out
at the limit before the applier runs. The Japanese code (`0x800420F4`, tier table `0x80015814`) and
the French code (`0x80041A9C`) have the same thirteen compares with the same limits. A menu figure
above 999 is the stored stat plus equipment, summed for display.

Two related details are separate from this report. The battle stats are never read as signed, so an
Attack or Speed at its limit does not turn negative; only the key has the sign problem, and it is
sign-extended with `sll` / `sra`, not with a signed load. The enemy self-buff Jugger Power (cast
`0xBA`, PROT entry 0945) adds a quarter to ten stat halfwords at `0x801F6DA0..0x801F6E34` without a
limit, which would make the caster's own stats small after enough casts; it is an enemy move and is
not related to Elixirs.

### What the port does

The port reproduces the overflow up to the pick. `World::apply_buff_item` raises both Speed
halfwords through `buff_ramp` with its `0xFFFF` limit, `seed_initiative` builds the key with 16-bit
`wrapping_add`, and `initiative_tie_pick` keeps the mixed-sign compare (tested by
`a_key_of_0x8000_or_more_never_wins`), so the over-boosted character and the seats before it lose
their turns as in retail. It does not reproduce the void turn: if the draw picks a used key,
`World::next_combatant_by_initiative` returns `None`, and the battle loop ends the round there
instead of giving that seat a turn. An empty slot, a fallen enemy or a fighter who has already acted
therefore never gets a turn. The freeze therefore cannot happen in the port.

### Addresses

| Address | Image | What | Evidence |
|---|---|---|---|
| `0x800402F4` | SCUS | item applier; class jump table `0x80014FA0` | disassembly |
| `0x80041464` | SCUS | class 7 arm (Elixirs); Speed pair `0x800414D8..0x80041568`, ceiling `0xFFFF` | disassembly |
| `0x800425F0` | `SCPS_100.59` | Japanese class 7 arm, through `0x8004295C`; no ceiling | disassembly |
| `0x80041E24` | `SCES_019.44` | French Elixir arithmetic, with the `0xFFFF` ceiling | disassembly |
| actor `+0x164`, `+0x166` | RAM | battle Speed, working and base | disassembly |
| actor `+0x16C` | RAM | turn-order key, 16 bits | disassembly |
| `0x801DA780` | PROT 0898 | key seed; store at `0x801DA84C` | disassembly |
| `0x801DA84C` | PROT 0898 | sum `0x146A9` stored as `0x46A9`; `0xA9E5` stored from Speed `0x8000` | capture (poked Speed) |
| `0x801DA908`, `0x801DAA08` | PROT 0898 | Slow halving and Speed Chain `+0x1000`, both 16-bit | disassembly |
| `0x801DABA4` | PROT 0898 | next-actor picker; compare `0x801DACA4..0x801DACB0` | disassembly |
| `0x801DAD60` | PROT 0898 | result store to `ctx[+0x274]`; empty seats 5 and 6 drawn, seat 2 drawn twice | capture (poked Speed or key) |
| `0x801E2C50` | PROT 0898 | turn start, through `0x801E2D54`: seat taken unchecked, camera call | disassembly |
| `0x801C9370` | RAM | actor pointer table indexed by seat | disassembly |
| `0x801DDBFC` | Japanese PROT 0898 | key seed, same code | disassembly |
| `0x801DE048` | Japanese PROT 0898 | picker compare, through `0x801DE080` | disassembly |
| `0x801DB524` | French PROT 0898 | picker compare, through `0x801DB55C` | disassembly |
| one turn per seated fighter, minus the skipped | PROT 0898 | `0x801E679C..0x801E67E4`: the end-of-action check increments the turn cursor `ctx[+0x1A]` and continues the round while it is below `ctx[+0] + ctx[+1] - ctx[+0x25]` (party seats plus monster seats, minus the fighters the order dropped without acting) | disassembly |
| `0x801F69D0` | RAM | turns begun this round: zeroed at `0x801E2ABC` and `0x801E2E08`, incremented by the seed arm at `0x801E2C24..0x801E2C38`; its one read (`0x801E2B9C`) tests it against zero to pick the wait arm's camera yaw step, so it does not hand out turns | disassembly |
| a defeated enemy taking a turn | - | the tie list admits any key-0 seat; not captured | community report |
| the freeze | PROT 0898 | a fallen enemy's void turn replays its last attack and waits in the short step `0x19` | capture (poked Speed and HP) |
| `0x8004112C` | SCUS | class 6 arm (permanent stat-up); tier table `0x800151B0` | disassembly |
| `0x80041178` | SCUS | tier 0 Life Water: record `+0x11C` `+16`, ceiling `0x270F` | disassembly |
| `0x800411C4` | SCUS | tier 1 Power Water: `+0x124` `+4`, ceiling `0x3E7` | disassembly |
| `0x800413F4` | SCUS | tier 2 Guardian Water: `+0x126` and `+0x128` `+4`, ceiling `0x3E7` | disassembly |
| `0x80041210` | SCUS | tier 3 Swift Water: `+0x12A` `+4`, ceiling `0x3E7` | disassembly |
| `0x8004125C` | SCUS | tier 4 Wisdom Water: `+0x12C` `+4`, ceiling `0x3E7` | disassembly |
| `0x800412A8` | SCUS | tier 5 Magic Water: `+0x11E` `+8`, ceiling `0x3E7` | disassembly |
| `0x800412F4` | SCUS | tier 6 Honey / Miracle Water: `+4` to eight fields, AGL ceiling `0x118` | disassembly |
| `0x800420F4` | `SCPS_100.59` | Japanese class 6 arm (tier table `0x80015814`), same ceilings | disassembly |
| `0x80041A9C` | `SCES_019.44` | French class 6 arm, same ceilings | disassembly |
| `0x8003FB10` | SCUS | usability check that greys an item with no valid target | disassembly |
| `0x80042558` | SCUS | live-stat rebuild; clamps `0x80042C0C..0x80042CE0` | disassembly |
| `0x801F6DA0` | PROT 0945 | Jugger Power stat block, through `0x801F6E44` | disassembly |

### Scope

Which party members lose their turns depends on the seat of the over-boosted one, because the picker
checks the seats in order:

| Over-boosted seat | Never picked while the key is `0x8000` or more |
|---|---|
| 0 (first party member) | seat 0 |
| 1 | seats 0 and 1 |
| 2 | seats 0, 1 and 2: the whole party |

The enemies are in the later seats and always act. The freed turns are drawn from the seats behind
the over-boosted one, so with seat 2 over-boosted every extra turn goes to an enemy slot: a living
enemy acting again, an empty slot or a fallen one.

The Wonder Elixir boosts Speed along with three other pairs (Attack, both defences, and `+0x168/+0x16A`, which is
Intelligence), so it counts toward the same total as the Speed Elixir. The Power and Shield Elixirs pin their stats at
65,535 on the USA and French discs with no known side effect; on the Japanese disc those stats wrap.

### Verifying it

- On a poked state: at the entry of `0x801DA780`, write `0x8000` to `+0x164` and `+0x166` of the party member in seat
  1. A breakpoint at `0x801DA84C` shows `a0` between `0x8001` and `0xC001`; a breakpoint at `0x801DAD60` never shows
  seat 0 or seat 1 as the result, and shows an empty seat once seats 2 and up have acted.
- Unpoked: use Speed Elixirs on one character until the count in the table above is reached and watch the same two
  breakpoints. This has not been done.
- The permanent items: set Vahn's stored ATK (`0x8008482C`) to `0x03E6` and use a Power Water. It reads back `0x03E7`,
  and at `0x03E7` the menu refuses the item.

<a id="the-freeze-a-fallen-enemys-replayed-attack"></a>

### The freeze: a fallen enemy's replayed attack

Captured with the [forced-battle probe](../../tooling/pcsx-redux-automation/probe-traps.md#the-forced-formation-battle-probe) on
`battle_rugi_barra_strike` (fingerprint `0ec4d555...`, a random `rugi` fight against two Barra and a
Slippery reached in play, three party members). Poked: party HP restored at each round prompt; the second Barra (seat
4) set to 1 HP and killed by an injected Aluru on round 3, after it had attacked on rounds 1 and 2; seat 2's Speed
pair held at `0x8000` from round 4. Command: `forced_battle.py --state battle_rugi_barra_strike --inject
0:2:0x8E:4:1:3 --inject-poke s4+0x14C/2=1 --learn 0:0x8E:9 --hold-round 4 --hold s2+0x164/2=0x8000 --hold
s2+0x166/2=0x8000`.

From round 4 the party never acts; the turns go to seats 3, 5, the empty seat 6 (void turns that end
at once) and, in round 5, to the fallen seat 4. Its queue still reads its last action, an attack on
seat 2 (`+0x1DE = 3`, `+0x1DD = 2`). The turn runs `0x0C`, `0x14`, `0x19` and stops: `ctx[+0x07]`
reads `0x19` for the remaining 12,000 vsyncs of the run, the countdown `ctx[+0x6D8]` frozen at 6,
the fallen Barra at 0 HP, colour word 0, clip 0 with the walk clip staged and never committed, about
1,700 units from its target. That is the reported freeze. Grade `capture` (poked Speed, HP and an
injected kill).

A first run that killed the same Barra before it had acted ran thirteen rounds with five void turns on its seat and
seven on the empty one, and never stopped: its queue read category `0`.

### Open questions

- A played reproduction, with real Elixirs in place of written values, and a fallen enemy whose last action was a
  spell (its replayed cast was not run).

## Story equipment removal skips the re-check

**Status:** explained
**Reported as:** when the plot takes a piece of equipment off a character, its bonus keeps working until something else
re-checks equipment.

An accessory's effect is not looked up each time it is needed. One routine calculates it in advance
and stores it in each character record: it rebuilds an "ability bitfield" and the live stat block
from the contents of the eight equipment slots. Battle, the encounter roll and the menus all read
this stored copy.

The script instruction the story uses to take an item away tries the bag first. If the item is not
in the bag because it is being worn, it empties the equipment slot directly. It does not call the
rebuild routine, so the stored copy still says the item is worn.

The game has a second script instruction that writes an equipment slot and *does* run the rebuild;
it is used when a Ra-Seru changes form. The take-item instruction does not use it.

How long the old bonus lasts is only partly traced: it ends at the next event that runs the rebuild.
A scene change is certain to do it.

### Mechanism

1. **The rebuild.** `FUN_80042558` runs over three records. For each it zeroes the ability words
   `+0xF4..+0x100` (`0x800425EC..0x800425F8`), copies base stats to live, goes through slot bytes
   `+0x196..+0x19D` (`0x80042620..0x8004270C`) setting bit `index` for every item whose passive
   index is below `0x40`, applies the percentage boosts for those bits (`0x80042994..0x80042C08`),
   applies the limits, and ORs the words into the party-wide mask at `0x80074358`
   (`0x80042D38..0x80042D88`). Index space:
   [`accessory-passive-table.md`](../../formats/accessory-passive-table.md).
2. **It runs only on certain events.** Every reference to `0x80042558` on the disc is a `jal`, and
   none is in the battle overlay. The callers are listed under Scope.
3. **Taking the item.** Field-VM op `4C 52 <item>`, handler `0x801E1ABC` in PROT entry 0897:

   ```text
   801e1ac4  lbu a0,1(s6)              ; item id
   801e1ac8  jal 0x80042310            ; remove one from the bag
   801e1ad8  li v1,0x100
   801e1adc  bne v0,v1,0x801e00b8      ; found in the bag: done
   801e1ae8  jal 0x800430ac            ; not in the bag: unequip it
   801e1af0  j 0x801e3628              ; exit, with no jal 0x80042558
   ```

   `FUN_800430AC` goes through the members currently in the party and slots 5..7 of each (record
   `+0x19B..+0x19D`, the three accessory slots), zeroes the first byte that matches
   (`sb zero,0x196(v1)` at `0x80043108`) and returns. Its one caller on the disc is `0x801E1AE8`.
4. **The instruction that does rebuild.** Field-VM op `0x3B`, handler `0x801E07DC`, takes
   `(character << 4 | slot, value)`, stores the value with `sb v1,0x75e(v0)` at `0x801E0814` (record
   `+0x196 + slot`) in the delay slot of `jal 0x80042558` at `0x801E0810`. Scripts use it for
   Ra-Seru stage changes (`3B 03 03`, `3B 12 0B`, `3B 23 13`).
5. **Readers of the stored copy.** The battle damage kernels read the record's ability words
   directly, battle load copies the live stat block, and party-wide passives are tested through the
   global mask ([`battle-formulas.md`](../../subsystems/battle-formulas.md)).

### What the port does

The port reproduces the skipped re-check. Its `4C 52` handler (`FieldHostImpl::take_item`) falls
back to `party_unequip_accessory_by_id` and calls no rebuild, while op `0x3B` (`set_equip_slot`)
calls `World::refresh_party_ability_bits`. As on retail, the next scene load ends it: the MAN
loader's rebuild (`World::man_load_equipment_rebake`, `0x8003B2B8`) runs on every field and
world-map entry. One thing differs: the port also re-derives the bits at every battle entry
(`World::seed_party_battle_stats`, which adds the equipment to the battle stats there), so in a
battle fought before the next scene load the port does not keep the old passive that retail would
keep.

### Addresses

| Address | Image | What | Evidence |
|---|---|---|---|
| record `+0x196..+0x19D` | RAM | equipment slots; `+0x19B..+0x19D` are the accessories | disassembly |
| record `+0xF4..+0x103` | RAM | ability bitfield, four words, bit = passive index | disassembly |
| record `+0x104..+0x11A` | RAM | live stats; base at `+0x11C..+0x12C` | disassembly |
| `0x80074358` | SCUS | party-wide ability mask, four words | disassembly |
| `0x80042558` | SCUS | the bake (stat and ability rebuild) | disassembly |
| `0x801E1ABC` | PROT 0897 | op `4C 52` take-item arm, through `0x801E1AF4` | disassembly |
| `0x80042310` | SCUS | bag remove; returns `0x100` when the item is absent | disassembly |
| `0x800430AC` | SCUS | unequip by id, 36 instructions, no rebuild | disassembly |
| `0x801E07DC` | PROT 0897 | op `0x3B` equipment-slot write with rebuild | disassembly |
| `0x8003B2B8` | SCUS | rebuild call inside the scene-entry init `FUN_8003AEB0` | disassembly |
| `0x801D6DA8` | PROT 0897 | `FUN_801D6704` calling `FUN_8003AEB0` on every field scene entry | disassembly |
| `0x80024378` | SCUS | save-screen driver reloading the field overlay without a scene init | disassembly |

### Scope

Decoding every `4C 52` site on the disc with the opcode census
([`field-op-census.md`](../../tooling/field-op-census.md)) and keeping the operands whose descriptor
has a passive index leaves nine sites. Every other site takes a key item or consumable with `0x41`,
the value for "no passive", and no bonus is left. The effect needs the item to be **equipped** at
that moment; from the bag it is removed cleanly.

| Item | Id | Passive left behind | Scene | PROT / record / offset |
|---|---|---|---|---|
| Yuma's Ring | `0xAF` | `0x02` max MP +10%, `+0xF4` bit 2 | `geremi` (Jeremi) | 166 / P2[16] / `+0x0109` |
| Earth Egg | `0x6E` | `0x1D` Earth Guard, `+0xF4` bit 29 | `geremi` | 166 / P2[19] / `+0x1056` |
| Water Egg | `0x6F` | `0x1E` Water Guard, `+0xF4` bit 30 | `geremi` | 166 / P2[19] / `+0x1192` |
| Light Egg | `0x70` | `0x22` Light Guard, `+0xF8` bit 2 | `geremi` | 166 / P2[19] / `+0x12CE` |
| Dark Stone | `0x71` | `0x23` Dark Guard, `+0xF8` bit 3 | `geremi` | 166 / P2[19] / `+0x1409` |
| Ra-Seru Egg | `0xAB` | `0x21` Thunder Guard, `+0xF8` bit 1 | `vozz` (East Voz Forest) | 104 / P2[17] / `+0x01D7` |
| Star Pearl | `0xAE` | `0x0B` INT +5%, `+0xF4` bit 11 | `stone` (Shadow Gate) | 175 / P1[4] / `+0x018D` |
| Nemesis Gem | `0xB5` | `0x3B` High Encounter, `+0xF8` bit 27 | `deroa` (Jette's Fortress) | 606 / P2[4] / `+0x03D4` |
| Fire Droplet | `0xBC` | `0x2A` Maximum AP, `+0xF8` bit 10 | `doman` variant (Usha Research Center) | 401 / P1[15] / `+0x1F82` |

The events that run the rebuild and so end the old bonus:

| Caller | Image | When |
|---|---|---|
| `0x8003B2B8` | SCUS | every field scene entry (unconditional inside `FUN_8003AEB0`) |
| `0x801E0810` | PROT 0897 | field-VM op `0x3B` |
| `0x801EA28C`, `0x801EA348`, `0x801EAB28` | PROT 0897 | developer panel edits |
| `0x801EDF58` | PROT 0897 | return-to-title sequence |
| `0x801D5038`, `0x801D5158` | PROT 0899 | party equip-compare panel (trial equip) |
| `0x801D751C` | PROT 0899 | developer parameter editor |
| `0x801D8540` | PROT 0899 | field item use |
| `0x801D9440`, `0x801D97AC` | PROT 0899 | field magic use |
| `0x801D9B88` | PROT 0899 | Best Equipment |
| `0x801D9F68`, `0x801DA080`, `0x801DA1D0` | PROT 0899 | equip, swap and remove |
| `0x801DB6E8` | PROT 0899 | shop buy-and-equip |
| `0x801D0EF0`, `0x801D0F30`, `0x801D0FF0` | PROT 0977 | Muscle Dome contest start and settlement |
| `0x801D8194` | PROT 0899 | item use from the menu, after the item's effect `FUN_800402F4` (`0x801D818C`) |
| `0x801F7034` | PROT 0955 | an enemy cast that destroys an accessory, after it zeroes the slot (`0x801F700C`) |

The enemy cast and the Muscle Dome also remove equipment, but correctly. The cast rebuilds right
after it zeroes the slot. The Muscle Dome zeroes four slot bytes at contest start and then runs
the rebuild.

Duration: a scene change always clears it. The field scene is reloaded after a battle
([`battle-round-loop.md`](../../subsystems/battle-round-loop.md)), so the old bonus lasts for at
most one battle in the same scene visit; this comes from the linked page and was not re-read here.
The in-field save screen changes overlays without a scene init, so saving does not clear it, and
neither does the pause menu: an execution watch on `FUN_80042558` and on the scene init
`FUN_8003AEB0` over a `town01` walk that opens the menu (game mode `0x16` / `0x17`) and closes it
back to the field sees neither run, while the clip driver, watched as a control, runs every frame
(`autorun_arena_read_watch.lua`, `LEGAIA_WATCH_EXECS`). Grade `capture`.

### Verifying it

Equip Yuma's Ring on Vahn. `0x800847FC` (record `+0xF4`) has bit `0x4` set and `0x80084810` (live max MP) is 110% of
`0x80084826` (base max MP). Hand the ring to Zalan. Straight afterwards the slot byte in `0x800848A3..0x800848A5` is
zero while `0x800847FC` still has bit `0x4` and the live max MP is unchanged. An execution breakpoint on `0x80042558`
that logs the return address shows which event finally clears it.

### Open questions

- A capture showing the effect surviving a scene change would mean a second path is involved.

## Enemy items aimed at an ally

<a id="point-card-softlock"></a>

**Status:** explained
**Reported as:** an enemy-targeted battle item can be aimed at one of the party's own characters. With the Point Card
the battle hangs (the "Point Card softlock"); with the Lippian Flute an ally can be killed and stay on their feet
("Lippian Roulette"). The outcome matrix below is a community report by ZetaPhoenix.

Two consumables can be aimed this way: the **Point Card** and the **Lippian Flute**. The Spikefish Flute cannot,
because it targets every enemy at once and never opens a cursor.

There are three causes. The first applies to both items; the other two decide what each item does to
an ally.

1. **The cursor can reach an ally.** When a single-target enemy item is picked, the game builds a
   ring of selectable targets that starts from whoever this character targeted last. It builds the
   ring first and only afterwards checks that the last target was an enemy. If the last action was
   aimed at an ally, that ally is already stored as the ring's first entry. The cursor is moved to
   an enemy, but one press of Left moves it back onto the ally.
2. **The Point Card's damage skips the HP readout.** Its routine only subtracts HP from the target.
   Every other routine that changes a party member's HP also records how far the on-screen HP number
   still has to count. At the end of an action the game waits, turning the camera, until every party
   member's on-screen HP equals the real HP. Here they differ and nothing will change that, so the
   wait never ends.
3. **Lippian's kill is written for a monster.** It sets HP to zero, starts the target's knockdown
   and turns on the monster's defeat fade. On a party seat that fade is the one used for a revive:
   the body goes black, is put back in its standing pose and fades in again. HP stays 0, so the
   character counts as dead although the model is standing.

### Outcome matrix

Evidence: **C** = community report (ZetaPhoenix, in game), **D** = disassembly, **P** = captured on a poked state
(see [What was captured](#what-was-captured-enemy-items)).

| Item | Condition | Living ally | Dead ally |
|---|---|---|---|
| Point Card | has points | Battle hangs: the camera orbits for ever. Lethal or not. (C, D, P) | No hang; the points are still spent. (C, D, P) |
| Point Card | no points | Nothing; the turn is used. (C, D, P) | Nothing. (C, D) |
| Lippian Flute | kill roll fails | Nothing; the flute is used up. (C, D, P) | Nothing. (C, D, P) |
| Lippian Flute | kill roll succeeds | HP goes to 0 but the ally stands back up. (C, D, P) | The body stands up, still at 0 HP. (C, D, P) |

Notes on the matrix:

- **The dead-ally column applies only when the item user is the first fighter to act in the round.**
  For anyone acting later the game re-rolls a dead target among the *living party members*, the user
  included, and the living-ally column applies to the member it picks (D, P). See [the dead-target
  redirect](#the-dead-target-redirect).
- **Point Card on a dead ally still costs points.** All stored points, up to 9999, are spent, a
  damage number is shown and the body replays its collapse. Nothing hangs because real and on-screen
  HP are both 0 (D, P).
- **The Point Card is never used up.** It is taken from the bag when the command is confirmed and
  added back when the action starts. The Lippian Flute is consumed (D, P).
- **The kill roll is 1 in 128,** not 1 in 126: `rand() & 0x7F`, kill on zero. The number 126 does appear on the item,
  as the effect class byte of its descriptor, which is not a probability (D).
- **The game treats a standing character at 0 HP as dead.** The command ring skips them, and when
  the last living member is "killed" this way the battle ends in the ordinary defeat message with
  the character upright (D, P).

### Which items use this target picker

The Item window tests two flag bits of the item's effect descriptor: `0x40` (enemy side) and `0x20`
(all targets). Only `0x40` set with `0x20` clear enters the single-enemy picker, phase `0x5B`, whose
ring is built before its target is checked.

| Item | Id | Descriptor | Flags | Phase | Reaches an ally |
|---|---|---|---|---|---|
| Point Card | `0xFE` | subtype `0x7E`: `01 00 C4 41` | one enemy | `0x5B` | yes |
| Lippian Flute | `0x98` | subtype `0x27`: `7E 00 C4 41` | one enemy | `0x5B` | yes |
| Spikefish Flute | `0x99` | subtype `0x28`: `7F 00 E4 41` | all enemies | `0x5D` | no: target byte `9`, no cursor |

Those are the only three consumable records whose descriptor has `0x40` set. Descriptor rows `0x23`
(`7E 00 C6 41`) and `0x24` (`7F 00 E6 41`) have the same two classes with the field-usable bit
added, and no consumable record selects either. The game's own code uses the same pair: the
dead-target redirect tests the item id only against `0xFE` and `0x98`.

### Mechanism

**Reaching an ally (both items).**

1. **The Item window builds the ring before checking the target.** In `FUN_801D0748` of PROT entry 0898:

   ```text
   801d18f8  jal 0x801d8a88       ; build the target ring
   801d18fc  _sb v0,0(s3)         ; phase = 0x5B
   801d1918  lbu v0,0x1dd(v0)     ; only now read the stored target
   801d1920  addiu v0,v0,-3
   801d1924  sltiu v0,v0,5        ; a monster seat, 3..7?
   801d1930  jal 0x801db8b4       ; if not: first living monster
   801d1950  sb v0,0x1dd(v1)
   ```

   The Magic window does the same two steps in the other order (check at `0x801D1C8C..0x801D1CBC`,
   build at `0x801D1CC0`), and the Attack command checks at `0x801D1574..0x801D15AC` before its ring
   is built. Only the Item code has the wrong order.
2. **The ring builder** `FUN_801D8A88` counts living monsters into `ctx[+0x244]`, then stores the
   actor's current target, without a check, as the first ring entry: `sb v0,0x245(v1)` at
   `0x801D8B30`. Up to three other living monsters go to `ctx[+0x246..+0x248]`.
3. **The cycler** `FUN_801D8D00` finds the current target at ring index `i`. "Previous" returns
   `ctx[+0x244 + i]` for `i != 0` (`0x801D8DAC..0x801D8DC4`); "next" returns the first entry when
   `i` is the last index (`0x801D8DA0`). If an ally from an earlier action is the first entry and
   the cursor is on the first monster in the ring, Left returns the ally.
4. **The picker** (phase `0x5B`, handler `0x801D23F0`) stores the cycler's result at `0x801D2630`.
   Its confirm path `0x801D24AC..0x801D2540` does not check the target again.
5. **How an ally gets into the target byte.** The code for single-ally items starts the cursor on
   the actor's own seat (`sb v1,0x1dd(v0)` at `0x801D19A0`). The target byte is set to `3` once at
   battle start (`0x801D87CC..0x801D87D8`). At a round boundary it is picked again only when it
   points at a dead seat (`0x801D8A00..0x801D8A54`), so a living ally stays there from turn to turn
   and a dead one does not. A dead ally is stored within the command phase: the single-ally cursor
   (phase `0x64`) moves `+0x1DD` over the party seats without testing whether they are alive, and
   its cancel (`0x801D2A1C..0x801D2A34`) only plays the cancel sound and returns to the item window
   (`0x3C`), so the byte keeps the seat the cursor was on. If you open any one-ally item, move onto
   the fallen member, cancel, and pick the Point Card or the Lippian Flute, the first ring entry is
   the dead ally. Grade `disassembly`.

**Point Card.**

1. **The item.** Item `0xFE` has record bytes `02 7E 00 00`. When the command is confirmed one card
   leaves the bag (`FUN_80042310` at `0x801D24FC`). When the action reaches state `0x3E` of
   `FUN_801E295C`, the per-item routine `FUN_801F3990` puts it back: `jal 0x800421d4` with
   `(0xFE, 1)` at `0x801F3A58`.
2. **The selector override.** State `0x3E` special-cases the id:

   ```text
   801e4080  lbu v1,0x1df(s3)
   801e4084  addiu v0,zero,0xfe
   801e4088  bne v1,v0,0x801e40c8
   801e40bc  addiu v0,zero,0xe
   801e40c0  sb v0,0x1e8(s3)      ; applier selector = 0x0E
   ```

   State `0x3F` calls `FUN_800402F4` with that selector and the target seat at `0x801E4134`. Neither state tests the
   target's side or HP.
3. **The code that spends the points** is `0x8004209C`. It exits at `0x800420AC` when the point
   total at `0x800845B4` is zero, before any store. Otherwise it subtracts `min(bank, 9999)` from
   the total, starts a reaction clip on the target (`+0x1DA`, `+0x1DC`) and writes HP, with a
   minimum of 0 (`sh v0,0x14c(v1)` at `0x8004219C`). It writes neither the pending readout
   accumulator `+0x10` nor the displayed HP `+0x172`. The heal and revive cases of the same function
   set the accumulator at `0x800408FC`, `0x80040D28` and `0x800410BC`.
4. **The reaction is always the knockdown on a party seat.** The flinch is taken only when `+0x1F2`
   is zero and the hit is survivable (`0x800420F4..0x80042124`), and every party actor has
   `+0x1F2 = 5`. After the knockdown a survivor gets up; at 0 HP the collapse follows (clips `7`,
   then `8`).
5. **The wait.** State `0x51` turns the orbit yaw every frame (`0x801E6024..0x801E6040`) and counts
   its exit timer down only while `FUN_801E7250` returns 0 (`0x801E6044`). For a party seat that
   function compares `lhu 0x14c` with `lhu 0x172` at `0x801E72A8..0x801E72B4` and returns 1 when
   they differ. The displayed value changes only through a countdown that is skipped when the
   accumulator is zero. This is the first softlock class of
   [`battle-action-exit-gates.md`](../../subsystems/battle-action-exit-gates.md), the wait for the
   HP readout in state `0x51`; the wait for the approach in state `0x19` is a different one.
6. **A dead target cannot hang.** HP is already 0, the code writes 0 again, and `+0x14C == +0x172`. The points are still spent, because the code does not check the target first.

**Lippian Flute.** The flute casts spell `0x96`, whose module is `FUN_801F6A18` in PROT entry 0924.
The module reads its victim from the caster's target byte on every tick (`0x801F6A68..0x801F6A78`)
and does not check which side it is on.

1. **The roll.** Phase 0 calls `rand` and sets the kill flag `0x801F7C4C` only when the low seven
   bits are zero (`andi v0,v0,0x7f` at `0x801F6B14`).
2. **What every cast does to the victim.** Tint and animation-rate writes only:
   `+0x04 = 0x20080200`, `+0x21C = 0` (`0x801F73E0..0x801F73E8`), `+0x21D = 0` then `8`
   (`0x801F7468`, `0x801F7634`). HP is not changed.
3. **The failed branch** (`beq a0,zero` at `0x801F7664`) does nothing more to the victim. The only
   later difference is the "Ultimate Rave" caption.
4. **The kill branch**, `0x801F7684..0x801F76BC`:

   ```text
   801f7684  lbu v1,0x1f1(s3)     ; the victim's knockdown clip
   801f7688  lhu t0,0x14c(s3)     ; its HP
   801f7690  sb v0,0x225(s3)      ; = 2
   801f7694  sb v0,0x21c(s3)      ; = 2, the defeat fade
   801f76a0  sh zero,0x14c(s3)    ; HP = 0
   801f76a4  sb v1,0x1da(s3)      ; stage the knockdown
   801f76b4  addu v1,v1,t0
   801f76bc  _sw v1,0x10(s3)      ; readout accumulator += old HP
   ```

   The accumulator is set, so the on-screen HP counts down to 0 and state `0x51` ends. The Point
   Card code does not do this write.
5. **On a party seat the fade is treated as a revive.** `+0x21C = 2` selects case 2 of the per-actor
   presentation tick `FUN_80050120` (`0x80050230`). It normally waits for the lying pose, and a
   non-zero `+0x225` ends the wait at once (`0x8005023C..0x8005027C`). When the colour reaches black
   on a party seat it stores `+0x21C = 0`, **`+0x1DA = 0`** (the idle clip) and `+0x1DC = 1` (commit
   now) at `0x80050348..0x80050350`. Normally the revive case of the item applier sets `+0x21C = 2`
   on a party seat (`0x800410D0`), after it has restored HP.
6. **Living victim.** The knockdown plays, the commit code of `FUN_8004AD80` continues with the
   collapse because HP is 0, and the fade then overwrites the staged clip with idle. The character
   drops, goes black and stands up.
7. **Dead victim.** HP is 0, so the accumulator does not change. The same fade changes the lying clip to idle, so the body "gets up" at 0 HP.
8. **Afterwards.** `+0x225` is cleared before the next action begins. HP is not restored, and the
   rest of the battle reads HP: the next-member scans `FUN_801DBA04` / `FUN_801DB81C` skip a seat at
   0 HP, and the party-wipe count at state `0x5A` counts it as down.

### The dead-target redirect

`FUN_801DB124` in PROT entry 0898 re-aims a queued action whose target has died. For the item
category it acts on two ids only, so the game treats these as its two single-target enemy items:

```text
801db1e0  _li v0,0xfe
801db1e4  lbu v1,0x1df(s0)
801db1ec  beq v1,v0,0x801db1fc    ; Point Card
801db1f0  _li v0,0x98
801db1f4  bne v1,v0,0x801db300    ; anything but the Lippian Flute: leave it
801db1fc  sltiu v0,a1,0x3         ; is the dead target a party seat?
```

A dead party seat is replaced by `rand() % party_count`, retried until the seat is alive (`0x801DB210..0x801DB274`);
a dead monster seat by a living monster. The roll stays on the dead target's own side, so a card or flute aimed at a
dead ally moves to a living ally.

The redirect is called from the turn picker `FUN_801DABA4`, and for a party seat only while the
command flow byte `ctx[+0x06]` reads `0xFF` (`0x801DAF04..0x801DAF14`). The round's first pick is
made by the initiative roll `FUN_801DA780`, which the command-flow machine `FUN_801D0748` calls
(`0x801D0E8C`, `0x801D0ED8`) while that byte still has a menu state: in the capture the first
fighter is already chosen on the Begin / Run screen. The first fighter of a round is therefore never
redirected, and every later one is.

### What the port does

By default the port avoids it. Its battle Item window (`InventoryUseSession`) steps the cursor only
over rows on the item's side (`step_target_cursor` with `target_on_effect_side`, which puts
`PointCardStrike` and `SummonFlute` on the enemy row), so Left cannot reach an ally from an earlier
action; `offensive_item_cursor_never_reaches_an_ally_row` and
`fixed_point_card_cursor_stays_on_the_monster_row` pin it. That is the enemy-item cursor fix,
`WorldToggles::enemy_item_cursor_fix` ([gameplay
tweaks](../../subsystems/gameplay-tweaks.md#enemy-items-aim-at-enemies)).

Off (`--no-enemy-item-cursor-fix`, and under the retail-faithful pin) the picker is retail's:
`World::retail_enemy_item_input` builds the ring through the ported builder and cycler
(`build_attack_target_queue`, `cycle_attack_target`) with the member's stored target as its first
entry, then moves the cursor onto a monster; Left steps onto the ally and the confirm takes it
(`BattleState::item_enemy_ring`). The Point Card's discharge then writes the ally's HP without
setting the readout, so with the battle freeze guard (`hp_readout_guard`) also off the action hangs
in state `0x51` as retail's does; `retail_point_card_cursor_reaches_the_ally_and_strikes_them` tests
the cursor movement and this strike. The flute's ally kill runs through the ported PROT 0924 module
on the seat in the target byte; its revival fade on a party seat has no separate test.

### Addresses

| Address | Image | What | Evidence |
|---|---|---|---|
| `0x800845B4` | RAM | Point Card bank, u32 | disassembly |
| `0x80074F50`, `0x800754B8` | SCUS | item `0xFE` record and its descriptor `01 00 C4 41` | disc data |
| `0x80074A88`, `0x8007535C` | SCUS | item `0x98` record and its descriptor `7E 00 C4 41` | disc data |
| `0x80074A94`, `0x80075360` | SCUS | item `0x99` record and its descriptor `7F 00 E4 41` | disc data |
| `0x801D18E0` | PROT 0898 | Item window, enemy single-target branch, through `0x801D1964` | disassembly |
| `0x801D8A88` | PROT 0898 | target ring builder; head store `0x801D8B30` | disassembly |
| `0x801D8D00` | PROT 0898 | target ring cycler | disassembly |
| `0x801DB8B4` | PROT 0898 | first-living-monster pick | disassembly |
| `ctx[+0x244..+0x248]` | RAM | ring count, head, three more seats | disassembly |
| `0x801D23F0` | PROT 0898 | phase `0x5B` picker; target store `0x801D2630` | disassembly |
| `0x801D19A0` | PROT 0898 | ally-item arm seeding the actor's own seat | disassembly |
| `0x801D8A00` | PROT 0898 | round-boundary re-pick of a dead stored target, through `0x801D8A54` | disassembly |
| `0x801DB124` | PROT 0898 | dead-target redirect; item-id tests `0x801DB1E0..0x801DB1F4` | disassembly |
| `0x801DAF04` | PROT 0898 | turn picker's gate on the redirect for a party seat | disassembly |
| `0x801F3A58` | PROT 0898 | Point Card handed back to the bag | disassembly |
| `0x801E4080` | PROT 0898 | state `0x3E` selector override for item `0xFE` | disassembly |
| `0x801E4134` | PROT 0898 | state `0x3F` call into the applier | disassembly |
| `0x8004209C` | SCUS | Point Card discharge handler, through `0x8004219C` | disassembly |
| `0x801E7250` | PROT 0898 | HP-readout settle check | disassembly |
| `0x801E6044` | PROT 0898 | state `0x51` gate on the settle check; orbit yaw step at `0x801E6024` | disassembly |
| `0x801F6B0C` | PROT 0924 | Lippian kill roll; flag at `0x801F7C4C` | disassembly |
| `0x801F7684` | PROT 0924 | Lippian kill writes on the victim, through `0x801F76BC` | disassembly |
| `0x80050230` | SCUS | presentation arm 2; party-seat completion at `0x80050348` | disassembly |
| `0x800410D0` | SCUS | revive arm setting `+0x21C = 2` | disassembly |
| actor `+0x10`, `+0x14C`, `+0x172` | RAM | readout accumulator, live HP, displayed HP | disassembly |
| actor `+0x1DA`, `+0x1DC`, `+0x1F1` | RAM | staged clip, clip event flags, knockdown clip id (`4` on a party seat) | disassembly |
| actor `+0x1DD`, `+0x1DF`, `+0x1E8` | RAM | target seat, item id, applier selector | disassembly |
| actor `+0x21C`, `+0x225` | RAM | presentation arm, capture / fade-now byte | disassembly |

<a id="what-was-captured-enemy-items"></a>

### What was captured

Probe `scripts/pcsx-redux/autorun_enemy_item_ally_target.lua`, on the catalogued state
`cort_evolved_battle_first_menu` (three members on the first command screen). The script uses the
cursor as a player would: the probe presses Begin, opens the Item window, picks the item, presses
Left and confirms. **Poked** once before the script starts: the item into bag slot 0, the Point Card
bank, the user's stored target byte (the ally a healing item leaves there), and HP 0 plus a staged
knockdown on the two members who are not the user, so that they are lying dead when the script
starts. For the flute rows the kill flag is forced, since the roll is 1 in 128.

| Run | Logged |
|---|---|
| ring, any run | ring count 1, head = the ally seat, then the monster; Left moves the target byte from `3` to the ally |
| Point Card, 50 points, user on self | bank `50 -> 0`, HP `3437 -> 3387`, displayed `3437`, accumulator 0; clips `4`, `5`, idle; state `0x51` to the end of the run |
| Point Card, 9999 points, user on self | HP 0, displayed `3090`; clips `4`, `7`, then idle at state `0x51`; same hang |
| Point Card, 0 points, user on self | no store on the target; the round goes on to the monster's turn |
| Point Card, 50 points, dead ally, user first | bank `50 -> 0`, target HP 0 and displayed 0, clips `4`, `7`, `8`; no hang |
| Point Card, 50 points, dead ally, user not first | target byte re-rolled to the living user at the pick, then the hang |
| Lippian, kill forced, user on self | HP `3090 -> 0`, accumulator `3090` draining to 0; clips `4`, `7`, idle; `+0x21C` `2 -> 0`; defeat follows |
| Lippian, kill forced, dead ally | clips `8`, `4`, `7`, idle; HP 0 throughout; the round goes on |
| Lippian, roll forced to fail | no HP, clip or accumulator change on the target, living or dead |
| card and flute counts | the card `3 -> 2` at commit, `-> 3` at state `0x3E`; the flute `3 -> 2` and no return |

The hang also happens without the pokes. `autorun_point_card_ally_pad.lua` does the same with pad
input only from `battle_menu_rugi_barra_retail`, whose party owns the card and `1307371` earned
points, with a cancelled Healing Leaf cursor leaving the ally in the target byte. State `0x51` lasts
to the end of the run when the card is used on the user or on another member, and takes `81` vsyncs
when it is used on the monster.

In the hang the screenshots show the "Points returned" caption still up, the HP bar at its old value and the camera
at a different angle in each frame. In the kill-on-self runs the user is the last living member, so the standing
character is followed by the party-defeat message and the title screen. The dead-ally rows were run with the user as
the round's first fighter (seat 1 in that state) and once with a user who is not.

<a id="a-member-left-standing-at-0-hp"></a>

#### A member left standing at 0 HP

The Lippian kill on a living ally that is not the last one standing leaves that member standing at 0
HP, and the rest of the fight was then run with the [forced-battle
probe](../../tooling/pcsx-redux-automation/probe-traps.md#the-forced-formation-battle-probe) on
`gaza2_card_first_menu` (fingerprint `40d6a9ac...`, the retail executable at the Gaza 2 fight's
first command input, three members). Poked: party Speed kept so the order is seat 0, seat 1, Gaza,
seat 2; living members' HP restored at each round prompt; seat 0's queue rewritten to the Lippian
Flute on seat 2 and the kill roll forced at `0x801F6B18` (`--setreg 0x801F6B18:v0=0:1@29`). After
the kill seat 2 reads HP 0, clip 0 (idle), tint 0 and the "Faint" tag on the HUD, and drops out of
the turn order: its key is zeroed with the other fallen fighters' and it gets no turn.

| Run | What followed |
|---|---|
| Phoenix (`0x80`) from seat 1 on seat 2, the next round (`--inject 1:1:0x80:2:1:1`) | The applier's revive arm runs (`0x80040F58`, `0x800410D0`): HP 0 to 5215, the readout counts up to it, `+0x21C` 2 to 0, state `0x51` passes. Seat 2 takes its turns again from the next round. A revive item works on the standing member as on a fallen one |
| No revive; Gaza picks Neo Star Slash (`0xA6`, target `8`, the whole party) | The cast hits the two living members and then holds in PROT 0960's arm 6 for the remaining 9,600 vsyncs of the run: arm 6 waits for every party seat to be back on idle or, at 0 HP, on the down clip `8` (`0x801F7404..0x801F7484`), and the standing member is on idle at 0 HP. The battle never resumes |
| Control: the same fight with no kill, Neo Star Slash forced at Gaza's pick | Arm 6 passes in 230 vsyncs and the round goes on |

So a monster's whole-party move still hits the standing member's seat, and any move whose module
waits until the party's readouts have settled (Neo Star Slash, Chaos Breath, Doomsday's case `0x0C`,
the [same
check](../../subsystems/cast-module/routine-catalogue.md#twelve-capture-class-bodies-with-full-ports))
hangs the battle. A single-target move never hits it. The picker `FUN_801E9FD4` draws a party seat
as `rand() % ctx[+0]` with no HP test (`0x801EA1A8..0x801EA1F8`, `0x801EA8CC..0x801EA918`), so it
can choose the standing seat, but the redirect `FUN_801DB124` runs on every monster pick straight
after it (`0x801DAF48..0x801DAF50`) and treats a member as alive if `+0x14C != 0` (`0x801DB17C`): a
strike always, and a cast whose class byte is `0x0A` or more, is re-drawn until the seat has HP
(`0x801DB210..0x801DB274`). The records under `0x0A` that keep a dead party seat are ally heals and
revives (Heal, Revive, Vera, Orb, Spoon and the internal tiers), which no monster aims at the party,
and the status retarget `FUN_801E7320` re-draws on the same HP test (`0x801E73D0`). The port's
redirect uses the same test (`World::redirect_dead_battle_target`, HP `!= 0`). Grade `disassembly`.
The capture runs are grade `capture` (poked speed, HP and kill roll; the Lippian Flute and Phoenix
injected):
`forced_battle.py --state gaza2_card_first_menu --inject 0:1:0x98:2:1:1 --inject 1:1:0x80:2:1:1 --setreg 0x801F6B18:v0=0:1@29`,
the Phoenix inject dropped for the hang.

### Scope

- The hang needs stored points and a living party target when the card takes effect. It is the same
  for a lethal and a non-lethal hit.
- A lethal Point Card hit on the user's own seat shows the character collapse and stand up again
  before the hang: the end-of-action cleanup sets the acting actor's exit-to-idle flag (`+0x1DC` bit
  2), which ends the collapse in idle. The readout still shows the old HP. A report that the
  character is "revived" describes this.
- Aimed at a monster both items work as designed: the readout check returns 0 for seats `3..7`, and
  the defeat fade on a monster seat removes it.
- Japanese and PAL builds were not read for this entry.

### Verifying it

Use a healing item on the acting character, or open and cancel its ally cursor. Next turn pick the Point Card or the
Lippian Flute and press Left. A breakpoint at `0x801D2630` shows `v0` in `0..2`.

- Point Card: confirm, then watch `ctx[+0x07] == 0x51` with `ctx[+0x6D8]` frozen at `0x3C`, the target's `+0x14C`
  different from its `+0x172`, and its `+0x10` zero. Writing `+0x172 = +0x14C` by hand releases the battle.
- Lippian Flute: write a non-zero word to `0x801F7C4C` once the cast's phase byte `ctx[+0x279]` has left 0. At
  `0x801F76A0` register `s3` is the ally's actor. Afterwards its `+0x14C` is 0 and its playing clip `+0x1D9` is 0.
- Redirect: break on `0x801DB260`. It is hit only when the user is not the round's first fighter.

### Open questions

- The outcome matrix was observed on the USA release; other builds are unread.

## Coin vendor purchases past 99 (Japanese release)

**Status:** explained
**Reported as:** on the Japanese release a coin vendor lets a purchase through while 99 are already held; the coins are
taken and the count stays at 99.

At a coin prize counter the Japanese game makes one check before the Yes / No box, whether the coins
cover the price. It does not check how many of the item are already held. After Yes it adds the item
and subtracts the coins with no further test.

The bag's add routine does not check the count first. It adds the item and then cuts the stack back
to 99 without a message. A hundredth copy therefore costs the coins, is added, and is removed again,
as reported.

The USA build added two checks before that. The prize list dims a row when 99 are held, and the
confirm step buzzes unless fewer than 99 are held. The French build has both. The purchase and the
add routine are the same in every build. The ordinary gold shop's buy paths do not have this test,
but on the USA build its list refuses a row built at 99 before either runs ([scope](#scope-3)).

Both the Japanese and the USA code are read from the instructions; the Japanese result on screen has not been
captured.

### Mechanism

The Japanese build, PROT entry 0899 at load base `0x801D05C8`:

1. The prize session is `0x801DE978..0x801DEE64` (file offset `0xE3B0`). It makes the same calls as the USA session except one: the held-count lookup.
2. On confirm (`0x801DEB1C..0x801DEBAC`, file `0xE554`) the only test is coins against price:

   ```text
   801deb6c  slt v0,v0,v1            ; coins < price?
   801deb70  beqz v0,0x801deb88      ; can afford: open the Yes / No box
   801deb78  jal 0x8002cabc          ; otherwise buzz
   ```

   There is no other check between the compare and the confirm window.
3. The commit (`0x801DEC5C..0x801DED24`, file `0xE694`) calls the bag add with a quantity of 1 (`jal 0x80043210` at
   `0x801DECA8`), ignores what it returns, subtracts the price from the coin bank (`0x801DECD8..0x801DECF0`) and sets
   the row's one-shot flag.
4. The bag add in `SCPS_100.59` is `0x80043210` (file `0x33A10`). It ends by cutting the stack back and returns the slot index in both cases:

   ```text
   8004332c  addu v0,v1,v0           ; count + quantity
   80043334  slti v0,v0,0x64
   80043340  addiu v1,zero,0x63      ; over 99: 99
   8004334c  sb v1,-0x4037(at)       ; count byte of the slot
   ```

5. The prize-list row draw (`0x801D8014..0x801D80A8`, file `0x7A4C`) picks the normal text colour, a
   second colour for a one-shot row and the dim colour when the row is unaffordable. It makes no
   held-count call. A search of the whole image confirms this: the Japanese PROT entry 0899 contains
   no signed compare against `0x63`.

The USA build, PROT entry 0899 at `0x801CE818`:

1. The prize session is `FUN_801DC1CC`. Its table is at `0x801E4518`: 8-byte records of
   `[i16 item id][i16 one-shot flag][u32 coin price]`, `0x60` bytes per vendor
   ([`shop.md`](../../subsystems/shop.md)). The Japanese table at `0x801E7A3C` has the same record shape.
2. On confirm the held-count test follows the coin test:

   ```text
   801dc3c0  lw v0,0x45a4(a2)        ; coins
   801dc3c4  lw v1,0x4(a0)           ; price
   801dc3d0  bne v0,zero,0x801dc3f8  ; cannot afford: buzz
   801dc3dc  jal 0x80042f4c          ; held count
   801dc3ec  slti v0,v0,0x63
   801dc3f0  bne v0,zero,0x801dc408  ; fewer than 99: open Yes / No
   801dc3f8  jal 0x80035bd0          ; otherwise buzz and stay
   ```

3. The row draw makes the same lookup at `0x801D5ED4..0x801D5EF4` (`jal 0x80042f4c` / `slti v0,v0,0x63`) and uses
   text colour 0, the dim one, when 99 are held. These two are the only compares against `0x63` in the image.
4. The commit has no test, as in the Japanese build:

   ```text
   801dc514  jal 0x800421d4          ; bag add (id, 1), result ignored
   801dc54c  subu v1,v1,v0
   801dc550  sw v1,0x464(a0)         ; coins -= price
   ```

5. The bag add `FUN_800421D4` cuts the stack back at `0x800422E0..0x80042300` (`slti v0,v0,0x64`, then `0x63` stored).

The French build has both USA additions: the front check at `0x801DCEF8..0x801DCF10` (`jal 0x80043898` /
`slti 0x63`) and the row dim at `0x801D69E4`, in its PROT entry 0899 at load base `0x801CF0A8`.

### Addresses

| Address | Image | What | Evidence |
|---|---|---|---|
| `0x801DE978` | Japanese PROT 0899 (file `0xE3B0`) | prize-exchange session, through `0x801DEE64` | disassembly |
| `0x801DEB1C` | Japanese PROT 0899 (file `0xE554`) | confirm: coins against price only, then the confirm window | disassembly |
| `0x801DEC5C` | Japanese PROT 0899 (file `0xE694`) | commit: `jal 0x80043210` at `0x801DECA8`, coins minus price | disassembly |
| `0x801D8014` | Japanese PROT 0899 (file `0x7A4C`) | prize-list row draw, no held-count call | disassembly |
| `0x801E7A3C` | Japanese PROT 0899 (file `0x17474`) | prize table, same record shape as USA | disc data |
| `0x80043210` | `SCPS_100.59` (file `0x33A10`) | bag add; trim at `0x80043334..0x8004334C` | disassembly |
| `0x80043088` | `SCPS_100.59` | held count; not called from the prize session | disassembly |
| `0x801CAC14`, `0x801CBFC8` | Japanese RAM | coin bank; bag, two bytes per slot | disassembly |
| `0x801DC1CC` | PROT 0899 | USA prize-exchange session; phase word `0x801E46AC` | disassembly |
| `0x801E4518` | PROT 0899 | USA prize table, 8-byte records, `0x60` per vendor | disc data |
| `0x800845A4` | RAM | USA coin bank | disassembly |
| `0x801DC3C0` | PROT 0899 | USA affordability and held-count checks, through `0x801DC3F8` | disassembly |
| `0x801D5ED4` | PROT 0899 | USA prize-list row draw: dim text colour when 99 are held | disassembly |
| `0x801DC4C0` | PROT 0899 | USA commit: add, debit, set one-shot flag | disassembly |
| `0x80042F4C` | SCUS | held count of an item id, 0 when absent | disassembly |
| `0x800421D4` | SCUS | bag add; trim at `0x800422E0..0x80042300` | disassembly |
| `0x801DCEF8`, `0x801D69E4` | French PROT 0899 | front check and row dim, as on USA | disassembly |
| `0x801DB21C` | PROT 0899 | USA gold-shop buy-list confirm; one compare, gold against price, at `0x801DB314` | disassembly |
| `0x801DB380` | PROT 0899 | USA buy recipient picker; "to the bag" row `0x801DB478..0x801DB4C8` | disassembly |
| `0x801DDB14` | Japanese PROT 0899 | "to the bag" row, through `0x801DDB6C`; `jal 0x80043210` at `0x801DDB2C` | disassembly |
| the Japanese result on screen | - | coins taken, count stays 99 | community report |

### Scope

Everything on the disc that gives an item uses the same add routine, so a chest, a battle drop or a
prize at 99 is discarded without a message.

The gold shop's buy path past the list has no held-count test for either kind of item. The buy-list
confirm `FUN_801DB21C` tests only gold before it branches on the item kind. Equipment goes to the
recipient picker, whose "to the bag" row runs `jal 0x800421d4` at `0x801DB490` and then subtracts
gold with no held-count read for the item between them. Stackable items go to the quantity stepper
`FUN_801DB7F4`, whose upper limit is `min(gold / price, 99, 99 - held)` (`jal 0x80042ee0` at
`0x801DB8B0` on USA, `0x801DDEF8..0x801DDF5C` on the Japanese disc). The limit only stops the number
from rising: the list starts the number at `1` (`sw t0,0x46b4` at `0x801DB2B4`) and the stepper's
confirm buys it regardless of the limit, so a stepper opened at 99 held buys the one copy and takes
its gold. The stepper case is run in the retail differential (`shop_quantity`).

On the USA build the check comes one step earlier, in the list. The row builder (`FUN_80030628` case
`0x0B`) marks a row whose held count is not below `0x63` with `0x800` (`sltiu v0,v0,0x63` at
`0x80030F0C`, `ori s0,s0,0x800` at `0x80030F18`), and the list kernel buzzes on a marked row before
the sub-screen's confirm runs; a capture confirms a row built at 99 neither opens the stepper nor
buys ([shop.md](../../subsystems/shop.md#screen-composition)). So a stack that is at 99 when the
list is built is safe, and the missing tests after the list have no effect. Two things are not read:
whether the list's rows are rebuilt when a purchase inside one visit brings a stack to 99 (if not,
the next confirm on that row reaches the stepper at limit `0` and buys a hundredth copy), and
whether the Japanese build's list builder has the same check. The port's shop refuses the purchase
in either case.

### Verifying it

On a Japanese disc hold 99 of a prize item and buy another: a breakpoint at `0x801DEB70` shows the branch to the
confirm window taken, and after Yes the coin word at `0x801CAC14` drops by the price while the count byte stays
`0x63`. On the USA disc the same attempt buzzes and no box opens; forcing the branch at `0x801DC3F0` to be taken
reproduces the Japanese behaviour.

### Open questions

- A run of the equipment case: hold 99 of one weapon, buy one more to the bag, read gold and the count byte.

## War God Icon can be missed for good

**Status:** explained
**Reported as:** the War God Icon is permanently missed if the Muscle Dome Expert Course is beaten before defeating
Jette.

The report has one mistake: the course is **Master**, the third of the dome's three (Beginner,
Expert, Master). Neither the script nor the overlay connects the Icon to the Expert course.

The prize is handled in two places that define "cleared the course" differently. The arena program
adds the item, but only when the contest ended on its thirteenth fight and an "already awarded" flag
is clear. The lobby's victory scene sets the flag, and it only checks whether this was a Master
contest and whether it was won.

Early in the story the Master course is cut short to 8, 11 or 12 fights. Winning the shortened
course counts as a win for the victory scene, so it sets the flag and plays the presentation in
which the announcer names the Icon. But the arena counted fewer than thirteen fights and added no
item. The flag stays set, so the arena skips the item every time after that.

The last of the three story flags that lengthen the course is set inside Jette's Fortress. This
explains the "before defeating Jette" in the report.

### Mechanism

1. **Storing the course.** The sign-up counter is record P1[9] of scene `koin1` (PROT entry 543).
   Each course branch takes the fee, sets flag `0x509`, sets one of `0x536` / `0x537` / `0x538` and
   clears the other two, then warps into the arena. The Master branch is at record `+0x0B6F` and
   sets `0x538`.
2. **Course length.** In `FUN_801CEA6C` of PROT entry 0977, for the Master course only (`bne v1,2` at `0x801CED28`),
   three story flags are tested in order. Each is skipped until the round counter has reached its threshold (`slti` at
   `0x801CED38`, `0x801CED60`, `0x801CED88`), and a missing one sets the length to that threshold:

   ```text
   801ced44  jal 0x8003ce64   ; a0 = 0x378, missing: length 8
   801ced6c  jal 0x8003ce64   ; a0 = 0x382, missing: length 11
   801ced94  jal 0x8003ce64   ; a0 = 0x471, missing: length 12
   801cedb4  slt v0,s0,v0     ; finished when length < round + 1
   ```

   Finishing with the party standing sets the win flag at `0x801CEE10`; only this instruction writes
   a non-zero value to it.
3. **End of the contest.** `FUN_801D0F60` sets flag `0x50A` on a win (`0x801D101C`), then:

   ```text
   801d111c  slti a1,a1,0xd          ; round reached below 13?
   801d1124  bnez a1,0x801d1148      ; yes: no item
   801d112c  jal 0x8003ce64          ; a0 = 0x6cb
   801d1134  bnez v0,0x801d114c      ; flag set: no item
   801d113c  addiu a0,zero,0xcd
   801d1140  jal 0x800421d4          ; War God Icon x1
   ```

   The arena never sets `0x6CB`.
4. **Back in the lobby.** The scene-entry script `koin1` P1[0] at `+0x0181` clears `0x509` and spawns the result
   scenes. Record P2[9] is gated to require `0x50A`, so it is the winner's scene and plays after any won contest.
5. **The winner's scene** branches at record `+0x0369`: `76 CB` tests `0x6CB` and takes the ordinary
   ending when it is set; `75 38` tests `0x538` and jumps to `+0x03E1`, whose first instruction is
   `56 CB`, set `0x6CB`. The presentation text follows. The item appears there only as a name token;
   the record has no give-item instruction. Neither test checks the round count.
6. **Result.** A Master contest won at 8, 11 or 12 fights sets `0x50A`, gives nothing, and the lobby
   sets `0x6CB`. Every later contest fails the test at `0x801D1134`. No instruction on the disc
   clears `0x6CB`.

### What the port does

The port behaves the same way. `course_length` applies the three story-flag cuts to the Master
course in retail's order, `settle_contest` grants the Icon only at round 13 or later with flag
`0x6CB` clear, and `World::settle_muscle_contest` leaves `0x6CB` for the lobby's winner's scene to
set, as retail's arena does. A shortened Master win therefore sets the flag without giving the item,
and later full runs do not give the Icon either.

### Addresses

| Address | Image | What | Evidence |
|---|---|---|---|
| `koin1` P1[9] `+0x0B6F` | PROT 543 | Master arm of the course menu, sets `0x538` | disc data |
| `0x801CED28` | PROT 0977 | course-length overrides, through `0x801CEDA4` | disassembly |
| `0x801CEE10` | PROT 0977 | win latch store (`0x801D1ADC`) | disassembly |
| `0x801D1A90`, `0x801D1A94` | PROT 0977 | course index, round reached | disassembly |
| `0x801D0F60` | PROT 0977 | settlement; item test `0x801D111C..0x801D1144` | disassembly |
| `koin1` P1[0] `+0x0181` | PROT 543 | lobby dispatch of the result scenes | disc data |
| `koin1` P2[9] `+0x0369` | PROT 543 | the two flag tests (MAN offset `0x4C93`) | disc data |
| `koin1` P2[9] `+0x03E1` | PROT 543 | set `0x6CB` (MAN offset `0x4D0B`) | disc data |
| `0x80085831` mask `0x10` | RAM | flag `0x6CB`, Icon presented | disc data |
| `0x800857FF` mask `0x80` | RAM | flag `0x538`, Master chosen | disc data |
| `0x800857F9` mask `0x20` | RAM | flag `0x50A`, contest won | disassembly |
| `0x800857C7` mask `0x80` | RAM | flag `0x378`, lifts the 8-fight cut | disassembly |
| `0x800857C8` mask `0x20` | RAM | flag `0x382`, lifts the 11-fight cut | disassembly |
| `0x800857E6` mask `0x40` | RAM | flag `0x471`, lifts the 12-fight cut | disassembly |

### Scope

The first missing flag decides the length. Each test applies only once the run has reached its
round, and the course ends there. With all three missing the course runs 8 fights.

Of the eleven scripts that set `0x382` (op `53 82`, `asset field-op-census --only 53 --context`),
ten are behind an `Exit` or `End flag setting` prompt in a developer warp menu (`conc` P1[47],
`concnow`, `doman`, `bubu1`, `uru`, `uru2`, `kor5`, `conc2`, `conc3`, `jou`). The story sets the
flag once, in `taiku` P2[16] at `+0x0021` (PROT 373), straight after `0x380`, so the 11-fight cut
lasts until that Floating Castle scene. Grade `disassembly` (decoded scripts).

| Flag | Course length while clear | Set by |
|---|---|---|
| `0x378` | 8 | `map03` P2[15] and scripts in nine other scenes |
| `0x382` | 11 | `taiku` P2[16] (Zora's Floating Castle), the one story site; ten more are developer warp menus |
| `0x471` | 12 | `chitei2` P1[0] only (Jette's Fortress), on the first scene entry after the Jette fight |

The Icon is the only item the arena program grants. The dome's forfeit prize does not have this
fault: its scene gives the item with a give-item instruction next to its own flag.

Course menu and arena rules: [`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md).

### Verifying it

From a save with flag `0x471` clear, win the Master course. It ends after fight 12, a breakpoint at
`0x801D1124` shows `a1 = 1` (the branch is taken and the add is skipped), and after the lobby scene
byte `0x80085831` has bit `0x10`. To test the opposite case, clear that bit, set `0x471`, win
thirteen fights, and you get the item. Clearing bit `0x10` at `0x80085831` repairs an affected save.

The 12-fight cut lasts until Jette is beaten. `chitei2`'s scene-entry script P1[0] sets `0x471` at
`+0x0151` when `0x470` is set (`74 70` at `+0x014A`), and the one setter of `0x470` is the first
instruction of the Jette record P2[11] (`54 70` at `+0x0018`, PROT 706), whose `3E FF 0C` at
`+0x1333` stages formation row 12, Jette alone (monster 170). No scene loads between the two inside
that record, so P1[0] first finds `0x470` set on the scene entry that follows the fight, and `0x471`
is never set while Jette is undefeated. Grade `disc data` (decoded scripts and formation table).

## The Throw Out confirm loses its count

**Status:** explained
**Reported as:** not a community report. Found by running the window's painter against the port.

Choosing an item under Items > Throw Out opens a small Yes / No window. On the USA disc it shows the
item's name and, under it, "Throw out?". The window was meant to show more: the name, then how many
are in the bag, then "You are about to", with "Throw out?" below. The count and that first line are
drawn, but far beyond the right edge of the screen, so they are not visible.

### Mechanism

The painter `FUN_801D1B20` (PROT 0899, window 9) draws the name at the window's origin and then has
to place the count after it. It calculates the pen position as `WX + 8 + n * 12`, where `n` is meant
to be the name's glyph count. It takes `n` from the first byte of the name string (`lbu v1,0x0(a1)`
at `0x801D1BB4`), through the same pointer it has just passed to the string writer. The names on
this disc have no count byte. They start with a letter, so `n` is that letter's code. `P` is 80, and
the pen is 968 pixels right of the window. The count is drawn there and "You are about to" 8 or 16
pixels further right. The GPU reads a sprite's x as a signed 11-bit number and draws nothing outside
the 320-pixel frame.

### Addresses

| Address | What |
|---|---|
| `0x801D1B20` | The confirm window's painter (menu overlay, PROT 0899). |
| `0x801D1BB4` | The load of the name's first byte as a glyph count. |
| `0x801CEA60` | `@You are about to`, the line that is lost. |
| `0x801CEA74` | `@Throw out?`, the line that is seen. |

### Scope

Every item is affected, since every name starts with a printable byte. A first byte of `0xAA..=0xC5`
would wrap the pen back onto the screen; no item name has one.

### In the port

The port keeps retail's position (`throw_confirm_count_x` in `engine-ui`), which the retail
differential compares. If it were drawn after the name, "You are about to" would not fit the
window's 144 pixels and would run across the item list.

### Verifying it

Open Items > Throw Out, pick any stack, and read the window: the name's row shows only the name. In
a debugger, break at `0x801D1C20` (the count's number writer) and read `a2`, the pen's x.

### Open questions

Whether the Japanese build's item names have a count byte, which would make the arithmetic right
there.

## Hovering an Equip candidate clips current HP or MP

**Status:** explained
**Reported as:** not a community report. Found by running the candidate step against the port in the retail
differential.

On the Equip screen's candidate list, every hovered row is previewed by equipping it on the real
character record for a moment. The preview runs the stat aggregator, and the aggregator lowers a
current HP or MP that is above the new maximum. When the preview ends the old equipment goes back
and the maximum returns, but the current value stays lowered. A character at full HP who wears an
HP-boosting accessory loses the amount of the boost from current HP by hovering the Remove row on
that accessory's row, or another accessory there, and backing out without equipping anything.

### Mechanism

The candidate step `FUN_801D9C14` (PROT 0899, sub-screen `0x14`) runs its state 2 every frame while
the list is shown. It copies the eight equip bytes to `0x801EF0C8`, writes the hovered candidate
into the slot's byte (`sb v1,0x75e(v0)` at `0x801D9E94`; the Remove row stages `-1` and writes `0`),
and calls the aggregator `FUN_80042558` (`0x801D9F68`). The aggregator rebuilds the maxima from the
base window and the worn passives, then applies the limits: `+0x106` is lowered to `+0x104` when it
exceeds it (`0x80042CE4..0x80042CFC`) and `+0x10A` to `+0x108` (`0x80042D00..0x80042D18`). The
routine then sums the trial block, copies the saved bytes back (`0x801DA05C..0x801DA078`) and calls
the aggregator again (`0x801DA080`). That second run restores the maxima but has no saved copy of
the current values, so they stay lowered.

### Addresses

| Address | What |
|---|---|
| `0x801D9C14` | The candidate step (menu overlay, PROT 0899). |
| `0x801D9E94` | The trial write into the record's equip byte. |
| `0x801D9F68` | The aggregator call over the trial equipment. |
| `0x801DA080` | The aggregator call after the restore. |
| `0x80042CE4..0x80042D18` | The current HP and MP clamps in `FUN_80042558` (`SCUS_942.54`). |
| `0x80084708 + char * 0x414` | Character record; `+0x104` / `+0x106` HP max / current, `+0x108` / `+0x10A` MP. |

### Scope

Only hovering a row that lowers a maximum has this effect: in practice an accessory row, since the
HP and MP boosts are accessory passives. A character who is already below the previewed maximum
loses nothing. The shop's party compare column `FUN_801D4C28` previews the same way for each member,
but it previews only equipment-class pieces and none of those has an HP or MP boost, so the shop
does not clip. Evidence: the disassembly, and the retail routine run in the `crates/retail-exec`
interpreter (`equip_candidates`), where frames that previewed a lower maximum clipped the record,
and a capture in an emulator ([below](#what-was-captured-equip-hover)).

### In the port

The port previews on a copy of the record (`aggregated_menu_block` in `engine-menus`), so the
preview does not change the character, and it does not reproduce the clip. The differential allows
the retail behaviour as the only record change that a preview frame may make.

### Verifying it

Equip an HP-boosting accessory, heal to full and open Equip, then that accessory's row, and hover Remove. Back out and
read the Status page: current HP is the unboosted maximum. In a debugger, put a write watch on `+0x106` of the
character's record (Vahn: `0x8008480E`); it fires inside `FUN_80042558` at `0x80042CFC`, called from `0x801D9F68`.

<a id="what-was-captured-equip-hover"></a>

### What was captured

PCSX-Redux on the USA disc, from the catalogued state `menu_equip_candidates_conc_retail`
(fingerprint `d2dbff5e...`: the pause menu's Equip candidate list over `conc`, Vahn, reached by pad
from a memory-card boot). Poked: Vahn's first accessory byte (`0x800848A3`, record `+0x19B`) written
to the Life Armband (`0xC1`, max HP +25%), and his current HP to 9999 so that the next aggregator
run limits it to the boosted maximum, which made him 2008 / 2008. The rest is pad input through the
[forced-battle
probe](../../tooling/pcsx-redux-automation/probe-traps.md#the-forced-formation-battle-probe)'s
`--pad` drive: Circle out of the weapon list, Down four times to the accessory row, Cross into its
list, Up onto Remove, Circle twice to back out. Command:
`forced_battle.py --state menu_equip_candidates_conc_retail --poke-at 5:0x800848A3=0xC1 --poke-at 30:0x8008480E/2=9999 --pad 60:CIRCLE --pad 100:DOWN --pad 130:DOWN --pad 160:DOWN --pad 190:DOWN --pad 230:CROSS --pad 270:UP --pad 310:CIRCLE --pad 350:CIRCLE --write 0x8008480E/2`.

The one store into Vahn's current HP came on the frame the cursor reached Remove: `0x80042CFC`, returning to
`0x801D9F70`, the aggregator call at `0x801D9F68`. Current HP went 2008 to 1607 there; the comparison column showed
`2008 -> 1607`. After backing out with nothing equipped or removed the maximum read 2008 again and the current HP 1607.
Grade `capture` (a poked accessory and HP).

## A win with only Terra standing gives her the wrong EXP

**Status:** explained
**Reported as:** not a community report. Found while porting the EXP split, and asked whether it can happen at all.

Terra fights beside Noa in Snowdrift Cave as an AI companion. The EXP split leaves her out of the
count it divides by, so a win with only Terra standing divides by zero. The PlayStation's divide
does not stop on that. It returns the largest number it has (all bits set), and the game adds that
to Terra's EXP. Her EXP drops by one, or, if she has none yet, jumps to the limit of 9,999,999. The
results window reads the same value as a signed number and shows `0`. Terra never levels up, so
there is no other effect.

### Mechanism

The full trace is on the level-up page ([XP
distribution](../../subsystems/level-up.md#xp-distribution)): the divisor loop skips seat byte `4`
(`0x8004F164`), the `divu` at `0x8004F198` has no check for zero, the loop that adds the EXP
includes every standing member (`0x8004F2B4`), and the limit at `0x8004F308..0x8004F33C` reduces a
wrapped `0xFFFFFFFF`.

### Scope

The fight must end while Noa is down and before Terra's next turn, since that turn always revives seat 0, and with
Noa below half HP it heals her instead. Damage over time never downs a member. So a monster has to take Noa from half
HP or more to 0 after Terra's turn and then flee at the start of the next round, ahead of Terra, with every other
monster already dead. Each party member's action setup sets Terra's live HP to 200 (`0x801EEE38`), the field the flee
roll reads, and a downed Noa doubles the monster side of that roll.

In Snowdrift Cave this cannot happen. The Mushroom, the only monster there whose roll can pass,
needs Terra above about 240 HP, which only Noa healing Terra gives, and its swing does at most about
25 to Noa, short of half her HP; a second monster adding its hits must die in the same time, and
that uses the action with which Noa would heal Terra.

It cannot happen on the rest of the way to Mt. Rikuroa either. The monster that downs Noa has used
its turn, so it must flee next round before Terra, whose turn-order key is at least 46; the species
on that route reach 37 at most. The Hornets of Drake's overworld are fast enough, but the Ravine's
doors block their region until long after Terra leaves
([level-up](../../subsystems/level-up.md#xp-distribution)). A cheat code that keeps Terra in the
party or moves the fight elsewhere can still cause it.

Evidence: disassembly, the scenes' collision grids, doors, formation and region tables and the
`terra_party_battle` capture for reachability, and the `crates/retail-exec` interpreter for what the
split writes and what the window draws.

### In the port

The port uses a divisor of at least one, so Terra gets the whole share and the window shows it.

### Verifying it

In a Terra fight, put a write watch on Terra's EXP word `0x80085344` and a breakpoint at
`0x8004F198`; on a win with Noa down, `s2` reads `0` at the `divu` and the watch triggers at
`0x8004F2B8` with all ones added.

