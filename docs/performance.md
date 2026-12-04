# Performance

Phase 6 (design §5, §11): a load generator whose clients play (they gather, fight, thieve, talk, trade, bank, walk and
idle where the live worlds' players do), a bench that boots a deployment live under it, and fastrsc measured against
the user's target (design §1) on a four-core stand-in for the live box: Against the target, below. At milestone 1 the
full deployment, ten worlds of 2,000, holds on this box: all 20,000 at 3 logins a second, every world inside its tick at
p99, on 1.82 cores, 0.91 times the budget of two. On an i5's slower cores that is about 1.05 to 1.19 times. Before the
perf pass it did not hold: it filled the four cores at 9,275 to 15,479 players and its logins stopped being answered.
What to optimise next ranks the fixes, the login path first; the perf pass did items 1 and 4 to 8, the third pass the
view. The earlier passes' numbers, from walk-and-chat clients, follow.
The store against upstream's is `docs/persistence-bench.md`.

## The load generator

Module `:load` (`load/`, `fastrsc.load`), one fat jar, `load/build/libs/fastrsc-load.jar` (`:load:fatJar`). It speaks
the custom client's protocol with its own encoding (`Wire`, kept out of the server's protocol layer), takes the
login's RSA and the chat cipher from `server`, and reads the realm's world image from `world`; it never runs the engine.

**A client** (`Client`) is one virtual thread. It connects, reads the session id, and logs in as a 10010 custom client:
the password in the RSA block, then the client's limitations as `mudclient.tellLimitations` sends them (mudclient.java:
15028-15052), the highest id of each kind its definitions hold. Then it reads what the server sends into its `View`,
parsing only the frames that feed it and skipping the rest by length: its server index (25), its tile, sprite and the
size of its local player list (the first 32 bits of 191), the NPCs in view (79, the known list kept in the server's
order, each moved, turned or removed, then the new ones), the ground items in view (99), its inventory (53, 90, 123),
its hits (156, 159), an open menu (245, 252), bank (42, 203), shop (101, 137) or trade (92, 97, 20, 128), a death (83)
and each server message's text, type and sender (131). Once a tick, on each player update, its activity acts on the
view, sending a packet or two as a player clicking would; every client also chats (216) every 30 to 120 s, changes its
combat style (29) every few minutes and heartbeats (67) every 5 s. A refused or unanswered login is tried again; a lost
connection logs in again.

**The activities** (`Act`), each a small state machine over the view:

| Activity | What it does |
|---|---|
| Mine, chop, fish | Works its site's rocks, trees or fishing spots within its level (136 or 79 on the tile, the command the fishing spot's tool needs); clicks again once its inventory changed or its patience ran out, or on Cabbage's batching once it stopped changing. A full inventory goes to the bank three times in four (the atlas's route, the banker asked, everything but the tools deposited a stack a tick, the bank closed, the route back), else is dropped where it stands |
| Fight | Attacks the nearest NPC of its camp that is not fighting (190), eats below half its hits (90 on its food), takes bones and coins within three tiles (247) and buries the bones; drops what fills its inventory |
| Pickpocket, steal | Pickpockets its site's marks within its level (202 or 203, whichever command is "pickpocket"), or steals from its stalls (136 or 79); eats when hurt, fights back when caught, drops loot once full |
| Talk | Talks (153) to its site's NPCs from a list of townsfolk, shopkeepers and quest givers that stay where they are, answers each menu at random after one to four ticks (116), closes a bank or shop the talk opened, then waits 10 to 35 s |
| Trade | Two accounts at one bank: the lower-numbered asks (142) every one to three minutes, the other answers the request (a type 6 message with the asker's name and no text) with its own; each offers coins and an item (46), accepts (55) and confirms (104). Upstream saves both at a trade's end |
| Wander | Walks from bank to bank by the atlas's routes, a minute or so in each |
| Idle | Stands about its tile, a short walk every few seconds: the crowd at the banks |

A client that dies, or loses its route (no progress after six resends), stands about where it is from then on.

**The atlas** (`Atlas`, `Grid`), read once per realm from its world image: the rocks, trees, fishing spots, stalls,
attackable NPCs of combat level 2 to 40, pickpocket marks and talkers of the ground floor outside the wilderness, grouped
into sites by 16-tile cell; each site's start beside a target it reaches, the targets reachable from there, and the
nearest bank within 160 steps with the route there and back; the banks as towns, each with routes to its four nearest.
A step is allowed as `PathValidation.checkAdjacent` allows it with no mobs (`Pathing.adjacent`), and a route's waypoints
are the furthest tiles `Path.addStep`'s slide reaches exactly, so the server walks a route as found; each walk leg is
at most 45 steps. Routes are found once and shared: no client plans. Uranium's atlas, in 2 s: 431 woodcutting, 41
fishing, 38 mining, 4 stall, 207 fighting, 70 talking and 87 pickpocketing sites, 17 banks and 64 routes between them.

**The mix and the spread** (`Mix`). Each account's activity is drawn from the mix's weights, and its site from that
activity's sites with weight `(rank + 1)^-crowding`, rank 0 being the site with the shortest walk to a bank. Crowding 0
spreads the players evenly over every site on the map; 1.3, the default, gathers about half of each activity at its
five busiest sites. Traders come in pairs on one bank; idlers stand at the townsfolk's spawns (bankers and men), ranked
by their town. The default mix, `mine=20,fish=12,pickpocket=12,stall=4,chop=7,fight=8,talk=4,trade=4,wander=7,idle=22`,
and the crowding are shaped on the live worlds (below, Calibration).

**Accounts** (`Kit`, `Seed`) are made from a seed before the servers boot, so two stores seeded alike hold the same
rows: the activity's skill at 30 to 99 (a fighter's attack, defence and strength at 35 to 85, its hits above them),
every other skill at 1 to 45; its tools (rune or bronze pickaxe and axe by level; every fishing tool, 2,000 feathers and
bait), a fighter's mithril, adamantite or rune armour and scimitar by level (worn in the inventory, or on the equipment
tab on Cabbage) and fourteen lobsters, swordfish or sharks, others a few lobsters and odds and ends; a sleeping bag on a
fatigue world; 5,000 to 105,000 coins; a bank of 40 to 160 stacks of tradeable items; six to eighteen quests (most
done); twenty cache keys; a few kill counts. Into the deployment's Postgres through `PgCharacterStore`'s inserts, each
identity with its free session and its character in its realm, at its site's start, logged in once already, last seen
from 127.0.0.1.

**The login rate.** Every client logs in from 127.0.0.1, which the packet filter exempts from the guesses, the players
per IP and every ban; fastrsc has no `max_logins_per_second` yet (`docs/backbone.md`, Not done), and its login executor
takes `max_logins_per_server_per_tick` (5) a tick, 7.8 a second at 640 ms. The bench ramps each world at `--rate`
logins a second, 4 by default, within it, and changes no rule. Each login costs the server a bcrypt check (cost 10).

**What it does not do.** The custom client only: no 235 client yet (its login, ISAAC framing and its own payloads
would need a second view parser). The ground floor only: no ladders, so no Dwarven Mine, no upper floors and no
dungeons, where the live worlds keep a third of their players. No smithing, cooking, crafting, magic, prayer, ranged,
agility or herblaw; no PvP, duels, shops bought from, private messages or friends; no sleeping, so a fatigue world's
gatherers reach full fatigue and gather on without experience. A client acts once a server tick, on what its view shows,
and its packets go when it acts: no human reaction-time spread within a tick.

**Where it runs above a live world.** Its clients log in again far more often than live players do. Over a run, about
one Uranium client in seven loses its connection and logs in again, against one in thirty on Coleslaw: about 0.4 logins
a second a world, all through the window. Most of them are idlers that the server logs out for standing still: with no
step aside at the server's warning, a run had 694 of them against 285 with it. Each login costs a bcrypt check and a
login notice to every world, so these logins weigh on the numbers below. The section Against the target says how much.
Its drop requests also run high: about 10,500 a minute in a world of 2,000, against about 1,000 items gathered. This is
not traced to its cause; ground items are about 4% of a Uranium tick and 17.6% of a Coleslaw one (r3). When the logins
back up, as in the r4 runs, its clients' retries, each after 30 s unanswered, add a storm of their own (What to optimise
next, item 2).

## Calibration

The bot's recordings of the live worlds hold every packet its bots were sent, other players in view included. One
evening of each (19:00 to 23:00 Europe/Amsterdam; Uranium 2026-11-11, 6.5 million bot-ticks; Coleslaw 2026-11-14,
7.4 million), aggregates only, players outside the swarm's 333 accounts counted as "others":

| | Uranium | Coleslaw |
|---|---|---|
| Online (`::online`) | 1,062 to 1,111 | 759 to 798 |
| Distinct IPs (`::uniqueonline`) | 227 to 240 | 73 to 75 |
| Others in view per bot-tick, mean / p50 / p90 / p99 / max | 28 / 8 / 86 / 129 / 155 | 26 / 5 / 66 / 86 / 91 |
| Everyone in view, the swarm included | 50 / 14 / 114 / 171 / 200 | 48 / 13 / 129 / 132 / 137 |
| Others' time in the busiest 1 / 5 / 10 regions (48 × 48) | 24% / 63% / 79% | 26% / 73% / 83% |
| Regions holding 50% / 90% of it | 4 / 25 | 3 / 20 |
| Others moving / in combat / standing still, per tick | 22% / 0.7% / 78% | 8% / 0.7% / 91% |
| Still beside a rock / fishing spot / furnace or anvil | 29% / 14% / 12% | 2% / 7% / 1% |
| Bytes a bot was sent per tick, mean / p99 | 636 / 5,769 | 312 / 2,159 |
| Player updates (234) of those bytes | 84% | 74% |

The live "others" are mostly other people's bots: a thousand accounts from a couple of hundred IPs, the population flat
all evening, half to three quarters standing still for ten ticks or more. The busiest regions are the Dwarven Mine
(underground), Falador, Catherby's beach, East Ardougne's market and its upper floor, the Fishing Guild and Al Kharid.
So the default mix weights mining, fishing and pickpocketing, keeps fighting under one in ten, and leaves a fifth idle
at the banks; crowding 1.3 puts about half of each activity at its five busiest sites, near the live concentration. The
generator cannot reach the underground and upper floors (no ladders), so its crowds stand on the ground floor instead.

## The bench

`java -jar fastrsc-load.jar bench --jar <deployment jar> --data-root <dir> --out <dir>
[--realms radium=uranium.conf:1,kimchi=rsccoleslaw.conf:5] [--players 2000] [--rate 4] [--crowding 1.3] [--mix …]
[--settle 60] [--window 120] [--windows 1] [--server-cpus 6-9] [--server-heap 5g] [--server-jvm "<flags>"]
[--pg-shared-buffers 1GB] [--memory-limit bytes] [--port 43300]`, then `report <out dir>` (also run at the end). With
`--kind reference --ref-jar <jar> [--db-memory 1G]` it boots the reference jar instead, one world on its stock conf,
on MariaDB with upstream's schema (`docs/persistence-bench.md`'s deployment of it), its ticks taken from a method trace
of `Server.run` and its phases. For real clients (`docs/real-client.md`): `--guests <name>,… [--guest-at x,y]` seeds
admin accounts the bench never logs in, `--hold-file <file>` holds the crowd once in until the file exists, and
`--still-file <file>` stands it still meanwhile. `--feed-token <file> [--feed-port 44000]` turns each world's feed on,
on 127.0.0.1 at the port plus the world's number, for a map service to read.

- **The deployment** (`Servers`): one embedded Postgres 18.6 (zonky; 1 GB of shared buffers, `synchronous_commit` on,
  1 GB of WAL between checkpoints), migrated, seeded, vacuumed and checkpointed before the worlds boot; one JVM per realm
  running `fastrsc.backbone.Main` on a deployment file of its own with that realm's worlds (numbered across the
  deployment, ports from 43301, Postgres's bus, one auction-house world per realm), eight store lanes a world.
- **The data root** is the bench's own: every entry of the given root linked in, but its logs and the packet filter's
  files, and each named conf it lacks copied from the reference's `server/` (stock at `273e630b6`).
- **Each server JVM**: `-Xms` = `-Xmx` (`--server-heap`), generational ZGC, compact object headers, and a flight
  recording of the whole run (`settings=default`, execution samples every 10 ms, each thread's allocation every second),
  its repository on the data volume beside it.
- **The run.** An idle window of 20 s; then every world fills in parallel at the rate; once each has 99% of its players
  in, or 15 minutes after the last client started, a settle and the measured windows. Then the clients log out and
  each JVM is stopped with SIGTERM, which its shutdown hook answers with everyone's save (the time to exit is in
  `stops.tsv`). The cgroup's `memory.current` is checked against `--memory-limit` before each JVM starts and every 5 s
  of the ramp.
- **Per window** (`Probe`): each JVM's CPU (utime + stime) and RSS, Postgres's CPU (every process of it, the reaped
  backends included) and PSS (its shared buffers counted once), its WAL bytes, bytes written and read
  (`pg_stat_io`), commits and rows changed; the generator's CPU; the box's load average and the cgroup's memory at each
  end; per world the bytes its clients received, a histogram of the players each client had in view each tick, and
  what its clients did (`actions.tsv`), and one client in 20's server messages by activity (`messages.tsv`).
- **Per thread** (`Probe`): every server thread's `/proc/<pid>/task/<tid>/schedstat` at each end of the window, the
  nanoseconds it ran and the nanoseconds it sat runnable on a run queue, named from the recording's thread ids.
- **From the recordings** (`Report`): per world (each game thread is named `<world> : GameThread`) its `fastrsc.Tick`
  events (`server.tick.TickEvent`, design §5) with each phase and the game thread's allocation, and the game thread's
  own CPU per tick (schedstat, else `jdk.ThreadCPULoad`); per JVM the GC's pauses and collections, the heap after each
  GC, every thread's allocation and CPU, and the execution samples of the game threads (top frames, top lines and
  inclusive) and of the other threads, in the last window.

## The i5 stand-in

