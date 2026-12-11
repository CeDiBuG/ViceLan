# Kerosene Multi

Co-op for America on ViceHook: the players of a lobby see each other in free roam.
Built as `Multi.asi`, installed beside `ViceHook.dll`.

This repository is **the mod only**. [Kerosene](https://kerosene.gg), the menu that loads ViceHook and
carries the mod's page, is a separate project: nothing here needs its sources,
and nothing here is part of the emulator.

There is no server of ours. By default the [ROCKNITE](https://online-services.rocknite-studio.com/nodes.json)
nodes relay each player's packets to the other members of the lobby, which is
what makes it work behind NAT without anyone hosting anything.

**This fork adds a LAN mode**: the relay can run on one of your own PCs, so a
group on the same network plays without Internet. It is built into the mod
(*host a LAN server* in the menu) and also ships as a standalone program,
**`lanrelay.exe`**, for a PC that is not running the game. See
[Playing on a LAN](#playing-on-a-lan-without-internet).

Inside a lobby one player is the **host**: the one who created it. Its game also
owns the world the others copy — the clock, the sky and the wanted level — so the
police and the time of day are the same on every screen. Each client stays the
only authority on its own ped; nobody is authoritative on the pedestrians, the
traffic or the story, which each game simulates from its own save.

## Quick start

1. Install the mod ([below](#install-on-windows)); `ViceHook.dll`
   (it comes with Kerosene) must already be in the launcher's `mods` folder.
2. In game: Kerosene menu > **Addons > Kerosene Multi > Multiplayer**. The mod
   ships **off** (`enabled=0`): switch **On**.
3. Same network? Use [**Local network**](#playing-on-a-lan-without-internet):
   one PC hosts, the others join its address, then everybody uses the lobby code.
4. Otherwise create a **private lobby** (6-character code) or a **public** one
   (no code, listed) and the others join it from the same page.

The player who created the lobby is the **host** and says so on the status line;
the others are `client`s and copy its world. A lobby made by two players who both
left the code empty is two lobbies: the code is what puts everyone in the same one.

`F8` shows and hides the status line (the page's `Status line` row does the
same, and remembers it). **Hold `players_key`** (`alt` by default) to list who is
there. Any key name works (`tab`, `shift`, `f7`, `p`, `0x12`).

The game must be able to reach the network. If your launcher sandboxes it with
no network interface, a mod that dials out fails on every address: enable the
network for the game there.

## Playing on a LAN, without Internet

The mod speaks the ROCKNITE node protocol itself ([`src/relay.rs`](src/relay.rs)),
so a lobby can live on one PC of your network and nothing leaves the house. No
TLS, no account: it is meant for a trusted LAN. Lobbies exist only as long as the
relay runs.

There are two ways to run that relay. Both listen on **TCP port 7777** and are
joined the same way.

| | Host in the game | `lanrelay.exe` |
|---|---|---|
| What it is | The relay runs inside the game process (`Multi.asi`). | A small console program, no game needed. |
| Use it when | One of the players hosts. | A PC or server relays for everyone, or you want it up before the game starts. |
| Start | Menu: *Host a LAN server on this PC*. | Double-click it, or `lanrelay.exe --port 9000`. |
| Stop | Switch the row off. | Close the window (`Ctrl+C`). |

### 1. Open the port (the PC that relays)

Windows asks the first time; allow it on **Private** networks. Or, once, in an
administrator PowerShell:

```powershell
New-NetFirewallRule -DisplayName "Kerosene Multi LAN" -Direction Inbound -Protocol TCP -LocalPort 7777 -Action Allow -Profile Private
```

### 2a. Host in the game

Kerosene menu > Addons > Kerosene Multi > Multiplayer:

1. Switch **On**.
2. **Local network (no Internet)** > **Host a LAN server on this PC**. **Your
   address** shows what the others type, like `192.168.1.20:7777`.
3. Back on the Multiplayer page: **Create a private lobby**. A 6-character code
   appears.

### 2b. Or host with `lanrelay.exe`

```powershell
.\lanrelay.exe              # port 7777
.\lanrelay.exe --port 9000  # another port
```

It prints the address to use (`192.168.1.20:7777`) and a line for every lobby,
join and leave. Every player, the host's PC included, then *joins* it as below.
Only one relay can use a port: do not run `lanrelay.exe` and the in-game host on
the same PC and the same port.

### 3. Join (every other PC)

1. Switch **On**.
2. **Local network (no Internet)** > **Join a LAN server** = the address above.
   The port 7777 is assumed when you type only the IP.
3. Multiplayer page > **Join with a code** = the host's code.

**Use the Internet instead** forgets the LAN server. **Network** shows which of
the two the mod plays on.

### Settings

The same things live in `Multi/settings.ini`:

| Key | Meaning |
|---|---|
| `lan_host=192.168.1.20:7777` | The relay to use. Empty: the Internet nodes. |
| `lan_serve=1` | Run the relay inside this game. |
| `lan_port=7777` | Port of that relay (1024 and up). |
| `nodes_url=http://192.168.1.20:7777/nodes.json` | The long way of `lan_host`. |

### If a client lags

The host's street is the usual cause: lower `ent_max` (peds and cars handed out,
default 8) or set `entities=0`. `ViceHook.log` has a `load: N passes a second`
line every ten seconds that shows it.

## Install on Windows

```powershell
.\windows\build.ps1                 # -> dist\KeroseneMulti-<version>.zip
.\windows\install.ps1 -Mods "D:\path\to\launcher\mods"
```

The zip holds `Multi.asi`, `Multi\settings.ini`, `lanrelay.exe`, the installer
and [`windows/INSTALL.txt`](windows/INSTALL.txt), which is what to give
friends. Pushing a tag `vX.Y.Z` makes GitHub Actions
([`.github/workflows/release.yml`](.github/workflows/release.yml)) build it and
attach it to the release.

## Fork notice

This repository is a fork of
[Satanas1275/Kerosene-multiplayer](https://github.com/Satanas1275/Kerosene-multiplayer).
Changes: the LAN relay and its page in the Addons menu, each player drawn with
the character they actually play (`pm` in the packet), a cap on the host's
street (`ent_max`), a fallback car when a peer's car will not stream in, and
the native Windows build and installer. Same licence, same credit to the
original author (see below).

## The menu (Addons > Kerosene Multi)

The mod is an **addon**: Kerosene's own menu carries it, under
**Addons > Kerosene Multi > Multiplayer**. The public lobby list is one row
further, on its own page. There is no second menu of the mod's own any more:
the status line and the player list are all it draws in the game.

| Entry | What it does |
|---|---|
| `On` | The switch. Off: nothing is sent, no ped is drawn. It is `enabled=` in the file, so it survives a restart. |
| `Status line` | Hides the line at the top of the screen (the same as `F8`), and remembers it. |
| `Name` | Your name, as the others see it. Changing it disconnects you from the lobby and dials **that same lobby** again under the new name — by its code if it is private, by its id if it is public. If the lobby no longer exists (host gone, last player left, admin deleted it), it does **not** make a new one: you stay offline until you pick a lobby. |
| `Create a private lobby` | A lobby of your own with a 6-character code, shown at the top of the screen. |
| `Create a public lobby` | A lobby of your own, listed for everyone: no code. |
| `Join with a code` | Type a private lobby's 6 characters. |
| `Public lobbies` | A page of its own: id, players, full or open, class. `Refresh` asks the nodes again, and the list keeps itself fresh while Kerosene's menu is open (the service publishes it with a 30 s ttl). Picking a row joins it on the node that hosts it. |
| `Leave` | Leave the lobby and stay out until you pick another. |
| `State`, `Players` | What the mod is doing, and who is in it, live. |

Kerosene keeps the keyboard while its menu is up, so the game does not walk,
drive or fire behind it; the mod itself never takes the keys any more.

## Settings and menu files

The Addons page writes `Multi/settings.ini`, which the mod re-reads once a
second (a change drops the session and redials with it), and reads
`Multi/status.ini`, which the mod rewrites once a second. Editing either file by
hand does the same thing.

## What it syncs

| | |
|---|---|
| Position, heading | 20 times a second (`sync_hz`), walked frame by frame between the last two packets |
| Health, alive/dead | each packet |
| Remote player | a ped of `ped_model` (the protagonist by default), invincible, drawn along the segment its two last packets describe instead of jumping at each one |
| A player in a car | the car crosses over with them: model, position and heading in the packet, rebuilt and driven on the other side |
| Clock, weather, wanted level | read in the host's game, in every packet, applied by the clients |
| Host / client | the player who created the lobby owns the world; the status line says which one it is |
| Pedestrians and vehicles near the host | its own nearby list, 24 nearest within `ent_radius`, `ent_hz` times a second, rebuilt as puppets |
| Their gait and their drivers | every replicated ped walks its own way with `TASK_GO_STRAIGHT_TO_COORD`, every replicated car holds a driver who drives it with `TASK_VEHICLE_DRIVE_TO_COORD` (`peds_walk`, `drivers`) |
| Not (yet) | weapons, damage, what the peds and the drivers decide on their own, the mission and the story |

The **host's game is the clock, the sky and the police for everybody**: it reads
`GET_CLOCK_HOURS` / `GET_CLOCK_MINUTES`, `GET_NEXT_WEATHER_TYPE_HASH_NAME` and
`GET_PLAYER_WANTED_LEVEL` and puts them in its packets; a client applies them with
`SET_CLOCK_TIME` (when the two drifted more than five game minutes apart),
`SET_WEATHER_TYPE` (when the weather changed) and
`CLEAR_PLAYER_WANTED_LEVEL` + `VI_RAISE_PLAYER_WANTED_LEVEL` (that one only
raises, hence the clear first). The game then sends its own patrols after every
player from the same wanted level, so a chase in one place is a chase on both
screens. The other side of that: a client's own crimes do not raise its stars —
the host's level is the one that counts.

## The host's street

The pedestrians and the vehicles are replicated the same way the clock is: the
host reads the list its own game keeps of what is around it
(`GET_PED_NEARBY_PEDS` / `GET_PED_NEARBY_VEHICLES` — those do not fill the buffer
they are given, they write a pointer to the game's managed array in its first
cell, the layout Kerosene read in game on 2026-12-02), keeps the 24 nearest
within `ent_radius`, and sends them `ent_hz` times a second. A client
`REQUEST_MODEL`s each model, creates a puppet through the game's own async
create — peds and vehicles both, the vehicle cells being Kerosene's — and
deletes it when the host has not had it for three packets.

What moves them is the game, not this mod. A puppet that is only placed every
packet slides: the model has no gait. So a replicated pedestrian is given
`TASK_GO_STRAIGHT_TO_COORD` towards the packet's position, with a move-blend
ratio derived from how fast the host's ped is going (under 1.4 m/s it walks,
above it jogs, above ~4 m/s it runs), and it is re-tasked only when the packet
has moved more than `WALK_STEP` — re-tasking every frame would restart the gait
every frame. A replicated car gets a driver: an ambient ped is spawned, seated
with `SET_PED_INTO_VEHICLE` in the driver's seat, its engine is turned over with
`SET_VEHICLE_ENGINE_ON`, and it is told `TASK_VEHICLE_DRIVE_TO_COORD` to the
packet's next position in the game's own normal driving style. The wheels turn,
the suspension works, the engine sounds, and the seat is not empty.

Both fall back to `SET_ENTITY_COORDS_NO_OFFSET` when the game cannot walk or
drive the error away: a teleport (more than 6 m for a ped, 15 m for a car), a
ped that has made no progress for 1.6 s — behind a wall — or a car stuck for
2.5 s. That placement is also what a lobby with `peds_walk=0` or `drivers=0`
uses for everything, which is the old, carried behaviour.

**The other players are not carried like that.** A remote player's packet gives
a segment — where it was and where it is now, `sync_hz` apart — and the puppet
is placed *inside* that segment on every frame ([`src/glide.rs`](src/glide.rs)):
a peer walking the street is drawn walking at the game's own frame rate, not
moved a packet's worth of ground at a time, which is what read as a teleport
every few seconds. Tasking the ped to walk to the packet itself reads worse: the
task starts when that position is already stale, and a task that never finishes
is only corrected by a placement, which is the jump. A packet lost on the way
does not freeze the puppet either: it is carried a quarter of a segment past the
newest packet, and waits there for the next one.

The ped has a gait too. This build has **no animation task** (`TASK_PLAY_ANIM`
is not among GTA VI 1.0.2.1's natives, as Kerosene's `npc.cpp` found), so the
only walking the engine plays is the one a walk task asks for. The puppet is
given `TASK_GO_STRAIGHT_TO_COORD` aimed **25 m past** the player, along the way
they are going, refreshed every 0.7 s: it never arrives, so it never stops
walking, and the placement above keeps it exactly on the interpolated spot. A
player who stops has their tasks cleared (`CLEAR_PED_TASKS`) so the ped idles.

There are no ids on the wire and none are needed: an entity reference means
nothing in another game, and the pool hands a freed slot to whatever is created
next. So a snapshot entry is matched to the nearest puppet of the same model,
within `MATCH_RANGE` ([`src/entities.rs`](src/entities.rs)): a car that drives
keeps its puppet, one that has moved further than that between two packets is
simply a new one.

`local_population=0` (the default) then holds the client's own pedestrians and
traffic at zero while the host's world is actually coming in — the density
natives are per-frame, so the client's city comes back by itself the moment the
host goes quiet, and a player alone in a lobby keeps their own world. Set it to
1 to keep both cities, at the price of seeing the host's cars and peds twice.

## Your own car

When the local ped is sitting in a vehicle (`IS_PED_IN_ANY_VEHICLE` /
`GET_VEHICLE_PED_IS_USING`), the packet says which car it is and where that car
is: `v` carries the game's model key, the position and the heading. The other
side makes that model, seats your puppet in the driver's seat with
`SET_PED_INTO_VEHICLE`, and eases the car onto the packets — aimed at where the
car is going (last packet plus the speed the last two packets imply), not where
it was, so four packets a second do not read as four jumps. Getting out deletes
the car and puts the ped back on its own feet. The pragmatic part: the wheels do
not spin and the engine is not the one you hear, because the car is placed
rather than physically driven — but it is in the right place, on both screens.

This is also why a stolen car used to look like a teleporting pedestrian: only
the ped crossed over, it was tasked to walk after a car doing 30 m/s it could
never catch, and the fallback put it back on the packet every couple of packets.
The host's own car is left out of the nearby list for the same reason: it is
already crossing over as a car, not as one more vehicle of the street.

What is still each player's own: weapons and damage, what a replicated ped or
driver decides on its own (the walk and the drive are ours, not their AI), and
the missions, the jobs and the story progress, which are the save's. A guest
script cannot carry the story machine from one game to another.

The local ped is read with `PLAYER_PED_ID` / `GET_ENTITY_COORDS` /
`GET_ENTITY_HEADING` / `GET_ENTITY_HEALTH`; remote ones are moved with
`SET_ENTITY_COORDS_NO_OFFSET` once per frame on the segment, with the velocity
that segment implies: a task does not move them (`TASK_GO_STRAIGHT_TO_COORD`
left the double standing while the packets walked away), and there is no
animation task on this build, so they slide on their idle clip:
`SET_ENTITY_COORDS` places a ped's *centre*, so the puppets hovered their own
height above the ground, gravity pulling them down between two packets. Model names become keys with the game's own hash
(MurmurHash3_x64_128, low 64 bits), checked in [`src/model.rs`](src/model.rs)
against the player key Kerosene verified in game. The model is requested and
waited for before the first spawn — a script that spawns a ped whose model is
not streamed in gets nothing — and the ped itself is created through the game's
own async create: ViceHook's `spawnPed` looks for the calling script program on
TLS slot 16, which this build does not use, so every call fails there (Kerosene
hit the same wall and wrote the sequence; [`src/game.rs`](src/game.rs)'s
`create` module is that sequence). ViceHook's `spawnPed` is still tried when
that path is unavailable, so a build where it works needs none of it.

## How it is laid out

| File | |
|---|---|
| [`src/netio.rs`](src/netio.rs) | URLs, `native-tls` streams (SChannel on Windows), one HTTP GET |
| [`src/ws.rs`](src/ws.rs) | WebSocket client that buffers partial frames: the mod polls, it never blocks |
| [`src/net.rs`](src/net.rs) | node list, `hello`, `create_lobby`/`join`, `relay`, ping, reconnect with backoff |
| [`src/proto.rs`](src/proto.rs) | the envelopes and our packet (`{"t":"s","n":…,"p":[…],"h":…,"hp":…,"a":…,"r":"host","w":{"tm":[21,40],"wt":…,"wl":3}}`) |
| [`src/entities.rs`](src/entities.rs) | the host's peds and vehicles on the wire, and matching them to the puppets a client draws |
| [`src/share.rs`](src/share.rs) | what the net thread and the script fiber exchange |
| [`src/addon.rs`](src/addon.rs) | Kerosene's addon page (API 1.1): its rows turn into the same `Command`s |
| [`src/live.rs`](src/live.rs) | `Multi/settings.ini` and `Multi/status.ini`, re-read and rewritten while the game runs |
| [`src/game.rs`](src/game.rs) | ViceHook's exports (resolved with `GetProcAddress`), the fiber, the puppets, the HUD |
| [`src/relay.rs`](src/relay.rs) | the LAN relay: node list, lobbies and relay on one TCP port |
| [`src/bin/lanrelay.rs`](src/bin/lanrelay.rs) | that relay as a program of its own (`lanrelay.exe`) |

The network thread never calls a native and the script fiber never blocks: the
fiber writes the local ped into `Shared` once a frame and reads the peers back,
the thread does everything else.

## Limits

- A lobby is local to one node: everyone must be on the same node, which the
  node list handles by picking the quietest one. `node_id=` pins one.
- A private lobby's code is a secret of six characters, and only the creator
  needs to share it. A public one has no code: the service lists it
  (`GET /v1/online/lobbies`) and it is joined by its id, on the node the list
  names. The list is a few seconds behind: a lobby made now appears shortly.
- The menu takes the keyboard while it is open: the game does not walk, drive
  or fire on the keys it reads, and it keeps them until the keys that closed it
  are released. Kerosene's own menu blocks input the same way.
- The status line and the player list are drawn by ViceHook, over Kerosene's
  menu when it is open, which is harmless.
- The default `game_id` is `america`, the product the node list carries for this
  mod. A node that still only knows `gta-vi` will not take it.

## Verification note

- this mod was made by Satanas1275 (me)
- my discord is satanas1275
- my fluxer is Satanas1275#1589
  
## Licence

The mod's own code is under the Creative Commons
[Attribution-NonCommercial-ShareAlike 4.0 International](https://creativecommons.org/licenses/by-nc-sa/4.0/)
licence (`LICENSE`): play it, change it, pass it on — with credit, without
selling it, and under the same terms.

What it links against keeps its own terms: ViceHook is MIT, and the natives it
exposes (`sdk/inc/natives.h`) are CC BY 4.0. The emulator and the game are not
this repository's, and neither is their licence.