The live box is an i5-6600K: four cores, four threads, 3.5 GHz Skylake, 6 MB of L3, 16 GB of DDR4-2133, Postgres on the
same machine (design §1). This box is an i9-10900K, ten cores and twenty threads (`/proc/cpuinfo`: CPUs 0 to 9 are the
ten cores' first threads, 10 to 19 their siblings), 20 MB of L3, in a 32 GiB cgroup shared with other sessions.

- **CPU.** The server JVMs and Postgres run on CPUs 6 to 9, one logical CPU on each of four physical cores
  (`taskset -c 6-9` for the JVMs; Postgres's processes moved onto them once it is up, and the backends it forks after
  inherit it), and see four processors (`-XX:ActiveProcessorCount=4`, the box's default). The generator runs on CPUs
  0 to 5 and 10 to 15, leaving 16 to 19, the server cores' siblings, to the rest of the box. Other sessions' processes
  are not confined, so they also run on 6 to 9 and on 16 to 19: the cgroup has no `cpuset` controller to fence them
  off, and their processes are not ours to move. Each run records the load average at both ends of its window.
- **Memory.** The cgroup has no controller left for a child group, so the 16 GB is a budget, not a fence: heaps fixed
  (`-Xms` = `-Xmx`), Postgres's shared buffers at 1 GB, and each window's RSS of the JVMs and PSS of Postgres (its
  shared buffers counted once) reported against it.
- **What it does not emulate.** The i9's cores clock higher (up to 5.1 GHz against 3.9 GHz turbo), its L3 is 20 MB
  shared by all ten cores against 6 MB for four, and it takes DDR4-2933 against the i5's 2133 (this box's modules are
  not visible from here). A run here at four cores is optimistic for the i5 by about the clock ratio, more where the L3
  decides; the factors below are against this box's four cores.

## Against the target

The target (design §1): the live box runs two JVMs, one of five Coleslaw worlds (cabbage) and one of five Uranium worlds
(authentic), at 2,000 active players each, 20,000 in all, with Postgres beside them, and runs them easily. It is read
here as two tests. First, every world's tick finishes inside its tick (640 ms on Uranium, 430 ms on Coleslaw) at p99.
Second, the servers and Postgres use at most half of the four cores, leaving the rest for bursts, the operating system
and whatever else the box runs.

**The runs.** Each run is 2,000 clients a world, the default mix, logged in at 1 to 5 a second a world (`--rate`, the
ramp's logins a second per world), then a 60 s settle and one 300 s window. Servers and Postgres run on the stand-in's
four CPUs, with a 2 GB heap for one world and 4 GB for each JVM of five, and a flight recording with
`DebugNonSafepoints`. Crowding 1.3 is the realistic case: the live worlds keep 63 to 73% of their players in five
regions (Calibration). Crowding 0 spreads them over every site. Scripts: `scratch/load-persist/bin/i5.sh` and
`queue2.sh` under `~/projects/openrsc/fastrsc-data/`, outputs under `perf/`:
- r1, r1s, r1ref: `i5-r1-crowded-615bac7`, `i5-r1-spread-615bac7`, `i5-r1-reference`; the r1 repeat
  `i5-r1-crowded-615bac7-b`.
- r2, r3: `i5-r2-uranium5-615bac7`, `i5-r3-coleslaw5-615bac7`.
- r4, both JVMs, five Uranium and five Coleslaw worlds: `i5-r4-both-615bac7-rate3` (crowded, 3 a second),
  `i5-r4-both-spread-615bac7-rate3` (spread, 3 a second), `i5-r4-both-615bac7-rate1` (crowded, 1 a second).
- The runs at `4073937`: `i5-r1-crowded`, `i5-r1-spread`.
- r4 at milestone 1, crowded, 3 a second: `i5-r4-both-ms1`.

**The jars.**
- `615bac7`: this branch with main's protocol layer merged (main `5aacee8`), built by Gradle (`:server:fatJar
  :backbone:fatJar :load:fatJar`; deployment jar sha256 `ca0fc613…`). Every final number is on it. From the spread r4
  on, the load jar has `ce4ffbd`'s load sources compiled in (`bin/jar.sh`), which count the clients' logins per window;
  the deployment jar is the same.
- `4073937`: the branch before that merge. Its crowded world ran on a javac-patched jar of the same sources, its
  spread world on the Gradle-built one.
- The reference: `b62470c93` on MariaDB.
- `aa7e8349`: `main` at milestone 1, with the third pass and everything merged since, its deployment jar built by
  Gradle (`:backbone:fatJar`).

**Wall clock against CPU.** The box was shared all night. Its load average was 6 to 65 on 20 threads, and other
sessions' processes ran on the server CPUs too. So a tick's wall-clock time includes the game thread waiting for a CPU
(Wait, its schedstat run-queue time per tick: up to 48 ms in the runs of one JVM, 155 to 412 ms in the r4 runs, whose
four CPUs were full), and the ticks' percentiles move with the box. The capacity tests therefore use CPU: each process's
utime and stime over the window, and each game thread's own CPU per tick. CPU time moves with the box too, through the
shared L3 and the busy sibling threads, though less: the same single world took 89.5 ms of CPU a tick on a busy box
(r1, 47.8 ms of Wait a tick) and 56.6 ms on a quiet one (its repeat, 0.5 ms of Wait).

| Run | Jar | Worlds × clients | Crowding | In view, mean / p99 | Tick, mean / p99 / max (wall) | Game thread CPU / tick | Servers + DB (cores) | 10 worlds at this rate | JVM RSS + DB PSS | Out | Ticks cut short |
|---|---|---|---|---|---|---|---|---|---|---|---|
| r1 | `4073937` | 1 Uranium × 1,996 | 1.3 | 114 / 255 | 254 / 653 / 1,010 ms | 172 ms | 0.44 | 4.42 cores (110%) | 1,358 MB | 2.7 MB/s | 16 (more than 255 in view) |
| r1s | `4073937` | 1 Uranium × 1,998 | 0 | 31 / 108 | 332 / 865 / 1,320 ms | 164 ms | 0.45 | 4.5 cores | 2,214 MB | 1.5 MB/s | 0 |
| r1ref | reference | 1 Uranium × 1,996 | 1.3 | 114 / 255 | 914 / 1,448 / 1,815 ms (329 ticks of 469) | 728 ms | 1.33 (MariaDB 0.24) | 13.3 cores, and late | 2,938 MB | 2.0 MB/s | 0 |
| r1 | `615bac7` | 1 Uranium × 1,995 | 1.3 | 113 / 255 | 133 / 424 / 490 ms | 89.5 ms | 0.30 | 2.98 cores (75%) | 1,231 MB | 2.5 MB/s | 0 |
| r1, repeat | `615bac7` | 1 Uranium × 1,996 | 1.3 | 113 / 255 | 56 / 113 / 146 ms | 56.6 ms | 0.22 | 2.16 cores (54%) | 1,101 MB | 2.6 MB/s | 0 |
| r1s | `615bac7` | 1 Uranium × 1,998 | 0 | 30 / 113 | 62 / 119 / 143 ms | 62.0 ms | 0.25 | 2.45 cores (61%) | 1,069 MB | 1.5 MB/s | 0 |
| r2 | `615bac7` | 5 Uranium × 2,000 | 1.3 | 112 / 255 | worst world 79 / 166 / 377 ms | 73 to 79 ms | 1.13 | 2.26 cores (57%) | 4,771 MB | 13.8 MB/s | 0 |
| r3 | `615bac7` | 5 Coleslaw × 2,000 (430 ms) | 1.3 | 113 / 255 | worst world 112 / 325 / 505 ms | 78 to 90 ms | 1.51 | 3.01 cores (75%) | 4,676 MB | 19.6 MB/s | 13 (not built) |
| r4, 3 a second | `615bac7` | 5 Uranium × 1,038 to 1,107 and 5 Coleslaw × 1,130 to 1,176: 11,172 of 20,000 | 1.3 | 91 to 99 / 255 | worst Uranium 373 / 762 / 949 ms, worst Coleslaw 330 / 642 / 961 ms | Uranium 86 to 94 ms, Coleslaw 77 to 83 ms | 3.66 (Postgres 0.22) | 3.66 cores (92%) at 11,172, the CPUs full | 9,058 MB | 29.4 MB/s | 0 |
| r4s, 3 a second | `615bac7` | 5 Uranium × 864 to 923 and 5 Coleslaw × 923 to 1,009: 9,275 of 20,000 | 0 | 26 to 37 / 102 to 147 | worst Uranium 298 / 458 / 586 ms, worst Coleslaw 256 / 439 / 583 ms | Uranium 70 to 78 ms, Coleslaw 57 to 71 ms | 3.79 (Postgres 0.24) | 3.79 cores (95%) at 9,275, the CPUs full | 9,532 MB | 10.8 MB/s | 1 (not built) |
| r4, 1 a second | `615bac7` | 5 Uranium × 1,563 to 1,661 and 5 Coleslaw × 1,439 to 1,538: 15,479 of 20,000 | 1.3 | 98 to 111 / 255 | worst Uranium 547 / 847 / 925 ms, worst Coleslaw 392 / 616 / 908 ms | Uranium 132 to 143 ms, Coleslaw 93 to 102 ms | 3.74 (Postgres 0.18) | 3.74 cores (93%) at 15,479, the CPUs full | 9,504 MB | 33.8 MB/s | 0 |
| r4, 3 a second, after the perf pass | `perf` (`4695ecc`) | 5 Uranium × 1,998 to 2,000 and 5 Coleslaw × 1,998 to 2,000: 19,993 of 20,000 | 1.3 | 108 to 115 / 255 | worst Uranium 135 / 549 / 745 ms, worst Coleslaw 174 / 645 / 923 ms | Uranium 57 to 59 ms, Coleslaw 81 to 87 ms | 2.44 (Postgres 0.07) | 2.44 cores (61%) at 19,993 | 7,376 MB | 35.8 MB/s | 0 |
| r4, 3 a second, milestone 1 | `main` (`aa7e8349`) | 5 Uranium × 1,997 to 2,000 and 5 Coleslaw × 1,998 to 2,000: 19,988 of 20,000 | 1.3 | 107 to 115 / 255 | worst Uranium 51 / 130 / 229 ms, worst Coleslaw 100 / 206 / 322 ms | Uranium 31 to 37 ms, Coleslaw 52 to 65 ms | 1.82 (Postgres 0.06) | 1.82 cores (45%) at 19,988 | 9,454 MB | 35.7 MB/s | 0 |

"10 worlds at this rate" is the run's servers and Postgres, scaled by 10 over its world count, as a share of four
cores; the r4 runs have ten worlds, but fewer players than 2,000 a world. "Ticks cut short" are ticks the world's log
says an exception ended early. The r4 rows' clients are those online at the window's end.

**Run to run.** The r1 repeat ran the same jar on the same world with the box quiet: 0.5 ms of Wait a tick against
47.8 ms. Its game thread took 56.6 ms of CPU a tick against 89.5, servers and Postgres 0.22 cores against 0.30, and its
p99 was 113 ms against 424. The repeat is the final r1. The first run stays as the comparison with the reference
(Against the reference, below), which ran on a box as busy. A busy box adds over a third to the CPU time of one run.

**The r4 runs: ten worlds did not hold 20,000.** Each ramp kept pace for a while; then the four CPUs filled and the
logins stopped being answered.
- At 3 logins a second a world (30 for the deployment) the worlds kept pace to about 1,120 players each crowded and
  930 spread, peaked at 1,273 to 1,361 crowded and 1,076 to 1,171 spread, and lost players from then on.
- At 1 a second a world they kept pace for 27 minutes, to about 1,590 a world, and peaked at 1,819 to 1,926 on Uranium
  and 1,626 to 1,734 on Coleslaw.
- What fills the CPUs is the logins' bcrypt beside the growing game threads. During the ramps the carriers took 0.86
  to 0.97 cores a JVM at 3 a second and 0.31 to 0.39 at 1: early in the ramps, about 55 to 60 ms of carrier CPU a
  login, most of it bcrypt. Where the ramps fell behind, the two JVMs' game threads took 1.9 cores at 3 a second and
  2.3 at 1, their carriers 1.4 and 1.1. The slower ramp left the game threads more room: 15,479 players in its window
  against 11,172.
- After that the logins collapse (What to optimise next, item 2). In the windows of the spread run and of the run at 1
  a second, the clients got no login answered at all; the crowded run at 3 a second, which came before them, did not
  count its window's logins. Each world still took
  in at least 92 to 206 players whose clients had given up, by the worlds' own counts. The carriers spent 0.58 to 1.06
  cores a JVM, 89 to 92% of their samples bcrypt. Over each run, the logins left unanswered within the client's 30 s
  were 32,600 to 39,400 a world crowded at 3 a second, 41,100 to 48,000 spread, and 9,500 to 22,600 at 1 a second.
- The game threads' time went to the login notices: 44.6 to 65.2% of their samples (`Friends.everyone`, item 1),
  against 36.6% in r2. The view had 17.5 to 41.7%.

**Crowded against spread.** At the same rate, crowding 0 put 26 to 37 players in a client's view against 91 to 99, and
sent 10.8 MB/s against 29.4. A Uranium world's update phase took 45 to 59 ms a tick (wall) against 105 to 122. Its game
thread took 70 to 78 ms of CPU a tick at 864 to 923 players, against 86 to 94 ms at 1,038 to 1,107. The spread run still
filled the CPUs, at 9,275 players: the notices and the bcrypt do not depend on crowding. It began on a busier box (load
average 38.8 at its start against 9.2), so its lower count is not crowding's doing alone.

**Memory.** The servers' RSS and Postgres's PSS came to 9,058 to 9,532 MB, 55 to 58% of 16 GB:
- each JVM 4.3 to 4.5 GB, its fixed 4 GB heap (`-Xms` = `-Xmx`, all of it touched) and 0.3 to 0.5 GB beside it;
- Postgres 445 to 576 MB (1 GB of shared buffers, counted once).

That leaves about 6.5 GB for the operating system and the page cache. The heaps hold while the logins keep up: r2's and
r3's five worlds of 2,000 kept 1.0 and 1.1 GB after GC. They do not hold under the backlog. In the crowded run at 3 a
second, authentic's heap after GC climbed from 0.7 GB at the stall to 3.5 GB at the window's end, while its players
fell from 6,600 to 5,800; at 1 a second it went from 1.1 to 2.5 GB. A 4 GB heap would have filled within minutes more.

**Against the reference.** On the same crowded world of 2,000, the reference's game thread needed 728 ms of CPU a tick
against a 640 ms tick. It ran 329 ticks in the 300 s window where 469 were due, every one late, at a mean of 914 ms;
one reference world of 2,000 does not keep time on this box. fastrsc's game thread at `615bac7` needs 89.5 ms on the
same world, 8 times less, and the whole JVM 0.28 cores against the reference's 1.09 (and MariaDB's 0.24); that is the
first r1, run on a box as busy as the reference's, and the quiet repeat needed 56.6 ms. Both send the
clients the same bytes, 946 and 852 B per client per tick, on the same protocol. The reference's samples: the
appearances' half of the update 45% (`Player.requiresAppearanceUpdateFor` 32%, Player.java:669-681), the players' half
26%, the scenery in view 12%; its other threads are 59% bcrypt for the logins.

**What `615bac7` changed.** Main's protocol layer halved the crowded world's game-thread CPU, 172 to 89.5 ms a tick:
appearances and chat encoded once per view epoch, the scenery rescans skipped, the 255 cap. The cap also ended the
ticks that the 256th player in view used to throw out of (16 in r1 at `4073937`). Crowded and spread used the same CPU
before it, 172 and 164 ms: the spread world sees a quarter as many players, but pays it back in scenery, NPCs and ground
items across many more regions. After it, spread costs less than crowded, 62 against 89.5 ms.

**Where the time goes** at `615bac7`, inclusive shares of the game threads' samples in the window:

| | r1, 1 Uranium world | r1, repeat | r2, 5 Uranium worlds | r3, 5 Coleslaw worlds | r4 at 1 a second, authentic | r4 at 1 a second, cabbage |
|---|---|---|---|---|---|---|
| The view (`ViewUpdater.update`) | 64.9% | 53.4% | 43.0% | 71.6% | 28.5% | 41.7% |
| of which the players (`updatePlayers`) | 27.3% | 21.7% | 15.9% | 21.5% | 13.2% | 16.8% |
| the appearances (`updatePlayerAppearances`) | 10.0% | 6.7% | 6.2% | 14.2% | 5.1% | 10.5% |
| the scenery (`updateGameObjects`) | 11.2% | 10.6% | 8.4% | 7.5% | 2.5% | 2.2% |
| the NPCs (`updateNpcs`) | 8.5% | 6.1% | 5.8% | 8.2% | 4.5% | 6.3% |
| the ground items (`updateGroundItems`) | 4.1% | 3.9% | 3.5% | 17.6% | 2.1% | 4.8% |
| Login and logout notices (`Friends.everyone`) | 9.5% | 18.9% | 36.6% | 7.5% | 59.4% | 44.6% |
| Player ticks (`PlayerTick.process`) | 8.8% | 9.7% | 7.5% | 8.2% | 3.7% | 5.0% |
| NPC movement (`NpcAi.process`) | 4.1% | 5.4% | 3.7% | 2.5% | 2.4% | 2.2% |
| The socket writes (`GameServer.flush`) | 3.4% | 2.2% | | | 0.9% | 1.2% |

Off the game threads, each JVM's carriers (the clients' virtual threads) took 0.10 cores for one world and 0.44 for
five. Their Java samples were 72 to 85% bcrypt on Uranium and 50% on Coleslaw, the password check of the clients'
logins. The rest was the sockets. In the r4 windows they took 0.58 to 1.06 cores a JVM, 89 to 92% bcrypt.

**The bench's logins.** Its clients log in again far more often than live players do (The load generator, Where it
runs above a live world), at about 0.4 a second a world: r2's worlds each took in about 130 players in the window and
let as many go, by their own counts, 2.2 logins a second for the five. Each login costs three things:
- A bcrypt check (cost 10) on a carrier, about 55 to 60 ms of CPU: about 0.37 of r2's 0.44 carrier cores.
- `Friends.everyone` on every world of the deployment, which walks all of that world's players. It runs for each
  login, logout and privacy change anywhere in the deployment.
  - For a login, `backbone.online(hash)` is called again for each player walked (Friends.java:536). That call scans
    the world's own players before it asks the map of the other worlds' players (SharedBackbone.java:145-148,
    GameServer.java:207-214). So a login costs every world the square of its players: about 4 million player reads at
    2,000, 26 to 38 ms of game thread (the r1 repeat). A logout or a privacy change walks the players once.
  - The profiles' top line, the logout's friends test (Friends.java:538), is where the JIT's debug information puts
    the login's inlined scan, not a cost of its own. In the r1 repeat, whose only costly notices are its own logins,
    it holds 13.6% of the samples, all of them under `Friends.loggedIn`. A world's own logouts cost 0.1 to 0.2% of its
    game thread in r2 and r4, its own logins 4 to 7%, at about the same counts.
  - It is 36.6% of r2's game threads, where the five worlds take each other's notices. It is also most of r2's
    "between" phase: 22 ms a tick in each of its worlds, against 5 ms for the lone world.
- The login on the game thread (`enterWorld`, 4.9 to 19.7%). Nearly all of it is the same walk for the world's own
  login (`Friends.loggedIn`, GameServer.java:723); the join itself is under 1%.

Without these logins, r2 would need about 0.55 cores, not 1.13. This is an estimate: it takes off r2's bcrypt on the
carriers and all of its notice share. r3 would need about 1.21, not 1.51 (its carriers' bcrypt, 0.23, and its notices,
0.07). A live world's login rate is far lower than the bench's, but not zero.

**Distance to the target.** Neither test passes as built.
- **The tick.** Crowded, every Coleslaw world and nine of the ten Uranium worlds of the two r4 runs missed it. The
  worst p99 was 762 to 847 ms on Uranium, 1.19 to 1.32 times its tick, and 616 to 642 ms on Coleslaw, 1.43 to 1.49
  times. Spread, all worlds but one kept it: Uranium's worst p99 was 458 ms (0.72 of 640), Coleslaw's 439 ms (1.02 of
  430), the other four Coleslaw worlds 336 to 406 ms. The game threads' own CPU was 57 to 143 ms a tick, inside every
  tick; the rest was waiting for a CPU, 155 to 412 ms a tick. So the tick fails because the cores do. Each realm alone
  at 2,000 a world passes: worst p99 166 ms on Uranium (0.26 of its tick, r2) and 325 ms on Coleslaw (0.76, r3).
- **The cores.** The r4 runs used 3.66 to 3.79 cores, 1.83 to 1.90 times the budget of two. That was at 9,275 to
  15,479 players with the CPUs full, so it is a floor. The realms measured apart add to 2.64 cores at 20,000 (r2 1.13,
  r3 1.51), 1.32 times the budget. Less the bench's logins (bcrypt off the carriers and the login notices off the game
  threads, an estimate), they add to about 1.76 cores, 0.88 times, on this box. The i5's clock alone (3.9 against
  5.1 GHz) makes that about 2.3 cores, 1.15 times, before its smaller L3. Postgres adds to it: 0.18 to 0.24 cores in
  the r4 runs against 0.04 for one realm (What to optimise next, item 5).
- **Memory** fits: 9.1 to 9.5 GB of 16 GB, if the heaps are spared the login backlog.

So the login path comes first (items 1 to 3), since it is what breaks the full deployment. Then about a fifth off the
rest, the view first (item 4), brings it to half of an i5's cores; margin needs more.

**After the perf pass** (`perf/i5-r4-both-perf-final`). This is the crowded r4 at 3 logins a second, on the pass's
final jar (The perf pass, below), with a 300 s window.
- **Every world took in its 2,000 and kept time.** 19,993 players were online across the window. The Uranium worlds ran
  469 or 470 ticks of the 469 due, and the Coleslaw worlds 696 to 698 of 698. The rows above stalled at 1,120 a world
  at this rate.
- **The tick passes on Uranium and fails on Coleslaw.** Uranium's worst p99 was 549 ms (0.86 of its tick), and
  Coleslaw's p99 was 529 to 645 ms (1.23 to 1.50 of 430). The game threads' own CPU was 57 to 59 ms a tick on Uranium
  and 81 to 87 on Coleslaw. They waited 67 to 89 ms a tick for a CPU. The server CPUs were 92% busy, with the box at
  load 39 to 42 from other sessions.
- **The cores: 2.44, 1.22 times the budget of two, at 20,000.** The rows above took 3.66 to 3.79 at 9,275 to 15,479.
  - The game threads took 1.44 cores: authentic's 0.46, cabbage's 0.99.
  - The carriers took 0.81, about half of it bcrypt: 61% of authentic's Java samples and 49% of cabbage's. The window's
    logins came at 0.44 to 0.51 a second a Uranium world and 0.22 to 0.30 a Coleslaw world.
  - Postgres took 0.07, at 368 commits a second against 1,749 to 2,172.
  - Less the bench's bcrypt, about 2.0 cores on this box. On an i5's clock, about 3.2 with it and 2.6 without, before
    its smaller L3.
- **Where the game threads' time goes.** The view is 65.6% of authentic's samples and 77.4% of cabbage's.
  - The players are 24.6% and 26.4%, the appearances 16.4% and 19.5%, and the ground items 4.9% and 18.0%.
  - The player ticks are 14.8% and 11.2%.
  - `Friends.everyone` no longer shows. It was 44.6 to 65.2% of these runs before.
- **Memory:** 7.4 GB in all. The heaps were 1.3 GB and 2.2 GB after GC.

**At milestone 1** (`perf/i5-r4-both-ms1`). The same crowded r4 at 3 logins a second, on `main` at `aa7e8349`, with a
300 s window. The box's load average was 12.6 to 13.9 at the window's two ends.
- **Every world took in its 2,000 and kept time.** 19,988 players were online across the window. The Uranium worlds ran
  469 or 470 ticks of the 469 due, and the Coleslaw worlds 698 or 699 of 698.
- **The tick passes on both realms.** Uranium's worst p99 was 130 ms (0.20 of its tick), Coleslaw's 206 ms (0.48 of
  430). The game threads' own CPU was 31 to 37 ms a tick on Uranium and 52 to 65 ms on Coleslaw. They waited 9 to 16 ms
  a tick for a CPU on Uranium and 10 to 36 ms on Coleslaw.
- **The cores: 1.82, 0.91 times the budget of two, at 20,000.** The perf pass's run above took 2.44.
  - The game threads took 0.96 cores: authentic's 0.26, cabbage's 0.70.
  - The password checks' pool (`bcrypt`) took 0.20: authentic's 0.14, cabbage's 0.06. The carriers took 0.50 beside it.
    The window's logins came at 0.50 to 0.58 a second a Uranium world and 0.19 to 0.25 a Coleslaw world.
  - Postgres took 0.06, at 215 commits a second.
  - Less the bench's bcrypt, about 1.62 cores on this box. An i5 core takes about 1.15 to 1.3 times this box's time
    (the clock ratio 1.31, more where the L3 decides: The i5 stand-in), which puts the deployment at about 2.1 to 2.4
    cores there, 1.05 to 1.19 of the budget, and 1.9 to 2.1 less the bench's bcrypt.
- **Where the game threads' time goes.** The update phase is most of each tick: 29 to 38 ms (wall) on Uranium and 52 to
  84 ms on Coleslaw. The view is 63.4% of authentic's samples and 79.1% of cabbage's.
  - The players are 24.8% and 27.8%, the appearances 18.0% and 20.2%, and the ground items 5.2% and 20.2%.
  - The player ticks are 14.5% and 9.3%.
- **Memory:** 9.5 GB in all, each JVM's fixed 4 GB heap among it. The heaps were 1.24 GB after GC in each JVM.

## What to optimise next

Ranked by what the profiles above show. Shares are of the game threads' samples in the window, from each run's
`report.md` and its recordings read again for callers, lines and allocation sites. Lines are at `98fbb51`, this branch
with main merged, where each item's code works as it did in the profiled `615bac7` but sits at other lines (item 2
notes the one change); the sections above cite `615bac7`'s. "Live" is what a live world pays at its own login rate;
"bench" is what the bench's relogins and retries add.

Items 1 and 4 to 8 are done on `perf` (The perf pass, below), all but item 4's friends set. Items 2 and 3 are the
store branch's. What leads the profiles after the pass is at the end of The perf pass.

1. **A login notice is quadratic in the world's players.** 44.6 to 65.2% of the r4 runs' game threads
   (`Friends.everyone`), 36.6% of r2's, 18.9% of the r1 repeat's (its own logins only), 7.5% of r3's (Coleslaw's
   clients log in again less often).
   - Where: Friends.java:537-539 walks the world's players for each notice. For a login, each player walked calls
     `backbone.online(subject)` (Friends.java:554). That asks the world's own lookup first (SharedBackbone.java:158),
     a scan of its `players` list (GameServer.java:224-231).
   - Why: the square of the world's players for each login, on every world, since every world applies every login of
     the deployment. That is about 4 million player reads at 2,000, 26 to 38 ms of game thread a login. The
     profiles' samples on `Friends.apply:538` and on `enterWorld` are this walk (The bench's logins, above).
   - Fix, in order:
     - Look the subject up once per notice, before the walk. The walk only queues friend updates, so who is online
       cannot change during it.
     - Index the world's players by hash, kept at `enterWorld` and `loggedOut` (GameServer.java:719, :836). Use it for
       `local` and for the same scans in the login's online test (GameServer.java:162-163) and NpcDeath's
       (GameServer.java:250-257).
     - Then a reverse friend index, from a hash to the players who list it. A login, a logout and a privacy change
       then visit only those players, since each case tests `other.friends` first (Friends.java:556, :561, :591).
       Each visit queues a packet to that player's own outbox, so visiting fewer players in world-list order sends
       the same bytes.
   - Live: every login anywhere in the deployment. A world's restart is 2,000 logins: about 60 s of game thread on
     every other world, spread over the ramp. A bus resync applies a login for every player of the other worlds at once
     (SharedBackbone.java:355-359): at 18,000 of them and about 30 ms each, some 9 minutes in one tick boundary.
   - Bench: its relogin rate, and in r4 the joins of the login backlog (item 2).
2. **The login lane falls behind and stays behind.** It starts where an r4 ramp stalls and does not recover.
   - Where: a pass admits up to `max_logins_per_server_per_tick` (5) a tick into the lane, whatever is still waiting
     there (Logins.java:334-339). The lane serves one login at a time (Logins.java:345-376). Each login goes through
     four completions on the game thread: the row (:1130), the login data (:1191), the password (:1196) and the claim
     (:1340).
   - Why: each completion waits for the game thread to be between ticks. With the four CPUs full a login takes
     seconds, and a lane served slower than 5 a tick only grows. Its requests are served after their clients' 30 s, the
     clients try again, and the lane works through requests nobody waits for.
     - In the windows of r4s and of r4 at 1 a second, no client got a login answered. The worlds still took in at
       least 92 to 206 players each whose clients had gone. Such a player gets no packets, so it is logged out 30 s on
       at the latest (PlayerEvents.java:323), and its login is a notice for item 1 on all ten worlds.
     - The carriers spent 0.58 to 1.06 cores a JVM on bcrypt.
     - Authentic's heap after GC climbed from 0.7 to 3.5 GB as its players fell (Memory, above). That is consistent
       with the lane's queued requests; it was not traced.
     - Upstream's login thread processes each request it admits within its pass, and drops the rest of the pass's set
       unanswered (LoginExecutor.java:64-69, :131-137). Nothing it admits outlives a pass.
   - Fix:
     - Bound the lane. Admit from a pass only while the lane holds nothing from an earlier pass, and drop the rest
       unanswered, as upstream's pass drops what it does not process. The cap stays 5 a tick; the lane then never
       holds more than one pass's admissions.
     - Fewer completions on the game thread: the row and the login data in one store call, and the bcrypt chained onto
       it off the game thread, so a login comes back twice (the password's result, then the claim) instead of four
       times. The tests keep their order: main checks the password right after the login data, before `validate`'s
       other tests, as upstream does (LoginRequest.java:186-199, cited at Logins.java:1180-1183).
     - Skipping a request whose connection has closed would be a deviation, since upstream's pass processes every
       request it admits (LoginExecutor.java:64-68). It needs a decision.
   - Live: whenever logins come faster than the lane serves them with a busy game thread, as after a restart or a
     network blip that drops every client.
   - Bench: the clients' 30 s timeout and their retry without a pause (load `Client.java:60`, :71-72) feed it.
3. **bcrypt on the carriers.** 89 to 92% of the carriers' samples in every r4 window (0.58 to 1.06 cores a JVM); about
   55 to 60 ms of carrier CPU a login.
   - Where: Logins.java:1196 hands `checkPassword` (Logins.java:1653, cost 10 from the stored hash) to the world's
     workers. Those are virtual threads (GameServer.java:155-157) on the JVM's four carriers, which also run every
     socket's reader and writer.
   - Why: upstream pays the same check on its login thread (`DataConversions.checkPassword`,
     DataConversions.java:150-163). Here five worlds' lanes can hold five checks on four carriers at once.
   - Fix: run the check on one or two platform threads per JVM. That caps a login storm's CPU and leaves the carriers
     to the sockets. Then measure a faster bcrypt against the same hashes; it must accept and refuse exactly as this
     one does. All 20,000 players logging in after a restart need about 19 core-minutes of it.
   - Live: per login. Bench: its relogins, and in r4 item 2's dead requests.
4. **The view update.** The biggest cost that grows with players and crowds, and a live world pays all of it: 53.4% of
   the r1 repeat's game thread, 43.0% of r2's, 71.6% of r3's (17.5 to 41.7% in r4, behind item 1). Its parts are in
   the table above.
   - The players (`updatePlayers`, 15.9 to 27.3% in the runs of one JVM).
     - Where: the keep-or-drop pass reads each local player's fields (ViewUpdater.java:211-223, the test at :213),
       up to 255 Player objects a viewer, each its own cache miss. The add pass tests every player of up to four
       regions (ViewUpdater.java:226-243: the walk at :228, the tests and `LocalPlayers.contains` at :229).
     - Why: every moving player leaves each viewer's list and comes back the same tick (GameStateUpdater.java:396-407),
       so in a crowd the add pass runs for most of the view, every tick.
     - Fix: once a tick, pack what these tests read into an array by server index: x, y, sprite, and the flags (logged
       in, teleporting, in combat, moved, sprite changed, invisible). The viewers' loops then read contiguous memory
       instead of Player objects. Walk a region's players as an index array, not the `regionNext` links.
   - The appearances (`updatePlayerAppearances`, 6.2 to 14.2% in the runs of one JVM).
     - Where and why: the same pass over the local players for their bubbles, chat, damage, hits and appearance
       (ViewUpdater.java:328-359); the chat test looks the speaker up in the viewer's `TreeMap` friends, boxed (:337).
     - Fix: the same per-tick array, with those flags; the friends test on a primitive set.
   - The ground items (`updateGroundItems`, 17.6% of r3's, 2.1 to 4.8% elsewhere).
     - Where and why: every viewer, every tick, walks its items, then every item of its visible regions, with two grid
       tests and a `LinkedHashSet.contains` each (ViewUpdater.java:725-761; :730, :749 and :753 hold r3's samples).
     - Fix: skip the add pass while the viewer's 8-tile cell and the items of its regions stand, as the scenery
       passes are skipped (`objectsSettled`). An item also turns visible to everyone when its owner's time runs out, so
       "stand" must include the next time an item of those regions changes who sees it.
     - Bench: its clients drop about ten times what they gather (Where it runs above a live world). The live share is
       not known.
   - The scenery and the NPCs (`updateGameObjects` 7.5 to 11.2%, `updateNpcs` 5.8 to 8.5%, in the runs of one JVM).
     - Where: when the viewer is not settled, the scenery pass walks every object of the visible regions and tests it
       against the view's set, with a `LinkedHashMap` entry for each one added (ViewUpdater.java:663-669; :663 and
       :664 hold the r1 repeat's samples). The NPCs' `LinkedHashSet` allocates an iterator per viewer per tick
       (ViewUpdater.java:446) and hashes each candidate (:477).
     - Fix for the scenery: count first how often a viewer is not settled, and why. A walker crosses an 8-tile cell
       every few steps, and any object change in the regions around it, a rock mined out or back, rescans for every
       viewer there (ViewUpdater.java:610-618). Applying each tick's changed objects, in the order a rescan would add
       them, would keep most viewers off the pass. For the NPCs: an ordered set by index, as `LocalPlayers` is
       (Next, item 7, below).
5. **The bus readers: most of Postgres's work in r4, by its commits.** Postgres took 0.18 to 0.24 cores in the r4
   runs against 0.04 in r2 and r3. Its rows written were alike: 84 to 178 inserted a second against 110 to 153. Its
   commits were not: 1,749 to 2,172 a second against 217 to 315, and about 109 a second in r4's idle windows.
   - Where: every bus write ends with a `NOTIFY` (PgBus.java:121-123). Every world's reader then runs two statements
     (PgBus.java:395, :407-409), on each ring and on each 200 ms poll (PgBus.java:461-464, Worlds.java:21). So the
     statements grow with the worlds times the writes.
   - Why it is wasted: the game thread applies deliveries only at its tick boundary (SharedBackbone.java:206-212).
   - Fix: read at most once a tick per world, at the boundary or on a ring coalesced over some tens of ms. Read
     `pruned_below` only when the ids show a gap.
   - That the commits are the readers' is inferred: `pg_stat_statements` was not on. Confirm it first.
   - Live: ten worlds on one bus, as here.
6. **The presence sweep.** 1.1 to 1.8% of the r4 runs' game threads and 3.4% of the r1 repeat's, plus 4 to 10% of
   the game threads' allocation.
   - Where: every tick boundary, `sweep` copies each player's friends and ignores, builds a `Wire.Presence`, compares
     it, and fills a `HashSet<Long>` of every hash. It reads `sent`, a `TreeMap` (SharedBackbone.java:240-251,
     :370-407).
   - Fix: as `docs/backbone.md` has under Not done. Mark a player whose socials change, sweep only those, and retire
     the ones who left at their logout. Live.
7. **NPC movement's blocking test.** 2.8 to 4.4% (`Pathing.isMobBlocking`), of which `Regions.npcAt` 1.8 to 3.7%.
   - Where: each step tested scans the region's NPCs for one on the tile (Regions.java:87-103). For a player it also
     allocates a lambda (Pathing.java:281-282), 2 to 4% of the game threads' allocation.
   - Fix: a count of NPCs per tile, kept as they move. A tile with none skips the scan; one with some scans as now,
     since the first NPC in last-move order is the one returned. Live.
8. **Allocation.** The game threads allocate 3.2 to 6.4 MB a tick per world, 42 to 74 MB/s a JVM in r4. GC pauses
   were 0.05 ms at most in r4, so this is GC work off the game threads, not pauses. Last, unless a profile shows GC CPU.
   - `Outbox.take` copies each player's tick into a fresh array for its writer (Outbox.java:186): 25 to 33% of it.
     Hand the connection the buffer and take a spare, or a pooled one the writer returns.
   - `PlayerStatRestore` makes an iterator per skill per player per tick, and a sorted copy of its list
     (PlayerStatRestore.java:48-55, :106-108): 10 to 13% in r2 and r4, where the JIT did not remove it. Use
     per-skill arrays, and keep the order its sort emulates.
   - `byIndex` builds a new list per call (GameServer.java:686-694), a dozen times a tick and once per notice: 3 to 6%.
     Keep the list in index order as players join and leave.
   - `objectsInView` lists the scenery in view for each lookup of one tile's object (ViewUpdater.java:577-589, from
     `Interactions.sceneryAt`, Interactions.java:540-547): 3 to 7%. The lookup needs the first match only, so it can
     walk the regions in the same order without the list.
   - `LoginRequest.orderKey` sanitizes the username on every comparison of the pass's sort (LoginRequest.java:77,
     Logins.java:332): up to 5% in r4, where the batches were large. Bench. Compute it once per request.

What the bench adds, apart from what a live world pays: its relogin rate, mostly idle kicks (item 1's and item 3's
share in r1 to r3); its clients' retry storm, which turns item 2 into the collapse of r4; and its drops (item 4's ground
items). What a live world pays in full: items 4 to 8, and items 1 to 3 at its own login rate, with the restart, the
network blip and the bus resync as the times when that rate is not low.

## The perf pass

Branch `perf`, from `main` at `8b13263`, with `main` merged again at `0a4f48d`, `9f304b8`, `b982418` and `11a4d86`. It
does items 1 and 4 to 8 of What to optimise next. Items 2 and 3, the login lane and bcrypt, are the store branch's.

Every change keeps every byte and every row. Each corpus replays clean with SAVED compared on the branch's jar (Proof,
below). The cross-world paths, which no corpus reaches, have generated scenarios in `backbone` that run the old way and
the new and require the same logs and bus messages. Under the test capability, each index or snapshot that stands for a
walk checks itself against the walk as it is read, so every replay checks it too. The one change a player can see is
U19's fix (Behaviour, below), which the user decided.

**How it was measured.**
- **The runs.** The four-core stand-in, as Against the target ran it (`perf/perf-pass-tools/i5.sh`, a copy of the load
  report's): r1 (one crowded Uranium world of 2,000), r2 (five), r3 (five Coleslaw).
  - Each run has one 120 s window after the 60 s settle. The r4 row below has the full 300 s.
  - The jars are cumulative, each the branch at an item's last commit. They ran in order under one hold of the bench
    lock (`perf/perf-pass-tools/queue.sh`). The scripts that read the outputs (`table.py`, `compare.py` and the rest)
    are beside it.
  - Every run has the same seed, mix and load jar (`8b13263`'s). r2 used its `--pg-statements` build, so every r2 run
    has `pg_stat_statements`.
  - Outputs are under `perf/i5-*-perf-*`.
- **The box would not hold still.** Its load average went from 19 to 62 between runs a quarter of an hour apart, with
  other sessions' replays on the server CPUs and their siblings. A game thread's CPU a tick moves with that by a third
  or more (Run to run, above). The r2 base ran at 104.2 ms a tick at load 20. Item 1 took a quarter of its samples away,
  yet ran at 106.8 ms at load 40.
- **So each run also counts its game threads' user-mode instructions and cycles** over the window. That is `perf stat
  --per-thread` on the `GameThread`s (`perfwatch.sh`), divided by the window's ticks.
  - Instructions count the work, which the box's load does not change. Cycles and CPU time count what the work cost on
    the box as it was.
  - They part where a change is about memory, not work. Item 4a packs what the view reads into arrays: it runs more
    instructions and costs a quarter fewer cycles.
  - From r1's item 7 on, each run also records how busy the server CPUs and their siblings were over its window.

**The effects.** Means over a run's worlds. "CPU" is the game thread's own CPU a tick (schedstat), "cycles" and
"instr." its user-mode cycles and instructions a tick, "alloc" its allocation a tick, and "JVM" the server JVM's cores
over the window.

| Run | Adds | CPU | Cycles | Instr. | Alloc | JVM | Postgres | Commits | Bus reads | Load |
|---|---|---|---|---|---|---|---|---|---|---|
| r2 base (`perf-base-b`) | | 104.2 ms | 497 M | 305 M | 6.24 MB | 1.393 | 0.058 | 325/s | 56.5/s | 19 to 21 |
| r2 1 (`perf-1c-b`) | the notices | 106.8 ms | 496 M | 200 M | 6.20 MB | 1.374 | 0.058 | 260/s | 43.4/s | 36 to 44 |
| r2 6 (`perf-6`) | the sweep | 98.4 ms | 464 M | 195 M | 5.58 MB | 1.301 | 0.060 | 251/s | 41.6/s | 48 to 50 |
| r2 5 (`perf-5-b`) | the bus readers | 102.5 ms | 485 M | 200 M | 5.68 MB | 1.315 | 0.047 | 166/s | 7.8/s | 38 to 43 |
| r1 base | | 100.4 ms | 473 M | 220 M | 4.90 MB | 0.295 | 0.019 | 48/s | | 31 to 38 |
| r1 5 | 1, 6, 5 | 102.9 ms | 481 M | 192 M | 4.50 MB | 0.306 | 0.012 | 36/s | | 35 to 37 |
| r1 4a | the players packed | 79.1 ms | 371 M | 244 M | 4.40 MB | 0.257 | 0.011 | 35/s | | 27 to 39 |
| r1 7 | 4f, 7: NPCs | 60.4 ms | 285 M | 241 M | 4.10 MB | 0.221 | 0.010 | 35/s | | 18 to 22 (CPUs 60% busy) |
| r1 8 | 4d, 8a to 8d | 70.5 ms | 331 M | 233 M | 3.50 MB | 0.245 | 0.011 | 35/s | | 20 to 28 (78%) |
| r1 8e | `main` and 8e | 71.6 ms | 336 M | 230 M | 1.80 MB | 0.236 | 0.011 | 33/s | | 24 to 26 (80%) |
| r1 4e | the scenery since | 61.2 ms | 287 M | 182 M | 1.70 MB | 0.216 | 0.011 | 35/s | | 21 to 33 (75%) |
| r3 7 | five Coleslaw worlds, through item 7 | 97.5 ms | 462 M | 262 M | 4.28 MB | 1.672 | 0.037 | 130/s | | 26 to 31 (88%) |
| r3 8 | 4d, 8a to 8d | 90.4 ms | 428 M | 241 M | 3.80 MB | 1.617 | 0.038 | 134/s | | 23 to 27 (85%) |

What each did, from the runs' profiles (inclusive shares of the game threads' samples):
- **1, the login notices** (`7162cdf`, `fd221dc`, `9092fbc`).
  - The change: the subject is looked up once per notice. The world's players are indexed by hash
    (`model/PlayersByHash`). A reverse friend index (`social/FriendIndex`) means a login, a logout or a privacy change
    visits only the players who list its subject, in world-list order.
  - The effect in r2: `Friends.everyone` went from 25.7% of the samples to below the listing, and the "between" phase
    from 26.5 to 10.1 ms a tick. The game threads ran 34% fewer instructions.
  - Their CPU a tick did not move, at twice the box's load.
- **6, the presence sweep** (`6ef7f60`).
  - The change: the engine marks each change to what a presence carries and the store each session epoch it moves.
    The boundary refreshes only those players.
  - The effect in r2: the sweep's 7.2% (`sweep` and `refresh`) went below the listing, "between" went from 10.1 to
    0.06 ms, and allocation fell by 0.6 MB a tick.
- **5, the bus readers** (`20a6832`).
  - The change: one prepared statement a read, the prune mark joined in, and a live reader reads once a tick.
  - The effect in r2: the readers' statements went from 2 × 41.6 to 7.8 a second, which is one read a tick for each of
    the five worlds. Commits fell from 251 to 166 a second, and Postgres from 0.060 to 0.047 cores.
  - `pg_stat_statements` confirms what item 5 inferred. The readers' statements run in autocommit, so each one is a
    commit: 113 of the base's 325 commits a second.
- **4a, the players packed** (`74faee8`). r1's cycles and CPU a tick fell by 23% at the same load, and `updatePlayers`
  went from 32.4% to 20.0%. Instructions rose by 27%: the packing.
- **4f and 7, the NPCs** (`c6b420f`, `8d4945e`). `updateNpcs` went from 8.8% to 5.8%, and `Pathing.isMobBlocking`
  (3.9%, of which `Regions.npcAt` 3.3%) went below the listing.
- **4d and 8a to 8d** (`2e6ecd7`, `f2cb180`, `82f8f7b`, `5f657dc`, `c2a2d02`). r1's ground items went from 6.3% to
  3.5%, allocation fell by 0.6 MB a tick and instructions by 3%. Its CPU rose by 17% on a busier box (the server CPUs
  78% busy against 60%). On Coleslaw, whose clients drop far more, r3's ground items went from 23.1% to 17.4%, and its
  CPU, cycles and instructions a tick fell by 7 to 8% on a box as busy.
- **`main`'s merge and 8e, the tick's buffer lent to the writer** (`127b995`, `7fa038f`). r1's game-thread allocation
  halved, from 3.5 to 1.8 MB a tick, and the JVM went from 0.245 to 0.236 cores. The game thread was level, on a box as
  busy.
- **4e, the scenery since** (`976b95d`).
  - Why it matters: in r1, 46% of the viewers a tick stood settled. 50% had an object of their regions change, a rock
    mined out or back or a tree felled, which sent them through the full scenery pass. 3% had moved cell and 0.6% had
    changed regions (`fastrsc.Tick`'s scenery counters, `b6d548f`).
  - The change: an object change now adds only the objects added since, and walks for removals only after a removal.
  - The effect: `updateGameObjects` went from 19.4% to 10.6% and `updateWallObjects` from 3.8% to below the listing.
    Instructions fell by 21%, cycles by 15%, and CPU a tick from 71.6 to 61.2 ms. Kept.
- **4c, the chat test's friends on a primitive set: not done.** It runs only for a chatting player in view, a few a
  viewer a tick, below what these runs can see.

Over the pass, r1 went from 100.4 to 61.2 ms of CPU a tick (39% less) and from 473 to 287 M cycles (39%). Its
instructions fell by 17%, its JVM's cores from 0.295 to 0.216, and its game thread's allocation from 4.9 to 1.7 MB a
tick. The box was a little quieter at the end. The pass on the full deployment is the r4 row in Against the target.

**Behaviour.**
- **U19 is fixed (`4695ecc`), as the user decided (design §2).**
  - The bug: on worlds with invisible NPCs (Coleslaw, Cabbage), an NPC turning invisible as it leaves a viewer's range
    was removed twice in one pass. The second removal threw as upstream's does, and the viewer was logged out
    (`docs/upstream-bugs.md`, U19).
  - Now it is removed once and the tick sends what the NPC walking out of view sends.
  - `InvisibleNpcLeavingTest` drives the live run's tiles. An NPC turning invisible within range still gets a removal
    and then the entry for its step, as upstream sends it.
  - It changes no corpus: the four with Coleslaw recordings replay as before on the fixed jar.
- **Item 5 moves the live bus's timing.** A message committed within about 30 ms of a boundary now applies at the next
  boundary. Its content and order are unchanged, and stepped and replayed endpoints read as before.
- **Kept as it was:** the cross-world race at a release (the store drops the session epoch before the game thread's
  logout, so a boundary in between posts an epoch-0 presence that the other worlds ignore), and the null subject's
  throw at a notice's first player.

**Proof**, at `4695ecc`, whose deployment jar is `perf/i5-r4-both-perf-final/deployment.jar`:
- Every corpus is clean with SAVED compared: shakeout 210/210, exit 226/226, 235 131/131, 203, 177 and 69 49/49 each,
  and explorer 178/178.
- The full suite is 1,077/1,078. The Legends file `.16` diverges at tick 100,106, the known one.
- The tests: `:server:test` 162, `:backbone:test` 81, `:content-api:test` 29, `:harness:test` 97
  (with the deployment jar), `:server:differentialTest` 128.
- After `main`'s merge at `b982418` (`5439135`), on its jar, every corpus gave the same results again: shakeout 210,
  exit 226, 235 131, 203, 177 and 69 49 each, explorer 178, and the full suite 1,077 of 1,078. The tests:
  `:server:test` 178, `:backbone:test` 106, `:content-api:test` 29, `:harness:test` 97, `:server:differentialTest`
  141.
  - `LiveLoadTest` failed once in the full run, with the box at load 45 and the replays beside it: 53 logins answered
    of the 150 it requires. It passed on its own (469).
- After `main`'s merge at `11a4d86` (`a21392e`, the store redesign), on its jar:
  - The replays: shakeout 210, exit 226, explorer 178, rev235 131 and hostile 38. Explorer round three was 286 of 287:
    the OpenPK `points` file diverges at tick 133, the known deviation. Its ten rename flows (`other-1`, `other-2`)
    check the friend index after each rename.
  - The tests: `:server:test` 185, `:backbone:test` 114, `:content-api:test` 29, `:harness:test` 99,
    `:server:differentialTest` 142.
- The tests that pin the pass:
  - `PlayersByHashTest`, `FriendIndexTest` and `IndexedSocialsTest`: generated three-world scenarios, the index
    against the walk, and the Postgres bus against the in-memory bus.
  - `BusTest.a_live_reader_reads_once_a_tick`.
  - `LocalNpcsTest` (against a `LinkedHashSet<Npc>`) and `RegionsTest` (the per-tile counts against the walk).
  - `InvisibleNpcLeavingTest`.

**What leads now**, from the final r4's profile (authentic and cabbage, inclusive), r1 4e's and r3 8's:
1. **The view's players.**
   - The shares: `updatePlayers` 24.6% and 26.4%, of which `regionPlayers` is 8.0% on Coleslaw. The appearances
     (`updatePlayerAppearances`) are 16.4% and 19.5%, of which `ViewGenerator.playerUpdates` is 10.7% and 16.2%. The
     packing (`pack`, `fill`) is 5.9% and 9.2%.
   - What remains: the per-viewer loops over up to 255 local players, the add pass over four regions' listings, and the
     copy of each encoded appearance.
2. **The ground items on Coleslaw**, 18.0%. `itemsToAdd` (6.2%) runs the full add pass for a viewer that moved cell or
   whose regions changed, and the keep pass walks the view's `LinkedHashSet`.
3. **The view's sets walked by iterator:** `LinkedHashMap$LinkedKeyIterator.next` 4.8% and 6.8%, and
   `HashMap$Node.getKey` 4.7%. These are the scenery's, boundaries' and ground items' `LinkedHashSet`s
   (PlayerView.java:18-20), walked for each removal pass and keep pass. An ordered set on the identity hash, as
   `LocalNpcs` is, would take out the entries and the hashing.
4. **`Player.cacheBool` on Coleslaw**, 4.9% (`TreeMap.get` 4.1%): the appearances' `invisible` and `invulnerable` reads
   (rev235/ViewGenerator.java:202-203), each a `TreeMap` lookup.
5. **Player ticks**, 11.2 to 14.8%, and NPC movement, 2.7 to 5.7% (`NpcAi.handleRoam`, `Pathing.adjacent`).
6. **The logins** (the store branch's items 2 and 3): bcrypt on the carriers, about 0.44 cores of the r4 window. The
   join on the game thread is `Logins.takeJoins`, 3.3 to 3.9%.

## The numbers

One Uranium world (`uranium.conf`, stock, 640 ms ticks), JDK 27, a 1,536 MB heap, on this box (20 cores shared with
other sessions' replays and builds, every JVM capped at 4 processors). Each window is 60 s, about 94 ticks, after the
step settled 30 s. Allocation is per tick; "Out" is what the clients received per tick, summed over all of them; RSS is
the server JVM's (Postgres's own processes are not in it); CPU is the server JVM's, in cores over the window. Pauses
are generational ZGC's `jdk.GCPhasePause`; "Heap after GC" is the mean of the window's collections (none at the
smaller steps of some runs).

**fastrsc on SQLite, before the fixes** (`b97f0d6`, bench `sqlite1`):

| Clients | Mean | p50 | p99 | Max | Alloc/tick (game thread) | Alloc/tick (JVM) | GCs | Pause max | Heap after GC | Out/tick | RSS | CPU |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 3.0 ms | 2.1 ms | 9.1 ms | 9.1 ms | 797 kB | 804 kB | 0 | | | 0 | 440 MB | 0.03 |
| 250 | 9.8 ms | 9.4 ms | 20.9 ms | 20.9 ms | 4.5 MB | 4.6 MB | 2 | 0.010 ms | 89 MB | 85 kB | 658 MB | 0.05 |
| 500 | 18.2 ms | 17.2 ms | 47.3 ms | 47.3 ms | 9.5 MB | 9.6 MB | 5 | 0.022 ms | 108 MB | 323 kB | 670 MB | 0.07 |
| 1,000 | 73.8 ms | 73.6 ms | 133.6 ms | 133.6 ms | 24.2 MB | 24.3 MB | 5 | 0.036 ms | 143 MB | 1.24 MB | 891 MB | 0.19 |
| 2,000 | 153.0 ms | 151.0 ms | 226.4 ms | 226.4 ms | 72.2 MB | 72.5 MB | 6 | 0.049 ms | 265 MB | 4.93 MB | 1,729 MB | 0.36 |

**fastrsc on SQLite, after the fixes** (`25055b5`, bench `sqlite2`):

| Clients | Mean | p50 | p99 | Max | Alloc/tick (game thread) | Alloc/tick (JVM) | GCs | Pause max | Heap after GC | Out/tick | RSS | CPU |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 3.2 ms | 2.1 ms | 9.4 ms | 9.4 ms | 66 kB | 69 kB | 0 | | | 0 | 434 MB | 0.04 |
| 250 | 8.5 ms | 8.0 ms | 14.9 ms | 14.9 ms | 859 kB | 1.0 MB | 0 | | | 85 kB | 534 MB | 0.04 |
| 500 | 12.7 ms | 12.1 ms | 19.4 ms | 19.4 ms | 2.1 MB | 2.3 MB | 1 | 0.015 ms | 140 MB | 323 kB | 665 MB | 0.05 |
| 1,000 | 41.1 ms | 38.7 ms | 85.4 ms | 85.4 ms | 6.0 MB | 6.2 MB | 4 | 0.019 ms | 135 MB | 1.22 MB | 696 MB | 0.17 |
| 2,000 | 118.8 ms | 114.9 ms | 187.8 ms | 187.8 ms | 20.2 MB | 20.3 MB | 3 | 0.036 ms | 208 MB | 4.90 MB | 1,052 MB | 0.30 |

**fastrsc on an embedded Postgres, after the fixes** (`25055b5`'s deployment jar, one world, bus in memory, bench
`pg1`):

| Clients | Mean | p50 | p99 | Max | Alloc/tick (game thread) | Alloc/tick (JVM) | GCs | Pause max | Heap after GC | Out/tick | RSS | CPU |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 2.9 ms | 2.1 ms | 7.9 ms | 7.9 ms | 66 kB | 76 kB | 0 | | | 0 | 435 MB | 0.03 |
| 250 | 9.2 ms | 8.8 ms | 15.9 ms | 15.9 ms | 937 kB | 1.1 MB | 0 | | | 85 kB | 567 MB | 0.05 |
| 500 | 20.0 ms | 18.9 ms | 41.8 ms | 41.8 ms | 2.2 MB | 2.5 MB | 2 | 0.030 ms | 116 MB | 322 kB | 514 MB | 0.08 |
| 1,000 | 47.8 ms | 47.4 ms | 78.5 ms | 78.5 ms | 6.3 MB | 6.6 MB | 4 | 0.050 ms | 137 MB | 1.22 MB | 552 MB | 0.15 |
| 2,000 | 136.0 ms | 134.7 ms | 194.9 ms | 194.9 ms | 20.8 MB | 20.9 MB | 3 | 0.031 ms | 217 MB | 4.91 MB | 1,000 MB | 0.34 |

**Phases**, mean ms per tick at each step (before → after on SQLite; Postgres after):

| Clients | Between | Events, joins | NPCs | Players | Logouts | Updates | Cleanup, digest |
|---|---|---|---|---|---|---|---|
| 250 | 0.00 → 0.01; 0.36 | 0.31 → 0.27; 0.29 | 2.70 → 2.29; 2.36 | 0.58 → 0.61; 0.63 | 0.01 | 6.0 → 5.1; 5.3 | 0.19 → 0.22; 0.22 |
| 500 | 0.00 → 0.00; 0.67 | 0.26 → 0.19; 0.32 | 2.91 → 2.10; 2.75 | 1.11 → 0.87; 1.30 | 0.02 | 13.7 → 9.3; 14.5 | 0.24 → 0.22; 0.35 |
| 1,000 | 0.01 → 0.01; 1.31 | 0.57 → 0.43; 0.33 | 4.36 → 2.86; 3.06 | 2.78 → 2.19; 2.45 | 0.05 | 65.4 → 35.1; 40.1 | 0.66 → 0.49; 0.52 |
| 2,000 | 0.00 → 0.01; 2.72 | 0.34 → 0.30; 0.33 | 3.67 → 3.39; 3.54 | 4.38 → 4.29; 4.77 | 0.2-0.3 | 143.7 → 109.9; 123.6 | 0.77 → 0.78; 0.90 |

- **The update phase is the tick.** At 2,000 it is 92% of the game thread. It grows faster than linearly because each
  player sees most of its town (about 100 to 200 at 2,000): every viewer re-adds every player that moved, as upstream's
  local list does for a custom client (`GameStateUpdater.java:396-407`), and sends its appearance again.
- **The store is off the tick.** SQLite and Postgres differ by a few ms, inside the run-to-run noise of a shared box,
  except between ticks: on Postgres the backbone's presence sweep compares every player's lists at each boundary
  (`docs/backbone.md`, Not done), 2.7 ms at 2,000.
- **GC is not a factor yet.** Generational ZGC's longest pause in any window is 0.05 ms, with a handful of collections a
  minute at 1.5 GB.
- **Outbound bytes** grow with the square of the crowds: 85 kB a tick at 250, 4.9 MB at 2,000 (2.5 kB per player per
  tick, 3.8 kB/s each).
- **Logins**: 2,000 at 6 a second, each answered in 214 to 244 ms on average (from the login packet: the pass and
  bcrypt); none refused or unanswered; one or two connections a run dropped and logged in again.

## Hot spots and their fixes

The game thread's samples at 2,000 before the fixes (`sqlite1`, 1,378 samples, the top frames):

| Share | Frame | Where |
|---|---|---|
| 32.6% | `TreeMap.getEntry` | `Player.cacheBool("invisible")` in `invisibleTo`, for every viewer and every player in view |
| 8.2%, 6.2%, 4.1% | `HashMap.removeNode`, `putVal`, `getNode`, `Long.valueOf` 3.9% | the known appearances, `Map<Long, Integer>`, boxed per pair per tick |
| 8.1% | `ArrayList.grow` | the lists built per player per tick: players, NPCs and scenery in view, the appearance lists |
| 4.8%, 4.2%, 1.5% | `playersInView`, `updateGameObjects`, `updateWallObjects` | each player's candidates listed, the scenery twice |
| 2.4%, 1.3% | `Outbox.room`, `Arrays.copyOf` | a fresh 512-byte `Outbox` per update packet, grown and copied |

Fixed in `25055b5`, each behaviour-neutral by construction, checked by a unit test where it is arithmetic, and by both
corpora (210/210, 226/226):

- `invisibleTo` and `invulnerableTo` test the rank before the cache: two pure tests that never throw, so their order
  is free, and a player of equal rank never reaches the `TreeMap`.
- The known appearances in `view.LongIntMap`, a primitive open-addressing map, never iterated.
- `visibleRegions` without its `LinkedHashSet` (the offsets name distinct regions, so the set never drops one); checked
  against upstream's set on every tile for three view distances.
- `Point.withinRange` in integers: `floor(sqrt(s)) <= r` exactly when `s < (r + 1)²`, checked against upstream's doubles.
- One scratch `Outbox` for the update packets (each payload is copied out by `take()`); the appearance lists reused; the
  players and scenery in view walked in their regions' order with no per-player list.
- NpcAi's `"gnome baller".equals(name.toLowerCase())`, per NPC per tick, worked out once per definition.

The result at 2,000: the tick from 153 to 119 ms (p99 226 to 188), the allocation from 72 to 20 MB a tick, the heap
after GC from 265 to 208 MB, RSS from 1.7 to 1.05 GB; at 1,000 the tick from 74 to 41 ms. The idle tick's allocation
fell from 797 to 66 kB.

What the profile shows after them (`sqlite2`, 1,053 samples at 2,000):

| Share | Frame | Where |
|---|---|---|
| 17.7% | `Arrays.fill` | `Outbox.writeBits` zero-filling one or two bytes per call |
| 16.1% | `TreeMap.getEntry` | `cacheBool("invisible")` and `("invulnerable")` in each appearance written |
| 11.8%, 6.8% | `HashMap.getNode`, `HashSet.add` | the local players' `LinkedHashSet`, every moved player removed and re-added per viewer |
| 10.0% | `Outbox.room` | the bounds test on every write |
| 7.1% | `LongIntMap.remove` | the same re-adds forgetting the known appearance |

That table misleads. Without `-XX:+DebugNonSafepoints` (diagnostic, off by default, and a flight recording does not
turn it on) a sample's frame is taken from the nearest debug information the JIT kept, at a call or a loop's
safepoint poll, so time spent stalled on loads lands on a nearby inlined loop: `Arrays.fill`, `TreeMap.getEntry`,
`Outbox.room`. The second pass profiles with it (`--server-jvm`, below).

## The second pass

Branch `perf2`, from `48f8f98` (the 235 client merged). Paused before its end; the hand-off is under Next.

**The profile with `DebugNonSafepoints`** at 1,000 (`perf2-base-1000`, 586 samples, inclusive):

| Share | Where |
|---|---|
| 29.4% | `updatePlayers`: the local players' `LinkedHashSet` walked, every moved player removed and re-added, `contains` for each candidate, `LongIntMap.remove` 3.2% |
| 19.5%, 3.8% | `updateGameObjects`, `updateWallObjects`: the view's scenery walked each tick, then every object of the visible regions tested (`SceneryLoc` read through `WorldObject`, `HashSet.contains`) |
| 16.7% | `updatePlayerAppearances`: the loop over the local players reading each one's fields |
| 9.9% | `updateNpcs`: `npcsInView`'s list, the NPCs' `LinkedHashSet` |
| 7.5% | NPC movement: `Pathing.isMobBlocking` scanning a region's NPCs (`Regions.npcAt`) per step tested |
| 4.1% | `Outbox.writeBits`, of which `Arrays.fill` 0.7% |
| under 0.5% | `TreeMap.getEntry` from `cacheBool` (the bench's accounts have almost empty caches); `Outbox.room` (`writeShort` 0.7% in all) |

**Done: the local players without hashing** (item 3 of Next, `a860b24`). `LocalPlayers` holds upstream's `LinkedHashSet<Player>`'s
order (GameStateUpdater.java:396-407, :444-447): entries in the order added, a removed one gone from its place, one
added again at the end. Membership is by the player's index, checked by identity; the removal sweep closes up in place.
Two players online never share an index: a slot is freed only once its player's `loggedIn` is false, and the sweep
drops such a player before anything is added. `LocalPlayersTest` runs it against a `LinkedHashSet<Player>` over 50,000
view updates with indices reused; shakeout 210/210 and exit 226/226, SAVED compared on every file.

| Run | Clients | Ticks | Mean | p50 | p99 | Max | Alloc/tick (game thread) | Alloc/tick (JVM) | GCs | Pause max | Heap after GC | Out/tick | Updates phase |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `48f8f98` (`perf2-base-1000`) | 1,000 | 141 | 44.9 ms | 43.6 ms | 77.7 ms | 92.2 ms | 6.1 MB | 6.4 MB | 5 | 0.016 ms | 141 MB | 1.24 MB | 38.2 ms |
| local players (`perf2-item3-1000`) | 1,000 | 141 | 33.1 ms | 31.4 ms | 55.6 ms | 103.8 ms | 4.6 MB | 5.0 MB | 4 | 0.022 ms | 139 MB | 1.24 MB | 27.4 ms |

The window is 90 s; the box is shared, so a single tick's max moves with the other sessions' load.

**The profile after it** (`perf2-item3-1000`, 433 samples, inclusive): `updatePlayers` 21.2%,
`updatePlayerAppearances` 20.1% (the loads of each local player's fields, which the JIT's debug information puts on the
friends test, ViewUpdater.java line 344), `updateGameObjects` 18.5%, NPC movement's `Regions.npcAt` 9.2%,
`updateNpcs` 8.5%, `updateWallObjects` 6.0%, `Outbox.writeBits` 4.6%, `LongIntMap.remove` 1.8%, `cacheBool`'s
`TreeMap` 1.2%.

## The protocol layer's pass

Branch `protocol2` (`docs/protocol-layer.md` §4.3), on the second pass's item 3. It takes Next's items 1, 4 and 6
below, and leaves out item 2.

- **The view through the generators.** Each packet's frame is written straight into the viewer's outbox: no
  `Outbound.Built`, no payload copied out of a scratch buffer, no region array, NPC list or appearance list made per
  viewer.
- **Encoded once.** Every moving player leaves its viewers' local players and comes back the same tick
  (GameStateUpdater.java:396-407), so its appearance goes to every viewer every tick it moves. The custom block, the
  235 tail and usernames, and each chat entry are now encoded once an epoch (`protocol/Encoded`) and copied after.
  This is also why item 2 is not needed: `cacheBool("invisible")` and `("invulnerable")` now run once a player a
  tick, not once a viewer.
- **The scenery and boundary passes skipped** while the viewer's cell, visible regions and the object change counts
  of the regions they touch stand (item 6).
- **`writeBits` through a long** (item 1) and **the known appearances in `LocalPlayers`** (item 4, `LongIntMap` gone).

| Run | Clients | Ticks | Mean | p50 | p99 | Max | Alloc/tick (game thread) | Alloc/tick (JVM) | GCs | Heap after GC | Out/tick | Updates phase |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `main` (`protocol2-ab-0`) | 1,000 | 141 | 38.2 ms | 36.6 ms | 62.3 ms | 64.5 ms | 4.7 MB | 5.0 MB | 4 | 136 MB | 1.24 MB | 31.9 ms |
| `protocol2` (`protocol2-ab-1`) | 1,000 | 141 | 28.7 ms | 25.4 ms | 75.5 ms | 88.1 ms | 2.2 MB | 2.5 MB | 2 | 137 MB | 1.24 MB | 20.6 ms |
| `protocol2` (`protocol2-ba-0`) | 1,000 | 141 | 30.4 ms | 24.0 ms | 78.5 ms | 89.1 ms | 2.2 MB | 2.5 MB | 2 | 130 MB | 1.24 MB | 21.9 ms |
| `main` (`protocol2-ba-1`) | 1,000 | 140 | 73.5 ms | 68.0 ms | 136.8 ms | 137.8 ms | 4.7 MB | 5.0 MB | 4 | 146 MB | 1.24 MB | 64.9 ms |

Two pairs, each back to back, the second in the other order, on a box at a load average of 27 to 40 from the other
sessions (`main` at `5cb028e`, `protocol2` at `a403cc9`, both on SQLite, before Postgres was merged). `protocol2` ran
alike both times; `main`'s update phase doubled in its second run. `protocol2`'s p99 was above `main`'s first run
both times: its slowest ticks are a few update phases of 60 to 80 ms in 140, against 55 ms at most in `main`'s first
run, with the other phases spiking beside them (NPC AI up to 23 ms, player ticks up to 15 ms). Nothing in the pass
makes a viewer's update dearer than before, but these runs cannot tell the box from the pass there: a quiet box
decides p99.

**The profile after it** (`protocol2-ab-1`, inclusive): the view 58% of the tick (79% before); `updatePlayers` 18.6%,
`updateNpcs` 13.5%, `updatePlayerAppearances` 11.7%, `updateGameObjects` 5.7%; NPC movement's `Regions.npcAt` 10.6%;
`GameServer.flush` 6.3%, of which the writer queue's `offer` 5.2%.

## Against the reference

The reference jar (`b62470c93`, upstream `273e630b6` with the harness's patches, which are off live) run live with the
stock `uranium.conf` and its two ports moved, on the same box, heap and JVM flags, under the same clients (bench
`ref2`). Its idle step measured 32 ticks, not 94. fastrsc is the SQLite run after the fixes.

| Clients | Mean, fastrsc / ref | p99, fastrsc / ref | Alloc/tick (game thread), fastrsc / ref | Heap after GC, fastrsc / ref | RSS, fastrsc / ref | CPU, fastrsc / ref |
|---|---|---|---|---|---|---|
| 0 | 3.2 / 16.6 ms | 9.4 / 46.8 ms | 66 kB / 14.0 MB | — / 142 MB | 434 / 842 MB | 0.04 / 0.08 |
| 250 | 8.5 / 42.4 ms | 14.9 / 85.8 ms | 859 kB / 25.4 MB | — / 192 MB | 534 / 1,886 MB | 0.04 / 0.12 |
| 500 | 12.7 / 73.6 ms | 19.4 / 119.9 ms | 2.1 / 41.1 MB | 140 / 217 MB | 665 / 1,904 MB | 0.05 / 0.17 |
| 1,000 | 41.1 / 181.5 ms | 85.4 / 245.5 ms | 6.0 / 87.7 MB | 135 / 265 MB | 696 / 1,985 MB | 0.17 / 0.36 |
| 2,000 | 118.8 / 598.2 ms | 187.8 / 750.7 ms | 20.2 / 248.1 MB | 208 / 422 MB | 1,052 / 1,989 MB | 0.30 / 1.12 |

- **The tick is 4 to 5 times shorter** at every step (5.0 at 2,000, 3.9 before the fixes), and **the allocation 12
  times smaller** at 2,000. At 2,000 the reference's p99, 751 ms, overruns its 640 ms tick; its 26 collections in the
  window against fastrsc's 3 still pause at most 0.04 ms.
- **The same bytes go out**: 4.95 MB a tick at 2,000 against fastrsc's 4.90 (the same clients, the same protocol).
- **Its phases** at 2,000: events 3.6 ms (fastrsc's events and joins 0.3), NPCs 11.6 (3.4), pidless and global 0.3,
  cleanup 2.1 (0.8), and its players, logouts and updates together 580.6 (fastrsc's 114.4). Its idle tick is NPCs
  (10.2 ms) and events (3.9).
- **Its profile** at 2,000 (4,866 samples): the update is 95% of the game thread, the appearances' half of it 47%.
  `Player.requiresAppearanceUpdateFor` is 24% inclusive: it walks every entry of the known appearances for each player
  in view (Player.java:669-681), quadratic in the crowd per viewer, where fastrsc's `LongIntMap` looks the one up. Then
  the scenery in view, listed from the regions twice per viewer per tick (`ViewArea.getGameObjectsInView`, 10%;
  GameStateUpdater.java:1079, :1236), and the packets' generation (`PayloadCustomGenerator.generate`, 10%).
- **Its logins** took 6.6 s each on average over the run; 1,942 attempts went unanswered within the client's 30 s and
  were tried again, and 83 retries were refused as already logged in (4), the first attempt having joined meanwhile.

## Memory per player

The heap after GC grows by about 70 kB a player from 1,000 to 2,000 after the fixes, 120 kB before them, 160 kB in the
reference. A rough figure: generational ZGC's young collections leave the old generation's garbage in the count, and a
player's view state (its local lists, its known appearances) grows with its crowd, so it is per player at this crowd.
RSS is no measure of it: with `-Xms` = `-Xmx` it is the heap ZGC has touched, which grows with the allocation rate (the
reference's is 1.9 GB at 250 already).

**Five worlds of 2,000 in one JVM** (design §5's target), extrapolated linearly from one world at 2,000, not measured:

- The game threads: 5 × 119 ms of 640, 0.93 cores on five threads; each world's p99, 188 ms, under a third of its tick.
- The JVM: 5 × 0.30, about 1.5 cores with the writers, the readers and the store lanes.
- The live heap about 1.05 GB (5 × 210 MB, if the worlds share nothing), allocation 5 × 20 MB a tick, 160 MB/s; a 3 to
  4 GB heap leaves generational ZGC its headroom.
- Outbound 5 × 4.9 MB a tick, 38 MB/s, about 310 Mbit/s.

The caveats: one shared box, every JVM capped at four processors; clients that walk, chat and heartbeat in crowded
towns, with no fights, trades, drops or skilling, and no NPCs attacking; a real world's crowds are thinner and its
actions busier.

## Replays on Postgres

Every replay's world keeps its rows on Postgres (design §7): one embedded Postgres per `rrec verify` JVM (64 MB of shared
buffers; `fsync`, `synchronous_commit`, `full_page_writes` and autovacuum off), and a scratch database per file, the
schema's template cloned (`CREATE DATABASE … TEMPLATE … STRATEGY FILE_COPY`), dropped once the file is done. The full
suite (`7ef722825-8c2855b8b-full`, 1,078 files, `--jobs 4`, `-Xmx1536m`), the main jar on SQLite in memory against this
one on Postgres, both 1,077 clean with SAVED compared, the Legends `.16` diverging at the same byte:

| Run | SQLite | Postgres |
|---|---|---|
| Side by side, the box loaded alike (load average 20 to 43 on 20 threads): wall | 1,710 s | 1,734 s (+1.4%) |
| The same: the files' own times, summed | 5,975 s | 6,047 s (+1.2%) |
| The same: the JVM's peak RSS | 2.09 GiB | 2.24 GiB, and Postgres 71 MiB (PSS, 16 processes at peak) |
| One after the other, the box loaded differently (an IT run beside the second): wall | 966 s | 1,064 s |

- **Per file** the median is 9.6% slower, and a file under 2 s takes 0.28 s more on the loaded box: the scratch
  database's clone (30 ms), the pool's opening and the world's registration (20 ms), its close (7 ms) and its drop
  (12 ms), each measured on the same server mid-run, and the store's first round trips. The long files, which decide the
  wall, barely move.
- **The store is off the game thread's critical path.** A profiled file (`ShopStockParityIT…[uranium].227`, 5,589 ticks):
  the game thread waited for the store about 50 ms in all, its logins, its claim and the final `saved()`.
- Unlogged tables were not needed.

## The update cap

What design §2's player-update bound (`updcap`) costs the hot path: every viewer's appearances now record where each
came from and what its entry knew, and each entry of a SEND_UPDATE_PLAYERS is measured against the client's buffer.
r1 of Against the target (one crowded Uranium world of 2,000, 5 logins a second, one 120 s window), the base
(`9c53025`, `upfixes` with `main` merged) and the branch (`539b9e8`) in turns under one hold of the bench lock:
base, branch, branch, base, the box loaded alike throughout (load average 25 to 34; two replay lanes and a test run
beside them). The game thread's user instructions and cycles over the window are `perf stat`'s, per tick of 640 ms. The
bench's clients are custom clients, whose 30,000-byte buffer an update of this crowd never reaches, so no appearance
waited: this is the bound's bookkeeping alone.

| Run | Instructions / tick | Cycles / tick | CPU / tick | Wait / tick | Updates phase | In view, mean |
|---|---|---|---|---|---|---|
| base, first | 189.6 M | 333.7 M | 71.8 ms | 69.4 ms | 102.4 ms | 113.3 |
| branch, first | 191.0 M | 293.7 M | 62.6 ms | 32.3 ms | 68.6 ms | 113.1 |
| branch, second | 190.1 M | 330.0 M | 70.9 ms | 54.3 ms | 93.6 ms | 112.3 |
| base, second | 189.5 M | 279.8 M | 59.7 ms | 22.9 ms | 59.4 ms | 113.3 |

- **About 0.5% more instructions a tick** (means 190.6 M against 189.6 M), some 500 a viewer. The base's two runs
  agree within 0.1%, the branch's within 0.5%.
- **The box decides the rest.** Cycles and CPU time swing by a sixth between runs of the same jar, more than the change.
- Outputs: `perf/updcap-r1-{base,updcap}-{a,b}`; scripts `scratch/updcap/perf/r1.sh` and `pair.sh` under
  `~/projects/openrsc/fastrsc-data/`.

## The third pass

Branch `perf3`, from `main` at `1f76d74`: the view update, every byte unchanged.

**What `main` already had.** Two of the second pass's three drafts landed with `protocol2`: `writeBits` through a
`long`, and the known appearances in the local players' entries. The third, a change-counted `PlayerCache`, read
`invisible` and `invulnerable` once per change of the cache instead of once a viewer. Since `protocol2` encodes an
appearance once an epoch (`Encoded`), they are read once a player a tick, so it was set aside. The scenery rescans'
skip is there too: `protocol2`'s settled plan and the perf pass's 4e (`planScenery`).

**How it was measured.** r1 of Against the target at 1,000 and 2,000 clients: one crowded Uranium world (crowding 1.3,
the default mix), 5 logins a second, a 60 s settle and one 120 s window, a 2 GB heap, the servers and Postgres on the
stand-in's four CPUs, with `DebugNonSafepoints`. Each run counts the game thread's user instructions and cycles over the
window (`perf stat`). The jars are cumulative, one per commit, run one at a time under the bench lock, on a quiet box
(load average 2 to 6 on 20 threads, the game thread's Wait under 1 ms a tick). Scripts `scratch/perf3/r1.sh` and
`queue.sh` under `~/projects/openrsc/fastrsc-data/`, outputs `perf/perf3-*`. "Updates" is the update phase,
which includes each player's flush.

**Where the time went on `main`**, inclusive shares of the game thread's samples (303 at 1,000, 547 at 2,000):

| | 1,000 | 2,000 |
|---|---|---|
| The view (`sendUpdatePackets`) | 52.1% | 61.1% |
| of which the players (`updatePlayers`) | 15.8% | 26.1% |
| the appearances (`updatePlayerAppearances`) | 13.5% | 12.6% |
| the scenery and boundaries (`updateGameObjects`, `updateWallObjects`) | 10.9% | 9.9% |
| the NPCs (`updateNpcs`) | 7.6% | 6.6% |
| the ground items (`updateGroundItems`) | 2.0% | 4.4% |
| Player ticks (`PlayerTick.processTick`) | 19.8% | 16.3% |
| The account state's compare (`AccountPlay.change`) | 3.3% | 4.4% |

- **The scenery's removal walk**, about 7% at 1,000 and 6.5% at 2,000 (ViewUpdater.java at `1f76d74`, lines 1092 to
  1102). Half the viewers a tick, 47% at 1,000 and 52% at 2,000, had an object of their regions change, a rock mined
  out or back, and every removal sent each of them through the walk of both its sets.
- **The add passes' candidates**: each player of the visible regions read through `pack` (4.2% self at 2,000), each
  NPC through the regions' linked lists (`Regions.next` 2.2% self).
- **The chat test**, 5.1% at 2,000 on its first line (ViewUpdater.java:608 at `1f76d74`), though the bench's accounts
  have no friends and ignore no one.

**The changes**, each a refactor of how, never of what:
1. **The chat test** (`45f6303`, `5e4bccc`). Its terms are pure, so the cheap ones go first, the friend list is asked
   only under the privacy setting that turns on it, and the speaker's hash is read only for a list that is not empty.
   `ViewUpdaterTest` runs every case against upstream's expression (GameStateUpdater.java:646-650).
2. **The scenery removals from a log** (`600ec71`, `8fec1cc`). `Regions` logs each object removed, the last 4,096 kept.
   A viewer in the cell of its last plan holds only objects in grid range, none of them removed after that plan's
   passes, so the ones its passes remove are those removed since that it holds. The view's scenery and boundary sets are
   `LocalSet`s, ordered by identity with each entry's position (upstream's `LinkedHashSet<GameObject>`,
   Player.java:127-128), so those removals go out in the set's order without walking it. A full plan, a log overrun, or
   more logged removals than the set holds walks the set as before. Under the test capability every pass from the log
   is checked against the walk. `LocalSetTest` runs the set against a
   `LinkedHashSet` over 20,000 passes; `SceneryRemovalsTest` removes objects in a settled view out of the sets' order,
   from the log and past it.
3. **The add passes over each region's listing** (`416117b`). The players' listing, made once an epoch, keeps each
   player's packed entry beside it, so the pass reads a region's candidates in order and packs nothing; the NPCs' add
   pass reads a listing of each region's NPCs and their tiles, made once an epoch as the players' is, not the linked
   lists. Under the test capability each listing is made again and checked against the one it stands for.

| Run | Clients | Mean | p99 | CPU / tick | Alloc / tick | Updates | Instr. / tick | Cycles / tick |
|---|---|---|---|---|---|---|---|---|
| `main` (`perf3-base-1000`) | 1,000 | 18.2 ms | 32.6 ms | 17.8 ms | 1.3 MB | 11.8 ms | 83.2 M | 84.0 M |
| 1's order, 2 and 3 (`perf3-lists-1000`) | 1,000 | 14.4 ms | 28.4 ms | 14.8 ms | 1.2 MB | 8.6 ms | 74.9 M | 69.2 M |
| `main` (`perf3-base-2000`) | 2,000 | 34.8 ms | 58.7 ms | 34.9 ms | 2.2 MB | 25.3 ms | 191.7 M | 164.6 M |
| `main` again, last (`perf3-base-2000-b`) | 2,000 | 34.2 ms | 59.6 ms | 34.5 ms | 2.2 MB | 24.9 ms | 191.3 M | 161.8 M |
| 1, the chat test's order (`perf3-chat-2000`) | 2,000 | 36.2 ms | 63.2 ms | 36.3 ms | 2.3 MB | 26.1 ms | 189.6 M | 171.2 M |
| 2, the log (`perf3-scenery-2000`) | 2,000 | 30.1 ms | 46.1 ms | 30.6 ms | 2.1 MB | 21.4 ms | 182.4 M | 143.4 M |
| 3, the listings (`perf3-lists-2000`) | 2,000 | 28.4 ms | 49.5 ms | 29.0 ms | 2.1 MB | 19.8 ms | 168.8 M | 136.7 M |
| 1, the speaker's hash only for a list; final (`perf3-guard-2000`) | 2,000 | 28.4 ms | 43.7 ms | 28.8 ms | 2.0 MB | 19.7 ms | 163.2 M | 135.9 M |
| the same again (`perf3-guard-2000-b`) | 2,000 | 27.8 ms | 44.3 ms | 28.6 ms | 2.0 MB | 19.3 ms | 165.4 M | 133.9 M |
| final (`perf3-final-1000`) | 1,000 | 13.3 ms | 21.3 ms | 13.8 ms | 1.2 MB | 7.8 ms | 72.5 M | 65.0 M |

- `main`'s two runs at 2,000 agree within 0.2% in instructions and 1.7% in cycles.
- **The log** took 3.8% of the instructions and 16% of the cycles: the walk was memory, not work.
- **The listings** took 7.5% of the instructions and 4.7% of the cycles.
- **The chat test** took 1.0% of the instructions with its order and 2 to 3% more with the speaker's hash read only for
  a list, and no cycles that the runs can see. The test's line held 5.1 to 5.6% of the samples before the hash was
  left unread, none after, but the cycles a tick did not fall with them. Kept for the instructions: every run of each
  step is below its parent's.
- **Dropped: the log's removals filtered by region** (`perf3-box-2000`, `-b`): each logged removal outside the regions
  the plan's removal count covers skipped before the set's lookup. Its two runs, 161.0 and 164.4 M instructions and 147.6
  and 132.3 M cycles, are not apart from the step before it (163.2 and 165.4 M, 135.9 and 133.9 M; the run at 147.6 had
  a busy box). The runs cannot show it is worth its code.
- Run to run, the instructions of one jar move by up to 2% here (the bench's clients do not repeat a window exactly).

**The profile after**, on the final jar (`perf3-final-1000`, 224 samples; both `perf3-guard-2000` runs, 902):

| | 1,000 | 2,000 |
|---|---|---|
| The view | 44.2% (52.1% on `main`) | 58.0% (61.1%) |
| of which the players | 14.3% | 21.8% |
| the appearances | 11.6% | 15.7%, of which the generator's copy 8.5% |
| the scenery and boundaries | 6.3% | 7.9% |
| the NPCs | 7.6% | 6.3% |
| the ground items | 1.3% | 3.9% |
| Player ticks | 20.5% | 16.9% |
| NPC movement (`NpcAi.process`) | 9.4% | 5.9% |
| `AccountPlay.change` | 4.9% | 2.6% |

In time a tick at 2,000, the view went from about 21 to 17 ms: the players from 9.1 to 6.3 ms, the scenery and
boundaries from 3.4 to 2.3 ms, the NPCs from 2.3 to 1.8 ms; the appearances stayed at 4.4 to 4.5 ms. The samples are
few, so a share is good to a couple of points.

**What leads now.** None of what is left stands out as the walk did.
- The per-viewer loops over the local players, their keep and appearance passes, and the copy of each encoded
  appearance (`ViewGenerator.playerUpdates` 8.5% at 2,000): each moving player is sent to every viewer anew every tick
  (GameStateUpdater.java:396-407), so these are the bytes themselves.
- `AccountPlay.change`, 1 to 5% of the samples from run to run (4.4% on `main` at 2,000, 4.0 of it
  `CharacterStore.accountKeys`): every player's account keys read out of the cache into a new `TreeMap` each tick to
  compare with what the world last knew. The user's flags are now a record of the player's own (`p.flags`, `CharacterStore.UserFlags`)
  rather than cache keys, and the pass compares it with what the world last knew by reference, then by value, and the
  rank; it reads no cache. What it writes, and when, is unchanged (`AccountPlayTest`'s walk checks each call against
  the flags that differ).
- The player ticks' events (`EventStore.runPlayer`, 7.8 to 10.3%), content's own work.
- `Logins.takeJoins:1730`, 5.3 to 6.8% of the samples at 1,000 in every run: a `HashSet` removal for each of the tick's
  few joins, so the JIT's line for some other work, not traced.

**Proof** at `86da86c`, whose server and deployment jars are byte for byte the ones benched and replayed (its last
commit changes a comment): shakeout 210/210 and exit 226/226 clean with SAVED compared, the same files and first ticks
as `main`'s (`scratch-lead/schemac-*`), each pass from the log checked against the walk and each listing against a
fresh one; `:server:test` 360 and `:server:differentialTest` 146 with a data root, none skipped.

## The fourth pass

Branch `perf4`, from `main` at `d59ef80b`, whose server is `aa7e8349`'s: headroom on the i5, every byte unchanged.

**How it is measured.** The crowded r4 at 3 logins a second of Against the target, its 300 s window, on the stand-in's
four CPUs. Each run is under the build lock, with nothing else of this pass's beside it (`scratch/perf4/bench.sh`,
which runs `scratch/load-persist/bin/queue2.sh`). The baseline is the milestone's run (`perf/i5-r4-both-ms1`).
`scratch/perf4/tools/Callers.java` reads a recording's game-thread samples for one method's topmost frame on the stack,
by line and callers; `LongEvents.java` lists a span's long events. `Shares.java` gives several frames' inclusive and top
shares in one pass, `Under.java` the top frames under a method, `When.java` a frame's samples by thread, second and
bytecode index, `Writes.java` the slow `jdk.FileWrite` and `jdk.FileForce` events by thread and file, `Allocs.java`
the allocation samples by site and class, and `CpuSplit.java` a thread's user and system CPU. All are under `~/projects/openrsc/fastrsc-data/`. The window
is the one `windows.tsv` gives. Lines are at `aa7e8349`. `scratch/load-persist/bin/i5.sh` takes more server JVM
options for a run from `PROF_EXTRA`.

**The ranking**, from the milestone's profiles: inclusive shares of the game threads' samples in the window, Uranium's
(authentic) then Coleslaw's (cabbage).
1. **The view epoch moved within the update phase** (Coleslaw only). With `want_custom_quests` on, each player's timed
   event (every `timed_events_interval`, 30 s) moved the epoch before its trigger (PlayerEvents.updateTimeouts): about
   29 times a tick at 2,000 players. Each move made the next viewer list its regions' players again, pack them again
   and encode their appearances again. On Coleslaw `regionPlayers` was 10.7% (Uranium 1.2%), the appearances' encoding
   (`ViewGenerator.appearance`, under it the cache reads of `Player.cacheBool` and `TreeMap.getEntry`) 10.7% (2.2%),
   and the packs' refills 6.1% (0.5%). That is about 22% of Coleslaw's game threads, 12 to 14 ms of its 52 to 65 ms a
   tick.
2. **The ground items**, 20.2% of Coleslaw's game threads and 5.2% of Uranium's. Each viewer walks its whole known set
   every tick (ViewUpdater.java:1380-1391, 10.5% and 3.6%), though a viewer in its last pass's cell and regions, with
   the same iron man state and no shared loot, can lose a known item only to the item's removal. Then the add pass
   scans whole regions when the viewer is not settled (:1418, `itemsToAdd`, 6.9% of Coleslaw's). It is the third
   pass's scenery walk again (The third pass, change 2).
3. **The server log on the game thread.** `ServerLog.line` writes each line through an autoflushed `PrintStream`, one
   `write` a line, on the game thread: logins, logouts and warnings. In item 1's run a stall of the disk, under the
   audit logs' `fsync` (`jdk.FileForce`, 1.6 s), held two Uranium game threads 0.6 and 1.6 s in `jdk.FileWrite`. It
   costs no CPU to speak of, but it is the max tick, two ticks late on Uranium3.
4. **The player events' lookup** (EventStore.java:147), 3.5% of Uranium's: a map of boxed username hashes asked once a
   player a tick, most of it cache misses. `EventStore.cleanup`, which walks every event every tick, is 2.0% more.
5. **`Logins.takeJoins:1745`**, 4.5% of Uranium's and 2.3% of Coleslaw's: a `HashSet` removal for each of a tick's few
   joins, so the samples are some other work's, not yet traced (The third pass, What leads now).
6. **The rest of Uranium's view.** The players are 24.8%, the appearances 18.0% (half of it each encoded appearance
   copied to each viewer, `PlayerUpdateFrame.appearances` 9.0%). These are the per-viewer loops and the bytes
   themselves, with no single hot spot.
7. **bcrypt**, 0.20 cores on its pool, the most of any work off the game threads. That is the bench's logins, which come
   far more often than a live world's; a faster implementation of the same hash would help the bench more than play.

**The changes:**
1. **No epoch move for a trigger the update phase fires.** A trigger runs its plugins' `block` tests at once and queues
   their events, which run in a later tick's events phase (`Registry.dispatch`, `queue`). Neither changes what a viewer
   is shown, so the timed event's trigger, and the kitten's growth from a periodic save's activity, leave the epoch
   standing. Under the test capability the view checks every packed entry and region listing against the players
   within an epoch. Proof: `custom-walk` 6/6 clean (Coleslaw's conf, a crowd of twenty in Aubury's mine) and `season8`
   3/3 (A Bone To Pick on, whose plugin takes the timed event), the same as `main`'s; `:server:test` 382,
   `:server:differentialTest` 146, `:content-api:test` 101 and 7, none skipped.
2. **Ground items: removals from a log, and only the young items rescanned** (`e2528a09`). It is the scenery's change of
   the third pass, for items.
   - `Regions` logs each ground item's removal, as it logs each object's. An item is removed once: a respawn is a new
     item.
   - The view's known items are a `LocalSet`, which keeps each entry's position. Upstream's `GroundItem` has no
     `hashCode` and only an overload of `equals` (GroundItem.java:85-93), so its `LinkedHashSet` goes by identity too.
   - A viewer in place has the same cell, iron man mode and client profile as at its last pass, and shares no loot now
     or then. Such a viewer can lose a known item only to the item's removal: only an owner's time makes an item
     visible, and nothing takes visibility back.
   - Its removals come from the log's entries since its last pass, at their positions in the set, sorted into the
     set's order. The walk is kept for a log the viewer has overrun and for more removals logged than the set holds.
   - Past the soonest time an item it passed over turns visible, the add pass no longer scans its regions whole. That
     time comes when an owner's 64 s run out (GroundItem.java:164-165), which is the item's placing time plus a fixed
     span, and a region's list is in the order of placing. So the items that can have turned visible since the last
     pass end the list: they are those placed after the last pass's time less the span.
   - The profile is in the test for `::setversion`, whose new profile can have fewer item ids (GroundItem.java:156-157).
     That also closes a gap in `main`'s settled add pass: an item over the old ids stayed unsent once the new ones took
     it in, until the viewer moved.
   - Under the test capability, each pass from the log is checked against the walk, and each pass short of a full one
     against the full one. `GroundItemPassesTest` covers removals out of the set's order, a far removal, items coming
     of age at two times, a log overrun and a profile change. Without the young items' rescan, or without the profile
     in the test, the checks fail it.
   - Proof: `exit` 226/226, `shakeout` 210/210 and `hostile` 36 clean plus the 2 diverged that `main` has, with the
     same files, ticks and causes; `:server:test` 386, `:server:differentialTest` 146, `:content-api:test` 101 and 7,
     none skipped.
3. **The server log written by a thread of its own** (`4167b9fc`).
   - `ServerLog.line` stamps the line and queues it under the log's lock, and the log's thread writes the queue in
     order. So the file holds the lines in the calls' order, from every thread, as before. The journal's copy is still
     written at the call, so it keeps its place among the world's other lines on standard error.
   - The game thread never waits on the disk.
   - While the disk holds the writes, the queue keeps up to 4 Mi characters: about 45,000 lines at the bench's 93
     characters a line, or 24 s of its busiest second (1,890 lines, the logout at the end). The lines past that are
     dropped and counted, and a line giving the count goes just before the first line kept after the gap, or at the
     stop.
   - A stop writes every line queued, waiting up to 10 s for a disk that holds them. A stuck writer leaves the file
     open to the process's end rather than hang the stop.
   - What changes at a crash: a kill of the process loses the lines queued and not yet written. That is the last
     moments' lines normally, and up to the bound during a stall. Before, a line was with the operating system when its
     call returned. Neither syncs the file, so a power loss is as before.
   - `GameServer.logFile()` waits for the writer to catch up, for the tests that read the file. `ServerLogTest` covers
     the order across three threads and a trace, a stalled disk (no caller held, the bound, the count's place) and the
     count at a stop. `OutageEngineTest` reads its worlds' files after they stop.
   - Proof: as change 2 (one jar); `:backbone:test --tests OutageEngineTest` 1.
4. **The events' cleanup takes only the events told stopped.**
   - An event tells its store when it stops: by `stop()`, every override of which calls it, or by its own run clearing
     its flag, as `SingleEvent` and two staff commands' events do (SingleEvent.java:22-25). One added stopped is told of
     at once. No code clears the flag any other way.
   - The cleanup takes the events told of that are still stopped and still in the store, instead of walking every
     event. The order it takes them in leaves every list and map as the walk left them.
   - Under the test capability, the cleanup also walks every event for one stopped some other way, and throws if it
     finds one.
   - `EventStoreTest` covers each way of stopping, a restart and the check. Without the run's notice it fails.
   - The bench's build also had each player keep the store's list of its events, so that its tick skipped the map of
     boxed hashes. That half is left out: its gain is beyond measure (change 5).
   - Proof, with that half: `exit` 226/226 and `season8` 3/3, the same as `main`'s, and `custom-walk` 6/6. Without it:
     `exit` again, and the suites.
5. **`Logins.takeJoins`, traced and left alone.**
   - The r4 runs of changes 3 and 4 kept it out of line (`-XX:CompileCommand=dontinline`) and timed each call with JFR's
     `jdk.MethodTiming`.
   - It took 3.8 µs a call on Uranium (8,338 calls) and 2.4 µs on Coleslaw (12,525). Its samples had said 1.2 ms a
     tick, and the whole between-ticks phase is 0.2 ms.
   - Kept out of line, it had no samples. The same 4.1% of both realms' game threads went to one place in `tick`, the
     `this::periodicSave` reference made for each player after its update.
   - These samples sit on a site that rarely runs, or not at all, in whichever method compilation laid out around it.
     In change 4's bench, whose build had each player keep its list of events, the map lookup was made only when that
     list changed hands: about once a session, since every player holds its prayer drain and stat restore for the whole
     session. Yet that line took 2.4% and 2.3%, where the lookup made every tick had taken 3.7% and 3.4%. Before change
     3, Coleslaw's lookup line took 0.11%, and after it 3.37%, with that code unchanged.
   - So about 4% of the game threads' samples are not where their lines say. The game threads' system time is 5% of
     their CPU, of that size. Placing it needs hardware samples: `perf` with a map of the compiled code.
6. **The audit log written by a thread of its own; a save's commit waits for its lines** (`6d086010`).
   - `AuditLog.flush` formats the pass's lines on the game thread, as before, and hands the bytes to the log's writer
     thread, which writes each flush in order. It returns the flush's number.
   - The store reads the last number handed where saves are asked for, on the game thread just after the flush: in
     `saveAll` and in an auction house operation's rows. Before it opens the transaction that commits them, it waits
     until that flush is written (`CharacterStore.AuditBarrier`, `PgCharacterStore.commit`). So a committed save's
     lines still reach the operating system first, which is item integrity's guarantee (docs/item-integrity.md §14.6),
     and the game thread no longer waits on the disk. A save waits instead, off the game thread.
   - Past 64 MiB handed and not yet written, a flush waits for the writer, as every flush did before. That is hours of a
     busy world's lines: a bench world writes about 2 KB a second.
   - A stop writes every flush. A kill loses the lines handed and not yet written, none of which a commit covers.
   - `AuditBarrierTest` holds the writer at its disk with the T lines of a save and of a group of two handed over: no
     commit reaches the database while they are held, and each does once they are in the file. Without the wait in
     `commit` it fails. `AuditLogWriterTest` covers the order, the wait, a stop and a flush after it.
   - Proof: `exit` 226/226, the same as `main`'s; `:server:test` 392, `:server:differentialTest` 146,
     `:content-api:test` 101 and 7, `:deviations:test` 7, backbone's store tests and `OutageEngineTest` 90;
     `RandomKillTest` at its default; the 8-minute `SoakTest` (2 kills, both at a commit with Postgres restarted):
     0 duplicates, 0 losses, 0 spans the logged changes do not explain, and every count matching.
   - A flush interrupted while it waits for room hands its lines over all the same, and keeps the interrupt for its
     caller (`9c705f01`). `AuditLogWriterTest` interrupts a flush held at a small bound; returning on the interrupt
     fails it.
7. **The view's sets tidied, not compacted, each pass; a far removal not looked up** (`ae636bbd`).
   - `LocalSet.add` closed up the places removals had left before each add, and the passes closed them up after their
     removals. Each entry moved is a lookup, so a pass with one removal near the front moved and looked up nearly the
     whole set. Now a pass leaves the places until they outnumber the entries, or 32 (`LocalSet.tidy`). The walks pass
     over them, and the positions the removals' log uses do not depend on them, so the order, and what every pass
     sends, are as before.
   - The scenery's and the ground items' passes from the log skip a removal outside the viewer's grid range before
     looking it up: every entry such a pass holds lies within it.
   - `LocalSetTest` covers the order and positions with the places left, then tidied.
   - Proof: `exit` 226/226 and `shakeout` 210/210, the same as `main`'s; the suites with change 8.
8. **The game port's plain TCP connections read and written by four shards** (`07bcc5ef`, `c13753a1`).
   - The experiment, at 39,063 sends a second over 10,000 connections (`scratch/perf4/netexp`): a reader and a writer
     per connection on virtual threads took 0.191 to 0.198 cores, flush to last byte p50 22.5 to 24.8 ms and p99 40.7
     to 49.5 ms; four platform writers with a selector each took 0.130 to 0.136 cores, p50 21.6 to 22.6 ms, p99 43 to
     49 ms; two took 0.127 to 0.130, but their p50 rose to 32 to 33.5 ms. Four it is.
   - Each plain TCP connection is dealt in turn to one of at most four platform threads, each with a selector, shared by
     every transport in the JVM (`SocketTransport.Shard`), so the worlds in a JVM share them. The channels are
     non-blocking. The WebSocket port, `ws://` and `wss://`, keeps its reader and writer per connection on virtual
     threads, unchanged.
   - The shards run while a transport holds them, from its plain TCP port's bind to its close. At the last close they
     end what they still have, close their selectors and stop, and none is made while nothing holds them. Shards that
     never stopped kept the replay harness's fresh class loaders alive, four threads each, until its targets ran out of
     heap at their start: the first build's `exit` replay failed 129 files so.
   - **Writes, as before.** What a connection is handed waits in its queue in order. The shard writes each item as far
     as the kernel takes it, and an item part written stays at the head, with `OP_WRITE` watched, until the kernel has
     taken it whole. So a later item never goes ahead of it, nor a later tick's. The game thread never waits: it adds to
     the queue and wakes the shard at most once until the shard next looks. A shard drains its list sooner than the next connection comes, so the update phase
     hands its connections over with the wakes held (`SocketTransport.holdWakes`): each shard is woken every
     `WAKE_EVERY` (16) connections handed to it, and once more at the phase's end, so the first of a run waits for at most
     fifteen more updates on its shard. The bound is U7's, counted as before: the
     bytes handed and not yet taken by the shard, the item it is writing taken, and the kernel's buffer left out. The
     handover that would pass 4 MiB closes the connection, which then ends as one the peer closed. A close the server
     asks for is upstream's `Channel.close()`: the shard writes what came before it as far as the kernel takes it at
     once, then ends the connection and drops the rest, as Netty's close fails what its outbound buffer holds. A
     logout's close waits for everything before it, as its `writeAndFlush(...).addListener(CLOSE)` does
     (ActionSender.java:1146), and is forced 2.5 s on, as upstream's "Free channel memory" event forces it
     (World.java:895-916). A WebSocket connection's writer blocks, so its close drops the rest once the writer parks
     in a write the kernel will not take. A stopping world writes its logout bytes and asks each connection to close
     after them, then saves, then closes the transport, which ends what is still waiting, as before: a client further
     behind than it reads meanwhile loses the tail.
   - **Reads, as before.** The reader the shards replace put no deadline on a plain TCP connection: no socket timeout,
     no keep-alive, no handshake (upstream's TCP pipeline has no idle or read-timeout handler either,
     Server.java:498-511). The timers are the game's, on game time on the game thread, and none reads a socket: a
     player's 30 s without a packet (GameStateUpdater.java:101-139), and the idle and movement time-outs. The session
     id's delay (`session_id_sender_timer`) is the connection's own, on wall time, on one timer thread for every
     connection (`PreLoginGate`). So the shards need no timer of their own. The TLS handshake's deadline belongs to the WebSocket
     port's wire. The decoder holds one frame at most: a length says at most 65,535 bytes after it in every framing
     (`FrameDecoder.MAX_FRAME`). A zero length at the head past that stalls the stream for good, the connection held
     with nothing more read (U5). A stream upstream's decoder throws on closes the connection
     (RSCConnectionHandler.java:217-220). The limits on packets, waiting and a second, and on packets that fail to
     parse, are the game thread's. Nothing pushed back on a peer: each frame went to the game's inbox, which has no
     bound (`GameServer.inbox`), whatever the game had taken, as Netty reads on (nothing in upstream turns `autoRead`
     off). So a shard always watches `OP_READ`. It reads up to 8 buffers of 8 KiB from a connection a turn, so a flood
     takes turns with its shard's other connections.
   - `SocketTransportTest`: the bytes in order through a peer that reads late, plain and lent frames mixed and part
     written; a peer that stops reading among eight that read, with one on its shard, dropped at the handover past the
     bound while no write waits over 200 ms and every other peer gets every byte; peers that send a byte at a time, the
     largest length a frame can say, a zero length past the largest frame, a stream the decoder throws on, and nothing at
     all, each given the frames, count and end a decoder of its own gives the same bytes, beside probes on their shards
     that are read within 500 ms throughout; a flood of 32 MiB or more that nothing takes from the sink, read whole
     with its writes never kept waiting, beside a probe on its shard; a close of the transport part way through a
     write, which ends the connection, drops its queue and leaves no shard holding it; and two transports, the second
     still served once the first has closed and the shards stopped once both have. `FlushAtCloseLiveTest`: a client that has read nothing while about 6 MB was handed
     over, more than both sockets' buffers hold, is kicked and gets every message in order, the logout confirm, then
     the end of the stream; at a world stop a client that keeps up gets the same, and one far behind gets the messages
     in order up to where the stop cut them, the logout confirm only after all of them. `WebSocketLoginTest`: a custom and a 235 client
     over plain TCP in the world at once with a custom client over `ws://` and a 235 client over `wss://`, each walking
     and sent its player update every tick. The hardening tests (`HostilePacketsLiveTest`, `LoginPacketTest`,
     `FrameDecoderTest`, the packet filter's, `WebSocketWireTest`, `WebSocketInflateBoundTest`) pass unchanged.
   - Proof, at `c13753a1`: `exit` 226/226, twice, and `213450e93-rev235` 131/131; at `07bcc5ef`, whose I/O is the
     same, `213450e93-rev38` to `rev203` 49/49 each, `b62470c93-hostile` 36 clean plus the 2 diverged that `main` has,
     and `cda2d0c3c-hostile` 1/1; each the same files, ticks and causes as `main`'s. The replays' connections are
     plain TCP, every byte compared. Over the second `exit` replay, sampled each minute, the replay JVM held 0 to 4
     shard threads and 2 or 3 live target loaders; its threads grew only by `bcrypt` threads, 18 to 289, `Hashing`'s
     fixed pool of two made again in each fresh loader that hashes and never shut down, which holds no loader.
     `:server:test` 404, `:server:differentialTest` 146, `:content-api:test` 101 and 7, `:deviations:test` 7, and
     backbone's engine tests 50, none skipped.


| Run | Uranium CPU / tick | Coleslaw CPU / tick | Coleslaw's update phase | Wait / tick | Worst p99, Uranium / Coleslaw | Servers + DB | Factor to fit 50% | Box load |
|---|---|---|---|---|---|---|---|---|
| `main` (`i5-r4-both-ms1`) | 31.2 to 37.0 ms | 51.7 to 65.1 ms | 52.2 to 84.3 ms | 9 to 36 ms | 130 / 206 ms | 1.82 | 0.91 | 12.6 to 13.9 |
| 1 (`i5-r4-both-perf4a`) | 32.6 to 33.5 ms | 39.3 to 41.7 ms | 33.0 to 39.2 ms | 3 to 8 ms | 85 / 101 ms | 1.59 | 0.79 | 10.1 to 11.6 |
| 1 to 3 (`i5-r4-both-perf4b`) | 31.9 to 33.8 ms | 33.3 to 35.8 ms | 28.8 to 34.1 ms | 4 to 11 ms | 96 / 114 ms | 1.49 | 0.75 | 9.8 to 10.2 |
| 1 to 4 (`i5-r4-both-perf4c`) | 30.8 to 36.4 ms | 33.3 to 35.5 ms | 27.7 to 38.9 ms | 3 to 15 ms | 97 / 117 ms | 1.49 | 0.74 | 10.7 to 10.8 |
| 1 to 6 (`i5-r4-both-perf4e`) | 32.6 to 34.7 ms | 35.2 to 36.3 ms | 32.3 to 38.7 ms | 7 to 15 ms | 134 / 118 ms | 1.48 | 0.74 | 16.0 to 19.3 |
| 1 to 8 (`i5-r4-both-perf4h`) | 27.2 to 31.5 ms | 28.1 to 29.2 ms | 22.5 to 23.3 ms | 2 to 14 ms | 103 / 67 ms | 1.18 | 0.59 | 7.0 to 10.4 |

From `main` to 1:

- Coleslaw's game threads took 0.47 cores against 0.70, its JVM 0.87 against 1.10. Uranium's, which never moved the
  epoch, took the same: 0.26 cores, the JVM 0.66.
- In Coleslaw's profile `regionPlayers` fell from 10.7% to 0.8%, the appearances' encoding from 10.7% to 1.7%, and the
  packs' refills from 6.1% to 0.3%. The ground items are now 24.8%.
- The box was a little quieter (load average 10.1 to 11.6 at the window's ends against 12.6 to 13.9), which shows in
  the Wait; Uranium's CPU a tick, which the change does not touch, did not move.
- Uranium3's max tick was 1,614 ms and Uranium5's 623 ms: item 3's disk stall.

From the run of 1 to that of 1 to 3:

- Coleslaw's game threads took 0.41 cores against 0.47, its JVM 0.77 against 0.87. Uranium's took the same: 0.26
  cores, the JVM 0.66.
- Change 2's share: the ground items fell from 24.9% of Coleslaw's game threads to 10.3%, the add pass from 9.3% to
  3.3%. On Uranium they fell from 5.0% to 2.8%. That is about 6 ms of Coleslaw's tick.
- Change 3's share costs no CPU: `ServerLog.line` was 0.00% before and after. Before, the game threads made 102
  (Uranium) and 88 (Coleslaw) writes to the server log over JFR's 20 ms threshold, 9.8 s and 8.1 s in all, the
  longest 1.58 s and 1.09 s. Now they make none. The log's threads made 38 and 51, the longest 220 ms and 364 ms.
- The worst max tick was 196 ms against 1,614 ms. The p99 rose with the Wait, the time the game threads waited for a
  CPU, while the CPU a tick fell.
- What still stalls a game thread is the audit log: its flush writes on the game thread. It made 68 and 132 writes over
  the threshold, 1.6 s and 4.2 s, the longest 284 ms and 344 ms, while its own thread's syncs over the threshold
  averaged 70 to 75 ms.

From the run of 1 to 3 to that of 1 to 4:

- The cleanup phase fell from 0.96 to 1.42 ms a tick to 0.35 to 0.53 ms on every world, and `EventStore.cleanup` from
  2.4% of Uranium's game threads to 0.3%, from 2.7% of Coleslaw's to 0.4%.
- The rest is in the noise: the game threads took 0.254 and 0.402 cores against 0.255 and 0.406, and the player phase
  did not move. The kept lists moved the lookup's share to a line that hardly ran (change 5), so it was never the
  lookup's.
- Uranium3's CPU a tick, 36.4 ms against the others' 30.8 to 32.0, and Coleslaw7 to 9's Wait, 14 to 15 ms, came with a
  busier box: its load was 10.7 to 10.8 against 9.8 to 10.2.

From the run of 1 to 4 to that of 1 to 6:

- Change 6's share is the stall, not CPU. `AuditLog.flush` was 0.01% to 0.03% of the game threads' samples before
  and after: what it cost was time blocked in the kernel, which execution samples do not see.
- In the window, before, the game threads made 25 (Uranium) and 56 (Coleslaw) audit writes over JFR's 20 ms threshold,
  1.5 s and 2.85 s in all, the longest 328 ms and 401 ms. After, they made none, and the writer threads made 19 and 32,
  0.5 s each, the longest 258 ms and 133 ms. No game thread waited on anything for 20 ms or more in the window.
- The box was far busier: other sessions held its load at 16.0 to 19.3, against 10.7 to 10.8. That shows in the Wait
  and the p99, and in the worst max tick, 214 ms against 172 ms, all of it time waiting for a CPU. The CPU a tick
  and the cores (servers and Postgres 1.48 against 1.49) did not move.

From the run of 1 to 6 to that of 1 to 8:

- Servers and Postgres took 1.18 cores against 1.48: the authentic JVM 0.53 against 0.65, the cabbage JVM 0.60 against
  0.77, Postgres 0.054 against 0.062. The factor to fit 50% is 0.59 against 0.74. The box was far quieter, its load 7.0
  to 10.4 against 16.0 to 19.3, so not all of it is the changes'.
- Change 8's share, off the game threads: the virtual threads' carriers and their poller took 0.46 cores (0.19, 0.25
  and 0.02); the shards now take 0.27, 0.105 in the authentic JVM and 0.165 in the cabbage one, whose ticks are
  shorter, and the carriers 0.03. That is 0.16 cores, the reads included, where the experiment measured 0.064 for the
  writes alone.
- On the game threads, handing a tick's bytes to a connection fell from 2.6% of the samples to 1.9%: no queue node and
  no writer to unpark. Change 7's share: `LocalSet.compact` and `positionOf` fell from 2.7% to 0.6% of Uranium's game
  threads and from 4.4% to 0.7% of Coleslaw's. Together that is about 0.03 cores.
- The game threads took 0.56 cores against 0.68. Those shares explain 0.03 of the 0.11; the rest came in every phase
  alike, the NPC and player phases these changes do not touch among them (Coleslaw's CPU a tick 28.1 to 29.2 ms against
  35.2 to 36.3, its Wait 2 ms against 9 to 15). That is the quieter box, and perhaps the carriers no longer waking on
  the game threads' four CPUs for every connection every tick; one run cannot tell the two apart. On item 6's box the
  changes come to about 0.19 cores: some 1.29.
- The worst p99 is 103 ms on Uranium and 67 ms on Coleslaw, against 134 and 118. The worst tick, 270 ms on Uranium3,
  is in the window's last half second, where the load stops: three Uranium worlds' ticks of it ran together on the four
  CPUs, as two did in item 6's run (195 and 180 ms). More than 5 s from the window's end the worst is 161 ms on Uranium
  and 201 ms on Coleslaw, against 190 and 214.
- The load generator: 0 errors, 0 unanswered and 0 refused on every world, as before; its lost connections, the
  sessions it ends, 68 to 333 a world against 70 to 326. The logins took 111 to 166 ms on average, against 159 to 196.

**Where the cores go now**, in the run of 1 to 8: the game threads 0.56 of the 1.18, the shards 0.27, bcrypt 0.20 (the
bench's logins), Postgres 0.05, and the compilers, the login threads and the rest 0.09. Of the game threads, the view
is 63% (Uranium) and 67% (Coleslaw): the players 27 to 28%, their appearances 17%, the NPCs 6 to 8%, and Coleslaw's
ground items 8.8%. The player tick is 15%, and the NPCs' AI 7% of Uranium's.

**What is left on the ranking:**
- bcrypt, 0.20 cores, left alone: the bench logs in far more often than a live world does.
- The shards, 0.27 cores: one `write` a connection a tick and the reads, most of it the kernel's (about 60% of the
  carriers' CPU was system time, `CpuSplit`). Little is left without fewer system calls.
- Coleslaw's ground items, 8.8% of its game threads: about 2.5 ms of its tick and 0.03 cores, at this pass's bar. It is
  the walk of the known set on a viewer's move and the add pass's scan.
- The rest of the view: per-viewer loops over players and appearances with no single hot spot, the hottest line
  `ViewUpdater.pack:323` at 4.4 to 4.7% of the samples.
- The NPCs' AI and pathing, 7% of Uranium's game threads.
- About 4% of the game threads' samples sit on sites the compiled code lays out, not on their lines (change 5): placing
  them needs `perf`.

## The world feed

What the world feed (`docs/deploy.md`, The world feed) costs a tick, from `WorldFeedCostBench` (`:server:soakTest`,
JDK 27, C2 and ZGC, on a builder): 2,000 players on Uranium's map with all of its 3,609 NPCs and 1,019 ground items, a
sample every tick, 3,000 ticks measured after 2,000. The game thread's share is the sample at the cleanup, which rides
the cleanup's own walk of every player and NPC; the feed's thread's is the diff and the frame, off the game thread.

| Load | Cleanup alone | Cleanup and sample | Game thread's share | Allocated on it | Feed thread | Its allocation | Delta frame |
|---|---|---|---|---|---|---|---|
| everyone walking, a tenth of the NPCs, a fiftieth hit and chatting | 40.8 µs | 165.8 µs | 125 µs | 0 B | 448 µs | 1.27 MB | 38.2 KB |
| a tenth walking, a tenth of the NPCs | 34.0 µs | 110.0 µs | 76 µs | 0 B | 87 µs | 242 KB | 7.2 KB |
| nothing moving | 31.2 µs | 87.0 µs | 56 µs | 0 B | 0.6 µs | 0.7 KB | 31 B |

A full snapshot, a new reader's first frame, is 511 KB, made on the feed's thread in 2.3 ms with its sample. Bytes are
counted by the thread's allocation counter net of its own 728 bytes a read (the bench reads -56 on the game thread: none).

- The game thread's share is 56 to 125 µs a tick, at most 0.02% of a 640 ms tick, and it allocates nothing: the four
  samples are reused, and a look's token and the rows are made on the feed's thread. With nothing moving the walk still
  reads each mob's tile, sprite, hits and the cache's write count against what it last copied.
- The feed's thread spends about 0.45 ms and 1.3 MB of short-lived rows a tick with everyone walking, and the delta is
  about 38 KB a tick, 60 KB/s a reader.
- So a sample every tick (`world_feed_interval` 1, the default) is what the bench supports; the interval stays a
  setting.

The binary frames (`FeedWire`, `docs/2026-11-24-world-map.md` §6), from `WorldFeedReplayBench` (`:server:soakTest`,
`-Pfastrsc.feed.recording`): a recorded feed of the production-host bench's world 1 at 2,000 players replayed through the
feed's thread, ticks 900 to 1,880, on a builder (C1, as the pool runs fastrsc's tests).

| Frames | Bytes a tick | Players | NPCs | Ground | Chat | Feed thread | Its allocation | Full snapshot |
|---|---|---|---|---|---|---|---|---|
| JSON (main) | 24,608 | 7,031 | 16,448 | 183 | 915 | 344 to 354 µs | 729 KB | 329 KB, 1.8 ms |
| binary, format 1 | 3,521 | 1,181 | 2,000 | 23 | 311 | 351 to 357 µs | 439 KB | 77 KB, 1.5 ms |
| binary, format 2 | 1,777 | 630 | 928 | 24 | 190 | 333 to 337 µs | 420 KB | 77 KB, 1.4 to 1.7 ms |

Format 2 (`docs/2026-11-24-world-map.md` §6.8) on builders of the same class: the diff alone (no reader) is 157 to 160
µs a tick, so the frame's encoding is about 178 µs, against format 1's 198 µs (355 to 360 µs with its reader, 159 µs
without, measured on the same build of the bench).

The thread's time is the diff, which both formats share; the frame is a seventh of the JSON's. With no reader the feed
encodes nothing.

## Next

Of the second pass's first six items: 3 is on `perf2` (`a860b24`); 1, 4 and 6 are on `protocol2` (above); 2 is not
needed (above); 5, `Outbox.room`, waits for a profile at 2,000. The drafts under
`~/projects/openrsc/fastrsc-data/scratch/perf2/drafts/` have landed or been set aside. Items 7 and 8 are
ranked again from the i5 runs' profiles in What to optimise next (its items 4, 6 and 7) and done in The perf pass,
but the writer queue's `offer`; item 9's clients and its five worlds in one JVM are in (The load generator, Against the
target). The rest:

9. The load: fights (NPCs and players), trades, drops, skilling and NPCs attacking in the client; five worlds in one
   JVM, once the cgroup has room for them.
10. The login details gap (`docs/engine-skeleton.md`, Next, live gaps).

**Proved for the second pass and `protocol2`** at `a403cc9`: `:server:test` (132), `:content-api:test` (21) and
`:server:differentialTest` (15) through Gradle, with the data root for the live tests; shakeout 210/210, 235
131/131 and the full suite 1,077/1,078 (the Legends file at tick 100,106 the known one). After Postgres's merge
(`0ce0d54`): the same tests (133, 21, 15), shakeout, 235, exit and the full suite as before, on embedded Postgres. **Still to prove:** the benches at 2,000 (only when
`memory.current` is under 4 GB at the start; the bench stops past `--memory-limit`), and p99 on a quiet box.

**The commands** (from the worktree, `JAVA_HOME=$HOME/.asdf/installs/java/temurin-27.0.1+0`):

- Build: `flock /tmp/headless-bot-java-build.lock ./gradlew :server:fatJar :harness:installDist :load:fatJar`.
- Bench, one step at 1,000 with a 90 s window:
  `java -Xmx768m -jar load/build/libs/fastrsc-load.jar bench --kind fastrsc --jar server/build/libs/fastrsc-server.jar
  --data-root ~/projects/openrsc/fastrsc-data/data-roots/ecd3a7f13cdd2e84 --out ~/projects/openrsc/fastrsc-data/perf/<name>
  --steps 1000 --window 90 --server-heap 1536m --memory-limit 24000000000 --port <a free port> --server-jvm
  "-XX:+UnlockDiagnosticVMOptions -XX:+DebugNonSafepoints"`; its `report.md` holds the table, the phases and the top
  frames. The default port, 43299, is every bench's: a server that cannot bind it leaves the load generator logging
  into whichever server holds it.
- Line-level profile of a window (its first two fields in the bench's `window:` log line):
  `java scratch/perf2/tools/Lines.java <out>/server.jfr <from ms> <to ms> <frames deep> [all]`, under
  `~/projects/openrsc/fastrsc-data/`.
- Replay: `RREC_OPTS=-Xmx1536m harness/build/install/rrec/bin/rrec verify --target <fat jar> --jobs 1 --no-dump --out
  <dir> --log-dir <dir> <corpus>`, with the corpora under `~/projects/openrsc/fastrsc-corpus/`:
  `e3d94fbab-9988c65ba-shakeout/20261114-020829-194594` (210), `ce5a5ce4c-78edf7901-exit.zst` (226),
  `b62470c93-rev235` (131), `7ef722825-8c2855b8b-full.zst` (1,078).
- Between Gradle runs, `scratch/perf2/patch.sh <base jar> <out jar> <sources…>` compiles sources against a fat jar and
  replaces their classes in a copy, with the build's javac flags, for a bench; `scratch/perf2/tools/unit.sh` runs JUnit
  classes against such a jar. The jars: `scratch/perf2/jars/base.jar` (`48f8f98`), `item3.jar` (item 3).

**The bench outputs**: `~/projects/openrsc/fastrsc-data/perf/perf2-base-1000` and `perf2-item3-1000`; the
replays' results under `~/projects/openrsc/fastrsc-data/scratch/perf2/verify/item3/`.
