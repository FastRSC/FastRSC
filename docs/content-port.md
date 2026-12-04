# Content port: design

How the reference's plugin tree (473 files, 125k lines) becomes fastrsc content: the script runtime
it runs on, the API it calls, dispatch, the codemod that writes it, and the order of slices. It
refines design §5 ("Scripts", "Plugin dispatch") and §6.

Sources: upstream at `273e630b6` (`File.java:line`, in `server/src` or `server/plugins`); the
reference at `ce5a5ce4c`, whose plugins equal upstream's but for its determinism patches and the
test commands. Evidence, all generated:
- `content-api-inventory.md` and `.csv`: every API element the plugin tree uses outside itself
  (`tools/content-tools`, `Inventory`).
- `content-slices.md`: which plugin handlers each corpus file runs, from the reference's own plugin
  log of a replay of corpus `e3d94fbab-9988c65ba-shakeout` (`Slices`).
- The port as built: modules `content-api` and `content`, wired into the engine (§7).

## 1. Recommendations

| Question | Recommendation |
|---|---|
| Runtime | A continuation per plugin invocation, driven by an event that is a port of `PluginTickEvent`: same store, key, phase and countdown. A script waits only in `Script.pause`. |
| Content API | A facade with upstream's types, names and semantics under `fastrsc.content.api`, so the rewrite is a package rename plus one explicit argument. Not a reshaped API. |
| Waiting in the types | `Script script` is the first parameter of every trigger `on*` method and of every plugin method the call graph says can wait, reads the plugin context or draws; every call to such a method passes it. |
| Dispatch order | Upstream's per-boot order, reproduced exactly: seeded hashes drawn in jar order into a real `java.util.HashSet` per trigger. Checked against the reference at 202 boots. |
| Linger race | Pin "the event retires on the tick its plugin finishes", as the reference already does in lockstep. |
| Codemod | javaparser with its symbol solver and lexical-preserving printer, driven by a call graph of the whole reference tree. Its output is committed and edited since: each behaviour change a deviation listed in §5.6, edits that change no behaviour (a held result, a comment) as needed. Upstream's changes are translated in, the three-way merge of codemod outputs a tool where it helps (§5.3). |
| First slices | The corpus's commands (`::b` first) with the equip defaults; then bankers, doors and the bank chests; then crackers, presents and the pick-up and attack defaults; then item actions and skills (§6). |

## 2. The script runtime

### 2.1 Upstream, as it runs

1. **Dispatch.** A handler calls `PluginHandler.handlePlugin(trigger, owner, data, walkToAction)`
   (`PluginHandler.java:185-230`). For every plugin of the trigger, in `HashMultimap` order (`:44`), it
   calls `block<X>` by reflection on the game thread (`:208-209`). A block that throws counts as not
   blocking (`:214-216`).
2. **Every blocker is queued.** `invokePluginAction` (`:232-305`) makes a `PluginTask` and a
   `PluginTickEvent` named `<simple class name>.on<X>` (`:252`). The default handler runs only when
   nobody blocked (`:220-223`).
3. **The event store** de-duplicates on name and owner (`GameTickEventStore.java:50-69, 172-226`).
   While an event of that key is held, a second dispatch is dropped. A stopped event stays held until
   the cleanup (`GameEventHandler.cleanupEvents`).
   - If the player has cancelled a menu and asks again, the plugin still talking to an NPC is stopped
     and replaced (`PluginHandler.java:282-291`).
4. **Where it runs.** The event has delay 0 (`PluginTickEvent.java:20`), so it runs every tick:
   - in its owner's event pass: phase 4, the player's PID slot, after packets and walk-to
     (`Player.java:2413-2423`), in insertion order among the player's events;
   - in phase 1 (non-player events) when it has no player.

   A dispatch from the player's own packets, its walk-to, phase 1 or the NPC phase runs in the same
   tick. One from a later PID slot runs the next tick.
5. **Each run** counts the task down once and resumes it at zero or below (`GameTickEvent.java:42-53`,
   `PluginTask.java:68-81`). The game thread then sleeps in 1 ms steps until the plugin thread pauses
   or finishes (`PluginTickEvent.java:43-50`).
6. **Starting** the task starts its `ScriptContext` (`PluginTask.java:102-109`,
   `ScriptContext.java:397-409`):
   - the owner becomes busy and records the plugin;
   - the trigger's second argument becomes the interaction (NPC, scenery, inventory slot).

   **Ending** it (`PluginTask.java:111-124`, `ScriptContext.java:411-445`):
   - lets the NPC go;
   - clears busy once the owner has no other plugin;
   - stops a running batch.

### 2.2 fastrsc

- **Dispatch** makes a `Script` (the task, a continuation) and a `ScriptEvent` (the `PluginTickEvent`
  port), and adds the event to the engine's event store. Same key, same insertion order, same phases.
- **`ScriptEvent.run`** is `PluginTickEvent.run`:
  - the walk-to check before the first run (`PluginTickEvent.java:27-35`);
  - then `Script.tick`: the countdown, and `continuation.run()` when due.
- **The first run** starts the context, then runs the plugin body up to its first pause, on the game
  thread, in the owner's slot.
- **A pause** is `Continuation.yield`. A plugin that never pauses runs to the end inside the first
  `run()`, and its event stops in that same run.
- Measured cost: about 0.1 µs a resume (`spikes/ResumeCost.java`). A menu polled every tick by 2,000
  players costs about 0.2 ms a tick.

Built: `content-api/src/main/java/fastrsc/content/runtime/{Script,ScriptEvent}.java`. The engine's
`PluginEvent` runs a `ScriptEvent` as its task, `Script.tick` every tick until it is done.

### 2.3 Every wait, tick by tick

"T" is the tick of the call. A resume happens in the same phase and slot as the call. At 640 ms
`normalizeTicks` is the identity (`Functions.java:127-135`). Otherwise it is `ceil(640 / tick × n)`:
at Coleslaw's 430 ms, 3 becomes 5, 4 becomes 6, and 500 becomes 745. `delay` itself is never
normalized.

| Helper | Upstream | When the script runs again |
|---|---|---|
| `delay(n)`, `RuneScript.delay(n)` | `pause(n)` (`Functions.java:159-165`, `RuneScript.java:124-130`, `PluginTask.java:89-100`) | T + max(n, 1): `delay(0)` waits a tick, as `delay(1)` does |
| `delay()` | `delay(1)` | T + 1 |
| `RuneScript.pause(a, b)`, `modpause(a, b)` | a draw `random(a, b)` on the plugin's stream, then `pause` (`RuneScript.java:137-163`); `modpause` scales by 60 / players when more than 60 are online | T + max(draw, 1) |
| `npcsay(p, n, lines…)` | per line: stop if the NPC is removed; the NPC's chat bubble; then `delay(normalizeTicks(calcDelay(line)))` (`Functions.java:657-678`). `calcDelay` is 4 for 65 characters or more, else 3 (`:1148-1150`). The literal "null" sends nothing but still waits | T + 3 or 4 per line at 640 ms; T + 5 or 6 at 430 ms |
| `say(p, n, lines…)`, `say(p, line)` | the player's chat, then the same wait (`:256-269`, `:314-317`) | as `npcsay` |
| `qsay` | chat with no wait (`:278-290`) | T |
| `mes(lines…)` | quest-tab messages, no wait (`:196-206`, `RuneScript.java:213-231`) | T. Content writes its own `delay` after it |
| `multi(p, [n,] options…)` | the menu: a 252 close, then 245 (`Functions.java:347-348`, `Player.java:1340-1344`); then a poll once a tick (`Functions.java:327-373`) | see below |
| `Menu.showMenu` (old menus) | poll with `delay()` while within 19.5 s (`menu/Menu.java:67`) | per tick, up to `scaledGameMs(19500)` on the tick clock |
| bank PIN entry, `validatebankpin` and the rest | `while (…) delay()` polls on an attribute or a login-thread request (`Functions.java:739-1080`) | per tick |
| batch helpers (`startbatch`, `updatebatch`, `ifinterrupted`, `isbatchcomplete`) | no wait of their own (`:1082-1142`). The skill loops recurse with `delay` between attempts (`Woodcutting.java:84-170`) | per the loop's `delay`s |
| `Player.sendQuestComplete`, `completeQuest` | waits through the quest's `handleReward` | as the reward's waits |

**`multi`'s poll**, once a tick from T, in order:
1. If attacked (`checkUnderAttack`), release it and return -1.
2. With an NPC: if the NPC's multi timeout moved, someone else took it: reset and return -1.
3. If an answer is in, return it. With an NPC and `sendToClient`, the player says the option first,
   which waits as `say` does.
4. If five minutes have passed or the menu is gone, reset (a 252) and return -1. Five minutes means
   more than `normalizeTicks(500)` ticks: the first cancel is at T + 501 at 640 ms. With an NPC
   another player wants, 20 s: at T + 32 at 640 ms (reference `Functions.java:375-383`, on the tick
   clock).

The answer packet is handled in the player's packets, earlier in the same tick:
- `MenuReplyHandler` resets the menu (a 252) and records the option (`MenuReplyHandler.java:11-30`);
- the poll in that tick's event pass returns it.

This is the design's "same tick and phase as upstream's poll": the poll is kept, not replaced by a
wake-up, and the reply's 252 and the plugin's output leave in one tick
(`WornGearIT#rubs_a_worn_amulet[uranium].25`).

### 2.4 Interruption and cancel

Upstream never interrupts a waiting plugin except when its events are stopped.

| Event | Upstream | fastrsc |
|---|---|---|
| Logout | The removal stops every event the player owns (`PlayerSaveRequest.java:60-61`). Stopping a task ends its context and interrupts its thread, which throws out of `pause` (`PluginTask.java:83-124`). A logout is refused while busy without a menu open (`Player.java:818-829`), so it lands only between plugins or during a menu | `ScriptEvent.stop`: the context ends as upstream's does, and the continuation is dropped, never resumed |
| An exception in the plugin | logged; the plugin is over (`PluginHandler.java:256-275`, `PluginTask.java:53-64`) | caught in `Script`; the plugin ends |
| `end()` | throws `PluginInterruptedException` or `ScriptEndedException`, ending the plugin (`Functions.java:712-714`, `RuneScript.java:205-207`) | `Script.End`; the plugin ends |
| Walking | Refused while busy without a menu. With `BATCH_PROGRESSION` the plugins are marked interrupted, which only `ifinterrupted()` reads (`WalkRequest.java:24-29`, `Player.java:858-870`) | the same; the flag is in the script context |
| Any other packet with a menu open | Before its handler, the menu is cancelled with no 252, busy is cleared, and `canceledMenuHandler` is set (`PayloadProcessorManager.java:174-188`, `Player.java:2671-2677`). The poll then finds the menu gone: one 252, and -1 | the same, at the same point of packet handling (`Packets.handle`, `cancelMenuHandler`) |
| A walk with a menu open | as above, then `resetAll` (`WalkRequest.java:94`) | the same |
| Combat | `multi` returns -1 when attacked. Speech carries on through a fight | the same |
| The same action again | the event key is held: dropped. After a cancelled menu, the NPC-talking plugin is replaced (`PluginHandler.java:282-291`) | the same, in dispatch |

"Never resume" equals upstream's interrupt only where no plugin catches the interrupt and then acts.
The inventory checks every `try` around a wait:
- **One catch:** `LostCity.java:103` catches `Exception` around a `delay`. On an interrupt it logs and
  falls out of the switch, which ends the method. Nothing observable follows.
- **No `finally`** around any wait.

Off the plugin task there is no task, so upstream's helpers behave differently:
- `delay` returns at once (`Functions.java:159-165`);
- a context read throws a `NullPointerException`.

Ported content keeps this through `Detached`:

| Where | Count | Upstream behaviour kept |
|---|---|---|
| `block*` methods | 3 (inventory, "`block*` methods that wait") | `TempleOfIkov.blockTakeObj`'s `ifnearvisnpc` throws (`Functions.java:629-631`), so the Staff of Armadyl's guardian check never blocks. `MagePlayer` and `RangePlayer` block through `AttackPlayer.attackPrevented`, whose `delay(2)` does nothing there (`AttackPlayer.java:13-26`, PK mode only) |
| anonymous classes (events, listeners) | 8 | MageArena's Kolodion event sends its messages and damage in one tick despite its `delay(2)`. `LegendsQuestBullRoarer`'s event `npcsay`s with no wait |

### 2.5 The linger race

Upstream's game thread leaves the wait loop as soon as the plugin thread stops running
(`PluginTickEvent.java:43-50`). The plugin thread drops that flag inside `call()`, before its
`Future` reads done. If the game thread looks in between, `isComplete()` is still false (`:55-58`):
- the event stays for one more tick;
- in that tick it turns away the player's next action of the same key.

The reference pins the other outcome in lockstep: it waits for the `Future` (reference
`PluginTickEvent.java:55-62`), so a finished plugin's event always stops on its own tick.

fastrsc gets that outcome by construction: the continuation finishes inside the event's run.

**Pin it permanently.** It is the outcome live shows almost always: the game thread re-checks after
1 ms, and the plugin thread needs microseconds. It also needs no emulation. This closes design §10's
open point. No live measurement of the linger's frequency was made.

### 2.6 What changes under a plugin before its first run and in its waits

A plugin's check holds only until it yields, and its trigger's items only until it first runs.

- **Before the first run.** A plugin first runs in its owner's event pass, after the tick's later packets and the
  plugins queued before it (`Player.java:2413-2423`), and the owner is busy only from that run
  (`ScriptContext.java:397-409`). A spell on the item sent behind the trigger takes it at once
  (`SpellHandler.java:760-814`); a drop sent before it queues its own plugin, which runs first
  (`ItemDropHandler.java:105-110`). fastrsc starts no plugin whose trigger's items are gone by the time the first
  plugin of the dispatch first runs (U178, `ScriptEvent`): a later plugin of the same trigger runs after an earlier
  one used the items, as upstream's does, and the default handler, which makes no item, runs whatever they have
  become. An option asked for several names an item made at that amount, as upstream's does
  (`ItemActionHandler.java:61`), which no container holds and which is not tested.
- **In a wait.** Busy keeps the owner's own packets out (`ItemDropHandler.java:24-27`), but not:
  - a plugin of the same tick, dispatched before busy was set, which runs beside this one;
  - a menu cancelled by another packet, which clears busy (`PayloadProcessorManager.java:174-188`,
    `Player.java:2671-2677`);
  - death, which drops the pack (`Player.java:2279-2280`) and ends no plugin;
  - another player's leaving: a logout waits for no one else's plugin, and an add to a player who has left is
    refused (`Inventory.java:112-114`).

  A logout of the owner itself is refused while busy without a menu open (`Player.java:818-829`).
- **What the plugins do about it.** A removal after a wait reads its answer, or the payment is checked again after the
  last wait, before anything is given (U179); a payment of several items is taken whole or not at all; a gift checks
  that its receiver is still in the world (U180). A payment that buys no item, a quest stage, a passage, a spell, is
  the same, each site's own edit (`docs/upstream-bugs.md` U182).

## 3. The content API

### 3.1 What the plugins use (inventory)

**Surface.** 3,944 core elements from 218 types, 91,428 uses:

| Kind | Elements | Uses |
|---|---|---|
| Callables (methods and constructors) | 1,054 | 74,416 |
| Fields | 207 | |
| Constants | 2,621 | |

**Concentration.** 10 callables carry half of all calls, 90 carry 90%, 524 carry 99%.
- 337 callables are called once.
- 544 are called from one file only.
- 7,495 calls are chains on core types (`player.getCarriedItems().getInventory().add`), in 325
  distinct shapes; 128 of those shapes occur once.

**Waiting and context.**
- 25 callables can wait: 15,821 calls, nearly all `npcsay`, `say`, `delay` and `multi`.
- 59 more read the plugin context: 20,664 calls (`mes`, `config()`, `ifnearvisnpc`, the batch
  helpers, `thinkbubble`).
- A few model methods wait too: `Player.sendQuestComplete` through `handleReward`,
  `Bank.quickFeature`, `Menu.showMenu`.

**The plugin side.**
- 1,306 of 3,643 plugin callables can wait, in 430 files.
- 448 files need the script handle somewhere.
- 120 waiting methods call themselves: the batch recursion.

### 3.2 Facade or a reshaped API

**A. Facade (recommended).** `fastrsc.content.api` mirrors upstream's packages, types and member
names for the used subset. Each body is upstream's, ported once with citations, over the engine's
model. The codemod renames packages and threads the script handle, nothing else.
- **Mechanical.** Eating's rewrite is its imports plus 24 lines that gained one argument.
  DragonstoneAmulet's is its imports plus 31 lines.
- **Reviewable.** Every line of plugin code is upstream's line: a reviewer checks the rename and the
  argument, never the logic.
- **Quirks survive where they live.** Plugin quirks stay because the plugin code is untouched. Eating's
  "You eat part of the  cake", with its double space, matched the corpus's bytes. Helper and
  model quirks are kept once, in the facade body that ports them:
  - `countId(id)` counts un-noted items only;
  - `remove` walks back from the item's database id;
  - `mes` does not wait.
- **The inventory is the facade's checklist.** Each row of the CSV is an element to implement.
  Unported paths throw "not built", as the engine already does, so a replay that reaches one fails
  loudly.

**B. Reshaped API.** A codemod with a rule per call shape onto new, cleaner calls.
- At least 325 chain shapes plus the single calls, 128 of the shapes used once.
- Every rule is a semantic claim (this chain equals that call, quirks included), and a reviewer has to
  prove each one.
- An error shows only where a recording covers the path. The corpus dispatches 94 plugin classes;
  the other 379 of the 473 files are reached by no recording, or only as helpers of those 94
  (`content-slices.md`).

**Tradeoffs of A.**
- The facade is large (218 types) and keeps upstream's object shape in content: an `Item` per
  slot, `Point` objects, getter chains. The engine's model has to offer views of that shape. Most of
  it is cheap: one `Player` per player, items per slot.
- Content stays as awkward as upstream's, until design §5's later primitives replace patterns one at
  a time, each proven byte-identical.
- Statics that upstream sets per JVM stay per JVM (§3.4).

**The boundary.** `Functions` and `RuneScript` are facade code, ported by hand from
their upstream bodies. They hold the most quirks and are plugin-facing, so an option is to codemod
them too, as content-support:
- `PluginTask.getContextPluginTask()` becomes `script`;
- `pause` becomes `script.pause`.

The boundary then moves down to what they call (`ActionSender`, `ScriptContext`, the model). Measure
that with the same inventory tool, pointed at those files, before deciding.

### 3.3 The script handle

- **Trigger interfaces** take it first in `on*` (`content-api/src/generated/java/fastrsc/content/api/plugins/triggers/`).
  `block*` keeps upstream's signature, since a block runs with no task.
- **Helpers that wait or read the context** take it first: `npcsay(script, player, n, …)`,
  `mes(script, …)`, `config(script)`.
- **Draws.** Every draw made outside a scope of its own takes the handle's stream: purpose
  `plugin:<class after the plugin root>`, owned by its player, else by the first NPC among the
  trigger's arguments (purpose `…@npc`), else the world (rng-streams §3, §4). The runtime builds the
  player owner only.
  - `DataConversions.random(script, a, b)`; 28 API callables draw (247 calls).
  - `DataConversions.getRandom(script)`, the generator itself, is a `java.util.Random` over the script's
    stream (`StreamRandom`): its `next(bits)` is the stream's, so `nextInt(n)`, `nextBoolean` and
    `nextDouble` keep `Random`'s algorithms and draw counts. The codemod names it in `SCRIPTED_CORE`, since
    the call graph marks only its callers as drawing.
  - A draw with no script (in an event a plugin made, rewritten to `Detached`) is refused as "not built"
    (`Detached.offTaskDraw`), never a `NullPointerException`.
  - Core helpers with scopes of their own (`SkillCapes`, `EnchantedCrowns`) keep them, and the call
    graph stops at them.
  - A block that draws would need the stream too. The inventory lists none.
- **Events made inside a plugin** keep drawing from its context (rng-streams §4): `SingleEvent`,
  `DelayedEvent` and anonymous `GameTickEvent`s, 84 anonymous subclasses in all. Their facade
  constructors take the script's stream. This rule is not in the codemod yet.

### 3.4 Upstream statics

- **Skill ids** are looked up by name in one table per JVM (`Skill.java:59-65`); upstream refuses a
  second table (`:85-91`). The facade keeps one table per JVM and refuses a different second one. One
  JVM per realm (design §8) keeps that sound.
- **Plugin-held mutable statics** become per world (order audit §3.F):
  - `Quest.nameMap` (F1);
  - `HerosQuest.gripReturnEvent` (F2);
  - `SheepHerder` and `LegendsQuestHolyWater`'s maps (F3, F4);
  - `Tourist_Trap_Mechanism`'s rates (F5).

  Those are the reference's own patches. `Development.abortFlag` (F6) is a hand edit (§5.6,
  `D-plugin-statics-per-world`): the field is the plugin instance's, and each world's registry makes its own. The
  codemod should report static non-final fields in content; that is not built.
- **Core statics a boot fills and content reads** become calls under the field's name, answered from the running
  script's world (`Codemod.WORLD_STATICS`): `CaptchaGenerator`'s sleep word lists and their flags
  (`CaptchaGenerator.java:29-34`), which `Moderator`'s sleep word commands read. One JVM holds several worlds, of
  realms whose data roots may hold other words.

## 4. Trigger registry and dispatch

- **Typed interfaces and dispatchers.** 34 trigger interfaces (`plugins/triggers/*`), each with a
  typed dispatcher method. No reflection after boot.
- **The order.** Upstream's order is the iteration order of each trigger's `HashSet` in a Guava
  `HashMultimap` (`PluginHandler.java:44`). The reference gives each instance a hash
  `1 + nextInt(Integer.MAX_VALUE)` from (plugin-order, world), in load order, skipping the first
  default handler (reference `PluginHandler.java:76-133`).
  - fastrsc draws the same values in the same order, from the data root's `plugins.jar` entry order.
  - It puts entries hashed by them into a `java.util.HashSet<>(3)` per trigger: Guava 30.1.1's
    per-key set is a plain `HashSet` of capacity `Maps.capacity(2) = 3`.
  - Iteration is then exact, collisions, resizes and treeified bins included. It is taken once into
    an array per trigger (`content-api` `runtime/Registry.java`; the census and draw are the engine's
    `PluginCensus` and `GameServer`).
  - `PluginOrderTest` checks the `CommandTrigger` order against the reference's own at all 202 corpus
    boots: every rank class blocks an admin's `::testreset`, so the log gives the full order.
- **Consequence.** The 13 overlap families of the order audit (§4) need no comparator allowance:
  fastrsc runs them in the reference's order, Dragon Slayer's map pieces included.
- **Live** has no recording to match. fastrsc uses its own class list in a fixed order and draws under
  a secret key, which gives the same distribution.
- **Dispatch rules, as upstream's:**
  - a block runs on the game thread under the plugin's stream;
  - a throwing block is not blocking;
  - every blocker is queued;
  - the default handler runs only when none blocked;
  - the cancelled-menu replacement applies.
- **De-duplication** is on the simple class name, so `Bartender` (Port Sarim, Varrock) and `Guide`
  (tutorial, retro) share keys (inventory §Triggers). Kept.
- **Empty default methods.** Upstream still makes a task for one (`Default.onSpellNpc`, 104 runs in
  the corpus), and starting and ending it has effects (`ScriptContext.java:397-445`):
  - the player is busy, then not;
  - an NPC argument becomes the interaction and is set busy (`:215-234`), and ending sets it not busy
    (`:342-363`). An NPC another player is talking to is left not busy.

  The engine must dispatch these as upstream does, or prove case by case that nothing shows.
- **AbstractShop.** It is core code that acts as a plugin. Its `onOpNpc` body is in `server/src`
  (`AbstractShop.java:20-41`), but it runs as `GeneralStore.onOpNpc` and the rest. The codemod ports
  it with the plugins, as content-support.

## 5. The codemod

### 5.1 Tool

javaparser 3.27.1, with its symbol solver over `server/src`, `server/plugins` and `server/lib`, and
its lexical-preserving printer.
- 133,741 calls resolve; 98 in the core and 18 in the plugin tree do not.
- Untouched lines print as they were.
- OpenRewrite would need a compiled classpath model and recipe infrastructure for what is, here, one
  analysis and three rewrites. Its type attribution is no better than the 0.02% left unresolved.

### 5.2 Pipeline

`./gradlew :content-tools:codemod -Pcontent.reference=<checkout> -Pcodemod.files=<a,b,…>`:

1. **Parse** the reference's core, plugins and libraries (about 60 s).
2. **Call graph** over core and plugins together (`CallGraph`): calls resolved, an override linked
   from every method it overrides. Three flags are carried up the callers:
   - *waits*: reaches `PluginTask.pause`;
   - *context*: reaches `getContextPluginTask`;
   - *draws*: reaches a draw with no stream scope on the way.
3. **Per file:**
   - rename packages, imports and fully qualified names (`com.openrsc.server.plugins.{authentic,custom,retro,shared}`
     to `fastrsc.content.plugins`, the rest of `com.openrsc.server` to `fastrsc.content.api`);
   - add `Script script` to trigger `on*` methods and flagged plugin methods;
   - pass `script` to every flagged callee;
   - off the task, rewrite to `Detached.*`.
4. **Write** under the content module's source root, with a report per file.

The output is a function of the reference tree alone, never of the slice, so files ported in
different slices agree on every signature. `src:` paths take core data files over unchanged; `ItemId`,
`MessageType` and the trigger interfaces come that way.

### 5.3 Re-running when upstream moves

Codemod output was committed, and the plugins are fastrsc's code since. The user's rule (2026-11-21): they
may be edited freely, so long as their structure stays upstream's. Cleanups (design §6: "then cleaned up by
hand") are commits of their own, each proven byte-identical by the harness. An edit that changes no
behaviour needs no marker, chiefly a `var _ =` holding an item's result that cannot fail or whose failure
makes or loses nothing (`engine-skeleton.md`, Checked results). Every behaviour change is a deviation of
design §2, marked in its comment and listed in §5.6.

When upstream moves, its plugin changes are translated into the edited files (`upstream-tracking.md` §3.4):
1. Rebase the reference.
2. Translate each changed hunk as the codemod would write it. Where it helps, for a new file or one upstream
   rewrote, run the codemod at the old and the new pin, and take the new file or merge three ways, the
   current file as ours (`git merge-file`).
3. Read again each row of §5.6 whose upstream lines changed, and drop it with its edit if upstream fixed the
   bug itself.

**Clock reads.** The reference's plugins read one clock, `getWorld().now()` or `getServer().now()`.
fastrsc has two (design §2, `GameClock`), and the content API has no `now()`: each of content's reads
names its clock, a cleanup like any other, with no marker and no §5.6 row, since it is no deviation
(the replays prove it byte-identical, the two clocks differing under lockstep). The rule:
- `gameTime()` for time elapsed within one world, where the time of day does not matter: a wait, a
  cooldown, a combat or movement timer held in memory for the session;
- `wallTime()` for what time it is (a date, a calendar window), and for every time that outlives the
  session: a stamp or an end stored in the cache or the database, compared after a later login, possibly
  on another world.

A base bump that brings a new clock read fails to compile on `now()`, in the new output (theirs) or a
merged hunk: that is the prompt to classify the read by the rule. A read the rule cannot place, one
whose value crosses from one clock to the other, is a question for the lead, not a guess.

### 5.4 What it does not do, and reports

- A named class's override of a core method that would need the script, unless the method is in
  `Codemod.SCRIPTED_CORE`: `QuestInterface.handleReward` and `MiniGameInterface.handleReward`, which
  `sendQuestComplete` waits through, take it with every override, and `DataConversions.getRandom()` takes it
  at every call. Any other is reported.
- A constructor that would need the script; a name `script` already in scope.
- Direct `PluginTask`, `Thread` or `synchronized` use.
- Unresolved calls that look like helpers.
- Events made in a plugin carrying its stream (§3.3); static mutable fields (§3.4). Neither is built
  yet.

### 5.5 Gating a slice

A slice is a set of plugin classes. It is done when:
1. **Coverage.** Every corpus file that runs any of its classes (`content-slices.md`, per file) is
   listed.
2. **Replay.** Those files replay CLEAN under `rrec verify` against fastrsc, or diverge only at a
   named engine gap.
3. **Lines.** The slice's upstream lines that the corpus covers are measured on the reference
   (JaCoCo during a reference replay; not built). Uncovered branches are listed as unverified, and
   new recordings are asked for where they matter.

A slice's own files must not call into an unported class. The codemod's cross-file calls say which
classes come along: `Sleeping` calls `Death.bedTeleport` (`Sleeping.java:18`), a custom minigame's.

### 5.6 Hand edits on the codemod's output

The deviations of design §2 that are edits to the plugins, one row per site: the file under
`content/src/main/java/fastrsc/content/plugins`, upstream's lines at `273e630b6`, the bug's number in
`docs/upstream-bugs.md`, what fastrsc does where upstream throws or errs, and the commit. Each site's
comment carries the marker "a deliberate deviation (design §2, Unn)" with its number; `HandEditsTest`
(the content module's tests) counts the markers by file and number and checks them against this
table both ways, so an edit missing from it fails, and so does a stale row. A deviation that is no upstream bug carries its
`docs/deviations.tsv` row's `D-` name in the number's place. 577 sites.

| File | Upstream | U | What fastrsc does instead | Commit |
|---|---|---|---|---|
| `authentic/commands/Admins.java` | `Admins.java:251` | U80 | `::unhash` with no argument or no number ends | `6a40858` |
| `authentic/commands/Admins.java` | `Admins.java:984` | U80 | `::item`'s amount that is no number ends | `6a40858` |
| `authentic/commands/Admins.java` | `Admins.java:1149` | D-stored-writes-held | `::wipebank` of a character online on another world: "Could not find player; invalid name." and nothing removed | `account-paths` |
| `authentic/commands/Admins.java` | `Admins.java:1170` | D-stored-writes-held | `::wipebank` whose removals the store refused, a world having taken the character since: "Could not find player; invalid name." before the check, and no line of success | `reviewfix-content` |
| `authentic/commands/Admins.java` | `Admins.java:1556` | D-stored-writes-held | `::rbitem` of a character online on another world: "Could not find player; invalid name." and nothing removed | `account-paths` |
| `authentic/commands/Admins.java` | `Admins.java:1598` | D-stored-writes-held | `::rbitem` whose removals the store refused, a world having taken the character since: "Could not find player; invalid name." before the check, and no line of success | `reviewfix-content` |
| `authentic/commands/Admins.java` | `Admins.java:1726` | D-stored-writes-held | `::ritem` of a character online on another world: "Could not find player; invalid name." and nothing removed | `account-paths` |
| `authentic/commands/Admins.java` | `Admins.java:1766` | D-stored-writes-held | `::ritem` whose removals the store refused, a world having taken the character since: "Could not find player; invalid name." before the check, and no line of success | `reviewfix-content` |
| `authentic/commands/Admins.java` | `Admins.java:1835` | D-stored-writes-held | `::wipeinventory` of a character online on another world: "Could not find player; invalid name." and nothing removed | `account-paths` |
| `authentic/commands/Admins.java` | `Admins.java:1860` | D-stored-writes-held | `::wipeinventory` whose removals the store refused, a world having taken the character since: "Could not find player; invalid name." before the check, and no line of success | `reviewfix-content` |
| `authentic/commands/Admins.java` | `Admins.java:2529-2554` | U79 | `::shootme` reads its damage and type from its second and third arguments, and needs no NPC 11 near | `11f5586` |
| `authentic/commands/Admins.java` | `Admins.java:2581-2582` | U79 | `::npcrangeevent` tests its shooter before it reads it | `11f5586` |
| `authentic/commands/Admins.java` | `Admins.java:2612-2613` | U80 | `::npcfightevent` tests its first NPC before it reads it | `2d1b299` |
| `authentic/commands/Admins.java` | `Admins.java:2658` | U80 | `::getnpcstats` of an id that is no number ends | `6a40858` |
| `authentic/commands/Admins.java` | `Admins.java:2685` | U80 | `::strpotnpc` of an id that is no number ends | `6a40858` |
| `authentic/commands/Admins.java` | `Admins.java:2712` | U80 | `::combatstylenpc` of an id that is no number ends | `6a40858` |
| `authentic/commands/Admins.java` | `Admins.java:2743-2747` | U80 | `::setnpcstats` with an argument that is no number ends | `6a40858` |
| `authentic/commands/Admins.java` | `Admins.java:3485-3486` | D-account-target-elsewhere | `::copypassword` refuses a player online on another world as one online here | `account-paths` |
| `authentic/commands/Admins.java` | `Admins.java:3512-3513` | D-staff-rank-checks | `::copypassword` onto an account of the issuer's stored rank or above: "You can not modify the password of a staff member of equal or greater rank." and nothing copied | `staff-command-rank-fixes` |
| `authentic/commands/Admins.java` | `Admins.java:3165-3289` | D-uncapped-experience | `::setxp` on a world with `uncapped_experience`: the count typed is set whole, as a long, no limit held to (`:3270-3272`) and no int to wrap in (`:3165`, `:3171`, `:3208`, `:3222`); its lines name that count | `uncapped-xp` |
| `authentic/commands/Admins.java` | `Admins.java:3276-3278` | U200 | `::setxp` of prayer: the prayer drain's count is kept, not started again at the level | `sundae-player` |
| `authentic/commands/Admins.java` | `Admins.java:3292-3294` | U200 | `::setxp` of every stat: the prayer drain's count is kept, not started again at the level | `sundae-player` |
| `authentic/commands/Admins.java` | `Admins.java:3436-3438` | U200 | `::setstat` of prayer: the prayer drain's count is kept, not started again at the level | `sundae-player` |
| `authentic/commands/Admins.java` | `Admins.java:3452-3454` | U200 | `::setstat` of every stat: the prayer drain's count is kept, not started again at the level | `sundae-player` |
| `authentic/commands/Development.java` | `Development.java:44` | D-plugin-statics-per-world | `abortFlag` is the plugin instance's, one per world, as upstream's static is one per server's class loader | `reviewfix-content` |
| `authentic/commands/Development.java` | `Development.java:624` | U80 | `::cycleclothing` with its delay missing or no number ends | `6a40858` |
| `authentic/commands/Development.java` | `Development.java:765` | U80 | `::debugregion` tests four arguments before it reads the fourth | `2d1b299` |
| `authentic/commands/Development.java` | `Development.java:805`, `:808` | U80 | `::fishingrate` with a level or trials that is no number ends | `6a40858` |
| `authentic/commands/Development.java` | `Development.java:834` | U80 | `::fishingrate` of an unknown spot ends | `2d1b299` |
| `authentic/commands/Development.java` | `Development.java:875`, `:878` | U80 | `::protodarts` with a level or trials that is no number ends | `6a40858` |
| `authentic/commands/Development.java` | `Development.java:900`, `:904` | U80 | `::lograte` with a level or trials that is no number ends | `6a40858` |
| `authentic/commands/Development.java` | `Development.java:961` | U80 | `::points` that is no number ends | `6a40858` |
| `authentic/commands/Development.java` | `Development.java:998-1005` | U80 | `::droptest` with an argument that is no number ends, on its own thread | `6a40858` |
| `authentic/commands/Event.java` | `Event.java:437-450` | D-stored-writes-held | `::teleport` of a character online on another world: "Invalid name or player is not online"; the stored tile written only while no world holds the character, the line at the refusal otherwise (`StoredWrites.move`) | `account-paths` |
| `authentic/commands/Event.java` | `Event.java:436-454` | D-staff-rank-checks | `::teleport` of an offline account of the issuer's stored rank or above: "You can not teleport a staff member of equal or greater rank." and its tile kept, the online path's test (`:456-459`) | `staff-command-rank-fixes` |
| `authentic/commands/Event.java` | `Event.java:654` | U119 | `::weird` of a Lain possessing no player ends after the reset | `13f8065` |
| `authentic/commands/Event.java` | `Event.java:986-1058` | D-account-target-elsewhere | `::setgroup` of a player online on another world: its group and name the account's, the change in the store with the rank test on the stored group, the lines at the commit and the target's on its world (`changeGroupIdElsewhere`) | `account-paths` |
| `authentic/commands/Event.java` | `Event.java:993-997` | D-account-target-elsewhere | `::setgroup` of a player online on another world takes the online path instead of "Invalid name or player is not online" | `account-paths` |
| `authentic/commands/Event.java` | `Event.java:124-126` | D-staff-rules-in-game | `::setgroup` with a group given also runs for the groups the staff rules give `manage_ranks`, which the plugin's test holds by default | `staff-sanctions` |
| `authentic/commands/Event.java` | `Event.java:1004-1007` | D-staff-rules-in-game | `::setgroup`'s change of a group asks the staff rules' `manage_ranks` in place of `isAdmin`, the same groups by default | `staff-sanctions` |
| `authentic/commands/Event.java` | `Event.java:986-1058` | D-staff-rules-in-game | `::setgroup`'s change of a group of a player online on another world asks `manage_ranks` as the online path does (`changeGroupIdElsewhere`) | `staff-sanctions` |
| `authentic/commands/Event.java` | `Event.java:1327-1350` | U99 | a group teleport walks a copy of the region's players, so each is moved and told once | `9db7734` |
| `authentic/commands/Moderator.java` | `Moderator.java:561-564` | D-admin-only-names | `::rename` and its aliases by staff below Admin to a name only an Admin gives (`AdminOnlyNames`, "shar") are refused, the staff member told `The name "Shar" can only be given by an admin.`, and nothing renamed | `reserve-name-shar` |
| `authentic/commands/Moderator.java` | `Moderator.java:601-603` | D-account-target-elsewhere | `::rename` of a player online on another world takes the online path: parked with that world until its logout | `account-paths` |
| `authentic/commands/Moderator.java` | `Moderator.java:603-618` | D-account-target-elsewhere | `::rename`'s online path for a player on another world: the rename parked there, the lines once it is, the offline lines when it was made at once (`renamePlayerElsewhere`) | `account-paths` |
| `authentic/commands/Moderator.java` | `Moderator.java:1032-1068` | D-account-target-elsewhere | `::kick` of a player online on another world: a kick of its session where held, the line once made, the not-online line when no world held it (`kickPlayerElsewhere`) | `account-paths` |
| `authentic/commands/Moderator.java` | `Moderator.java:1037-1041` | D-account-target-elsewhere | `::kick` of a player online on another world takes the online path instead of "Invalid name or player is not online" | `account-paths` |
| `authentic/commands/Moderator.java` | `Moderator.java:1248` | D-account-target-elsewhere | `::ban` and `::unban` of a player online on another world: the ban made in the store, the rank tested on the stored group, the reply once made | `account-paths` |
| `authentic/commands/Moderator.java` | `Moderator.java:1268-1271` | D-user-flags | `::checkcache` of `mute_expires`, `global_mute`, `shadow_mute` or `map_hidden` answers that the player does not have the key set: they are the user's columns, no cache keys | `schema-cache` |
| `authentic/commands/Moderator.java` | `Moderator.java:49-51` | D-staff-rules-in-game | `::ban` and `::unban` run for the groups the staff rules give `ban`, `::kick` `kick`, and the six word commands `manage_filter`, upstream's test by default; the plugin's other commands keep its test | `staff-sanctions` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:293-371` | D-account-target-elsewhere | the mutes' online path for a player on another world: the keys and the shadow mute in the store, the rank tested on the stored group, the target told there, the lines once made (`muteElsewhere`) | `account-paths` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:299-300` | D-account-target-elsewhere | a mute of a player online on another world takes the online path instead of the offline one | `account-paths` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:344` | D-user-state | a mute or its lift on this world, the target online here or offline: the user's other characters online told the online path's line unless shadow | `staff-sanctions` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:317-343` | D-user-state | a mute or its lift of a player online on another world: the user's other characters online told its lines once it is made (`muteElsewhere`) | `staff-sanctions` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:413-415` | U165 | `::mute` and `::gmute` of a target not online here test its stored group's rank before the lookup | `22fc5a5` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:573-578` | D-account-target-elsewhere | `::muteall`'s linked account online on another world is set apart from the offline ones | `account-paths` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:589-590` | D-account-target-elsewhere | `::muteall`'s linked accounts online on another world, each skipped on its stored mute or muted by the online path there (`muteElsewhere`) | `account-paths` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:560` | D-staff-rank-checks | `::muteall` and `::unmuteall` skip a linked account of the issuer's rank, the issuer's own included, as one above it, counted among the staff skipped | `staff-command-rank-fixes` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:511-513` | D-sanction-reach | `::mute`, `::unmute`, `::gmute` and `::ungmute` below Moderator, forced or not, refuse to lift or shorten a mute they could not give, with "<name> has a longer mute in force."; so do `::muteall` and `::unmuteall` of the player named, a webclient-only one too; a target not online here read in the store off the game thread, the mute made once it is read, and a store that fails refused with "The database is out of reach: nothing was changed." | `staff-sanctions` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:567-570` | D-sanction-reach | `::muteall` and `::unmuteall` below Moderator skip a linked account whose mute they could not give, counted among the skipped, read as the named one's is | `staff-sanctions` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:513` | D-sanction-reach | once the reach is read, the target is the one the world holds then, online here or not, so a mute lands where the player is | `staff-sanctions` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:40-42` | D-staff-rules-in-game | `::mute`, `::unmute`, `::gmute`, `::ungmute`, `::muteall` and `::unmuteall` run for the groups the staff rules give `mute`, upstream's test by default; the plugin's other commands keep its test | `staff-sanctions` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:840` | U80 | `::setrobes` with no argument returns after its usage line | `2d1b299` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:954` | U80 | `::becomenpc` with no argument returns after its usage line | `2d1b299` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:1202` | U78 | `::becomenpc` reads the NPC's definition and makes no NPC | `11f5586` |
| `authentic/commands/RegularPlayer.java` | `RegularPlayer.java:83` | U17 | `::leaveparty` with no party returns | `6144276` |
| `authentic/commands/RegularPlayer.java` | `RegularPlayer.java:467` | U80 | `::language` reads its name as `args[0]` | `2d1b299` |
| `authentic/commands/RegularPlayer.java` | `RegularPlayer.java:537` | U17 | `::claninvite` with no clan returns | `6144276` |
| `authentic/commands/RegularPlayer.java` | `RegularPlayer.java:565` | U16 | `::clankick` tests the kick setting, index 0, as the clan interface does | `6144276` |
| `authentic/commands/RegularPlayer.java` | `RegularPlayer.java:669` | U17 | `::g` with no text returns | `6144276` |
| `authentic/commands/RegularPlayer.java` | `RegularPlayer.java:768` | U17 | `::joinclan` with no name returns | `6144276` |
| `authentic/commands/RegularPlayer.java` | `RegularPlayer.java:779` | U17 | `::shareloot` with no party returns | `6144276` |
| `authentic/commands/RegularPlayer.java` | `RegularPlayer.java:796` | U17 | `::shareexp` with no party returns | `6144276` |
| `authentic/commands/RegularPlayer.java` | `RegularPlayer.java:183-185` | D-map-opt-out | `::mapoptout` and `::mapoptin`, after upstream's last command: the account's `map_hidden` set and cleared, with a line | `world-feed` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:511-514` | U165 | `::ipban` by the name of a target not online here tests its stored group's rank before the IP is read | `22fc5a5` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:396` | D-staff-rank-checks | `::banall` and `::unbanall` skip a linked account of the issuer's rank, the issuer's own included, as one above it, counted among the staff skipped | `staff-command-rank-fixes` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:614-617` | U165 | `::ipmute` by the name of a target not online here tests its stored group's rank before the IP is read | `22fc5a5` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:666-668` | U109 | `::ipmute <ip> 0` lifts the mutes of that IP's players alone | `98dbc74` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:666-668` | D-ipv6-sanction-prefix | `::ipmute <ip> 0` lifts the mutes of every player online whose address the mute held, an IPv6 one's whole /56, in any form the IP is typed | `real-ips` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:560` | D-sanction-reach | `::ipban` below Admin refuses to shorten a host's ban they could not give, with "IP <host> has a longer ban in force.", the store read off the game thread as `::mute`'s is | `staff-sanctions` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:662` | D-sanction-reach | `::ipmute` below Admin refuses to shorten a host's mute they could not give, with "IP <host> has a longer mute in force.", the store read off the game thread as `::mute`'s is | `staff-sanctions` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:62-65` | D-sanction-reach | `::unbanall` and `::banall` take their turns in the world's sanction queue, after every sanction command issued before them | `staff-sanctions` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:37-39` | D-staff-rules-in-game | `::banall` and `::unbanall` run for the groups the staff rules give `ban_related`; `::ipban`, `::ipmute`, `::viewipbans`, `::viewipmutes`, `::syncipbans` and `::syncipmutes` `ip_sanctions`, upstream's test by default; the plugin's other commands keep its test | `staff-sanctions` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:115-120` | D-user-flags | `::setcache` of `mute_expires`, `global_mute` or `shadow_mute` is refused for every group with "Can not change that cache value. Use ::mute instead.", of `map_hidden` with "... Use ::mapoptout instead.", as for `invulnerable` | `schema-cache` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:161-163` | D-user-flags | `::deletecache` of one of the user's flags, as `::setcache`'s | `schema-cache` |
| `authentic/commands/Moderator.java` | `Moderator.java:836-838` | D-staff-ips | `::info` leaves out the IP and Last IP lines for a staff member below the staff rules' IP rank | `staff-command-switches` |
| `authentic/commands/PlayerModerator.java` | `PlayerModerator.java:196` | D-staff-ips | `::check` shows the login IP to the staff rules' IP rank, an administrator by default | `staff-command-switches` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:486-494` | D-staff-ips | `::viewipbans` leaves each line's IP out below the IP rank | `staff-command-switches` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:590-592` | D-staff-ips | `::ipban` by a player's name leaves the IP out of its answer below the IP rank | `staff-command-switches` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:670-675` | D-staff-ips | `::ipmute` by a player's name leaves the IP out of its answer below the IP rank | `staff-command-switches` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:682-694` | D-staff-ips | `::viewipmutes` leaves each line's IP out below the IP rank | `staff-command-switches` |
| `authentic/commands/SuperModerator.java` | `SuperModerator.java:720` | D-staff-ips | `::ipcount` leaves the IP out of its line below the IP rank | `staff-command-switches` |
| `authentic/defaults/DoorAction.java` | `DoorAction.java:289-297` | U182 | coins gone by the end of Shantay's talk at the jail door leave the player jailed | `contentfix` |
| `authentic/defaults/DoorAction.java` | `DoorAction.java:336-344` | U182 | coins gone by the end of Shantay's second offer at the jail door leave the player jailed | `contentfix` |
| `authentic/itemactions/InvAction.java` | `InvAction.java:579-586` | U179 | pigeons gone by the end of the wait give no cage and no Biohazard stage | `hygiene2` |
| `authentic/itemactions/InvAction.java` | `InvAction.java:464-466` | U182 | a magic scroll gone by the end of the reading teaches no Ardougne teleport | `contentfix` |
| `authentic/itemactions/InvAction.java` | `InvAction.java:484-486` | U182 | a spell scroll gone by the end of the reading teaches no Watchtower teleport | `contentfix` |
| `authentic/minigames/barcrawl/AlfredGrimhandBarCrawl.java` | `AlfredGrimhandBarCrawl.java:100-111` | U182 | a barcrawl card gone by the end of the line completes no barcrawl | `contentfix` |
| `authentic/minigames/fishingtrawler/InspectNet.java` | `InspectNet.java:30-39` | U182 | a rope gone by the end of the attempt mends no net | `contentfix` |
| `authentic/minigames/gnomeball/GnomeBall.java` | `GnomeBall.java:63-72` | U180 | a catcher who left keeps the ball with the thrower | `hygiene2` |
| `authentic/minigames/gnomeball/GnomeBall.java` | `GnomeBall.java:64` | U179 | a ball gone before it lands is not caught | `hygiene2` |
| `authentic/minigames/gnomeball/GnomeBall.java` | `GnomeBall.java:113-124` | U182 | a ball gone by the end of the throw from a 1 XP zone scores nothing | `contentfix` |
| `authentic/minigames/gnomeball/GnomeBall.java` | `GnomeBall.java:148-159` | U182 | a ball gone by the end of the throw from a 2 XP zone scores nothing | `contentfix` |
| `authentic/minigames/gnomebar/DrinkMixing.java` | `DrinkMixing.java:55-100` | U179 | an ingredient or base gone by the end of the wait mixes nothing and gives no bucket or cocktail | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:182-184` | U179 | job 0 drinks gone during the say give no XP, coins or job | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:200-203` | U179 | job 1 drinks gone during the say give no XP, coins or job | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:224-228` | U179 | job 2 drinks gone during the say give no XP, coins or job | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:247-250` | U179 | job 3 drinks gone during the say give no XP, coins or job | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:266` | U179 | job 4 fruit blast gone during the say gives no XP, coins or job | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:425` | U179 | a fruit blast gone during the wait gives no drunk dragon ingredients or stage 3 | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:447` | U179 | a drunk dragon gone during the wait gives no XP, coin, ingredients or stage 4 | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:472` | U179 | an SGG gone during the wait gives no XP, coin, ingredients or stage 5 | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:499` | U179 | a choc saturday gone during the wait gives no XP, ingredients or stage 6 | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBar.java` | `GnomeBar.java:525-539` | U182 | a blurberry special gone by the end of the line completes no tutorial | `contentfix` |
| `authentic/minigames/gnomebar/GnomeBartending.java` | `GnomeBartending.java:120` | U179 | a glass gone by the end of the heating makes no Drunk Dragon | `hygiene2` |
| `authentic/minigames/gnomebar/GnomeBartending.java` | `GnomeBartending.java:125` | U179 | a glass gone by the end of the heating makes no odd looking cocktail | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeCooking.java` | `GnomeCooking.java:266` | U179 | Gianne dough gone by the answer to the menu makes no gnomebatta dough and no 100 cooking xp | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeCooking.java` | `GnomeCooking.java:282` | U179 | Gianne dough gone by the answer to the menu makes no gnomebowl dough and no 100 cooking xp | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeCooking.java` | `GnomeCooking.java:298` | U179 | Gianne dough gone by the answer to the menu makes no gnomecrunchie dough and no 100 cooking xp | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:206-211` | U179 | job 0: dishes gone by the end of the handover earn no 45 coins and 425 xp and the job stays open | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:231-236` | U179 | job 1: dishes gone by the end of the handover earn no 75 coins and 675 xp and the job stays open | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:256-257` | U179 | job 2: dishes gone by the end of the handover earn no 30 coins and 300 xp and the job stays open | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:277-279` | U179 | job 3: dishes gone by the end of the handover earn no 45 coins and 425 xp and the job stays open | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:298-301` | U179 | job 4: dishes gone by the end of the handover earn no 45 coins and 425 xp and the job stays open | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:322-324` | U179 | job 5: dishes gone by the end of the handover earn no 45 coins and 425 xp and the job stays open | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:345-348` | U179 | job 6: dishes gone by the end of the handover earn no 60 coins and 550 xp and the job stays open | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:371-376` | U179 | job 7: dishes gone by the end of the handover earn no 45 coins and 425 xp and the job stays open | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:398-400` | U179 | job 8: dishes gone by the end of the handover earn no 45 coins and 425 xp and the job stays open | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:578` | U179 | a cheese and tomato batta gone by the end of the handover gets no new ingredients and no stage 3 | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:601` | U179 | a choc bomb gone by the end of the handover gets no new ingredients and no stage 4 | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:628` | U179 | a toad batta gone by the end of the handover gets no new ingredients and no stage 5 | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:648` | U179 | a worm hole gone by the end of the handover gets no new ingredients and no stage 6 | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeRestaurant.java` | `GnomeRestaurant.java:667-679` | U182 | toad crunchies gone by the end of the line complete no tutorial | `contentfix` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:38` | U179 | a orange gone by the answer to the menu makes no orange slices | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:42` | U179 | a orange gone by the answer to the menu makes no diced orange | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:53` | U179 | a lime gone by the answer to the menu makes no lime slices | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:57` | U179 | a lime gone by the answer to the menu makes no lime chunks | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:75` | U179 | a pineapple gone by the answer to the menu makes no 4 pineapple rings | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:80` | U179 | a pineapple gone by the answer to the menu makes no pineapple chunks | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:91` | U179 | a lemon gone by the answer to the menu makes no lemon slices | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:95` | U179 | a lemon gone by the answer to the menu makes no diced lemon | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:106` | U179 | a grapefruit gone by the answer to the menu makes no grapefruit slices | `hygiene2` |
| `authentic/minigames/gnomerestaurant/GnomeSlice.java` | `GnomeSlice.java:110` | U179 | a grapefruit gone by the answer to the menu makes no diced grapefruit | `hygiene2` |
| `authentic/minigames/gnomerestaurant/SwampToads.java` | `SwampToads.java:27` | U179 | a toad gone by the end of the pull gives no legs | `hygiene2` |
| `authentic/minigames/mage_arena/MageArena.java` | `MageArena.java:75` | U76 | the return with no `kolodion_stage` ends after the teleport | `0a15581` |
| `authentic/minigames/mage_arena/MageArena.java` | `MageArena.java:614` | U76 | a Kolodion form summoned for no one does not block a spell | `0a15581` |
| `authentic/minigames/mage_arena/MageArena.java` | `MageArena.java:808` | U76 | a Kolodion form summoned for no one does not block an attack | `0a15581` |
| `authentic/misc/ChristmasCracker.java` | `ChristmasCracker.java:94-98` | U180 | the partner's prize, when the partner has left the world in the pull, is the cracker back to the puller | `hygiene2` |
| `authentic/misc/CoalTrucks.java` | `CoalTrucks.java:46-57` | U179 | coal gone after a pass's wait raises no truck count, so no coal comes back out of the truck | `hygiene2` |
| `authentic/misc/DiskOfReturning.java` | `DiskOfReturning.java:18-20` | U182 | a noted disk teleports nowhere and is kept | `contentfix` |
| `authentic/misc/HalloweenCracker.java` | `HalloweenCracker.java:148-150` | U180 | a partner who left during the pull gets the cracker back to the puller, and no prize or mask is made | `hygiene2` |
| `authentic/misc/Panning.java` | `Panning.java:51` | U179 | a tray gone by the end of the swirl makes no full tray and no 20 mining xp | `hygiene2` |
| `authentic/misc/Panning.java` | `Panning.java:170` | U179 | a full tray gone by the end of the search gives no empty tray and no find | `hygiene2` |
| `authentic/misc/Panning.java` | `Panning.java:187` | U179 | the gold-nugget tray's removal read before the empty tray and the nuggets; no noted tray can reach it, as the tray is not noteable | `hygiene2` |
| `authentic/misc/Panning.java` | `Panning.java:129-130` | U182 | tea gone by the end of the talk unlocks no panning | `contentfix` |
| `authentic/misc/Panning.java` | `Panning.java:61` | U189 | the Digsite guide that stops the panning is the lowest index within 8 tiles, as Jagex's | `nearnpc` |
| `authentic/misc/Zamorak.java` | `Zamorak.java:73-93` | U220 | a Monk of Zamorak's curse: the message 3 ticks after the line, attack, strength and defence each lowered by 1 + 6% of the current level, then Hits damaged by 1 + 6% of the current Hits, as Jagex's | `sundae-small` |
| `authentic/npcs/Bankers.java` | `Bankers.java:379-381` | U173 | a coin deposit the bank cannot take keeps the coins in the pack: "You don't have room for that in your bank" | `reviewfix-content` |
| `authentic/npcs/Certer.java` | `Certer.java:421-424` | U179 | un-noted items short by the end of the hand-over are not exchanged, and none is taken | `hygiene2` |
| `authentic/npcs/alkharid/ShantayPassNpcs.java` | `ShantayPassNpcs.java:120` | U179 | a pass gone by the end of the guard's line gives no disclaimer and no passage | `hygiene2` |
| `authentic/npcs/alkharid/ShantayPassNpcs.java` | `ShantayPassNpcs.java:533` | U179 | a pass gone by the end of the guard's line at the stone gate gives no disclaimer and no passage | `hygiene2` |
| `authentic/npcs/alkharid/ShantayPassNpcs.java` | `ShantayPassNpcs.java:222-236` | U182 | coins gone by the end of the talk leave the player jailed | `contentfix` |
| `authentic/npcs/alkharid/ShantayPassNpcs.java` | `ShantayPassNpcs.java:280-294` | U182 | coins gone by the end of the second offer leave the player jailed | `contentfix` |
| `authentic/npcs/ardougne/west/SpiritOfScorpius.java` | `SpiritOfScorpius.java:58` | U179 | an unblessed symbol gone by the end of the ghost's line is not blessed | `hygiene2` |
| `authentic/npcs/brimhaven/BoatFromBrimhaven.java` | `BoatFromBrimhaven.java:78` | U189 | the customs official at the gangplank is the lowest index within 8 tiles, as Jagex's, one 5 to 8 tiles away included | `nearnpc` |
| `authentic/npcs/catherby/CandleMakerShop.java` | `CandleMakerShop.java:50` | U179 | a wax bucket gone by the end of the line gives no black candle | `hygiene2` |
| `authentic/npcs/catherby/Chef.java` | `Chef.java:55` | U179 | worn steel gauntlets beside a second pair in the pack give no gauntlets of cooking | `hygiene2` |
| `authentic/npcs/catherby/Chef.java` | `Chef.java:96-100` | U179 | a fish gone by the end of the wait gives no crest fragment and no stage 3 | `hygiene2` |
| `authentic/npcs/draynor/Aggie.java` | `Aggie.java:126-133` | U179 | an ingredient gone by the end of the wait gives no skin paste | `hygiene2` |
| `authentic/npcs/draynor/Aggie.java` | `Aggie.java:226-229` | U179 | onions or coins short by the end of the wait give no yellow dye | `hygiene2` |
| `authentic/npcs/draynor/Aggie.java` | `Aggie.java:259-262` | U179 | redberries or coins short by the end of the wait give no red dye | `hygiene2` |
| `authentic/npcs/draynor/Aggie.java` | `Aggie.java:292-295` | U179 | woad leaves or coins short by the end of the wait give no blue dye | `hygiene2` |
| `authentic/npcs/draynor/Aggie.java` | `Aggie.java:461-465` | U179 | pie ingredients gone by the end of the line make no pie, and none is taken | `hygiene2` |
| `authentic/npcs/draynor/Ned.java` | `Ned.java:119-120` | U179 | coins gone by the end of the dialogue give no rope | `hygiene2` |
| `authentic/npcs/draynor/Ned.java` | `Ned.java:136-139` | U179 | wool short by the end of the dialogue gives no rope | `hygiene2` |
| `authentic/npcs/draynor/Ned.java` | `Ned.java:167-172` | U179 | wool short by the end of the wait gives no wool wig | `hygiene2` |
| `authentic/npcs/edgeville/BrotherJered.java` | `BrotherJered.java:42` | U179 | an unblessed symbol gone by the end of the menu gives no holy symbol | `hygiene2` |
| `authentic/npcs/falador/Barmaid.java` | `Barmaid.java:43-57` | U182 | coins gone by the end of the line give no cocktail and no barcrawl stamp | `contentfix` |
| `authentic/npcs/karamja/BoatFromKaramja.java` | `BoatFromKaramja.java:79` | U189 | the customs officer at the gangplank is the lowest index within 6 tiles, as Jagex's, one 4 to 6 tiles away included | `nearnpc` |
| `authentic/npcs/khazard/Docky.java` | `Docky.java:36-42` | U182 | coins gone by the end of the line give no crossing | `contentfix` |
| `authentic/npcs/khazard/KhazardBartender.java` | `KhazardBartender.java:26-27` | U179 | a player with no coin gets no beer | `hygiene2` |
| `authentic/npcs/portsarim/Bartender.java` | `Bartender.java:43` | U179 | coins gone by the end of the line give no beer | `hygiene2` |
| `authentic/npcs/portsarim/BettysMagicEmporium.java` | `BettysMagicEmporium.java:183-200` | U182 | runes or eye gone by the end of the talk teach no spell and set no stage, and neither is taken | `contentfix` |
| `authentic/npcs/portsarim/Klarense.java` | `Klarense.java:104-108` | U182 | coins gone by the end of the line buy no ship | `contentfix` |
| `authentic/npcs/portsarim/NedInShip.java` | `NedInShip.java:78-83` | U182 | a map gone by the end of the line gives no voyage to Crandor | `contentfix` |
| `authentic/npcs/portsarim/NedInShip.java` | `NedInShip.java:84-93` | U182 | map pieces gone by the end of the line give no voyage, and none is taken | `contentfix` |
| `authentic/npcs/shilo/CartDriver.java` | `CartDriver.java:33-39` | U182 | coins gone by the end of the line give no ride to Brimhaven | `contentfix` |
| `authentic/npcs/shilo/CartDriver.java` | `CartDriver.java:66-72` | U182 | coins gone by the end of the line give no ride to Shilo Village | `contentfix` |
| `authentic/npcs/shilo/Kaleb.java` | `Kaleb.java:61` | U183 | the pack of five dorm tickets is the fifth option, answered 4, and sells for 175 coins as Jagex's did | `contentfix` |
| `authentic/npcs/shilo/Yanni.java` | `Yanni.java:97` | U179 | bone key gone by the end of the line gives no 100 coins | `hygiene2` |
| `authentic/npcs/shilo/Yanni.java` | `Yanni.java:103` | U179 | stone plaque gone by the end of the line gives no 100 coins | `hygiene2` |
| `authentic/npcs/shilo/Yanni.java` | `Yanni.java:109` | U179 | tattered scroll gone by the end of the line gives no 100 coins | `hygiene2` |
| `authentic/npcs/shilo/Yanni.java` | `Yanni.java:115` | U179 | crumpled scroll gone by the end of the line gives no 100 coins | `hygiene2` |
| `authentic/npcs/shilo/Yanni.java` | `Yanni.java:121` | U179 | tomb notes gone by the end of the line gives no 100 coins | `hygiene2` |
| `authentic/npcs/shilo/Yanni.java` | `Yanni.java:127` | U179 | locating crystal gone by the end of the line gives no 500 coins | `hygiene2` |
| `authentic/npcs/shilo/Yanni.java` | `Yanni.java:133` | U179 | beads gone by the end of the line gives no 1000 coins | `hygiene2` |
| `authentic/npcs/tutorial/CommunityInstructor.java` | `CommunityInstructor.java:55` | U12 | an unanswered menu ends the dialogue | `618bf46` |
| `authentic/npcs/tutorial/CommunityInstructor.java` | `CommunityInstructor.java:79` | U12 | an unanswered menu ends the dialogue | `618bf46` |
| `authentic/npcs/tutorial/CommunityInstructor.java` | `CommunityInstructor.java:132` | U12 | an unanswered menu ends the dialogue | `618bf46` |
| `authentic/npcs/tutorial/MagicInstructor.java` | `MagicInstructor.java:80` | U76 | a player with no tutorial stage is not advanced | `0a15581` |
| `authentic/npcs/tutorial/MagicInstructor.java` | `MagicInstructor.java:46` | U189 | the chicken for the wind strike is the lowest index within 8 tiles, as Jagex's | `nearnpc` |
| `authentic/npcs/varrock/Apothecary.java` | `Apothecary.java:97` | U179 | cadavaberries gone by the end of the wait give no Cadava potion and no stage 6 | `hygiene2` |
| `authentic/npcs/varrock/Apothecary.java` | `Apothecary.java:294-310` | U179 | gold short by the end of the menu empties no more potions and gives no more vials | `hygiene2` |
| `authentic/npcs/varrock/Apothecary.java` | `Apothecary.java:350-362` | U179 | vials or gold short by the end of the menu fill no vials | `hygiene2` |
| `authentic/npcs/varrock/Baraek.java` | `Baraek.java:124` | U179 | coins gone by the end of the line give no fur | `hygiene2` |
| `authentic/npcs/varrock/Baraek.java` | `Baraek.java:155` | U179 | selling a fur with none held gives no 12 coins | `hygiene2` |
| `authentic/npcs/varrock/Baraek.java` | `Baraek.java:170` | U179 | a wolf fur gone by the end of the wait gives no 120 coins and ends the sale | `hygiene2` |
| `authentic/npcs/varrock/Baraek.java` | `Baraek.java:190` | U179 | coins gone by the end of the line give no haggled fur | `hygiene2` |
| `authentic/npcs/varrock/Baraek.java` | `Baraek.java:38-41` | U185 | the wolf fur's option is counted as shown, so each option reaches its own dialogue | `contentfix` |
| `authentic/npcs/varrock/Baraek.java` | `Baraek.java:43-44` | U185 | the quest option has no full stop whenever a fur option is shown | `contentfix` |
| `authentic/npcs/varrock/Curator.java` | `Curator.java:50-51` | U179 | a shield half gone by the end of the wait gives no certificates | `hygiene2` |
| `authentic/npcs/varrock/Curator.java` | `Curator.java:160` | U179 | an unstamped letter gone by the end of the dialogue gives no stamped letter | `hygiene2` |
| `authentic/npcs/varrock/Curator.java` | `Curator.java:189` | U179 | a level 3 certificate gone by the end of the menu gives no chocolate cake | `hygiene2` |
| `authentic/npcs/varrock/Curator.java` | `Curator.java:194` | U179 | a level 3 certificate gone by the end of the menu gives no fruit blast | `hygiene2` |
| `authentic/npcs/varrock/King.java` | `King.java:40` | U179 | a certificate gone by the end of the wait gives no quest completion and no 600 coins | `hygiene2` |
| `authentic/npcs/varrock/ManPhoenix.java` | `ManPhoenix.java:58` | U179 | a candlestick gone by the end of the dialogue gives no master thief armband | `hygiene2` |
| `authentic/npcs/varrock/ManPhoenix.java` | `ManPhoenix.java:116` | U179 | a report gone by the end of the wait gives no keys and no stage 5 | `hygiene2` |
| `authentic/npcs/yanille/SidneySmith.java` | `SidneySmith.java:401-404` | U179 | items short by the end of the dialogue give no certificates | `hygiene2` |
| `authentic/quests/free/BlackKnightsFortress.java` | `BlackKnightsFortress.java:60-71` | U216 | Sir Amik's reward: the completion 3 ticks after "hands you 2500 coins", the coins and quest points 3 after that, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/BlackKnightsFortress.java` | `BlackKnightsFortress.java:196`, `:198` | U216 | the cabbage down the hole: 5 ticks to the froth and 5 to the groan, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/CooksAssistant.java` | `CooksAssistant.java:88-90` | U182 | an egg, flour or milk gone by the end of the talk gives no completion, and none is taken | `contentfix` |
| `authentic/quests/free/CooksAssistant.java` | `CooksAssistant.java:88-90` | U222 | the cook takes the milk, the flour, then the egg, as Jagex's | `sundae-small` |
| `authentic/quests/free/CooksAssistant.java` | `CooksAssistant.java:87` | U216 | the cook's hand-in completes 5 ticks after its line, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:84` | U179 | a water bucket gone by the end of the wait gives no empty bucket and no key | `hygiene2` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:211` | U12 | an unanswered menu of Captain Rovin's ends the dialogue | `618bf46` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:708-710` | U179 | a key gone by the end of the wait gives no Silverlight and no stage 4 | `hygiene2` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:274` | U216 | Captain Rovin's key given with its line, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:367-370` | U216 | each of Traiborn's bones: the line, 4 ticks, then the bone; a bone gone by then ends the hand-in uncounted, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:391-392` | U216 | Traiborn's key given with its line, the wait after it, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:463`, `:465` | U216 | Traiborn's spinach roll: both lines, the roll and the thanks in one tick, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:707-715` | U216 | Sir Prysin: 5 ticks after each line, then Silverlight given and the keys taken in one tick, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:1114` | U216 | the gypsy thinks for 15 ticks, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:1136` | U216 | the gypsy thinks for 15 ticks, asked again, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/DemonSlayer.java` | `DemonSlayer.java:1291-1296` | U216 | the wrong incantation: 3 ticks after each of its lines, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/Dorics.java` | `Dorics.java:104-109` | U179 | clay or ore lost during the talk gives no 180 coins and no quest | `hygiene2` |
| `authentic/quests/free/DragonSlayer.java` | `DragonSlayer.java:234` | U216 | Oziach's key and his menu with its line, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ErnestTheChicken.java` | `ErnestTheChicken.java:199-217` | U131 | a lever never pulled reads up | `1c15ea3` |
| `authentic/quests/free/ErnestTheChicken.java` | `ErnestTheChicken.java:348-350` | U179 | a tube, gauge or oil can lost during the talk restores no Ernest and gives no 300 coins | `hygiene2` |
| `authentic/quests/free/ErnestTheChicken.java` | `ErnestTheChicken.java:87-90` | U182 | poisoned fish food not taken poisons no fountain | `contentfix` |
| `authentic/quests/free/ErnestTheChicken.java` | `ErnestTheChicken.java:81-87` | U216 | the poisoned fish food taken with its line, 7 ticks to the eating and 8 to the deaths, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ErnestTheChicken.java` | `ErnestTheChicken.java:93-99` | U216 | the fish food taken with its line, 7 ticks to the eating and 8 to the hunger, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ErnestTheChicken.java` | `ErnestTheChicken.java:112` | U216 | the compost's small key given with its line, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ErnestTheChicken.java` | `ErnestTheChicken.java:338-351` | U216 | Oddenstein's machine: 5 ticks after each line, the chicken found and the parts taken with the machine's start, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ErnestTheChicken.java` | `ErnestTheChicken.java:348-352` | U216 | a chicken removed in the waits, which no other player's machine can take as the scene holds it, gives Oddenstein's parts back | `sundae-pacing` |
| `authentic/quests/free/ErnestTheChicken.java` | `ErnestTheChicken.java:502` | U216 | Veronica's "Eeeeek" with the shriek, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/GoblinDiplomacy.java` | `GoblinDiplomacy.java:152` | U179 | light blue armour lost during the talk completes no quest and gives no gold bar | `hygiene2` |
| `authentic/quests/free/GoblinDiplomacy.java` | `GoblinDiplomacy.java:118` | U182 | orange armour gone by the end of the wait gives no stage 3 | `contentfix` |
| `authentic/quests/free/GoblinDiplomacy.java` | `GoblinDiplomacy.java:134` | U182 | dark blue armour gone by the end of the wait gives no stage 4 | `contentfix` |
| `authentic/quests/free/GoblinDiplomacy.java` | `GoblinDiplomacy.java:61-164`, `:205-211` | U221 | Wartface says the leading lines whichever general is clicked, as Jagex's | `sundae-small` |
| `authentic/quests/free/ImpCatcher.java` | `ImpCatcher.java:81-84` | U179 | a bead lost during the talk gives no amulet of accuracy and no quest | `hygiene2` |
| `authentic/quests/free/ImpCatcher.java` | `ImpCatcher.java:79-89` | U216 | Mizgog: 5 ticks after the hand-over and after the amulet's line, the beads taken as the amulet is given, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/KnightsSword.java` | `KnightsSword.java:259-261` | U179 | an iron bar or the blurite lost during the talk gives no Faladian knight's sword | `hygiene2` |
| `authentic/quests/free/KnightsSword.java` | `KnightsSword.java:217` | U182 | a portrait gone by the end of the talk gives no stage 5 | `contentfix` |
| `authentic/quests/free/KnightsSword.java` | `KnightsSword.java:331` | U182 | a pie not taken gives no stage 3 | `contentfix` |
| `authentic/quests/free/KnightsSword.java` | `KnightsSword.java:397` | U182 | a sword gone by the end of the talk gives no completion | `contentfix` |
| `authentic/quests/free/KnightsSword.java` | `KnightsSword.java:257`, `:269` | U216 | Thurgo's sword: the materials taken and the sword given each with its line, the wait after, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/KnightsSword.java` | `KnightsSword.java:330` | U216 | Thurgo's pie taken with its line, the wait after, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/PiratesTreasure.java` | `PiratesTreasure.java:190` | U179 | rum lost during the talk gives no chest key and no stage 2 | `hygiene2` |
| `authentic/quests/free/PiratesTreasure.java` | `PiratesTreasure.java:111` | U216 | Hector's chest key taken with the last line; a key gone by then gives no stage 3, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/PiratesTreasure.java` | `PiratesTreasure.java:203` | U216 | Frank's key given with its line, the wait after, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/PiratesTreasure.java` | `PiratesTreasure.java:371`, `:376` | U216 | the crate: the rum given with its line, the wait after; the banana's menu with its line, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:615` | U179 | soft clay lost during the talk gives no key print | `hygiene2` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:303-322` | U182 | beers gone by the end of the talk leave Joe sober, and the beer taken first comes back | `contentfix` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:1096-1099` | U182 | a key print or bronze bar gone by the end of the line makes no key, and neither is taken | `contentfix` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:1253-1256` | U182 | a wig, skirt, paste or key gone by the end of the line frees no prince and gives no stage 3, and none is taken | `contentfix` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:300` | U223 | with three beers the player says "it must be tough", as Jagex's | `sundae-small` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:53`, `:58` | U216 | the chancellor's coins, their line and the completion in one tick, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:302`, `:310`, `:315` | U216 | Joe's beers: each hand-over's beers taken with its lines and Joe's answer in the same tick, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:612`, `:614` | U216 | Keli's key print: both lines, the clay, the print and the thanks in one tick, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:753` | U216 | Leela's key given with its line, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:756` | U217 | Leela, giving the key to a player holding the whole escape kit, goes on to the kit's talk in the key's tick, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/PrinceAliRescue.java` | `PrinceAliRescue.java:1258`, `:1265`, `:1268` | U216 | the prince's line with the hand-over; the escape's three lines in one tick, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/RomeoAndJuliet.java` | `RomeoAndJuliet.java:289` | U182 | no Cadava potion held gives no stage 7 | `contentfix` |
| `authentic/quests/free/RomeoAndJuliet.java` | `RomeoAndJuliet.java:116-118` | U216 | Romeo takes the message and answers 5 ticks after its line; a message gone by then gives nothing, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/RomeoAndJuliet.java` | `RomeoAndJuliet.java:288-290` | U216 | Juliet takes the potion and answers 5 ticks after its line, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/SheepShearer.java` | `SheepShearer.java:151` | U179 | a ball lost during the hand-over is not credited and cannot complete the quest or pay 60 coins | `hygiene2` |
| `authentic/quests/free/ShieldOfArrav.java` | `ShieldOfArrav.java:81`, `:86` | U76 | an `arrav_gang` stored as no number is neither gang | `0a15581` |
| `authentic/quests/free/ShieldOfArrav.java` | `ShieldOfArrav.java:276` | U179 | candlestick lost during the talk gives no master thief armband | `hygiene2` |
| `authentic/quests/free/ShieldOfArrav.java` | `ShieldOfArrav.java:220-223` | U182 | crossbows gone by the end of the talk give no stage 5, and neither is taken | `contentfix` |
| `authentic/quests/free/ShieldOfArrav.java` | `ShieldOfArrav.java:132` | U216 | the book given with its line, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ShieldOfArrav.java` | `ShieldOfArrav.java:157`, `:159` | U216 | the Phoenix chest: both lines and the shield half in one tick, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ShieldOfArrav.java` | `ShieldOfArrav.java:185`, `:187` | U216 | the Black Arm cupboard: both lines and the shield half in one tick, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ShieldOfArrav.java` | `ShieldOfArrav.java:372-373` | U216 | Katrine speaks 3 ticks after she spits, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ShieldOfArrav.java` | `ShieldOfArrav.java:423-424` | U216 | Katrine speaks 3 ticks after she groans, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/ShieldOfArrav.java` | `ShieldOfArrav.java:483-510` | U216 | the book read: 4 ticks after each of the eight long lines, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/TheRestlessGhost.java` | `TheRestlessGhost.java:346` | U182 | a skull gone by the end of the wait gives no completion | `contentfix` |
| `authentic/quests/free/VampireSlayer.java` | `VampireSlayer.java:160` | U179 | beer lost during the talk gives no stake and no stage 2 | `hygiene2` |
| `authentic/quests/free/VampireSlayer.java` | `VampireSlayer.java:164-165` | U216 | Dr Harlow speaks 3 ticks after he sobers up, as Jagex's | `sundae-pacing` |
| `authentic/quests/free/WitchesPotion.java` | `WitchesPotion.java:119-122` | U182 | an ingredient gone by the end of the talk gives no stage 2, and none is taken | `contentfix` |
| `authentic/quests/free/WitchesPotion.java` | `WitchesPotion.java:325-335` | U182 | ashes gone by the end of the line enchant no Eak | `contentfix` |
| `authentic/quests/members/BioHazard.java` | `BioHazard.java:157` | U179 | distillator lost during the talk gives no vials, no plague sample and no stage 6 | `hygiene2` |
| `authentic/quests/members/BioHazard.java` | `BioHazard.java:975-982` | U182 | a plague sample gone by the end of the talk gives no stage 8, and nothing is taken | `contentfix` |
| `authentic/quests/members/BioHazard.java` | `BioHazard.java:1201-1203` | U182 | bird feed gone by the end of the wait sets no bird_feed | `contentfix` |
| `authentic/quests/members/BioHazard.java` | `BioHazard.java:1218-1220` | U182 | rotten apples gone by the end of the wait set no rotten_apples | `contentfix` |
| `authentic/quests/members/ClockTower.java` | `ClockTower.java:404-405` | U179 | a bucket of water gone by the end of the pour gives no black cog | `hygiene2` |
| `authentic/quests/members/ClockTower.java` | `ClockTower.java:457-458` | U179 | a bucket of water gone by the end of the pour gives no black cog | `hygiene2` |
| `authentic/quests/members/DruidicRitual.java` | `DruidicRitual.java:357` | U179 | raw chicken gone by the end of the dip gives no enchanted chicken meat | `hygiene2` |
| `authentic/quests/members/DruidicRitual.java` | `DruidicRitual.java:364` | U179 | bear meat gone by the end of the dip gives no enchanted bear meat | `hygiene2` |
| `authentic/quests/members/DruidicRitual.java` | `DruidicRitual.java:371` | U179 | rat meat gone by the end of the dip gives no enchanted rat meat | `hygiene2` |
| `authentic/quests/members/DruidicRitual.java` | `DruidicRitual.java:378` | U179 | beef gone by the end of the dip gives no enchanted beef | `hygiene2` |
| `authentic/quests/members/DruidicRitual.java` | `DruidicRitual.java:268-271` | U182 | a meat gone by the end of the wait gives no stage 3, and none is taken | `contentfix` |
| `authentic/quests/members/DwarfCannon.java` | `DwarfCannon.java:163` | U179 | 750000 coins gone by the end of the handover give no cannon, mould or manual | `hygiene2` |
| `authentic/quests/members/DwarfCannon.java` | `DwarfCannon.java:336` | U182 | remains gone by the end of the talk give no stage 3 | `contentfix` |
| `authentic/quests/members/DwarfCannon.java` | `DwarfCannon.java:437-438` | U182 | notes or mould gone by the end of the wait give no completion, and neither is taken | `contentfix` |
| `authentic/quests/members/DwarfCannon.java` | `DwarfCannon.java:518` | U182 | no railing held mends no railing | `contentfix` |
| `authentic/quests/members/FamilyCrest.java` | `FamilyCrest.java:130` | U179 | a crest lost during the talk completes no quest and gives no gauntlets | `hygiene2` |
| `authentic/quests/members/FamilyCrest.java` | `FamilyCrest.java:137-139` | U179 | a crest fragment lost during the talk completes no quest and gives no gauntlets | `hygiene2` |
| `authentic/quests/members/FamilyCrest.java` | `FamilyCrest.java:244-266` | U179 | gauntlets gone by the last step of the disenchanting give back the drinks and coins taken | `hygiene2` |
| `authentic/quests/members/FamilyCrest.java` | `FamilyCrest.java:247-255` | U179 | drinks or coins lost during the hand-over swap no gauntlets, and drinks already handed over come back | `hygiene2` |
| `authentic/quests/members/FamilyCrest.java` | `FamilyCrest.java:247-255` | U179 | drinks or coins lost during the hand-over swap no gauntlets, and drinks already handed over come back | `hygiene2` |
| `authentic/quests/members/FamilyCrest.java` | `FamilyCrest.java:413-414` | U179 | a ruby ring or necklace lost during the talk gives no crest fragment two | `hygiene2` |
| `authentic/quests/members/FamilyCrest.java` | `FamilyCrest.java:724` | U182 | a cure poison potion gone by the end of the wait gives no stage 8 | `contentfix` |
| `authentic/quests/members/FightArena.java` | `FightArena.java:364` | U179 | a brew gone by the end of the talk gives no cell keys and no guard_sleeping | `hygiene2` |
| `authentic/quests/members/FishingContest.java` | `FishingContest.java:468` | U182 | a trophy gone by the end of the wait gives no completion | `contentfix` |
| `authentic/quests/members/FishingContest.java` | `FishingContest.java:501` | U182 | garlic gone by the end of the wait stashes none and moves no one | `contentfix` |
| `authentic/quests/members/GertrudesCat.java` | `GertrudesCat.java:218` | U179 | coins gone by the end of the talk give no kitten | `hygiene2` |
| `authentic/quests/members/GertrudesCat.java` | `GertrudesCat.java:486-487` | U179 | leaves or sardine gone by the end of the rub take nothing and give no seasoned sardine | `hygiene2` |
| `authentic/quests/members/GertrudesCat.java` | `GertrudesCat.java:302` | U182 | coins gone by the end of the talk give no stage 2 | `contentfix` |
| `authentic/quests/members/GertrudesCat.java` | `GertrudesCat.java:444-445` | U182 | milk gone by the end of the wait sets no cat_milk | `contentfix` |
| `authentic/quests/members/GertrudesCat.java` | `GertrudesCat.java:456-457` | U182 | a sardine gone by the end of the wait sets no cat_sardine | `contentfix` |
| `authentic/quests/members/GertrudesCat.java` | `GertrudesCat.java:468` | U182 | kittens gone by the end of the wait give no stage 3 | `contentfix` |
| `authentic/quests/members/HazeelCult.java` | `HazeelCult.java:179` | U179 | armour gone by the end of the talk gives no 5 coins and no stage 5 | `hygiene2` |
| `authentic/quests/members/HazeelCult.java` | `HazeelCult.java:1179` | U179 | a script gone by the end of the talk gives no ceremony, no 2000 coins and no completion | `hygiene2` |
| `authentic/quests/members/HerosQuest.java` | `HerosQuest.java:349-351` | U182 | an armband, eel or feather gone by the end of the line gives no completion, and none is taken | `contentfix` |
| `authentic/quests/members/HerosQuest.java` | `HerosQuest.java:655` | U227 | the pirate guard at Grip's cupboard is the lowest index in the player's own zone, else outside it, within 8 tiles, as Jagex's | `sundae-small` |
| `authentic/quests/members/Jungle_Potion.java` | `Jungle_Potion.java:213` | U182 | snake weed gone by the end of the talk gives no stage 2 | `contentfix` |
| `authentic/quests/members/Jungle_Potion.java` | `Jungle_Potion.java:246` | U182 | ardrigal gone by the end of the talk gives no stage 3 | `contentfix` |
| `authentic/quests/members/Jungle_Potion.java` | `Jungle_Potion.java:279` | U182 | sito foil gone by the end of the talk gives no stage 4 | `contentfix` |
| `authentic/quests/members/Jungle_Potion.java` | `Jungle_Potion.java:322` | U182 | volencia moss gone by the end of the talk gives no stage 5 | `contentfix` |
| `authentic/quests/members/Jungle_Potion.java` | `Jungle_Potion.java:358` | U182 | a rogues purse gone by the end of the talk gives no completion | `contentfix` |
| `authentic/quests/members/MerlinsCrystal.java` | `MerlinsCrystal.java:244` | U179 | a bucket gone by the end of the waits gives no wax and keeps squirt | `hygiene2` |
| `authentic/quests/members/MerlinsCrystal.java` | `MerlinsCrystal.java:306` | U179 | bread gone by the end of the wait gives no Excalibur and opens no door | `hygiene2` |
| `authentic/quests/members/MerlinsCrystal.java` | `MerlinsCrystal.java:408` | U182 | a grail gone by the end of the talk gives no Holy Grail completion | `contentfix` |
| `authentic/quests/members/MonksFriend.java` | `MonksFriend.java:252` | U182 | a bucket of water gone by the end of the wait gives no stage 5 | `contentfix` |
| `authentic/quests/members/Observatory.java` | `Observatory.java:286-288` | U182 | planks short by the end of the line are not taken and give no stage 2 | `contentfix` |
| `authentic/quests/members/Observatory.java` | `Observatory.java:307` | U182 | a bronze bar gone by the end of the line gives no stage 3 | `contentfix` |
| `authentic/quests/members/PlagueCity.java` | `PlagueCity.java:152` | U179 | a cure gone by the end of the talk gives no stage 10 and no warrant | `hygiene2` |
| `authentic/quests/members/PlagueCity.java` | `PlagueCity.java:457` | U179 | berries gone by the end of the talk give no gas mask and no stage 2 | `hygiene2` |
| `authentic/quests/members/PlagueCity.java` | `PlagueCity.java:813-822` | U179 | a bucket of water gone by the end of the pour gives no empty bucket, no count and no soft soil | `hygiene2` |
| `authentic/quests/members/PlagueCity.java` | `PlagueCity.java:813-822` | U179 | a bucket of water gone by the end of the pour gives no empty bucket, no count and no soft soil | `hygiene2` |
| `authentic/quests/members/ScorpionCatcher.java` | `ScorpionCatcher.java:263` | U182 | a cage gone by the end of the talk gives no completion | `contentfix` |
| `authentic/quests/members/TempleOfIkov.java` | `TempleOfIkov.java:542-547` | U152 | the Staff of Armadyl's take check finds a guardian near without the script context, so the take's own refusals and the guardian run | `4da5605` |
| `authentic/quests/members/TempleOfIkov.java` | `TempleOfIkov.java:542-547`, `:570-573` | U152 | the take check also blocks at stage 2 or done with no guardian near, so "I shouldn't steal this" comes anywhere, past upstream's intended code on the archives' evidence | `4da5605` |
| `authentic/quests/members/TempleOfIkov.java` | `TempleOfIkov.java:184-186` | U182 | roots short by the end of the talk are not taken, and Winelda does not teleport | `contentfix` |
| `authentic/quests/members/TempleOfIkov.java` | `TempleOfIkov.java:439` | U182 | a staff gone by the end of the wait gives no completion for Lucien | `contentfix` |
| `authentic/quests/members/TheHolyGrail.java` | `TheHolyGrail.java:502` | U182 | a whistle gone by the end of the wait gives no stage 5 | `contentfix` |
| `authentic/quests/members/TreeGnomeVillage.java` | `TreeGnomeVillage.java:535` | U179 | orbs gone by the end of the ceremony give no amulet and no quest completion | `hygiene2` |
| `authentic/quests/members/TreeGnomeVillage.java` | `TreeGnomeVillage.java:491-494` | U182 | an orb gone by the end of the talk gives no way out and no stage 6 | `contentfix` |
| `authentic/quests/members/TribalTotem.java` | `TribalTotem.java:187` | U179 | a totem gone by the end of the talk gives no swordfish | `hygiene2` |
| `authentic/quests/members/TribalTotem.java` | `TribalTotem.java:468` | U182 | a label gone by the end of the line does not label the crate | `contentfix` |
| `authentic/quests/members/Waterfall_Quest.java` | `Waterfall_Quest.java:58-64` | U184 | the quest's reward clears all 18 rune placements | `contentfix` |
| `authentic/quests/members/Waterfall_Quest.java` | `Waterfall_Quest.java:798-818` | U184 | Glarial's amulet opens the statue only with an air, a water and an earth rune on each of the six stands | `contentfix` |
| `authentic/quests/members/Waterfall_Quest.java` | `Waterfall_Quest.java:867` | U182 | a seed gone by the end of the wait sprouts no flower | `contentfix` |
| `authentic/quests/members/WitchesHouse.java` | `WitchesHouse.java:120` | U182 | a ball gone by the end of the talk gives no completion | `contentfix` |
| `authentic/quests/members/WitchesHouse.java` | `WitchesHouse.java:321` | U182 | a cheese gone by the plugin's first run spawns no rat | `contentfix` |
| `authentic/quests/members/WitchesHouse.java` | `WitchesHouse.java:360` | U182 | a magnet gone by the end of the wait gives no stage 2 | `contentfix` |
| `authentic/quests/members/digsite/DigsiteDigAreas.java` | `DigsiteDigAreas.java:208` | U11 | the training-area trowel's nothing rolls give nothing | `618bf46` |
| `authentic/quests/members/digsite/DigsiteExaminer.java` | `DigsiteExaminer.java:85` | U179 | a letter gone by the end of the talk starts no exam (no trowel, no level 1 certificate) | `hygiene2` |
| `authentic/quests/members/digsite/DigsiteExpert.java` | `DigsiteExpert.java:182` | U179 | a talisman gone by the end of the talk makes no digsite scroll | `hygiene2` |
| `authentic/quests/members/digsite/DigsiteExpert.java` | `DigsiteExpert.java:191` | U179 | a liquid gone by the end of the talk makes no nitroglycerin | `hygiene2` |
| `authentic/quests/members/digsite/DigsiteExpert.java` | `DigsiteExpert.java:208` | U179 | a powder gone by the end of the talk makes no ammonium nitrate | `hygiene2` |
| `authentic/quests/members/digsite/DigsiteExpert.java` | `DigsiteExpert.java:235` | U179 | a tablet gone by the end of the talk gives no gold bars and no quest completion | `hygiene2` |
| `authentic/quests/members/digsite/DigsiteStudents.java` | `DigsiteStudents.java:272` | U182 | an opal gone by the end of the line gives no exam answer | `contentfix` |
| `authentic/quests/members/digsite/DigsiteStudents.java` | `DigsiteStudents.java:322` | U182 | the orange sample gone by the end of the line gives no help | `contentfix` |
| `authentic/quests/members/digsite/DigsiteStudents.java` | `DigsiteStudents.java:333` | U182 | the green sample gone by the end of the line gives no help | `contentfix` |
| `authentic/quests/members/digsite/DigsiteStudents.java` | `DigsiteStudents.java:344` | U182 | the purple sample gone by the end of the line gives no help | `contentfix` |
| `authentic/quests/members/digsite/DigsiteWorkman.java` | `DigsiteWorkman.java:176` | U182 | a scroll gone by the end of the talk gives no winch permission | `contentfix` |
| `authentic/quests/members/grandtree/GnomeGlider.java` | `GnomeGlider.java:57-59, :88-178` | D-resumable-crossings | each flight from its take-off records its crossing and step in the cache before each wait and clears it as it lands; a login whose record names a flight runs it on from that step | `resumable-crossings` |
| `authentic/quests/members/grandtree/GrandTree.java` | `GrandTree.java:347` | U179 | notes gone by the end of the talk give no pebbles and no stage 13 | `hygiene2` |
| `authentic/quests/members/grandtree/GrandTree.java` | `GrandTree.java:451` | U182 | a bark sample gone by the end of the wait gives no stage 2 | `contentfix` |
| `authentic/quests/members/grandtree/GrandTree.java` | `GrandTree.java:963` | U182 | coins gone by the end of the ride's lines leave the player outside the stronghold | `contentfix` |
| `authentic/quests/members/grandtree/GrandTree.java` | `GrandTree.java:1058` | U182 | a daconia rock gone by the end of the talk gives no completion | `contentfix` |
| `authentic/quests/members/grandtree/GrandTree.java` | `GrandTree.java:1793` | U182 | a pebble gone by the end of the wait stores no pebble in the far left indent | `contentfix` |
| `authentic/quests/members/grandtree/GrandTree.java` | `GrandTree.java:1804` | U182 | a pebble gone by the end of the wait stores no pebble in the centre left indent | `contentfix` |
| `authentic/quests/members/grandtree/GrandTree.java` | `GrandTree.java:1815` | U182 | a pebble gone by the end of the wait stores no pebble in the centre right indent | `contentfix` |
| `authentic/quests/members/grandtree/GrandTree.java` | `GrandTree.java:1826` | U182 | a pebble gone by the end of the wait stores no pebble in the far right indent | `contentfix` |
| `authentic/quests/members/legendsquest/mechanism/LegendsQuestHolyWater.java` | `LegendsQuestHolyWater.java:37` | U179 | a vial or bowl gone by the end of the pour makes no holy water and no emptied bowl | `hygiene2` |
| `authentic/quests/members/legendsquest/mechanism/LegendsQuestHolyWater.java` | `LegendsQuestHolyWater.java:60` | U179 | a vial or bowl gone by the end of the pour makes no vial of water and no emptied bowl | `hygiene2` |
| `authentic/quests/members/legendsquest/mechanism/LegendsQuestInvAction.java` | `LegendsQuestInvAction.java:186` | U179 | a vial gone by the end of the spell makes no enchanted vial | `hygiene2` |
| `authentic/quests/members/legendsquest/mechanism/LegendsQuestMapJungle.java` | `LegendsQuestMapJungle.java:189` | U179 | scrolls gone by the end of the mapping make no completed map | `hygiene2` |
| `authentic/quests/members/legendsquest/mechanism/LegendsQuestOnDrop.java` | `LegendsQuestOnDrop.java:23` | U179 | a blessed bowl gone before the drop runs leaves no empty bowl on the ground | `hygiene2` |
| `authentic/quests/members/legendsquest/mechanism/LegendsQuestOnDrop.java` | `LegendsQuestOnDrop.java:29` | U179 | a golden bowl gone before the drop runs leaves no empty bowl on the ground | `hygiene2` |
| `authentic/quests/members/legendsquest/npcs/LegendsQuestEchnedZekin.java` | `LegendsQuestEchnedZekin.java:141` | U182 | a glowing dagger gone by the end of the talk stores nothing and summons no Nezikchened | `contentfix` |
| `authentic/quests/members/legendsquest/npcs/LegendsQuestSirRadimusErkle.java` | `LegendsQuestSirRadimusErkle.java:460` | U179 | coins gone by the end of the talk buy no copy of the map | `hygiene2` |
| `authentic/quests/members/legendsquest/npcs/LegendsQuestSirRadimusErkle.java` | `LegendsQuestSirRadimusErkle.java:527` | U182 | a totem pole gone by the end of the wait gives no stage 11 | `contentfix` |
| `authentic/quests/members/legendsquest/npcs/LegendsQuestUngadulu.java` | `LegendsQuestUngadulu.java:932` | U179 | a dark dagger gone by the end of the talk gives no Holy Force spell | `hygiene2` |
| `authentic/quests/members/legendsquest/npcs/LegendsQuestUngadulu.java` | `LegendsQuestUngadulu.java:951` | U179 | a glowing dagger gone by the end of the talk gives no Holy Force spell | `hygiene2` |
| `authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java` | `LegendsQuestGameObjects.java:988` | U179 | a red crystal gone by the end of the placing makes no glowing crystal | `hygiene2` |
| `authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java` | `LegendsQuestGameObjects.java:1194-1211` | U179 | a container or reed gone by the end of the syphon fills nothing | `hygiene2` |
| `authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java` | `LegendsQuestGameObjects.java:1194-1211` | U179 | a container or reed gone by the end of the syphon fills nothing | `hygiene2` |
| `authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java` | `LegendsQuestGameObjects.java:1194-1211` | U179 | a container or reed gone by the end of the syphon fills nothing | `hygiene2` |
| `authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java` | `LegendsQuestGameObjects.java:977` | U182 | a glowing crystal gone by the end of the wait does not open the cavern | `contentfix` |
| `authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java` | `LegendsQuestWallObjects.java:204-208` | U132 | the flame wall talks with the Ungadulu it spawns | `1c15ea3` |
| `authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java` | `LegendsQuestWallObjects.java:213-218` | U132 | the flame wall talks with the Ungadulu it spawns | `1c15ea3` |
| `authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java` | `LegendsQuestWallObjects.java:403` | U179 | a rune gone after the burn drops no extra rune | `hygiene2` |
| `authentic/quests/members/shilovillage/ShiloVillageObjects.java` | `ShiloVillageObjects.java:229-239, :469-527` | D-resumable-crossings | the raft and the handholds' fall record their crossing and step in the cache before each wait and clear it as they end; a login whose record names one, or the fissure's fall, runs it on from that step | `resumable-crossings` |
| `authentic/quests/members/shilovillage/ShiloVillageObjects.java` | `ShiloVillageObjects.java:700-702` | U182 | a rope gone by the end of the wait is not secured: no line, no SV_DIG_ROPE | `contentfix` |
| `authentic/quests/members/shilovillage/ShiloVillageObjects.java` | `ShiloVillageObjects.java:721-729` | U182 | a candle gone by the end of the wait does not light the fissure: no line, no SV_DIG_LIT | `contentfix` |
| `authentic/quests/members/shilovillage/ShiloVillageTombDolmen.java` | `ShiloVillageTombDolmen.java:189` | U179 | papyrus or charcoal gone by the end of the note-taking makes no tomb notes | `hygiene2` |
| `authentic/quests/members/shilovillage/ShiloVillageTombDolmen.java` | `ShiloVillageTombDolmen.java:212` | U182 | remains gone by the end of the wait give no completion | `contentfix` |
| `authentic/quests/members/shilovillage/ShiloVillageUtils.java` | `ShiloVillageUtils.java:37-55, :66-69` | D-resumable-crossings | the fissure's fall without the rope records its crossing and step in the cache before each wait and clears it as it ends | `resumable-crossings` |
| `authentic/quests/members/shilovillage/ShiloVillageUtils.java` | `ShiloVillageUtils.java:444` | U179 | wire or beads gone by the end of the crafting make no Beads of the dead | `hygiene2` |
| `authentic/quests/members/shilovillage/ShiloVillageUtils.java` | `ShiloVillageUtils.java:463` | U179 | a shard gone by the end of the crafting makes no bone key and no XP | `hygiene2` |
| `authentic/quests/members/shilovillage/ShiloVillageUtils.java` | `ShiloVillageUtils.java:482` | U179 | a pommel gone by the end of the crafting makes no bone beads and no XP | `hygiene2` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:178` | U179 | Ana gone by the end of Irena's line gives no key, stage or reward menu | `hygiene2` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:712` | U179 | a bet whose coins are gone is not stored, so it pays nothing later | `hygiene2` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:1284-1288` | U179 | desert clothes gone by the end of the undressing give no slave robes and no stage 4 | `hygiene2` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:1479` | U179 | coins gone by the end of the wait buy no bucket of water | `hygiene2` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:1512` | U179 | coins gone by the end of the wait buy no full waterskin | `hygiene2` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:1544` | U179 | coins gone by the end of the wait buy no jug of water | `hygiene2` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:1894` | U179 | a dart gone by the end of the wait gives no pineapple, darts or stage 8 | `hygiene2` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:2610` | U179 | Ana gone by the end of the wait at the stone gate gives no key, stage or reward menu | `hygiene2` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3294-3296` | U182 | rocks short by the end of the line are not taken, and the guard does not let the player out | `contentfix` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:510-528` | U188 | the mercenaries' guards search only a player holding a key, two ticks before the next line, and take each key on a draw of its own, 1 in 6 and 1 in 4, for upstream's one draw of 0 to 3, and the scene runs at Jagex's pacing: three ticks to the beating, five to the cell's line | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:1074-1089` | U188 | the guards who find a player without slave robes at the mines search only a player holding a key, two ticks before the next line, and take each key on a draw of its own, not the cell door key always; the beating two ticks after their help and the cell's line four after that, Jagex's pacing, where upstream waits three and three | `u187`, `tourist-thin` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:1236-1243` | U188 | the guards who spot a lock picked search only a player holding a key, two ticks before the next line, take each key on a draw of its own, and the scene runs at Jagex's pacing: three and five ticks | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:2010-2028` | U188 | Captain Siad's guards search only a player holding a key, two ticks before the next line, take each key on a draw of its own, for upstream's one draw, and the scene runs at Jagex's pacing: two and four ticks, the cell with the cell's line | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:2263-2275` | U188 | the guards who find a player without slave robes with Ana search only a player holding a key, take each key on a draw of its own, not the cell door key always and with no wait, and the scene runs at Jagex's pacing: two, two and four ticks | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:2469-2476` | U188 | the guards who overhear Ana search only a player holding a key, take each key on a draw of its own, and the scene runs at Jagex's pacing: two, two and four ticks | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:2682-2685` | U188 | the guards who catch a slave escaping to the desert search a player holding a key, as Jagex's did, before "Guards, guards!" | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3010-3013` | U188 | Captain Siad attacked: the attack a tick after his "Guards! Guards!", the search two after that, as Jagex's | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3024-3036` | U188 | a mercenary attacked: the attack a tick after "Guards! Guards!", the search of a player holding a key two after that, which upstream's never makes; the escape gates' guard's cell three and five ticks on | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3067-3082` | U188 | a mercenary of the cave attacked: the attack a tick after "Guards! Guards!", Ana's barrel two ticks before the search, the search of a player holding a key, and two, two and four ticks to the cell's line | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:530-551` | U190 | the way to the desert at Jagex's pacing, two ticks where upstream waits three, the water skins taken after the teleport with an empty one given back and a guard there to say so, and the cart's line "The guards move off in the cart leaving you stranded in the desert." | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3038-3055` | U190 | the attacked guards' way to the desert at Jagex's pacing, two ticks where upstream waits three, the water skins taken after the teleport, the player in the desert in the cart's line's tick | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3138-3145` | U190 | Captain Siad's guards' way to the desert from the cart at Jagex's pacing, two ticks where upstream waits three, the teleport before the cart's line, the water skins taken after it as the mercenaries' | `tourist-thin` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3092` | U190 | the guards' punishment for insulting the mercenary captain by the player's count of them in its cache, three warnings then the way to the desert, where upstream draws it | `tourist-thin` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3121-3137` | U190 | the captain's guards' way to the desert before the cart in Jagex's three shapes by that count, two ticks to the guard's first line, the grab's line as a message or the guard's, 4, 5 or a draw of 5 to 6 damage, where upstream draws the prefix, the branch and 4 to 7 | `tourist-thin` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:2108-2112` | U191 | Captain Siad, told his plans will be taken, attacks a tick after his guards' search, as Jagex's | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:1086` | U192 | the guards who find no slave at the mines send a player from stage 9 to the cave's cell at 75,3625, Jagex's tile | `tourist-thin` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3031-3056` | U192 | an attacked mercenary, captain or escape gates' guard takes the player where it stands: in the cave to the cave's cell (89,801 from its east end, 75,3625 from the rest), above ground to 89,801 at x 91 or less, else the desert | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3082` | U192 | the lift's and jail door's guards send the player to the cave's cell at 75,3625, Jagex's tile | `u187` |
| `authentic/quests/members/touristtrap/TouristTrap.java` | `TouristTrap.java:3283` | U189 | the jail door's guard is the lowest index within 4 tiles, as Jagex's | `nearnpc` |
| `authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java` | `Tourist_Trap_Mechanism.java:158` | U179 | a mining barrel gone by the end of the talk makes no Ana in a barrel | `hygiene2` |
| `authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java` | `Tourist_Trap_Mechanism.java:193` | U179 | no bronze bar held makes no prototype dart tip | `hygiene2` |
| `authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java` | `Tourist_Trap_Mechanism.java:1005` | U179 | Ana gone by the end of the lift talk sets no ana_lift, so the winch and barrels give no Ana in a barrel | `hygiene2` |
| `authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java` | `Tourist_Trap_Mechanism.java:1044` | U179 | Ana gone by the end of the wait sets no ana_cart, so the barrels give no Ana in a barrel | `hygiene2` |
| `authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java` | `Tourist_Trap_Mechanism.java:1064` | U179 | Ana gone by the end of the wait sets no ana_in_cart, so no rescue gives Ana in a barrel | `hygiene2` |
| `authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java` | `Tourist_Trap_Mechanism.java:823` | U182 | 100 coins gone by the end of the line buy no ride out with Ana | `contentfix` |
| `authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java` | `Tourist_Trap_Mechanism.java:893-901` | U187 | the cart driver's guards: the mercenary near comes, one is added at the player only when none is near, and the scene runs at Jagex's pacing to the search: "Oi" in the notice's tick, the attack two ticks on, the search one after | `u187` |
| `authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java` | `Tourist_Trap_Mechanism.java:902-909` | U188 | the driver's guards search only a player holding a key, two ticks before the next line, take each key on a draw of its own, 1 in 6 and 1 in 4, and the scene runs at Jagex's pacing: three ticks to the beating, five to the cell's line | `u187` |
| `authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java` | `UndergroundPassMechanismMap1.java:121` | U182 | rocks gone by the end of the wait give no stepping stones across the swamp | `contentfix` |
| `authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java` | `UndergroundPassMechanismMap1.java:139` | U182 | rocks gone by the end of the wait give no stepping stones across the swamp | `contentfix` |
| `authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap2.java` | `UndergroundPassMechanismMap2.java:75-93` | U182 | an item gone by the end of the wait sets no flame and gives no howl | `contentfix` |
| `authentic/quests/members/undergroundpass/npcs/UndergroundPassIban.java` | `UndergroundPassIban.java:44` | U179 | a doll gone by the end of the wait kills no Iban and gives no staff, runes or stage 8 | `hygiene2` |
| `authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java` | `UndergroundPassKardiaTheWitch.java:69` | U182 | a cat gone by the end of the wait does not open the witch's door | `contentfix` |
| `authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java` | `UndergroundPassKardiaTheWitch.java:115` | U182 | a cat gone by the end of the wait does not open the witch's door | `contentfix` |
| `authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap3.java` | `UndergroundPassObstaclesMap3.java:110-112` | U179 | an amulet gone by the end of the wait opens no chest and gives no Iban's shadow | `hygiene2` |
| `authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java` | `UndergroundPassOrbs.java:112-127` | D-resumable-crossings | the south-west passage records its crossing and step in the cache before each wait and clears it as it swings down; a login whose record names it runs it on from that step | `resumable-crossings` |
| `authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java` | `UndergroundPassOrbs.java:197` | U179 | a rope gone by the end of the wait ties nothing, so searching the stalagmite gives no rope | `hygiene2` |
| `authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java` | `UndergroundPassOrbs.java:208` | U182 | an orb gone by the end of the wait sets no orb of light | `contentfix` |
| `authentic/quests/members/undergroundpass/obstacles/UndergroundPassPuzzle.java` | `UndergroundPassPuzzle.java:59-76` | D-resumable-crossings | the trap grill records its crossing, step and grill in the cache before each wait and clears it with the last line; a login whose record names it runs it on from that step, opening the grill on the record's tile if it is there | `resumable-crossings` |
| `authentic/quests/members/undergroundpass/obstacles/UndergroundPassSmearDollOfIban.java` | `UndergroundPassSmearDollOfIban.java:38` | U182 | a conscience gone by the end of the wait sets no cons_on_doll | `contentfix` |
| `authentic/quests/members/undergroundpass/obstacles/UndergroundPassSmearDollOfIban.java` | `UndergroundPassSmearDollOfIban.java:47` | U182 | a shadow gone by the end of the wait sets no shadow_on_doll | `contentfix` |
| `authentic/quests/members/watchtower/WatchTowerDialogues.java` | `WatchTowerDialogues.java:646` | U179 | stolen gold gone by the end of Og's line gives no relic head | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerDialogues.java` | `WatchTowerDialogues.java:683` | U179 | a tooth gone by the end of the talk gives no relic base or crystal | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerDialogues.java` | `WatchTowerDialogues.java:710` | U179 | dragon bones gone by the end of the talk give no relic body | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerDialogues.java` | `WatchTowerDialogues.java:1008` | U179 | an ogre potion gone by the end of the talk gives no magic ogre potion or stage 8 | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerDialogues.java` | `WatchTowerDialogues.java:610` | U182 | fingernails gone by the end of the line lead to no stage 2 | `contentfix` |
| `authentic/quests/members/watchtower/WatchTowerGateObstacles.java` | `WatchTowerGateObstacles.java:135` | U182 | a gold bar gone by the end of the line gives no passage at the east gate | `contentfix` |
| `authentic/quests/members/watchtower/WatchTowerGateObstacles.java` | `WatchTowerGateObstacles.java:77` | U189 | the north-west gate's ogre is the lowest index within 4 tiles, as Jagex's | `nearnpc` |
| `authentic/quests/members/watchtower/WatchTowerMechanism.java` | `WatchTowerMechanism.java:183` | U179 | a relic body gone by the end of the line sets no wizard_relic_part_1, so no ogre relic | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerMechanism.java` | `WatchTowerMechanism.java:196` | U179 | a relic base gone by the end of the line sets no wizard_relic_part_2, so no ogre relic | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerMechanism.java` | `WatchTowerMechanism.java:209` | U179 | a relic head gone by the end of the line sets no wizard_relic_part_3, so no ogre relic | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerMechanism.java` | `WatchTowerMechanism.java:221` | U179 | a vial gone by the end of the line gives no empty vial | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerMechanism.java` | `WatchTowerMechanism.java:245` | U179 | an ogre potion gone by the end of the talk gives no magic ogre potion or stage 8 | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerObstacles.java` | `WatchTowerObstacles.java:126-129` | U179 | the lever without all four crystals gives no quest reward | `hygiene2` |
| `authentic/quests/members/watchtower/WatchTowerObstacles.java` | `WatchTowerObstacles.java:563` | U182 | a rock cake gone by the end of the line gives no way over the battlement | `contentfix` |
| `authentic/quests/members/watchtower/WatchTowerObstacles.java` | `WatchTowerObstacles.java:85` | U189 | the tower guard at the ladder is the lowest index within 7 tiles, as Jagex's, one 5 to 7 tiles away included | `nearnpc` |
| `authentic/quests/members/watchtower/WatchTowerObstacles.java` | `WatchTowerObstacles.java:342` | U189 | the bridge's ogre is the lowest index within 4 tiles, as Jagex's | `nearnpc` |
| `authentic/skills/agility/AgilityShortcuts.java` | `AgilityShortcuts.java:122-139, :689-700, :726-738` | D-resumable-crossings | the bridge fall and both lava crossings past their rolls record their crossing and step in the cache before each wait and clear it as they end; a login whose record names one runs it on from that step | `resumable-crossings` |
| `authentic/skills/agility/GnomeAgilityCourse.java` | `GnomeAgilityCourse.java:109` | U189 | the trainer at the second net is the lowest index within 8 tiles, as Jagex's | `nearnpc` |
| `authentic/skills/agility/GnomeAgilityCourse.java` | `GnomeAgilityCourse.java:128` | U189 | the trainer at the pipe is the lowest index within 8 tiles, as Jagex's | `nearnpc` |
| `authentic/skills/agility/WildernessAgilityCourse.java` | `WildernessAgilityCourse.java:149-162` | D-resumable-crossings | the ledge past its roll records its crossing and step in the cache before each wait and clears it as it ends; a login whose record names it runs it on from that step | `resumable-crossings` |
| `authentic/skills/cooking/ObjectCooking.java` | `ObjectCooking.java:58` | U179 | rat meat gone by the end of the wait gives no XP, tutorial step or cooked meat | `hygiene2` |
| `authentic/skills/cooking/ObjectCooking.java` | `ObjectCooking.java:86` | U179 | oomlie meat gone by the end of the wait gives no burnt meat | `hygiene2` |
| `authentic/skills/cooking/ObjectCooking.java` | `ObjectCooking.java:116` | U179 | cooked meat gone by the end of the wait gives no burnt meat | `hygiene2` |
| `authentic/skills/cooking/ObjectCooking.java` | `ObjectCooking.java:101-102` | U182 | poison gone by the end of the wait sets no Hazeel Cult stage | `contentfix` |
| `authentic/skills/crafting/Crafting.java` | `Crafting.java:691-693` | U179 | a gold bar or gem gone by the end of the wait makes no jewel and no XP | `hygiene2` |
| `authentic/skills/crafting/Crafting.java` | `Crafting.java:1011` | U179 | soft clay gone by the end of the wait makes no unfired item and no XP, and ends the batch | `hygiene2` |
| `authentic/skills/crafting/Crafting.java` | `Crafting.java:1483-1497` | U182 | a thread gone by the end of the fifth use's wait makes nothing, and the leather taken comes back | `contentfix` |
| `authentic/skills/firemaking/Firemaking.java` | `Firemaking.java:222` | U179 | a log gone during the wait puts no log on the ground to light | `hygiene2` |
| `authentic/skills/herblaw/Herblaw.java` | `Herblaw.java:407` | U179 | a vial of water gone during the say turns no bat bones into an empty vial | `hygiene2` |
| `authentic/skills/herblaw/Herblaw.java` | `Herblaw.java:726-727` | U179 | an unfinished potion gone during the say makes no empty vial from the guam or bones | `hygiene2` |
| `authentic/skills/mining/Mining.java` | `Mining.java:180` | U225 | prospecting names gold, mithril, adamantite, runite, silver and the jail rocks in Jagex's words | `sundae-small` |
| `authentic/skills/mining/Mining.java` | `Mining.java:244` | U224 | "You just found an emerald!", as Jagex's | `sundae-small` |
| `authentic/skills/mining/Mining.java` | `Mining.java:383-385` | U210 | without `batch_progression`, coal, mithril, adamantite, runite, gold, silver, copper, tin, clay and the jail rocks give ore at Jagex's chance per ore, one U[1, 256] against interp(low, high) of the level, where upstream rolls one of 128 on one linear rule for every ore | `sundae-skill` |
| `authentic/skills/mining/Mining.java` | `Mining.java:239-240` | U232 | every swing past the fatigue test draws the gem table first, on `mining-gem`, 1 in 256 or 4 with the charged dragonstone amulet, whatever the level, the ore's roll undrawn on a hit, the table's nothing "You slip and fail to hit the rock" and the batch's end, where upstream draws 1 in 200 only on a swing that got the ore and never slips | `gem-roll` |
| `authentic/skills/mining/Mining.java` | `Mining.java:338-349` | U232 | the table gives a diamond, ruby, emerald or sapphire on 2, 8, 16 and 32 of 128 and a slip on the other 70, where upstream's are 10, 20, 30 and 41 of 101 | `gem-roll` |
| `authentic/skills/mining/Mining.java` | `Mining.java:293` | U235 | on a world at Jagex's 640 ms tick a rock whose ObjectMining.xml time is upstream's own stays empty Jagex's ticks (copper and tin 10, iron 20, coal 100, gold and silver 200, mithril 400, adamantite and blurite 800, runite 2,400, clay 5), cut to base × (N − players) / N for the world's players (`respawn_population`, 1,000), the delay a tick less for the queued spawn; any other rock or world keeps upstream's seconds | `stale-click` |
| `authentic/skills/mining/Mining.java` | `Mining.java:195-196` | U236 | a swing at a rock with no mining definition, the empty rock, shows no pickaxe; the sound, the two lines and the wait are upstream's | `stale-click` |
| `authentic/skills/mining/Mining.java` | `Mining.java:193` | U238 | Family Crest's gold rock (315) takes the empty-rock path at stages 0 to 5, before Boot, where upstream's test compares the ore with the rock's id and never holds; from stage 6 on and once the quest is done it is mined | `stale-click` |
| `authentic/skills/prayer/Prayer.java` | `Prayer.java:23` | U200 | an altar's "You already have full prayer points": the prayer drain's count is kept, not started again at the level | `sundae-player` |
| `authentic/skills/smithing/Smelting.java` | `Smelting.java:106` | U179 | a steel bar gone during the waits makes no cannon ball and no XP | `hygiene2` |
| `authentic/skills/smithing/Smithing.java` | `Smithing.java:238-239` | U179 | a gold bar gone during the wait makes no golden bowl | `hygiene2` |
| `authentic/skills/smithing/Smithing.java` | `Smithing.java:247-249` | U182 | a gold bar gone by the end of a failed forge gives no experience and ends the batch | `contentfix` |
| `authentic/skills/smithing/Smithing.java` | `Smithing.java:325-331` | U226 | the anvil's line names the item without its metal, the dart tips and throwing knives in Jagex's words | `sundae-small` |
| `custom/itemactions/LeatherTanning.java` | `LeatherTanning.java:242-245` | U179 | fat gone during the wait makes no treated hide; the cow hide taken before the wait goes back | `hygiene2` |
| `custom/minigames/ABoneToPick.java` | `ABoneToPick.java:112` | U179 | a bar gone by the end of the hammering makes no cog | `hygiene2` |
| `custom/minigames/ABoneToPick.java` | `ABoneToPick.java:220-228` | U179 | components gone by the end of the talk give no Bonecrusher and no FINISHED_BONECRUSHER | `hygiene2` |
| `custom/minigames/ABoneToPick.java` | `ABoneToPick.java:685` | U179 | bones gone by the end of the grinding give no Ring of skull and no completion | `hygiene2` |
| `custom/minigames/ALumbridgeCarol.java` | `ALumbridgeCarol.java:696` | U179 | a parchment gone by the end of the writing makes no apology letter | `hygiene2` |
| `custom/minigames/ALumbridgeCarol.java` | `ALumbridgeCarol.java:338-353` | U182 | a letter gone by the end of the menu delivers nothing and sets no stage | `contentfix` |
| `custom/minigames/ALumbridgeCarol.java` | `ALumbridgeCarol.java:411-420` | U182 | boots or cape gone by the end of the talk help no tramp, and neither is taken | `contentfix` |
| `custom/minigames/ALumbridgeCarol.java` | `ALumbridgeCarol.java:469-484` | U182 | a bronze dagger gone by the end of the line sets no stage | `contentfix` |
| `custom/minigames/ALumbridgeCarol.java` | `ALumbridgeCarol.java:503-518` | U182 | a bronze longsword gone by the end of the line sets no stage | `contentfix` |
| `custom/minigames/ALumbridgeCarol.java` | `ALumbridgeCarol.java:537-550` | U182 | a bronze short sword gone by the end of the line helps no Shilop | `contentfix` |
| `custom/minigames/ArmyOfObscurity.java` | `ArmyOfObscurity.java:483-484` | U179 | a book or amulet gone by the end of the talk gives no Boomstick and no completion | `hygiene2` |
| `custom/minigames/DwarfRescue.java` | `DwarfRescue.java:71` | U179 | a teddy gone by the end of the hand-over gives no smithy note and no lava forge stage | `hygiene2` |
| `custom/minigames/estersbunnies/Ester.java` | `Ester.java:101-116` | U182 | rabbit feet gone by the end of the wait set no stage 4, and none is taken | `contentfix` |
| `custom/minigames/mumsassistant/Mum.java` | `Mum.java:117` | U179 | ingredients gone by the first hand-over give no bagel and no completion | `hygiene2` |
| `custom/minigames/mumsassistant/Mum.java` | `Mum.java:117` | U179 | ingredients gone by the first hand-over give no bagel and no completion | `hygiene2` |
| `custom/minigames/mumsassistant/Mum.java` | `Mum.java:117` | U179 | ingredients gone by the first hand-over give no bagel and no completion | `hygiene2` |
| `custom/minigames/pets/AceArcher.java` | `AceArcher.java:52` | U179 | a crystal gone by the end of the attempt gives no red crystal and leaves the NPC | `hygiene2` |
| `custom/minigames/pets/BabyBlueDragon.java` | `BabyBlueDragon.java:52` | U179 | a crystal gone by the end of the attempt gives no red crystal and leaves the NPC | `hygiene2` |
| `custom/misc/EnchantDragonstoneJewellery.java` | `EnchantDragonstoneJewellery.java:55-58` | U179 | a jewel gone by the answer to the menu takes no runes | `hygiene2` |
| `custom/misc/GrapeEmpowerment.java` | `GrapeEmpowerment.java:159-160` | U179 | a pass without its grapes or jug ends the batch with no wine and no experience | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:412` | U179 | a present gone by the end of the ripping gives no prize | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:499` | U180 | a recipient gone before the cabbage-config prize is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:544` | U180 | a recipient gone before the kitten is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:558` | U180 | a recipient gone before the swamp toad is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:573` | U180 | a recipient gone before the cabbage is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:586` | U180 | a recipient gone before the crunchies or chocolate slice is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:597` | U180 | a recipient gone before the kebab is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:604` | U180 | a recipient gone before the bread dough is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:625` | U180 | a recipient gone before the gnome spirit is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:632` | U180 | a recipient gone before the poison chalice is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:642` | U180 | a recipient gone before the pearl bolt tips is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:648` | U180 | a recipient gone before the gnome ball is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:654` | U180 | a recipient gone before the Paramaya ticket is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:665` | U180 | a recipient gone before the ship ticket is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:679` | U180 | a recipient gone before the gnome robe is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:689` | U180 | a recipient gone before the gnome hat is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:699` | U180 | a recipient gone before the gnome top is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:713` | U180 | a recipient gone before the gnome boots is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:719` | U180 | a recipient gone before the desert boots is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:729` | U180 | a recipient gone before the special curry is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:737` | U180 | a recipient gone before the gnome batta is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/Present.java` | `Present.java:750` | U180 | a recipient gone before the default-case prize is handed over gets nothing and the giver gets the present back | `hygiene2` |
| `custom/misc/TeleportStone.java` | `TeleportStone.java:28-99` | U182 | a stone gone by the end of the menu teleports nowhere | `contentfix` |
| `custom/npcs/CustomCerter.java` | `CustomCerter.java:228-229` | U173 | an exchange into a bank that cannot take the items keeps the certificates: "Your bank seems to be too full to exchange certificates into it at this time." | `reviewfix-content` |
| `custom/minigames/micetomeetyou/Death.java` | `Death.java:390` | U155 | Mice to Meet You's side-quest stage written with `set`, an Integer, which its getInt reads | `046774a` |
| `custom/minigames/micetomeetyou/Death.java` | `Death.java:396` | U155 | Mice to Meet You's side-quest stage written with `set`, an Integer, which its getInt reads | `046774a` |
| `custom/minigames/micetomeetyou/Death.java` | `Death.java:406` | U155 | Mice to Meet You's side-quest stage written with `set`, an Integer, which its getInt reads | `046774a` |
| `custom/minigames/micetomeetyou/Death.java` | `Death.java:258-319` | U182 | a pumpkin pie gone by the end of the talk sets no side-quest stage | `contentfix` |
| `custom/minigames/micetomeetyou/EakTheMouse.java` | `EakTheMouse.java:231` | U155 | Mice to Meet You's side-quest stage written with `set`, an Integer, which its getInt reads | `046774a` |
| `custom/minigames/micetomeetyou/EakTheMouse.java` | `EakTheMouse.java:312` | U155 | Mice to Meet You's side-quest stage written with `set`, an Integer, which its getInt reads | `046774a` |
| `custom/npcs/ScotRuth.java` | `ScotRuth.java:29-33` | U182 | coins gone by the end of the line open no tunnel | `contentfix` |
| `custom/npcs/ToddSandyman.java` | `ToddSandyman.java:41` | U179 | fewer than 5 logs or planks by the hand-over give no box and take none | `hygiene2` |
| `custom/quests/free/PeelingTheOnion.java` | `PeelingTheOnion.java:567-574` | U179 | clay, onions or woad gone by the end of the line make no clay, and none is taken | `hygiene2` |
| `custom/quests/members/RuneMysteries.java` | `RuneMysteries.java:185` | U179 | a talisman gone by the end of the talk gives no research package and no stage 2 | `hygiene2` |
| `custom/quests/members/RuneMysteries.java` | `RuneMysteries.java:291` | U179 | notes gone by the end of the talk give no air talisman and no completion | `hygiene2` |
| `custom/quests/members/RuneMysteries.java` | `RuneMysteries.java:317` | U179 | a package gone by the end of the talk gives no research notes and no stage 3 | `hygiene2` |
| `authentic/itemactions/EventPartyChest.java` | `EventPartyChest.java:26` | D-staff-items | an administrator's untradable item is refused the event party chest with `staff_item_partychest` off, as a player's is | `staff-command-switches` |
| `authentic/itemactions/EventPartyChest.java` | `EventPartyChest.java:41` | D-staff-audit | an untradable item put in the event party chest writes a staff row | `staff-command-switches` |
| `authentic/itemactions/SeersPartyChest.java` | `SeersPartyChest.java:25` | D-staff-items | an administrator's untradable item is refused the Seers party chest with `staff_item_partychest` off, as a player's is | `staff-command-switches` |
| `authentic/itemactions/SeersPartyChest.java` | `SeersPartyChest.java:32` | D-staff-audit | an untradable item put in the Seers party chest writes a staff row | `staff-command-switches` |
| `authentic/npcs/varrock/Reldo.java` | `Reldo.java:231` | D-staff-items | Reldo gives staff no superchisel with `staff_item_superchisel` off, as he gives a player none | `staff-command-switches` |
| `authentic/npcs/varrock/Reldo.java` | `Reldo.java:232` | D-staff-audit | Reldo's gift of a superchisel writes a staff row | `staff-command-switches` |
| `custom/minigames/CombatOdyssey.java` | `CombatOdyssey.java:340` | D-staff-audit | a developer option of Biggum's writes a staff row naming its target | `staff-command-switches` |
| `custom/minigames/CombatOdyssey.java` | `CombatOdyssey.java:390` | D-staff-items | Biggum used on a player gives a moderator no developer options with `staff_item_biggum` off | `staff-command-switches` |
| `custom/minigames/CombatOdyssey.java` | `CombatOdyssey.java:397` | D-staff-items | Biggum used on a player is not taken for a moderator with `staff_item_biggum` off, as for a player | `staff-command-switches` |
| `custom/minigames/CombatOdyssey.java` | `CombatOdyssey.java:454` | D-staff-items | Biggum's menu offers a developer no developer options with `staff_item_biggum` off | `staff-command-switches` |
| `custom/minigames/CombatOdyssey.java` | `CombatOdyssey.java:514` | D-staff-items | Biggum's fourth option runs no developer options with `staff_item_biggum` off | `staff-command-switches` |
| `custom/misc/Fluffs.java` | `Fluffs.java:27` | D-staff-items | Fluffs used on a player does nothing for staff with `staff_item_fluffs` off, as for a player | `staff-command-switches` |
| `custom/misc/Fluffs.java` | `Fluffs.java:31` | D-staff-audit | Fluffs released on a player writes a staff row naming the player | `staff-command-switches` |
| `custom/misc/Fluffs.java` | `Fluffs.java:54` | D-staff-items | Fluffs stroked by staff lists no players with `staff_item_fluffs` off, as for a player | `staff-command-switches` |
| `custom/misc/Fluffs.java` | `Fluffs.java:56` | D-staff-audit | Fluffs' list of the players online writes a staff row | `staff-command-switches` |
| `custom/misc/ResetCrystal.java` | `ResetCrystal.java:50` | D-staff-audit | a scenery reset by the crystal writes a staff row | `staff-command-switches` |
| `custom/misc/ResetCrystal.java` | `ResetCrystal.java:56` | D-staff-items | the crystal used on scenery is not taken for staff with `staff_item_resetcrystal` off, as for a player | `staff-command-switches` |
| `custom/misc/ResetCrystal.java` | `ResetCrystal.java:67` | D-staff-audit | an NPC smitten by the crystal writes a staff row | `staff-command-switches` |
| `custom/misc/ResetCrystal.java` | `ResetCrystal.java:73` | D-staff-items | the crystal used on an NPC is not taken for staff with `staff_item_resetcrystal` off, as for a player | `staff-command-switches` |
| `custom/misc/ResetCrystal.java` | `ResetCrystal.java:82` | D-staff-items | the crystal's and the superchisel's menu answers staff "Only administrators can use this command" with `staff_item_resetcrystal` off, as a player | `staff-command-switches` |
| `custom/misc/ResetCrystal.java` | `ResetCrystal.java:99` | D-staff-audit | the NPCs in view smitten write a staff row with their count | `staff-command-switches` |
| `custom/misc/ResetCrystal.java` | `ResetCrystal.java:108` | D-staff-audit | the sceneries in view reset write a staff row | `staff-command-switches` |
| `custom/misc/ResetCrystal.java` | `ResetCrystal.java:114` | D-staff-items | the crystal's option is not taken for staff with `staff_item_resetcrystal` off, as for a player | `staff-command-switches` |
| `custom/misc/Superchisel.java` | `Superchisel.java:344` | D-staff-items | the superchisel used on Reldo is not taken for staff with `staff_item_superchisel` off, as for a player | `staff-command-switches` |

## 6. Slices and order

The engine's short files stop at plugins, every one (`content-slices.md`, per file):

| Engine note's blocker | Plugin |
|---|---|
| eat (90) | `Eating.onOpInv` |
| sleeping bag (90) | `Sleeping.onOpInv`; its bytes are mostly core (`sendEnterSleep`'s captcha image, the sleep event) |
| doors (14) | `Default.onOpBound`, which is `DoorAction` |
| scenery (136) | `Default.onOpLoc` (doors, ladders); `ShantayPassNpcs.onOpLoc` (the guild bank chests); `RandomObjects.onOpLoc` (the rowboat) |
| NPC trade (202) | `GeneralStore.onOpNpc`, the body `AbstractShop.onOpNpc` |
| use on player (113) | `ChristmasCracker`, `Present`, `HalloweenCracker` |
| `::b` | `RegularPlayer.onCommand` (`RegularPlayer.java:106`); for an admin, all seven rank classes see it |
| equip (169) | `Default.onWearObj`, the body core `Equipment.equipItem` |

Only 20 of the 210 files run no plugin past the fixtures. Greedy order by files fully opened, plugin
work only:

| Slice | Plugin classes | Files open after (of 210) |
|---|---|---|
| S0 | Runtime, registry, the facade's core (player, inventory, messages, menus, cache) | 20 |
| S1 | The commands the corpus uses (`::b`, `::item`, `::removeobject`, `::unskull`, `::holidaydrop`, `::winterholidayevent`), `Default.onWearObj`, `Default.onRemoveObj` | 41 |
| S2 | `Bankers` (dialogue, `multi`, the bank), `Default.onOpBound`/`onOpLoc` (`DoorAction`, `Ladders`), `ShantayPassNpcs`, `RandomObjects`, `MagicGuildPortals` | 70 |
| S3 | `ChristmasCracker`, `Present`, `HalloweenCracker`, and `Default`'s `onAttackNpc`, `onTakeObj`, `onDropObj`, `onUsePlayer`, `onAttackPlayer` | 109 |
| S4 | Item actions: `Eating`, `Sleeping`, `DragonstoneAmulet`, `Casket`, `Bones`, `CombatOdyssey`, `EnchantDragonstoneJewellery`, `Cannon` | 126 |
| S5 | Skills and batches: `Smelting`, `Smithing`, `Thieving`, `Mining`, `Fishing`, `Woodcutting`, `WoodcuttingGuild`, `Herblaw`, `Crafting`, `SpinningWheel`, `ObjectCooking`, `Harvesting`, `DigsiteDigAreas`, the agility courses and shortcuts | 167 |
| S6 | Shops and their NPCs: `GeneralStore`, `BobsAxes`, `Auctioneers`, `BorderGuard`, `CustomCerter`, `RobinBanks`, and nine single-file shops | 186 |
| S7 | The quests and quest NPCs the corpus reaches: 40 classes, from `ShieldOfArrav` and `Waterfall_Quest` to `WatchTowerObstacles` | 210 |

The counts are exact for these groups, from `content-slices.md`'s per-file table; its greedy order
is the finer ranking inside a slice. The slices refine design §6's "skills, NPC dialogue, quests,
minigames" by what the corpus reaches first. Beyond it, 379 plugin files are dispatched by no
recording; their slices need new ITs or fuzzer input first (design §4).

**Engine prerequisites** the plugins call into: the bank interface (S1, S2), shops (S6), combat
(S3's `onAttackNpc`), the sleep screen (S4's `Sleeping`), and the view's chat and bubbles (S2, for
every dialogue). The engine agent's queue (`engine-skeleton.md` "Next") already orders them close to
this.

## 7. Status

### 7.1 What is built

| Module | Holds |
|---|---|
| `content-api` | The facade, `fastrsc.content.api.*` under upstream's names: hand-written views over the engine in `src/main/java`, the core files the codemod takes whole (ids, enums, trigger interfaces) in `src/generated/java`. The runtime, `fastrsc.content.runtime`: `Script`, `ScriptEvent`, `Registry`, `Dispatch`, `Failures`, `ContentModule` (the engine's `Content` service), `Detached` |
| `content` | Codemod output only; `content/src/main/ported.txt` lists the 471 plugin files: every class implementing a trigger the registry runs, and what they reach |
| `tools/content-tools` | `./gradlew :content-tools:port -Pport.files=<a,b>`: the codemod over those files, everything in `ported.txt` and what they reach, then the facade's stubs (`throw new UnsupportedOperationException("not built: X.m")`) for every member they use that is not built. A field upstream gives a value (an initializer that is not a constant, or a static block) is not stubbed: the run fails naming it, to be ported by hand. `-Pport.explain=<method key>` says why a method takes the script |

The server's fat jar carries `:content`, found through `ServiceLoader`; without it the core's
stand-in runs. Scripts need `--add-exports java.base/jdk.internal.vm=ALL-UNNAMED`: the jar's manifest
and the harness's JVM flags carry it.

**The registry runs every trigger the engine hands over**: `TALK_NPC`, `OP_NPC`, `OP_LOC`, `OP_BOUND`,
`USE_LOC`, `USE_BOUND`, `USE_NPC`, `USE_PLAYER`, `USE_INV`, `TAKE_OBJ`, `DROP_OBJ`, `OP_INV`,
`ATTACK_NPC`, `ATTACK_PLAYER`, `KILL_NPC`, `ESCAPE_NPC`, `SPELL_NPC`, `SPELL_INV`, `SPELL_PLAYER`,
`PLAYER_RANGE_NPC`, `PLAYER_RANGE_PLAYER`, `SPELL_LOC` (the engine's `SpellDef`, viewed as the facade's),
`COMMAND`, `WEAR_OBJ`, `REMOVE_OBJ`, `TIMED_EVENT`, `USE_OBJ` (53, the ground item and the inventory item,
ItemUseOnGroundItem.java:80). Its boot line, `content: <conf>: the registry runs [...]; the core's stand-in the
rest; waiting for {}`, waits for no class.

A trigger with a walk-to action (an NPC, a location, a boundary, a ground item, a player) passes it to
the plugin task, as `handlePlugin`'s four-argument form does; the inventory, drop, kill, spell, escape
and range triggers pass none.

**Failures.** Upstream logs a throwing block and goes on as if it did not block
(PluginHandler.java:214-216), and a throwing plugin is over (PluginHandler.java:256-275), an `Error`
as well, which `Method.invoke` hands over as an `InvocationTargetException` (:209, :259). Both are
kept. With the test capability on, `Failures` also logs each with its trigger, class, exception and
top frames, because a facade gap that throws a `NullPointerException` instead of "not built" would
otherwise pass as upstream's rule:

    grep "block threw\|plugin threw" <log-dir>/embedded*.log

A "not built" refusal and `Script.End` are rethrown, so a stub fails the replay loudly. The boot line
names the conf; with `--jobs 1` the logs' boot lines come in the order of the files given.

**The engine's side** (`server/`), for the lead's merge:
- `action/Content.java`, the SPI: the plugin census with the drawn hashes, the engine's handlers, and
  the plugin classes the engine implements itself (`TestSetup`). `CoreTriggers` stays as the
  fallback for every trigger the registry does not take. `Content.Engine.dataRoot` is the data root,
  for the language bundles (`I18NService`, `<dataRoot>/conf/server/languages`).
- `action/Triggers.java`: every trigger above hands over through the seam. A talk passes no walk-to
  action, as `NpcTalkTo.java:71` calls the three-argument `handlePlugin`. `USE_INV` is content's
  addition, from `player/ItemUse.java` (91, `ItemUseOnItem.java:14-63`).
- `event/PluginEvent.java` runs a task every tick until it is done; `WalkToAction` records the
  running and the last executed action, which a plugin's start checks.
- Menus and the bank screen are player state (`MenuHandler`, `accessingBank`, both in the digest).
  Every packet but the seven of `Packets.KEEPS_MENU` cancels an open menu first; 116 answers it; the
  resets close menu (252) and bank (203); logout runs `resetAll`, its packets dropped behind the confirm.
- `player/BankPackets.java`: 212, 22, 23, 24, 26, 27 and 28 (presets saved and loaded, in the digest).
  199: the certificate and note toggles and the batch cancel.
- `Items`' operations are public, `equip` takes upstream's client-update flag; `Mob.content`,
  `WorldObject.content` and `GroundItem.content` cache the facade's views, `Mob.attributes` is
  upstream's attribute map; `Actions.interruptPlugins` is the content's hook;
  `ViewUpdater.objectsInView` takes any mob. `GameWorld.placeItem` and `registerItem` split
  `dropItem`, as upstream's `new GroundItem` and `World.registerItem` are two steps.
- `Player.clientLimits` keeps the login packet's limits whole (`ClientLimitations`), which content
  reads (`maxDialogueOptions` sizes a crafting menu). `Player.click` is mirrored into the facade's
  field at a plugin's entry and back at its exit, as both sides write it.
- `combat/Combat.CombatEvent` is public, with its attacker, defender and `resetCombat`, for the
  facade's `CombatEvent` view.
- `Player.preferredLanguage` is set at login. `GameWorld.questComplete` is content's hook for the
  fixture's `::testreset ... done`, which completes each quest through its `handleReward`
  (`TestSetup`). The registry runs the engine's own plugins as scripts too (`Script.ofEngine`), so a
  reward that waits (`LegendsQuestSirRadimusErkle.handleReward`) pauses the fixture as the
  reference's plugin task pauses; their failures fail the tick. An `OpBound` tele point runs after the
  default, as `GameObjectWallAction` does. `GameServer.call` names the game thread's failure.
- The fat jar's manifest is `Multi-Release`: log4j-api's `LogManager.getLogger()` (as the plugins' `Quest.java:11`
  has it) finds its caller only through the `StackWalker` variant.

**Loading** follows `PluginHandler.initPlugins` (PluginHandler.java:68-121), class by class in load
order: a minigame and a quest are registered with the world, a registrar's `init` runs, and a shop
plugin's shops join `World.getShops()`, each registered with the engine (`GameWorld.registerShop`),
which adds its `ShopRestockEvent` there, in load order among the boot's events. The census
(`PluginCensus`) lists every class the loader acts on, in jar order: the trigger classes, and the
minigames, quests and registrars with no trigger (the two custom quests and `QuestRewardRegistrar`, which
draw no hash). The registry makes and loads each as it comes, so a quest takes its jar place in the world's
quest list and the registrar's `init` runs at its own (`PluginOrderTest` checks the trigger-less three). A
plugin's static initialiser runs at boot (`Present`'s `DropTable`), so a stub reached from one fails every
boot.

**The facade** has 295 stubs that throw "not built" (a member whose whole body is the refusal; 365 at
`96fe42d`, 434 at `aac9f28`, 526 at `d3f3e77`, 654 at `8aae8fc` by the same count) and 19 refusals inside built members that name
the piece not built (a branch no recording reaches; 20 at `aac9f28`). Beyond S2's:
- the `Use*`, inventory, drop, take, attack, kill, spell, escape and range triggers'
  `ScriptContext` interactions (player, ground item, inventory) and batches (`setBatch`, the
  execution flag, the batch's end);
- items: catalog ids held per facade item, `Item.equals` (identity hash kept), the four-argument
  constructor, ground items as views, the inventory's `full` with its ground drop, the bank's `add`,
  `remove`, `contains`, `countId` and `hasItemId`, the worn fallback of `hasCatalogID`;
- definitions: fishing, mining, cooking and perfect cooking, woodcutting rates, crafting, smithing,
  gems, herbs and herb seconds, unidentified herbs, Combat Odyssey's tiers and tasks (`org.json`);
- formulae: production (`calcProductionSuccessful`, the legacy roll), gathering success, burning
  food, good wine, drop tables with the valuable-drop message;
- the player and the world: upstream's values for the public fields (`MAX_FATIGUE`,
  `MEMBER_MESSAGE`, `click`, `preferredIcon`, the world's event fields), `doGate`,
  `boundaryTeleport`, a non-teleport `setLocation`, sprites, `sendBox`, the walking queue's
  `finished`, `removeSkull`, `npcYell`, `canReceive`, `changeloc` with a replacement id,
  `addobject`, `addnpc` (all four, through the engine's `registerNpc`), `Npc.remove`,
  `Npc.setChasing`, `Mob.getCombatEvent` as a view, `Entity.isNpc` and `isPlayer`, an owned
  `GameObject`, `Mob.getUUID` (a version-4 UUID made on first use by a generator of the facade
  world's own, as `ResetCrystal` prints one), `Mob.damage` for a player (through the engine's
  `Combat.damage`, whose death is the engine's), `World.unregisterItem` and `GroundItem.remove`,
  `RuneScript`'s `give`, `ifheld` and `remove`, `MySqlGameLogger` as a sink.
- the runtime: a plugin asked for again after a cancelled menu replaces the first owned plugin
  talking to an NPC (PluginHandler.java:276-291), for ported and engine plugins alike.

Built over the engine's seams since:
- **Shops**: the facade's `Shop` is a view of the engine's (`fastrsc.server.model.Shop`), made as the plugin
  makes it, so the plugin's own field and the shop the trade packets act on are one; `setAccessingShop`,
  `accessingShop`, `resetShop`, `ActionSender.showShop`, `RuneScript.openshop`. Buying, selling, the prices,
  the stock's moves and the restocks are the engine's (`Shops`, `Shop.restock`).
- **Spells**: `EntityHandler.getSpellDef(Spells)`, a `SpellDef` view per engine definition,
  `SpellHandler.checkAndRemoveRunes` (the magic cape's roll the engine's) and `finalizeSpell`, through
  `Content.Engine.spells`.
- **Events content makes**: `GameTickEvent` is an engine `GameEvent`, so the store holds, de-duplicates
  (by class and owner) and runs it in its owner's slot as any other; `DelayedEvent` (milliseconds to
  ticks rounded up), `SingleEvent`, `SingleTickEvent`, `ImmediateEvent`, `RestartableDelayedEvent`;
  `GameEventHandler.add`, `remove`, `hasEvent`, `getEvents(type)` and `getEvents()`, which lists content's
  events only (every caller looks for one of content's types).
- **Skills**: a mob's (`Skills` over the engine's levels; an NPC's are the four the engine keeps, and a
  skill past them is refused), `setLevel` with the stat resync (`PlayerStatRestore.tryResyncStat`, the
  NPC's `npcStatSet`) and the prayer points, `subtractLevel`, `normalize`, `decrementLevel`,
  `getMaxStats`, the magic and prayer skills; the world's skill table (`Server.getConstants().getSkills()`,
  with upstream's short names); `addstat`, `substat`, `healstat` (with `HEALSTAT_ON_CURRENT_STAT`),
  `setCurrentLevel`, `isstatup`.
- **NPCs**: `damage` (the engine's `Combat.damage`), `getLevel`, `getLoc`, `teleport` and `setLocation`
  (the engine's move), `changenpc`, `delnpc`, `getNpcById`, `displayNpcTeleportBubble`,
  `cure` (the engine's `Poison.cure`), `initializeTalkScript` (an `ImmediateEvent` that dispatches `TalkNpc` through the registry, which the
  facade's `World` holds for content's own dispatches).
- **The world**: `getRegionManager`, `Region.getGameObject` over the engine's regions, `Entity.getRegion`,
  `withinRange90Deg`, `sendPlayerOnBlackHole`, certers (`EntityHandler.getCerterDef` over the engine's
  definitions), `Formulae.failCalculation` (its one draw on the script's stream), the cupboards,
  chests and generic closes, `createGroundItemDelayedRemove`, `Point`'s areas, `returnLocationName` and the
  Jagex coordinates.
- **The player**: the bank's `get`, `size`, `canHold` and `getRequiredSlots`, the multi-item
  `CarriedItems.remove` (its equipment branch refused with the tab), `Inventory.getLastIndexById(id)` and
  `hasInInventory`, the database id (and so `getID`), rank and invisibility tests, `getStaffName`,
  `getIcon`, `getIconAuthentic`, `isLoggedIn`, `isJailed`, `isRemoved`, the client version tests,
  `sendMemberErrorMessage`, `setPrayerStatePoints`, `resetCombatEvent`, `ActionSender.sendMessage` with
  a sender and a colour string; the quest-stage helpers,
  `ifbankorheld`, `parseBoolean`, `concat`, `resetGnomeBartending`.
- **Since the merge of `main` at `b8f284e`**: the auction house (`World.getMarket`, a view of the engine's
  `Market`, null without `spawn_auction_npcs`; `sendOpenAuctionHouse` and the collection, the bankers' and
  `Bank.quickFeature`'s included); the equipment tab (`Equipment.add` and `remove` over `Items.equipmentAdd`
  and `equipmentRemove`, the engine item's identity standing for upstream's item id; every
  `updateWornItems`; `sendEquipmentStats` with a slot sends that slot alone); `Npc.getBehavior().retreat()` and
  `npcWalkFromPlayer` (the `GameWorld` hooks); `setLevelTo` and `setExperience` with the max-skill write; the
  coloured server message (`mez`'s colour codes); `Region.getPlayers`; an NPC's every skill (the `kept`
  refusals gone); the skill table's short names from the engine's; the holiday drop's purpose.
- **Events**: the holiday drop's `HourlyEvent` (whole seconds of the world's clock) and `HolidayDropEvent`
  (on `holiday-drop`, the world); `UndergroundPassMessages` (`underground-pass-messages`, the player); the
  cannon's `FireCannonEvent` (`cannon-damage`, the player; the targets from the client's NPC list in its
  order, the clockwise sort, a projectile of type 5 that allows several in flight), with
  `isCannonEventActive`, `setCannonEvent`, `resetCannonEvent`, and the engine's every reset stopping it
  (`Player.cannonEvent`, `Actions`); `GameStateEvent` (Sheep Herder), whose swallowed failures rethrow a
  refusal. Every event content makes keeps the plugin stream it was made under, else draws on
  `event:<name>` of its owner (`@npc` for an NPC's), as the reference's `rngContext` has it; a draw off the
  task (`Detached.random`, `getRandom` with no script) takes the running event's stream
  (`Detached.drawIn`, around the engine's new `GameEvent.invoke`), and is refused outside one.
- **RuneScript**: `setvar`, `setcoord`, `playercoord`, `addobject`, `ifworn`, `ifnearnpc`, `ifnearvisnpc`
  (the engine's `canReach`), `nodefault` (a flag upstream never reads), `ifstatabove`, `ifvar`, `addnpc`,
  `teleport`, `npcattack`, `delnpc`, `ifrandom`, over `ScriptContext.getInteractingCoordinate` and
  `getInteractingPlayer`.
- **Where the transport leases go next**: `ActionSender.sendPlayerOnTutorial`, `Functions.doWallMovePlayer`,
  `Player.getSocial` (one per player; the global friend's add and the tutorial's notice of global chat, the
  friend's update as the engine sends it at login), `Npc.isChasing` (the engine's aggro state),
  `Player.getDeaths` (the engine's `pkDeaths`, unsaved), `AggroEvent` (its constructor runs the aggro scripts).
- **Elsewhere**: an NPC content makes (`new Npc` with a radius or a box, `World.registerNpc`,
  `unregisterNpc`), `Mob.walk` for an NPC (the engine's `Pathing.walk`), `CarriedItems.shatter`,
  `getWornItems`, a player's `getCombatLevel`, the firemaking definitions, `Formulae`'s web, cactus, log, pot,
  golden item, gem, herb and rare rolls; the cure poison and antidote protections; `Functions.mez`, `doTentDoor`, `completeQuest`;
  `World.today` (the reference's stand-in for `LocalDate.now()`) and `sendWorldAnnouncement`; `StaffLog` as
  a dropped row; `Inventory.add`'s notices of a missing definition and a restricted item; the item
  definition's wieldable, noteable, untradable, required skill and melee bonus (armour and the aim twice).
- **The engine's side, on this branch**: a gnome baller's tackle check (`NpcAi`, its unscaled combat timer;
  the tackle itself still refuses), Rowdy's aggro and start script, BlackKnight's aggro yell, an event-rank player told of an item
  past `restrict_item_id` (`Items.inventoryAdd`), a projectile's chosen de-duplication, the cannon event on
  the player, `GameEvent.invoke`, and the census of every class the loader acts on. Since the full-suite sweep:
  the melee hit's damage clamped before its sounds (`Combat.inflictDamage`, CombatEvent.java:249-253), the
  reference's `castdebug` line (`Combat.castDebug`, reference SpellHandler.java:1815-1845), `SilverlightEffect`
  either way round (`CombatScripts`), the shapeshifter's retreat on config 46 only (`NpcRetreats`), and the
  login's holiday drop notice over `GameWorld.holidayDropOccurring`, which content sets (`WorldEntry.send`).
- **Since the full-suite sweep**: `USE_OBJ` in the registry; `sendMiniGameComplete` with `World.getMiniGame`;
  `convertToTitleCase`; `Areas.getArea` and `Area`'s name and `inBounds`; `isInBank` (the bank screen's field);
  `getCombatTimer`; `Inventory.remove` unequipping a wielded item first; the fletching definitions over the world
  image's; `Path` for an NPC, `WalkingQueue.setPath`, an NPC's `setLocation`, `Npc.killedBy` (the engine's death);
  `sendAppearanceScreen`; `PRIDE_MONTH` with June of game time, as the engine's config frame decides it;
  `PlayerAppearance`'s colours and sprites and `PlayerSettings.setAppearance` over the engine player's fields.
- **For the explorer corpus** (`b62470c93-b5794460b-explorer.zst`, §7.2): Fishing Trawler whole (`FishingTrawler`
  on the `fishing-trawler` stream of its boat, `World.getFishingTrawler`, the trawler's frames, the engine's
  `fishingTrawlerLogout` hook at a logout); `ItemLoc`, a ground item made from one (`GameWorld.placeSpawn`) and its
  `getLoc` and `getDef`; `Server.getDatabase()` with `queryLoadPlayerData` and the item spawns' writes as dropped rows;
  poison (`Mob.startPoisonEvent`, `PoisonEvent` as a view of the engine's `Poison`, the `poisonEvent` attribute);
  `Damage` and `UpdateFlags.setDamage`; `Bank.getItems` as a live view; `Point.furthestWalkableTile`;
  `ViewArea.getItemsInView` and `getGroundItem`; `Region.toString` and the entities' `toString`s; the commands' player
  members: `tellCoordinates`, `save` (not at a logout), the combat style, the suspicious flag, `resetScenery`
  (`World.getSceneryLoc` from the world image), the party invite (its accept refused: the engine's parties are not
  reached), `getSessionPlay`, the OpenPK points, mutes on the game clock, summons and the return from one,
  `exitMorph`, `speakTongues` (the engine's `Chat.speakTongues`, public chat and private messages garbled), the
  invisibility and invulnerability toggles (the engine's view and combat read the cache keys),
  `PlayerSettings.getPrivacySetting`; `Mob.resetFollowing`, `isLain`; `DataConversions.getDateFromMsec`, `dateFormat`
  and `speakTongues`; `Rng.scope` and `Scope` (a player's purpose stream); the packet filter as a view of the
  engine's (`Server.getPacketFilter`, the IP bans and mutes, the logged-in counts and their recount);
  `ActionSender.sendOnlineList`. The engine's side: `GameWorld.queueSave` (a save `Logins` queues once per player and
  kind, as the login executor's set holds it), `packetFilter`, `placeSpawn` and `fishingTrawlerLogout`;
  `Player.speakTongues` with `Chat.speakTongues` in public chat and private messages; `PacketFilter.recalculateLoggedIn`;
  the blink walk (`Walking.step`).
- **For the explorer's command files and its newer recordings**: a negative damage splat (`::hp` raising the hits,
  Admins.java:1370; the engine's `Mob.NO_DAMAGE` is "none", as -1 was); `ActionSender.showBankOther` (the engine's
  `Items.showBank` over the items given); `Player.checkEquipment` and `checkEquipment2` (Player.java:1047-1171, the gear
  the max levels miss taken off, a worn item that stays dropped through the drop trigger); `Player.killedBy` (the engine's
  death); the PID shuffler (`Server.getPidShuffler`, a view of the engine's `PidOrder`), with `SHUFFLE_PID_ORDER`, its
  interval and `PIDLESS_CATCHING` read live from content's config, which its commands set in play (`GameWorld`'s
  suppliers); `Server.getPlayerService` (`savePlayerCache`: the cache's stores, then the engine's save of the player);
  `Server.submitSql` over the engine's `SqlLane` (§7.3.19) with `GameDatabase.playerIps` and `linkedPlayers` over the
  store's characters; the bank PIN's entry (`showbankpin`: the custom keypad, or the five-option menus) and `setbankpin`,
  `removebankpin`, `changebankpin`, `validatebankpin`'s check, on the engine's login lane; `getObjectHarvestingDef`;
  `ActionSender.sendInventory`; `World.hasNpc`; `Player.getParty` and `PartyInvite.accept` over the engine's parties (a
  `Party` view per party, `PartyPlayer` per member, loot and experience sharing switchable, and the loot share in
  `GroundItem.belongsTo`, GroundItem.java:107-117; `HpUpdate` and `UpdateFlags.setHpUpdate`); `Server.getGameUpdater`
  (the engine's player and NPC appearance updates for one viewer at once, a new view epoch first, as `::playertalk` and
  the yo-yo send them between setting a chat line and taking it back); `Player.getKillCache` (upstream's `HashMap` order
  rebuilt from the ids, refused where two ids share a bucket); `setFreezeXp` and `toggleFreezeXp`;
  `GameDatabase.queryLoadPlayerData` by name and `playerIdFromUsername` over the store's row (a character online gives
  its login's date; a `like` wildcard or a quote is refused); `PlayerService.retrievePlayerInventory` and
  `retrievePlayerBank`; the four privacy toggles over the engine's `WorldEntry.setPrivacySetting`, which the privacy
  packet shares; `Social.isFriendsWith`, `isIgnoring` and `toggleGlobalFriend`; the packet filter's connection counts;
  `Server.now`, `getClockOrigin` and `getServerStartedTime`; `getCastTimer`, the QoL and cert opt-outs, receipts,
  `setPreferredLanguage`, `getCurrentLogin`, `getDaysSinceLastLogin`, `setFatigue`, `getLastIP`, `Mob.getLastMoved` and
  `isUnregistering` (a player's); a chat line taken back (`setChatMessage(null)`); `StringUtil.convertLongToShortDuration`;
  `ChatLog` (a row made and dropped); the NPC loot events (`NpcLootEvent`, `HourlyNpcLootEvent`: the spiral of
  spawns, the prize drawn on the reference's `npc-loot-event` stream, its killer's loot through the NPC's death
  listeners); `UsernameChange` up to its abort for a character online (the rename itself is not built);
  `RandomUsername` on the reference's `random-username` stream; the database's `playerExists`,
  `getProperUsernameCapitalization` and `banPlayer` over the store; `Player.addSkull` and `setChangingAppearance`;
  `Server.getDiscordService` (null unless a Discord webhook or bot is configured); `DataConversions.hashToUsername`;
  `HourlyResetEvent` (counting what it would reset; putting scenery back is not built). The engine's side: the reference's `tearDownCannon` (reference TestSetup.java:735-749;
  cannon keys with no cannon at the tile leave the world as it is); a logout keeps the kitten's and the gnome ball's
  attributes (Player.java:2754-2760); an auto-created account's creation IP is the login's (reference
  LoginRequest.java:219); `GameWorld.onlinePlayer`, the online lookup by hash the facade's database reads; an NPC's
  death listeners (Npc.java:371-373); a save's quest points recounted from the completed quests and set on the player
  (GameDatabase.java:817, §7.3.22).
- **`World.delayedSpawnObject` forcing a full block** (World.java:189-198), as a depletable fishing spot respawns
  (Fishing.java:376-393, `fishing_spots_depletable`, Coleslaw): the respawned object's tile takes `FULL_BLOCK_C` in the
  engine's collision (`Collision.set`) whatever its definition, as upstream's tile does (`DelayedSpawnObjectTest`, with
  `-Pfastrsc.dataRoot`).
- **The other "not built" members** (`notbuilt2`, corpus `b62470c93-<commit>-facade`, `tools/rerecord`'s `Members`):
  - possession and Lain (`setPossessing`'s event per call, none stopped, U117; `becomeLain` serial by
    `World.getNextPlayer` or random by `getRandomPlayer` on the reference's `random-player` stream; `resetLain`,
    `isLain` as upstream's, U118), chat routed to what a moderator possesses, the moderator's blink resetting it, and
    the possessor shown with no equipment; `Mob.isBusy` and `setBusy` on the engine's flag, `setCombatTimer` on the
    game clock, `walkToEntityAStar` with upstream's `AStarPathfinder` (the bankers' walk home, Npc.java:1143-1145) and
    the engine's walk when it finds no path; `isUnregistering` and `setUnregistering` of an NPC;
  - the scenery morph (`::becomenpc logg` and `kenix`: a scenery that moves with its player, on every walk, teleport,
    respawn and logout move, through `GameWorld.sceneryMorphWalk`); `toggleDenyAllLogoutRequests` (`::stayin`, read by
    `canLogout` on the game clock); `canUsePool` and `secondsUntillPool` on the game clock; `setLastTileClicked`
    (the engine's `lastTileClicked`, in every blocking mode); `skipTutorial` with the tutorial's items
    (`skip_tutorial_gives_items`); `setClientVersion` (`::setversion` between 38 and 69, the generator switched on the
    same frames; a version of no family is refused, design §2, U116);
  - the outbound packets `SEND_OPENPK_POINTS_TO_GP_RATIO`, `SEND_YOPTIN` (69 only), the Ironman mode and interface, the
    progress bar's removal; `World.getRandomPlayer` and `getNextPlayer`; the skill capes' and enchanted crowns' rolls
    (`cape-<skill>`, `crown-<name>` per wearer) and the crowns' charges; `TimePoint`, `ObjectRemover`,
    `WalkingQueue.getNextMovement`, `Path.addDirect`; `Functions.bankpinoptout`; `AppearanceRetroConverter` (the
    engine's map); `Formulae.isF2PLocation`; `StringUtil.isIPv4Address` and `isIPv6Address`;
  - the packet filter's IP bans and mutes (`ipBanHost`, `ipMuteHost` and their reloads, over the engine's
    `packetFilter`; `cleanIdleConnections` answers 0, its body disabled upstream, SuperModerator.java:760-774);
    `DiscordService` (ops's: each call an event for the engine's sink, which `DiscordWebhooks` posts; staff commands
    reported by the engine's `Commands`; the JDA bot refused); the wine fermentation (`WineFermentation`, ported, on the engine's
    `changeZone` where `fermented_wine` is on); the empty shared plugins `PlayerDeath`, `PlayerLogin`, `PlayerLogout`
    and `ServerStartup`, ported so no plugin upstream loads is left unported;
  - fixed against the new recordings: a denied logout tells staff who deny logouts how to stop
    (LogoutRequest.java:16-18, Logout.java:16-18); a scenery morph is taken back at logout (World.java:876);
    `World.getPlayers` by index, as upstream's list iterates (EntityList.java:101-107), not the engine's join order
    (`::onlinelist` after a relogin, explorer round four's `skull`); an item spell takes off the worn item it leaves
    (SpellHandler.java:811-813, round four's `magic`);
  - `World.getWorldLoader` and `WorldLoader.loadWorld` (`::reloadworld`), built with the collision kept: the map
    files' landscape read again and every scenery and boundary's collision written onto it (design §2, U120,
    `ReloadWorldTest`); no recording, the reference's embedded reload being its own (design §2).

- **The staff tools and server control** (`notbuilt1`):
  - **The database** (`WorldDatabase`, every `GameDatabase` member): its lookups answered on the game thread from the
    world's `StaffIndex` (every character of the realm by id: name, group, ban, login and creation IPs, login date,
    skill total, the two mute keys), loaded at boot and kept by the world's logins, saves, renames and staff writes,
    so none waits for the store (design §7). Names compare as the reference's SQLite compares them: `LIKE` with
    ASCII case folding, `%` and `_` as wildcards and no escape (so `SQLUtils.escapeLikeParameter`'s backslash is a
    character), `LOWER(a) = LOWER(b)`, the first match by id. Writes go to the store on its lanes, waited for in
    lockstep and test mode. A statement SQLite cannot run (an `UPDATE` or `DELETE` with a `JOIN`: the offline bank
    and inventory removals, `::ipmute`'s lift, a mute-all's update) runs as MySQL runs it (upstream-bugs U110). The
    offline item removals name the slot `retrievePlayerInventory` or `retrievePlayerBank` handed the item out from;
    those loads give the plugin's ticks back until the store answers, live, and wait in lockstep and test mode.
    `getPlayerLoginData` keeps the password in the store: `queryCopyPassword` copies the account it names. The
    SQL pool's work reads the store, as upstream's SQL thread reads its database.
  - **Moderation:** `Player.toggleDenyAllLogoutRequests` (`::stayin`), `jail`, `release` and `setJailed`,
    `setIronMan`, `setIronManRestriction`, `getIronManRestriction`, `ActionSender.sendIronManMode` and
    `sendIronManInterface` (ActionSender.java:2473-2487); `World.getRandomPlayer` (the reference's `random-player`
    stream), `getNextPlayer` and `unregisterPlayer`; the packet filter's `clearAllIpBans`, `clearAllIpMutes` and
    idle-connection sweep; `CommandHandler.handleCommandString`.
  - **Server control** (`Server`): `closeProcess`, `shutdown`, `restart`, `getTimeUntilShutdown`, `getName`,
    `refreshWebsocketSSLContext`, over the engine's `Countdown` (the system update's event, Server.java:169-194,
    :981-1049; the daily shutdown, DailyShutdownEvent.java). `GameEventHandler.buildProfilingDebugInformation`
    (`::serverstats`), `DataConversions.formatBytes`, `StringUtil.isIPv4Address` and `isIPv6Address`.
  - **The word filter** (`MessageFilter`, its 13 members, over the world's `WordFilter`).
  - **The game logs** (`MySqlGameLogger`, `Query`, `ChatLog`, `GenericLog`, `StaffLog`): each row to the world's
    `GameLogWriter`, upstream's tables in Postgres (backbone.md, "The game logs"). The quest's and minigame's
    live-feed rows and the valuable drop's are written here; the engine writes chat, private messages, global chat,
    trades, abuse reports, the shops', pickups', telegrabs' and sleep words' lines and the other live-feed rows.
  - `::possess` (`Mob.setPossessing`, notbuilt2's) is built, and so is `DeathLog`'s row, the engine's
    (`Death.DeathLog`). Of Discord, the webhooks are built and off, and the bot is refused at boot
    (`docs/deploy.md`). `::cleanidle` answers that it is disabled, as upstream's does (SuperModerator.java:762-765).
  - Replayed: corpus `b62470c93-85b8b88-staff`, 14 of 14 CLEAN. The explorer's round-four `staff` flow
    (`b62470c93-6886bd7ff-explorer4`, `staff` on all four confs: jail and release, the mutes and the refused chat and
    private messages, the appearance screen, a forced sleep) matches to tick 128, where `::possess` stops it.

### 7.2 Slices, replayed

`rrec verify` against the content jar, SAVED compared:

| Slice | Files | Clean | Not clean |
|---|---|---|---|
| S0 | 20 | 20 | |
| S1 | 21 | 21 | |
| S2 | 29 | 24 | 5, all at the engine's NPC that steps off the tile of the player talking to it (core): `WornGearIT` `[uranium].23` and `.28`, `HolidayItemsSwarmIT#a_new_runner_reconciles_the_durable_intent_without_replaying_it` `[uranium].83` and `[coleslaw].199`, `QuickBankIT#bank_stops_deposit_and_withdraw[uranium].40` |

S2's files, clean: `ColeslawShantayJailRecoveryIT` (.145, .147, .148, .165), `ShantayJailRecoveryIT`
(.38, .45, .56, .80), `GuildBankChestsIT` (.150, .160), `ShantayTraderIT` (.37, .43), `PkCampStairsIT`
(.26, .31, .39, .47), `MarketDoorDiamondIT` (.19, .128), `QuickBankIT` .32, `TickSyncSwarmIT` .69,
`CrossMapWalkIT` .10, `CombatTrainerFoodUpgradeIT` .2, `SharkBotEatsCakeIT` .48, `TestResetWornIT` .166.

**The whole corpus** (210 files), at `df4199a`'s jar (main merged at `b8f284e`), as at `a591cf4`'s: **210
clean**, every one with SAVED compared, 0 diverged, none stopped; no "block threw" or "plugin threw" line, and
no event's swallowed failure logged. The nine past the
last sweep: the holiday drop (`HolidayDropSmokeIT` .124, .17), the cannon (`CombatOdysseyIT` .107),
`changeleveldown` (`QuestItemSourcesIT` .210), the auction house (`ColeslawAuctionIT` .88,
`ColeslawAuctionCollectIT` .91, `ColeslawAuctionOrdersSwarmIT` .93) and the equipment tab's slots
(`WornGearIT` .25, .171).

At the commit after `313c22b` it was 201: those nine stopped at the facade (4) and the engine (5). At `2989115` it was 188: 9 files stopped at the shop screen and the cupboards, which are clean now, and the
merge of `main` ended the kill divergence (`BatchingIT` .99, `NecromancerKillIT` .132) and built the spells
`RingLineColeslawIT` .143 and .153 needed.

**The exit corpus** (`ce5a5ce4c-78edf7901-exit.zst`, 226 files with the combat-camp and transport sweeps,
recorded with `jars/ce5a5ce4c.jar`), at `df4199a`'s jar: **226 clean**, every one with SAVED compared, 0
diverged, none stopped, the logs as quiet. At `cc1e48f` it was 201 clean and 25 stopped. Past the last sweep:
the four `CombatCampSweepIT` leases (the cure poison protection, the retreat), the nine the shakeout corpus
shares, and all twelve `TransportEntryIT` leases, 18 to 37 thousand ticks each. On their way the leases
passed `changeleveldown`, `getRandom`, a gnome baller's check, `mez`, `setcoord` and `teleport`,
`doTentDoor`, `doWallMovePlayer`, the underground pass messages, Rowdy, BlackKnight's yell through
`AggroEvent`, the tutorial's end (`sendWorldAnnouncement`, `sendPlayerOnTutorial`, the global chat notice),
`getDeaths`, and the fixture's restricted-item notice, whose absence was this round's one divergence
(§7.3.12). Intermediate sweeps: at `a591cf4`'s jar 214 clean and the twelve leases stopped, each further on.

**The full-suite corpus** (`7ef722825-8c2855b8b-full.zst`, 1,078 files, 820,387 ticks, recorded with
`jars/7ef722825.jar`). First sweep at `86714f0`'s jar (`content` with `main` merged): **990 clean, 49 diverged, 39
stopped at a refusal**, none refused at boot. Its 88 non-clean files by first stop:

| Cause | Kind | Files | Fixed in |
|---|---|---:|---|
| A PvP attack on a walking player starts no fight on the tick the reference's does (`PkInterceptIT#locksAsSoonAsTheServerWould`, Uranium's `pidless_catching: true`) | engine | 16 | `d6d6d84` |
| `USE_OBJ` not in the registry: the pot on flour, a tinderbox on logs on the ground, Gertrude's kittens (Cook's Assistant 4, Mice to Meet You 3, `WoodcuttingIT` 2, Prince Ali, Gertrude's Cat) | registry | 11 | `0937dac` |
| `Player.isInBank`, A Bone to Pick's timed-event block | facade stub | 11 | `9708c20` |
| The login's holiday drop notice while a `HolidayDropEvent` runs (`HolidayDropSweepSwarmIT` 8, `LumbridgeCarolV2SwarmIT` 1) | engine seam | 9 | `0ef0b19` |
| `Path`, `WalkingQueue.setPath`, an NPC's `setLocation`, `Npc.killedBy` (Sheep Herder) | facade stub | 6 | `cdb79ed`, `9708c20` |
| `PRIDE_MONTH` read as the bare key: the make-over mage's cape branch on Coleslaw (Peeling the Onion 4, `MakeoverIT` 2) | facade config | 6 | `974c630` |
| `Inventory.remove` of a wielded item (Vampire Slayer 4, Legends 1) | facade refusal | 5 | `9708c20` |
| `StringUtil.convertToTitleCase` (Tourist Trap 3, Legends 1) | facade stub | 4 | `9708c20` |
| `Areas.getArea` (Underground Pass) | facade stub | 4 | `9708c20` |
| `Player.sendMiniGameComplete` (Bar Crawl 2, Mage Arena 2) | facade stub | 4 | `0937dac` |
| The fletching definitions (`WoodcuttingIT` 2, `BatchCancelIT` 1) | facade stub | 3 | `570f503` |
| The shapeshifter's bear and spider retreat on every config, not config 46 only (Witch's House) | engine | 2 | `bdc4526` |
| The reference's `castdebug` line for a damage spell (`PreArmIT`) | engine | 2 | `12d51a2` |
| `ActionSender.sendAppearanceScreen` (`MakeoverIT` on Uranium) | facade stub | 1 | `974c630` |
| `SilverlightEffect` (Demon Slayer) | engine | 1 | `405354c` |
| The workman a pickpocket holds (`NPC_OP`) skips his roam at tick 1230 where the reference's draws it (`DigsiteV2IT#completes_from_scratch`) | engine | 1 | `49c98cb` |
| The pre-tick pass's `04` lost at a client close (`GrandTreeDeliberateStrandIT` .156, known) | harness | 1 | with the hygiene agent |
| `LegendsQuestV2IT#completes_from_scratch` .16, outside the contract (known) | none | 1 | |

By kind: facade 44 (38 stubs and refusals, 6 the config), registry 11, engine 31, harness 1, outside the contract 1.
No codemod gap showed. Past the first stop, three more causes showed:
- the melee hit's damage clamped to the NPC's hits before the sounds, as `inflictDamage` reassigns it (engine,
  `15045da`): 6 A Bone to Pick leases and the Vampire Slayer swarm;
- `PlayerAppearance` and `PlayerSettings.setAppearance` (facade, `a2fd9a8`): Peeling the Onion's ogre, 4;
- the player who uses an item on the herded sheep the tick it arrives beside him faces it in fastrsc and not in the
  reference (engine, `49c98cb`, the cause Digsite's workman shares, §7.3.18): 3 Sheep Herder leases
  (`completes_from_scratch`, the fourth sheep, the swarm).

**After the fixes**, at `bdc4526`'s jar: the 88 files give 66 clean, so **1,056 of 1,078 clean**, SAVED compared on
every one. The 22 left: the PvP catch 16, Sheep Herder's face 3, Digsite's held workman 1, the harness gap 1, the
Legends file outside the contract 1. That Legends file now matches the recording to tick 100,106, past the
reference's own replay (whose plugin thread overflows between 99,911 and 99,946): fastrsc's continuations do not
overflow. The shakeout and exit corpora stay 210/210 and 226/226 on the same commits' jar. `rrec verify --jobs 1`,
a heap of 1536m; the sweep took 69 minutes.

**The engine's last three**, at `49c98cb`'s jar: **1,077 of 1,078 clean**, SAVED compared on every clean one. The PvP
catch (§7.3.17), Sheep Herder's face and Digsite's workman (§7.3.18) replay clean, and the harness gap with them:
`GrandTreeDeliberateStrandIT` .156 is clean with the harness at `150bf98`, which makes a client close after its login
answer, both before tick k, after tick k's pass. The one left is the Legends file outside the contract, at the same
tick 100,106. The shakeout and exit corpora stay 210/210 and 226/226, SAVED compared on every file. `rrec verify
--jobs 1`, a heap of 1536m; the full sweep took 43 minutes.

**The explorer corpus** (`b62470c93-b5794460b-explorer.zst`, 40 files, 120,885 ticks: Uranium's chunks 0 to 39 of the
bot's `CoverageExplorerIT`, recorded with `jars/b62470c93.jar`; its README). First sweep: 25 clean, 15 stopped at a
refusal. Now **32 clean**, SAVED compared on each: all 31 batch files (talk to every NPC, both NPC commands, every
scenery, boundary and inventory verb, the use pairs, Fishing Trawler whole on `talk-010`) and `cmd-g1-002`. The other
eight are the long command files, one chunk of every command at one rank each (555 to 2,000 cases, 1,374 to 7,340
ticks), and each stops at a refusal, past every command before it:

| File | Ticks | Stops at tick | At |
|---|---:|---:|---|
| `cmd-g1-001` | 7,340 | 871 | `::hp 10 5`: a damage update below 0, which the engine's (`Player.damageUpdate`, -1 for none) cannot hold |
| `cmd-g2-001`, `cmd-g3-001` | 2,051, 1,982 | 674 | `::bank` of a player: `ActionSender.showBankOther` |
| `cmd-g5-001`, `cmd-g7-001` | 1,447, 1,374 | 761, 688 | `::currentstat`: `Player.checkEquipment` |
| `cmd-g8-001` | 1,670 | 995 | `::check`: `Server.submitSql`, the staff's database queries |
| `cmd-g9-001`, `cmd-g10-001` | 1,590 each | 1,105 | `::kills`: `Server.getPlayerService` |

On their way the command files passed the commands' player members of §7.1 ("For the explorer corpus"), and one
divergence of the engine's, fixed: a player content set to blink (`::blink`) walked where upstream puts it at its
path's end at once (`Walking.step`, WalkingQueue.java:81-87). Past the stops, by a scan of what the remaining commands
reach: the player service, the database's queries, Discord, the PID shuffler, the NPC appearance updates, parties'
members and the kill cache.

The same jar replays the corpus the same way twice (two sweeps of one jar gave the same 210 results).

**Throwing blocks.** The reference replays all 210 files clean and logs no "Error while handling
shouldBlockDefault plugin" line, so no block throws in upstream over this corpus. The content jar's
runs log no "block threw" and no "plugin threw" line either: every facade gap the corpus reaches
fails as "not built".

Since the harness's long-run fix (`b11bcdd`) one `rrec verify` takes the whole corpus; the counts are
single runs, `--jobs 1`, a heap of 1536m.

Tests: `:content-api:test` (22; `PluginOrderTest` matches the reference's `CommandTrigger` order at
all 202 boots and lists the trigger-less classes the loader acts on, `StreamRandomTest`, `PointTest`,
`ScriptTest`, `DelayedSpawnObjectTest` with `-Pfastrsc.dataRoot`), `:server:test` (134 with `-Pfastrsc.dataRoot`), all
green.

Diagnosing: `rrec verify --reference <the recorded jar>` writes both dumps and names the differing
field. The corpus's jar (sha256 `ecd3a7f1…`) is
`fastrsc-reference/.worktrees/rng-streams/server/build/embedded/openrsc-server-embedded.jar`.

### 7.3 What the port corrected

1. **Public fields need upstream's values.** Fields generated before the tool refused initialised
   ones read Java's defaults (`MAX_FATIGUE` 0, `MEMBER_MESSAGE` null, `click` 0, which broke the
   fishing progress bar). The tool cannot see a field its constructor assigns, so each facade field is
   checked against upstream's declaration and constructor by hand. A field core also writes
   (`Player.click`) is mirrored at a plugin's entry and exit; one core sets from the login packet
   (`ClientLimitations`) has to be kept by the engine.
2. **Off-task calls.** A call to a method that takes the script from code with no task (a block, an
   event's callback) is rewritten to pass `Detached.NO_SCRIPT`, for plugin methods as for core ones;
   a helper treats a null script as no task (`Functions.delay` returns).
3. **Boot runs plugin code.** Static initialisers run when the registry loads the classes, so they
   are part of every slice's facade.
4. **Content draws only where upstream does.** The digest lists every engine stream drawn from, so
   a value upstream takes from outside the world's streams (`UUID.randomUUID`'s `SecureRandom`)
   comes from a generator of the facade's own; drawn from an engine stream it put a row in `rng`
   that the reference never has.
5. **Engine citation.** The engine's `runDropEvent` cites `Mob.java:228-237`; upstream's lines are
   1228-1237.
6. **A generator is a draw too.** The call graph seeds "draws" at the callers of the draw helpers, so
   `DataConversions.random(script, …)` takes the script, but `DataConversions.getRandom()`, which returns
   the generator itself, is never given it: its 45 calls in 20 files (`getRandom().nextInt(…)`,
   `nextBoolean()`) take none, and it stays a stub. Fixed in the codemod: `getRandom` is in
   `SCRIPTED_CORE`, every ported file was re-run (27 changed, only at those calls), and the facade's is a
   `java.util.Random` over the script's `Stream` (`StreamRandomTest` checks its values and draw counts
   against the stream's own). The exit corpus's `TransportEntryIT` leases pass it with the RNG rows agreed.
7. **A shop is one object.** A shop plugin keeps its shops in fields and hands the same objects to
   `getShops` and `setAccessingShop`, so the facade's `Shop` holds the engine's from construction rather
   than copying stock: the restock and the trade packets act on what the plugin holds.
8. **Short skill names.** Upstream shortens only the authentic table's Woodcutting (to Woodcut,
   constants/Skills.java:239); the retro table keeps the long name (:222). The engine's `SkillTable` now
   holds the short names, and the facade's table takes them from it.
9. **An inherited field is not a missing one.** The facade's `GameTickEvent` is the engine's `GameEvent`,
   whose `running` is upstream's; the facade tool sees only a type's own members, so every run added a
   shadowing `running` stub. The tool now names inherited members (`Facade.INHERITED`).
10. **A swallowing core class hides a refusal.** `GameStateEvent`'s tasks catch and log every exception
    (GameStateEvent.java:78-86, :101-114), so a "not built" inside a state would end the event quietly. The
    facade's rethrows `UnsupportedOperationException`, as the engine's events do.
11. **An off-task draw.** A call that takes the script, made from an event's body, passes
    `Detached.NO_SCRIPT`; a draw there read the null script's stream and threw a
    `NullPointerException`, which an event's catch would log and pass. Such a draw now takes the running
    event's stream, the reference's `rngContext`, and is refused outside one.
12. **The fixture's notices.** Past the stops that hid it, `TransportEntryIT` `lease4[uranium]` and
    `lease6[uranium]` diverged at a `::testreset` that gives an item past `restrict_item_id` (1531 over
    1289): upstream tells an event-rank player "World doesn't allow itemid …" (Inventory.java:104-110). The
    engine's `inventoryAdd` refused the item silently; it now sends the notice.
13. **A config field can be computed.** `PRIDE_MONTH` is the key and June of the clock as the config loads
    (ServerConfiguration.java:756); the facade's reflective fill took the key alone, so on Coleslaw, whose conf sets
    it, the make-over mage asked about the cape of inclusion in November. It is the only field upstream computes
    from more than its key and a default.
14. **A trigger the engine hands over is not one content runs.** `USE_OBJ` reached the core's stand-in, which knows
    the blocked items but runs no plugin, so the pot took no flour and a tinderbox lit no logs on the ground,
    silently: the stand-in's "taken as blocked" looked like a plugin that did nothing.
15. **Data tables can be conditional.** Upstream's retreat table adds the shapeshifter's forms only for config 46
    (Retreats.java:88-93); the engine's flat table had them everywhere.
16. **A variable reassigned mid-method.** `inflictDamage` clamps `damage` to the NPC's hits for the damage record,
    and the sounds after read the clamped value (CombatEvent.java:249-253), so a hit on an NPC at 0 hits sounds as a
    miss. The engine clamped only the record.
17. **A distance can be an int.** `Point.getDistancePythagoras` truncates the root (Point.java:408-410), and
    `AttackHandler`'s both-moving test compares that with `max_pvp_melee_attack_distance` (AttackHandler.java:94-107).
    The engine compared the exact root, so at sqrt(5) with no pidless offset (2.24 against 2) an attack only reset the
    attacker's path where the reference's chased and caught: the 16 `PkInterceptIT` leases.
18. **A default plugin is still a plugin.** Every 50 activity (2 a step, 5 a periodic save) upstream fires
    `CatGrowthTrigger` (Player.java:1950-1958), kitten or not; with none carried `Default.onCatGrowth` runs, does
    nothing, and ends its script, and a script that ends as its player's only plugin clears the player's NPC
    interaction and the NPC's player (ScriptContext.java:411-430). Queued by the previous tick's step, it runs ahead
    of a plugin the walk-to queues this tick, which has not started yet, so it lets that interaction go: Sheep Herder's
    player does not face the sheep in `updatePosition` (Player.java:2425-2436), and Digsite's pickpocketed workman
    roams on his timer instead of being held, as `Npc.updatePosition` holds an NPC only while its player is set
    (Npc.java:945-975). The engine fired the trigger only with a kitten carried, as a refusal; it now goes through
    the seam, and the registry runs `CatGrowth` (`Dispatch`).
19. **Work off the game thread comes back as events.** `::check` hands a lambda to the SQL pool, which reads the
    database and adds `ImmediateEvent`s from its own thread (PlayerModerator.java:119-273); the reference's recording
    answers at T + 1. The engine's `SqlLane` runs such work between ticks (on the game thread in lockstep, on a worker
    live) and hands the events it added to the store once it is done, in order, so they run in the next event pass.
20. **A config field is state.** Upstream's commands write config fields in play (`SHUFFLE_PID_ORDER`,
    `PIDLESS_CATCHING`, Event.java:222-232, :1416-1437), which the tick reads; the engine read its immutable config, so
    the facade's write never reached it. The engine now reads the three through suppliers content installs. The
    facade's other written fields (`MAX_PLAYERS_PER_IP`, the Discord and monitor settings, the baby mode level, the
    tutorial skip) are still copies no engine code reads.
21. **A fixture's oracle is the reference.** The port of `tearDownCannon` refused cannon keys with no cannon; the
    reference looks up the scenery at the keys' tile and unregisters only a cannon there, so the explorer's
    `cannon_x = cannon_y = 1` fixtures pass. Its auto-create, likewise, stores the login's IP as the creation IP, which
    `::check` reads, where the port stored "0.0.0.0".
22. **A save writes back.** `querySavePlayerData` stores `calculateQuestPoints`, which also sets the player's points
    (GameDatabase.java:817, Player.java:1401-1410). The engine saved its running count, which after
    `::completeallquests` differed from the reference's saved total; no tick's digest showed it, only the SAVED row.
23. **A stub inside content's `catch (Exception)` is a divergence, not a stop.** `::becomenpc`'s lookup catches
    everything (PlayerModerator.java:1193-1231), so the facade's refusal of `setNpcAppearance` became the reply
    "Could not find an npc named" where the reference transforms the player. A first divergence at a catch-all is
    worth reading for a swallowed `UnsupportedOperationException`.

### 7.4 Next

1. **The full-suite corpus's last one** (§7.2) is the Legends file outside the contract. The PvP catch (16), Sheep
   Herder's face (3) and Digsite's workman (1) were the engine's (§7.3.17, §7.3.18); the replay driver's lost `04`
   (`GrandTreeDeliberateStrandIT` .156) was the harness's (`150bf98`).
2. **New recordings.** What the content port builds next is verified only by recordings that reach it (§7.6), so
   ITs or fuzzer input over the unverified paths come first.
3. **The engine's gaps content reaches beyond the corpus**: a gnome baller's tackle itself (`NpcAi`'s `TACKLE`
   state; the check is built), the aggro scripts still refused (MonkZamorak, Salarin, SkeletonMage), PK
   deaths saved across a relog (`Player.getDeaths` reads the engine's unsaved count), the missing-definition notice
   of `Items.inventoryAdd` (it names the item's database id), `Mob.setExperience` for an NPC, duels.
4. **Beyond the corpus**, by inventory call counts: the 295 stubs and 19 refusals, among them `GameStateEvent`'s
   notify links, a player's `Path`, the bank PIN, parties, clans and the social commands. Most of the rest are
   commands (`Server`'s database, Discord and packet filter, the staff logs' readers).
5. **A block's draws.** A `block*` method runs under the plugin's stream in the reference; the facade's
   blocks pass no script, so a draw there is refused (the inventory lists none that draws).
6. **The explorer** replays 178 of 178 (§7.5). What it does not reach is §7.6's; the other four confs and
   multi-client flows are the next recordings.

### 7.5 The explorer corpus, replayed

**The corpus:** `b62470c93-b5794460b-explorer.zst` (its README), every chunk of the bot's `CoverageExplorerIT` and
`ColeslawCoverageExplorerIT` plans, recorded with `jars/b62470c93.jar`: 178 files, 89 a world, 761,952 ticks, 646 MB
stored. It holds the 40 files above (38 of them; `cmd-g5-001` and `cmd-g7-001` were re-recorded once the explorer's
step moved a blinking player) and 140 new ones: Uranium's quest stages and three coverage-guided sections (commands
with real arguments, crafting with its tools, int cache-key stages), and all of Coleslaw. Each of the 178 replays
CLEAN into the reference's own jar, SAVED compared, and no index line has an ASYNC or unscoped record
(`docs/coverage.md`, "The explorer").

**At `bf6b950`'s jar** (`explorer2`, `main` merged with fixes2's work in it): **143 of 178 clean**, SAVED compared on
each, Uranium 75 of 89 and Coleslaw 68 of 89; the first 40 files give 32, as above. Before the merge, at `96fe42d`'s,
Uranium gave 68. Every non-clean file, by its first stop:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| `Functions.setbankpin`: a banker's bank PIN option, on a world with `want_bank_pins` | facade stub | 4 | Bankers.java:139, Gundai.java:73 | Coleslaw `talk-002`, `-003`, `-007`, `-010` |
| `ActionSender.showBankOther`: `::bank` of a player | facade stub | 4 | Moderator.java:70-71, :977 | `cmd-g2-001`, `cmd-g3-001`, both worlds |
| `Player.checkEquipment`: `::currentstat` | facade stub | 4 | Event.java:182-183, :1183, :1196 | `cmd-g5-001`, `cmd-g7-001`, both worlds |
| `Server.getGameUpdater`: `::playertalk`, and the yo-yo's tricks | facade stub | 3 | Admins.java:182-183, :2223; Yoyo.java:82-90 | `args-001` (`::playertalk $self explorer`), both worlds; Coleslaw `inv-003` (item 1496) |
| `Server.submitSql`: `::check`, a player's other characters | facade stub | 2 | PlayerModerator.java:91-92, :119 | `cmd-g8-001`, both worlds |
| `Server.getPlayerService`: `::pair`, the Discord token saved through the player service | facade stub | 2 | RegularPlayer.java:100-101, :1226 | Uranium `cmd-g9-001`, `cmd-g10-001` |
| `Player.getKillCache`: `::kills`, on a world with `npc_kill_list` | facade stub | 2 | RegularPlayer.java:98-99, :1148 | Coleslaw `cmd-g9-001`, `cmd-g10-001` |
| `ActionSender.sendInventory`: batched fletching's inventory refresh (`batch_progression`) | facade stub | 2 | Fletching.java:216, :296 | Coleslaw `use-006` (item 280 on 381), `use-007` (637 on 669) |
| `World.hasNpc`: Kolodion's fight checks his NPC still stands | facade stub | 2 | MageArena.java:304 | `cachestage-001`, both worlds |
| `EntityHandler.getObjectHarvestingDef`: Coleslaw's harvesting | facade stub | 1 | Harvesting.java:330 | Coleslaw `loc-005` (scenery 1243 at 725,468) |
| `::hp 10 5`: raising the hits sends a damage of the current minus the new, below 0, which the engine's update (`Player.damageUpdate`, -1 for none) cannot hold | facade refusal | 2 | Admins.java:162-163, :1370 | `cmd-g1-001`, both worlds |
| fastrsc's `::testreset` refuses to take down a placed cannon (`TestSetup.tearDownCannon`, `cannon_x` and `cannon_y` set); the reference's fixture stops its event and removes the object | harness | 6 | fastrsc-reference `TestSetup.java:735` (a harness plugin at `b62470c93`, not upstream) | `quest-002` (the cannon base set up, Dwarf Cannon complete), `quest-011` and `quest-012` (their `+cache` cases set the keys with no cannon), both worlds |
| The logout save stores 0 for the kitten's and the gnome ball's keys (`PlayerTick.java:255-257`); upstream stores the session's attributes (Player.java:2755-2760), which `KittenState` keeps (KittenState.java:60-61) | engine | 1 | Player.java:2755-2760 | Uranium `quest-013` at tick 5,230, its logout, a kitten carried at Gertrude's Cat stage 2: `kitten_hunger` 4 against 0, `kitten_loneliness` 5 against 0 (digest `players.cache`) |

By kind: facade 28 (26 stubs, 2 the negative damage), harness 6, engine 1; no registry entry is missing, nothing is
outside the contract, and no codemod gap showed. §7.2's table names `::kills` for Uranium's `cmd-g9-001` and
`cmd-g10-001`; on Uranium `npc_kill_list` is off, so `::kills` falls through and the stop is `::pair`, the next
command (the stack ends in `pairDiscordID`).

**Where the stops leave the corpus.** The 16 command files stop between ticks 674 and 1,129 of 1,592 to 7,481, so most
of each rank's commands are not yet replayed past; the fixture's cannon stops three quest files of each world, the
first at tick 61. Fixing a cause above opens the rest of its files, and they may show more. `rrec verify --jobs 4`, a
heap of 1536m, `--reference jars/b62470c93.jar`: Uranium's 89 files took 7 minutes, Coleslaw's 4.

**At `5f01e53`'s jar** (fixes3, `main` merged at `37c77f8`): **174 of 178 clean**, SAVED compared on each, Uranium 87
of 89 and Coleslaw 87 of 89. Every cause in the table above is fixed (the negative damage as `Mob.NO_DAMAGE`, the
fixture's cannon as the reference's `tearDownCannon`, the logout keys from the attributes, each stub built), and the
command files ran on past them through `::check`'s SQL pool, `::freezexp`, `::releasename`, `::removeformername`,
`::skull`, `::npcevent` and `::chickenevent`, `::resetevent`, `::ban` and `::unban`, `::offensivename` and the
quest commands, which showed two more causes: the SAVED quest points (§7.3.22) and the rename's random name, drawn
on the reference's `random-username` stream. The four left, by first stop:

| Cause | Kind | Files | Where |
|---|---|---:|---|
| `::becomenpc bob`: `PlayerAppearance.setNpcAppearance` refused inside the command's `catch (Exception)`, so the reply is "Could not find an npc named" where the reference transforms the player (§7.3.23) | facade stub | 2 | `cmd-g1-001`, both worlds, ticks 5,016 and 5,038 |
| `::shootme 3`: a `ProjectileEvent` whose caster is an NPC (the engine's projectiles have a player caster only) | facade stub, engine | 1 | Coleslaw `args-001`, tick 205 |
| `::npcrangeevent 3 3`: `RangeEventNpc`, an NPC ranging an NPC (`Mob.setRangeEventNpc`) | facade stub, engine | 1 | Uranium `args-001`, tick 212 |

The same jar replays the shakeout corpus 210 of 210, the exit corpus 226 of 226, the 235 corpus 131 of 131 and the
full-suite corpus 1,077 of 1,078 (the Legends file outside the contract, at tick 100,106 as before), SAVED compared on
every clean file: 1,818 of 1,823 in one `rrec verify --jobs 4` run, a heap of 1536m.

**Upstream bugs, flagged (none is a dupe, rollback or race).** The reference's own logs over this corpus show plugin
exceptions a player's input causes; `PluginHandler` logs each (PluginHandler.java:261-266) and the plugin's script ends
where it threw, so fastrsc must end the same way, and §7.7 is where one is proposed as a deviation:
- reachable by any player: `::leaveparty`, `::shareloot` and `::shareexp` outside a party (RegularPlayer.java:83, :779,
  :796, a null party), `::claninvite` outside a clan (:537), `::joinclan` with no name (:768, `args[0]`), `::g` with no
  text (:669);
- by staff only: `::language` with one argument (:467 reads `args[1]`), the NPC commands and Development's
  `::points`, `::protodarts` and `::fishingrate` given a name where they parse a number;
- kept as upstream's, not crashes: the NPC loot event's stop event calls its own `stop()`, not the loot event's
  (NpcLootEvent.java:170-176), and `::chickenevent` hands the loot event a lifetime in milliseconds that it multiplies
  again as minutes in `int` (HourlyNpcLootEvent.java:46, NpcLootEvent.java:156, :170);
- reached only from the explorer's fixture states, not checked as reachable in play: Ernest the Chicken's levers read
  before their keys exist (ErnestTheChicken.java:216), `arrav_gang` stored as a flag where Shield of Arrav reads an
  int (ShieldOfArrav.java:81), the Mage Arena's `kolodion_stage` read unset (MageArena.java:75), the tutorial's
  instructors at stages they do not expect (CommunityInstructor.java:55, :79, MagicInstructor.java:80), a drink
  whose item the plugin's re-read does not find (Drinkables.java:31-33).

**At `83746ee`'s jar** (fixes4): **178 of 178 clean**, SAVED compared on each. The four are the engine's now: a
player's appearance impersonating an NPC (`NpcAppearance`, the nearest-colour mapping of PlayerAppearance.java:58-238,
checked against the reference's own by `NpcAppearanceDifferentialTest`), projectiles from any mob (`Projectiles`,
ProjectileEvent.java:77-177), and `RangeEventNpc` as `NpcRanging`. Past them the command files ran on through
`::npcrangeevent2`, `::npcfightevent` (`Functions.npcattack` of an NPC by an NPC), an NPC's combat level and style,
`::freezexp`'s quest experience passed on, the stat restore's line, and `::pair`, whose `savePlayerCache` writes the
cache alone (PlayerService.java:430-441; the engine's whole save recounted the quest points, 0 against 7). The same jar
replays the shakeout corpus 210 of 210, the exit corpus 226 of 226, the 235 corpus 131 of 131, each 196–203 corpus 49
of 49 and the full-suite corpus 1,077 of 1,078 (the Legends file, at tick 100,106), SAVED compared on every clean file.

**Upstream bugs the fourth batch met**, kept as upstream's but the last but one:
- `RangeEventNpc` never shoots. Its damage is `RangeUtils.doRangedDamage` of the event's player owner, null for an NPC,
  which throws (RangeEventNpc.java:88, RangeUtils.java:233-234), so the event ends in `GameTickEvent`'s catch having
  only faced its victim; an NPC victim it cannot reach fails earlier, cast to a player (:54, :61); its third branch
  repeats the second's test and never runs (:65-68). Upstream has no NPC that ranges or casts at a mob in play.
- `::becomenpc` makes an NPC for its definition and never registers it (PlayerModerator.java:1206): it stays in the
  region at (0, 0), sent to any view in range each tick as removed and added again, and its stat restoration event
  (Npc.java:137) runs for good, one more each use.
- `::shootme` reads its damage from `args[2]` and its type from `args[3]` (Admins.java:2539-2554), so any second
  argument throws, and it refuses unless an NPC 11 stands near the shooter, which it never uses (:2529-2533).
  `::npcrangeevent` reads the shooter's tile before its null check, throwing for a shooter not found, and its victim is
  always an NPC 11 (Admins.java:2579-2580).
- A login by a former name keeps the request's name hash (LoginRequest.java:182, :196): upstream's "already logged in"
  tests the name typed (:244-245), so the account a former name leads to can log in a second time while online, a
  possible dupe, and the per-IP count it adds under that name (:289) is never taken back. fastrsc keeps the count but
  tests the account it logs in, as its one session per identity requires (design §2's deviation for a second login,
  §8).
- `BallProjectileEvent`'s `action` replaces its parent's without calling it (BallProjectileEvent.java:13-17), so the
  "benignprojectile" attributes set between two players are never cleared (BenignProjectileEvent.java:23-26, :36-41);
  nothing reads them.

**Round three** (`b62470c93-7c00a2508-explorer3.zst`, its README; `docs/coverage.md`, "Round three"): the explorer's
plans on Preservation and Cabbage, part of OpenPK's, the `kill` and `stats` sections on all five confs, and 15
multi-client flows on each: 287 files, 958,553 ticks, recorded with `jars/b62470c93.jar`. Each replays CLEAN into
the reference's own jar twice, SAVED compared.

**At `4f53fb2`'s jar** (`main`): **242 of 287 clean**, SAVED compared on each: Preservation 100 of 106 and Cabbage
98 of 106 (every one of their 182 plan chunks), OpenPK 22 of 39, Uranium 12 of 18, Coleslaw 10 of 18. Every
non-clean file is a flow or an OpenPK chunk; by its first stop:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| The OpenPK points option, interface option 13: parsed on every world, ignored unless `want_openpk_points` | handler not built | 5 | InterfaceOptionHandler.java:93-95, :738-1026 | `points`, all five confs, tick 3 |
| `Player.unregister`: `::unban` of an online player logs it out, as banned for 0 minutes, before it tests the time | facade stub | 5 | Moderator.java:94-95, :1191-1196; GameDatabase.java:467-469 | `other-2`, all five, tick 296 (`::unban explorerb`) |
| A worn item traded away is unequipped first, with its appearance (no equipment tab) | facade refusal | 3 | PlayerTradeHandler.java:383-384, :407-408 | `trade` on Uranium, Preservation and OpenPK, ticks 100-101 ("a worn sword traded") |
| `Player.getGlobalBlock`: `::g` on a world with `want_global_chat` | facade stub | 4 | RegularPlayer.java:642-648 | OpenPK `cmd-g1-001`, `-g2-`, `-g3-`, `-g8-` (ticks 5,395, 1,372, 1,372, 1,093) |
| `ActionSender.showPointsToGp`: OpenPK's points store | facade stub | 3 | PointsStore.java:74 | OpenPK `talk-001` to `-003` (NPCs 51, 82 and 185, which answer with the points store on OpenPK) |
| An item past the client's `maxItemId` drops to the ground with "Your client could not receive …" | facade refusal, engine | 3 | Inventory.java:115-120 | OpenPK `stats-001` (the fixture's item 1335, tick 543) and `items` (tick 4) refused; `talk-011` diverges at tick 515 (`players.inv`, `ground`): fastrsc puts NPC 821's item in the pack |
| Joining or making a clan or a party flags the player's appearance; fastrsc sends no appearance update | engine | 7 | Player.java:3622-3625, :3639-3642 | `clan` on Coleslaw, Cabbage and OpenPK (tick 29, the clan made); `party` (tick 9) and `partykick` (tick 6) on Coleslaw and Cabbage |
| The abuse report's reply, "Thank-you, your abuse report has been received.": fastrsc sends none | engine (handler) | 5 | ReportHandler.java:59-74 | `social`, all five, ticks 78-86 (a report of b) |
| A duel request at the flow's "while trading" step: the reference leaves explorerc's duel recipient unset (-1), fastrsc has it 0; not visible to a client | engine | 5 | PlayerDuelHandler.java:57-61, :79-116 | `duel`, all five, ticks 251-302 (digest `players.interaction`) |
| `::follow` naming another player: the reference's embedded-only test command (teleports to the target once it is more than ten tiles away), not upstream's | harness | 5 | the reference's Admins.java:251, :288-297 at `b62470c93` | `other-1`, all five, ticks 1,169-1,183 (`players.pos`, a `SEND_WORLD_INFO` fastrsc does not send) |

By kind: facade 23 (15 stubs or unbuilt handlers, 8 refusals or the item limit's divergence), engine 17, harness
5. No registry entry is missing and no codemod gap showed; every plan chunk of the two live confs is clean.

**Replaying mixed confs in one JVM.** fastrsc keeps one skill table per JVM, and `rrec verify` shares a loaded
server across the files on one data root, so a run holding OpenPK's files (no Runecraft, no Harvesting) beside
Cabbage's or Coleslaw's (both, on the same custom data root) failed four files at INIT ("a second skill table in
one JVM"); the reference's own dump in that run threw the same way (`Skill enum already initialized with a
different skill set`, Skill.java:92 at `b62470c93`). `--fresh-loaders` replays each file on its own load, as the
numbers above do; the four replay clean.

**Upstream bugs this round met**, kept as upstream's (for the user; none is fixed silently):
- **A coin mint on OpenPK, by any player.** A points amount of 2^29 or more makes its experience, four times it,
  wrap an `int` (InterfaceOptionHandler.java:747-748 and each option's like it), and every check passes: the amount
  is tested only for being negative (:740), the wrapped value against the experience held and the cap
  (:965-990). A reduce of 536,870,912 grants that many points, wraps the skill's experience negative and adds
  715,827,882 Hits experience (:752-753, :760); converting them gave the flow 134,217,728 coins at the conf's ratio
  of 3 (:930-961). Only where `want_openpk_points` is on (OpenPK; none of the four live confs).
- **A self-kick by any party member** (Coleslaw, Cabbage): a party made with the create option has no name
  (InterfaceOptionHandler.java:511-527), so an invite to it hands a null name to the invitation's packet
  (PartyInvite.java:142, ActionSender.java:2429-2434, PacketBuilder.java:166-167); `PayloadProcessorManager.processed`
  catches the exception and returns false (PayloadProcessorManager.java:167-168), and the inviter is unregistered for a "Malformed packet!"
  (Player.java:2518-2525).
- **`::clankick` throws for every clan member** (Coleslaw, Cabbage, OpenPK): it asks `Clan.isAllowed(3, …)`, which
  reads the fourth entry of a three-entry settings array (RegularPlayer.java:565, Clan.java:219), so no member can
  kick by command.
- **A sub-option the custom parser has no case for** (points, clan, party and auction options, and the interface
  index itself: PayloadCustomParser.java:878-879, :911-912, :934-935, :964-965, :1000-1001) switches on a null and
  throws out of the parse. `Server.guardPlayer` skips the rest of that player's tick — its walk-to actions, its
  events, its movement — and its later packets wait for the next tick; three in a row unregister it
  (Server.java:668, :673-685). Any player on any custom-client world, the four live confs among them; it touches
  only the sender's own tick.
- by staff only: `::unban` of an online player logs it out as banned (above); `::quickauction` on a world without the
  auction house (Admins.java:1199, ActionSender.java:2296, a null market; Preservation's spawned auctioneers too,
  Auctioneers.java:58, :106, :123); `::fishingrate` on a spot with no fishing definition (Development.java:834);
  `::npcrangeevent` and `::npcfightevent` with no such NPC near (Admins.java:2581, :2612);
  `::debugregion`, `::robe` and `::becomenpc` short of arguments (Development.java:765, PlayerModerator.java:840,
  :958);
- reached only from the explorer's fixture states: an NPC more than eight tiles outside its walk box throws on
  every random walk (`random(low, high)` with low above high, Npc.java:1126-1127, DataConversions.java:493-494; 488
  times, the explorer's spawned NPCs), and a Kolodion form nobody summoned throws when attacked
  (MageArena.java:808).

**At fixes5's jar** (`27d6564`…`4c68be0`, on `hardening` at `7435f08`): round three's corpus **286 of 287
clean**, SAVED compared on each, its five confs mixed in each `rrec verify` run, without `--fresh-loaders`. The one
left is OpenPK's `points`, at tick 133 by design: its reduce of 2^29 points is refused (design §2). At the base, 252
were clean: the clan and party appearance and the item limit were fixed on the way. The rest, by cause:
- **The points options:** `Points`, upstream's `handlePoints` (InterfaceOptionHandler.java:738-963) with its
  checks (:965-1026), each option's two point counts (Player.java:3084-3092, ActionSender.java:481-485) and
  `checkEquipment`; the points store's screen (`showPointsToGp`, ActionSender.java:468-471). The custom parser read
  an amount after a preset (14 to 18), which reads none (PayloadCustomParser.java:998-1017), a fastrsc bug;
  `MalformedDifferentialTest` now reads every interface option and sub-option through both parsers.
- **`Player.unregister`** is the engine's request (Player.java:972-978); **`getGlobalBlock`** the cache's key, 1
  without one (Player.java:3193-3198).
- **A worn item traded away** is taken off first, with no click, and its owner's appearance flagged a tick on
  (PlayerTradeHandler.java:382-385, :406-409, :421-443).
- **The abuse report:** `ReportHandler`'s checks and replies (ReportHandler.java:19-86) over who has spoken in the
  last minute (World.java:166-167; ChatHandler.java:84, FriendHandler.java:190, :195 and content's callers). The
  list keeps a minute only, all its one reader looks at (upstream-bugs U27). A name holding a `LIKE` wildcard is
  not built (`playerExists` is a `LIKE`, MySqlGameDatabase.java:117-127).
- **The duel:** a player out of the world list has index -1 (EntityList.java:117-121), which a partner's duel
  recipient still pointing at it reads.
- **`::follow`:** the reference's `processFollowTarget` (reference Player.java:2431-2439 at `b62470c93`) before
  each player's packets, under the test capability only. `FollowLiveTest` boots live settings: no answer, no move.

Past those stops the two `other` flows ran on into four more, all built: the rename at the logout save
(`UsernameChange.doChangeUsername`, UsernameChange.java:34-82: the socials of the players online, the store's
rows, MySqlGameDatabase.java:179-221, :2838-2852); a mute's saved expiry (`queryCheckPlayerMute`,
MySqlGameDatabase.java:2663-2683); `setGroupID` (Player.java:1985-1988); and `Region.getPlayers` as a live view,
which `::groupteleportto` needs (below). Hardening's two other unbuilt packets are built too: the black hole
(BlackHoleHandler.java:15-34) and the debug line, which answers nothing (ClientDebugHandler.java:17-20).

**Replaying mixed confs, and `::mip`.** `rrec verify` now shares a loaded server only between replays whose confs
and overrides agree (`Boot.loadKey`), so mixed confs replay in one run. A replay's server runs with
`monitor_online` off. Upstream's online monitor probes `monitor_ip` on its own thread each tick; after 10 s of
failures it holds the game thread and unloads every player (Server.java:729, :799-861). `::mip` sets that address
to anything (Admins.java:323-330; upstream-bugs U18). Every live conf has the monitor on. fastrsc builds no
monitor: its `::mip` sets the field and answers.

| Corpus | Files | Clean |
|---|---:|---:|
| round three, `b62470c93-7c00a2508-explorer3.zst` | 287 | 286 (`points`, by design) |
| shakeout, `e3d94fbab-9988c65ba-shakeout` | 210 | 210 |
| exit, `ce5a5ce4c-78edf7901-exit.zst` | 226 | 226 |
| full suite, `7ef722825-8c2855b8b-full.zst` | 1,078 | 1,077 (Legends `.16`, outside the contract) |
| the explorer, `b62470c93-b5794460b-explorer.zst` | 178 | 178 |
| hostile, `b62470c93-hostile` | 38 | 38 |
| 235, `b62470c93-rev235` | 131 | 131 |
| 203, `b62470c93-rev203` | 49 | 49 |

**Upstream bugs this batch met** (`docs/upstream-bugs.md`), kept as upstream's but the second:
- **U99. A group teleport reaches each moved player twice** (staff only). A region's players are a
  `LinkedHashMultimap`'s values, whose iterator checks for no change (Region.java:29, :102-104), and a moved player
  is put at the end. `::groupteleportto` to a tile within its radius of the caller teleports each player again when
  the walk reaches it, tells it "You have been teleported to … from …" twice and counts it twice
  (Event.java:1327-1350).
- **U4's other half: an OpenPK increase whose experience wraps passes its checks too:** the points needed are a
  quarter of a negative value, and the cap tests pass on it (InterfaceOptionHandler.java:1009-1016). The stat's
  experience falls and the points go below zero. No coins come of it (:945); the same refusal covers it.
- **U100. The points' Hits floor sets the current level, not the maximum** (`Skills.setSkill`, Skills.java:100-104;
  InterfaceOptionHandler.java:754-756): a reduce that takes the Hits maximum below 10 leaves it there, with level
  10's experience, until the next experience change. A quirk.

**Round four** (`b62470c93-6886bd7ff-explorer4`, its README; `docs/coverage.md`, "Round four"): 12 flows of one
player's reach (spells, shops, the bank and its PIN, ironmen, deaths, the skull, combat, the game settings, the
desert, staff commands on an ordinary player) on Uranium, Preservation, Coleslaw and Cabbage: 48 files, 47,666
ticks. Each replays CLEAN into the reference's own jar twice, SAVED compared.

**At `7cead06`'s jar** (`main`): **34 of 48 clean**, SAVED compared on each: Uranium 8 of 12, Preservation 8, Coleslaw 9,
Cabbage 9. By first stop:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| `Player.jail`: `::jail` naming another player | facade stub | 4 | Moderator.java:122-123, :1414; Player.java:3807-3850 | `staff`, all four, tick 6 (the flow's first command) |
| `Npc.walkToRespawn`: a banker or Gundai spoken to outside a bank walks back to its spawn by A* | facade stub | 4 | Bankers.java:73-75, Gundai.java:51-52, Npc.java:1143, Mob.java:699-703, AStarPathfinder.java | `bank`, all four, ticks 229-326 of 336-370 |
| `::onlinelist` lists the players in index order (`World.getPlayers()`, an `EntityList` by slot); fastrsc lists them in login order, so after a's logout and login a comes first on the reference and last in fastrsc | engine | 4 | RegularPlayer.java:822-850, ActionSender.java:2184 | `skull`, all four, ticks 272-280 (byte 13 of `SEND_ONLINE_LIST`) |
| An item spell on a worn item unequips it after the spell (no equipment tab) | facade refusal | 2 | SpellHandler.java:811-813 | `magic` on Uranium and Preservation, tick 386 (an enchant on a worn amulet); on Coleslaw and Cabbage worn items leave the pack and the cast refuses |

Clean on all four: `magic-pvp`, `shop`, `bankpin`, `ironman`, `death`, `combat`, `settings`, `desert`; `magic` on
Coleslaw and Cabbage.

**Upstream bugs this round met**, for the user; none is fixed silently:

- **A duplication by any player who finished Family Crest:** dying with the gauntlets, they drop with the rest of the
  pack, to the player who owns the ground item (they are untradeable), and the death gives a new pair back when none
  is in the pack or the bank (Inventory.java:504-510, :540-548; the comment calls it authentic). The dropped pair stays
  the player's for 1,000 ticks (Inventory.java:508), so walking back to it gives two pairs; round four's `death` flow
  ran the give-back (Inventory.java:546-547) but did not walk back. The
  gauntlets are untradeable and no live conf lets a shop buy an untradeable (`can_offer_untradeables` false on all
  four; InterfaceShopHandler.java:227), so the extra pair is worth nothing there.
- **A self-kick by any custom-client player:** game setting 3 indexes past the three game settings
  (GameSettingHandler.java:117, PlayerSettings.java:34, :108), and the exception becomes a "Malformed packet!"
  logout (PayloadProcessorManager.java:167-168, Player.java:2518-2525).
- **A self-kick during Tourist Trap:** a teleport while Ana is in the barrel calls `mes()` from the spell's packet
  handler, where no plugin task runs (SpellHandler.java:1833, Functions.java:197), with the same logout.
- **Every exception a packet handler throws is swallowed** (PayloadProcessorManager.java:167-168) into that logout,
  so each such bug ends the sender's session and the exception itself is never logged.

**Round five** (`b62470c93-29618c24e-explorer5`, its README; `docs/coverage.md`, "Round five"): the content a player
reaches. Four flows (`methods`, `gnome`, `magearena`, `custom`) and `ironman` again on all four confs; five plan
sections (`deep`, `deeptalk`, `npcitems`, `invcmd` on Preservation and Cabbage, `sides` on Uranium and Coleslaw):
126 files, 863,666 ticks. Each replays CLEAN into the reference's own jar twice, SAVED compared.

**At `130854e`'s jar** (`main`): **118 of 126 clean**, SAVED compared on each: Uranium 6 of 7, Preservation 57 of 59,
Coleslaw 5 of 7, Cabbage 50 of 53. By first stop:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| `ObjectRemover` (`GameTickEvent()`): the scenery of a god spell Kolodion casts is removed two ticks later by an event | facade stub | 5 | MageArena.java:287-360 (Kolodion's event), :624-644 | `magearena`, all four, ticks 354-706 of 1,546-1,760 (the human form or a later one casting); Preservation's `deeptalk-025`, tick 1,111 (Kolodion at `mage_arena` 5) |
| `SkillCapes.shouldActivate`: the harvesting cape's roll for double produce | facade refusal (the `cape-*` streams) | 2 | Harvesting.java:283, :416 | `custom` on Coleslaw and Cabbage, ticks 652 and 644 of 893 and 1,000 (a spot clipped wearing the cape) |
| `ActionSender.sendIronManInterface`: the Iron Man's second option | facade stub | 1 | IronMan.java:166-167 | Cabbage's `npcitems-004`, tick 1,960 (the Iron Man in Lumbridge) |

Clean on all four: `methods`, `gnome`, `ironman`; `custom` on Uranium and Preservation; every `sides`, `deep` and
`invcmd` file, every `deeptalk` file but Preservation's `deeptalk-025` and every `npcitems` file but Cabbage's
`npcitems-004`. `magearena` stops at a god spell of Kolodion's on every conf, so the rest of the duel, the battle
mages, the barrier and the stones are unchecked here.

**Upstream bugs this round met** (`docs/upstream-bugs.md`, triaged in `docs/upstream-bugs-triage.md`), for the user;
none is fixed here:

- **U130, the battle mages never strike:** their event looks for the mage with a plugin-thread function from the
  event thread (MageArena.java:244, Functions.java:609); the NPE stops the event (GameTickEvent.java:60-62) after
  its drain of attack and strength (:236-243). The rscplus archives show Jagex's mages striking. fastrsc keeps it
  (`Detached.ifnearvisnpc` throws), unreplayed: Cabbage's `magearena` stops at Kolodion's `ObjectRemover` first.
- **U131, a Draynor Manor lever inspected before any pull** throws on a cache key only a pull stores
  (ErnestTheChicken.java:199-217, :220-226); the player sees nothing. fastrsc keeps it: both `deep-001` files
  replay clean.
- **U132, the Legends Quest flame wall** spawns Ungadulu and passes its dialogue the null it had found
  (LegendsQuestWallObjects.java:204-208, :213-218; LegendsQuestUngadulu.java:681); the player sees one line and
  nothing. fastrsc keeps it: both `deep-015` files replay clean.
- Not filed: "bound must be positive" from an NPC's roam (Npc.java:1122-1127, NpcBehavior.java:164), only after
  the harness's `::testreset` teleport had dragged a fighting NPC out past its roam area, in `deep` and `deeptalk`
  chunks; no player moves an NPC so far. Those files replay clean.

**Round five, the 235 and 203 clients** (`b62470c93-0cec610-explorer-rev235` and `b62470c93-435879b-explorer-rev203`, their READMEs;
`docs/coverage.md`, "Round five"): the explorer's 213 Uranium and Preservation files translated into 235 and 203
sessions, 800,937 and 801,363 ticks.

**At `9b2e089`'s jar** (`main`): **235 213 of 213 clean, 203 211 of 213**, SAVED compared on each. The two 203 files
stop at one cause:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| A private message the server refuses, sent from a client of 204 or below, is answered "@cya@<name> is offline or has privacy mode enabled", for a refusal by privacy and for an offline account alike; fastrsc sends nothing for the first and "player unavailable" for the second (`Friends.processMessageQueue`; `ClientProfile.legacyPrivateMessageFeedback` is unread) | engine | 2 | GameStateUpdater.java:1345-1346, :1359-1363 | `social`, both confs, tick 40 (b has removed a from its friends and blocks non-friends) |

Two 203 files (`loc-002`, `loc-004`) first stopped at their login tick, which did not run within the harness's 10 s on
the saturated box, and replayed clean alone. fastrsc keeps U122 (a 235 client in the appearance screen is never timed
out), so the 235 `other-2` files compare clean; U122 is to be fixed, and they will then diverge at b's time-out by
design.

**Round six** (`b62470c93-3b0acdf92-explorer6`, its README; `docs/coverage.md`, "Round six"): the explorer aimed at
the conditions round five's unrun content sits under, and more than one player. Six flows (`odyssey`, `sessions`,
`trawler`, `gnomeball`, `login`, `social2`) on all four confs; the plan's `aim` section on Preservation and Cabbage
and its `season` section on Cabbage with Coleslaw's seasonal events on: 77 files, 368,635 ticks. Each replays CLEAN
into the reference's own jar twice, SAVED compared.

**At `2612b6e`'s jar** (`main`): **73 of 77 clean**, SAVED compared on each: Uranium 5 of 6, Preservation 30 of 31,
Coleslaw 5 of 6, Cabbage 33 of 34. The four others stop at one cause, by design:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| A forgotten password for an account with recovery questions: the reference answers 1 and the questions; fastrsc recovers no password and answers 0, as for an account without questions | by design (design §2, "No password recovery") | 4 | LoginPacketHandler.java:810-850; `Logins.forgotPassword` | `login`, all four confs, tick 172 to 174 of 216 to 218: explorerr1's forgotten password, after every refusal; the recoveries that succeed come after it (one with the account online, U153) |

The `login` files check everything before that request: the registrations, the recovery questions set in game, the
forgotten passwords of a name with no account and of one without questions, and the recovery attempts refused (a
name with no account, U151; no questions; wrong answers; a short password). Every `aim`, `season`, `odyssey`,
`sessions`, `trawler`, `gnomeball` and `social2` file is clean.

**At `9cd57d6`'s jar** (`main`, after `upfixes`): **66 of 77 clean**. The seven more stop where `upfixes`' fixes
change what the player is sent, by design: U132, the flame wall at 456,3728 investigated with Ungadulu away (his
"You see a white clad figure" and the player kept busy, where the reference's NPE ends the action): Preservation's
`aim-001` at tick 5,953 and `aim-002` at 5,303, Cabbage's `aim-003` at 1,933, `aim-012` at 14,711 and `aim-021` at
4,339; U72, the party's join line ("explorerb has joined the party"), which upstream never sends as it compares the
names by reference (Party.java:41): `social2` on Coleslaw and Cabbage at tick 97.

**At `4a25f3e`** (`main`, after `upfixes2`; its replay pass in `plan.md`): **63 of 77**, three more by design:
`aim-021` on Cabbage now stops at tick 312 and on Preservation at 5,225, the staff's take (U152), and `season-002`
and `season-004` on Cabbage at 3,011 and 6,513, Death's write of U155's stage. Of the earlier explorer corpora,
U155 also stops round five's `deeptalk-022` (Cabbage, 23) and `deeptalk-028` (Preservation, 2,847) and
`cachestage-004` in the first explorer corpus (Coleslaw 881, Uranium 578) and in round three's (Cabbage 894,
Preservation 682). Round seven was replayed at `9cd57d6`; of its files `season7-001` stops at `4a25f3e`, at tick
2,459 (U155).

**Upstream bugs this round met** (`docs/upstream-bugs.md`, triaged in `docs/upstream-bugs-triage.md`), for the user;
none is fixed here:

- **U150, a gnome baller's called-off tackle** sends it roaming, which forgets the target, then tests the target
  (NpcBehavior.java:285-293); the NPE skips the gnome's step that tick. fastrsc fixes it (design §2); every
  `gnomeball` file still replays clean, as no gnome had a step pending at any of the 98 tackles called off there.
- **U151, a recovery attempt for a name with no account** throws reading its login data
  (RecoveryAttemptRequest.java:102-103) and is answered 0, as one without questions. fastrsc recovers nothing
  (design §2) and answers the same: the `login` files compare clean past it.
- **U152, the Staff of Armadyl:** Temple of Ikov's take predicate calls `ifnearvisnpc` on the game thread
  (TempleOfIkov.java:542-547, Functions.java:630); the NPE leaves the take to `Default`, so the staff is taken at
  any stage, with one held, beside a guardian, and no guardian speaks or chases. The archives have the guardians'
  "That is not thine to take" 28 times. fastrsc fixes it as the archives show (design §2, §5.6): `aim-021` on Cabbage
  and on Preservation, the files that click the staff, diverge at the take (ticks 312 and 5225).
- **U153, a recovery's online check** looks the account's database id up as a world slot
  (RecoveryAttemptRequest.java:112, World.java:263-265): a recovery succeeds while the account is online, as in
  every `login` file, and throws for an id of 2,000 or more. fastrsc recovers nothing (design §2).
- Also met, not filed (round five's): "bound must be positive" from a City Guard's roam (the reference's
  Npc.java:1135 and NpcBehavior.java:168), after the harness's `::testreset` teleport dragged it, fighting, out of
  its roam area (Cabbage's `aim-004`, the Watchtower's guard attacked by menu); and U132's Ungadulu NPE in `aim`
  chunks on both confs. Those files replay clean.

**Round seven** (`b62470c93-bb2851eef-explorer7`, its README; `docs/coverage.md`, "Round seven"): the explorer's
`aim7` and `aim7b` sections (menu answers, tile bounds, the events' stage helpers, the handler of the id's kind) on
Preservation and Cabbage, `season7` on Cabbage with the seasonal events on, and `trawlerhome` (two Fishing Trawler
trips) on all four confs: 118 files, 1,115,730 ticks. Each replays CLEAN into the reference's own jar twice, SAVED
compared.

**At `9cd57d6`'s jar** (`main`, with its harness): **109 of 118 clean**, SAVED compared on each: Uranium 1 of 1,
Preservation 51 of 57, Coleslaw 1 of 1, Cabbage 56 of 59. The nine others stop where `upfixes`' fixes change what
the player is sent, by design:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| U132: the flame wall investigated with Ungadulu away; fastrsc's spawned Ungadulu speaks ("You see a white clad figure in the midst of the flames", the player busy), where the reference's NPE ends the action | by design (upfixes) | 3 | LegendsQuestWallObjects.java:204-208, :213-218 | Preservation `aim7-009` tick 8,409 and `aim7-045` 1,857; Cabbage `aim7-045` 2,433 |
| U131: a Draynor Manor lever inspected before any pull; fastrsc says which way it is ("The lever is …"), where the reference's throw shows nothing | by design (upfixes) | 2 | ErnestTheChicken.java:199-217 | Preservation `aim7-010` tick 2,731, Cabbage `aim7-011` 1,737 (the levers at 225,3386) |
| U38: the cat-growth trigger, which the reference fires without a kitten (its log has `Default.onCatGrowth` at the divergence's tick or the one before) and which ends the player's NPC interaction; fastrsc fires it only with a kitten, so the NPC and the player keep facing each other | by design (upfixes) | 4 | Player.java:1950-1958; ScriptContext.java:411-430 | Preservation `aim7-035` tick 2,716 (Irena, Tourist Trap), `aim7b-003` 15,480 (a Legends' Guild guard), `aim7b-007` 5,527 (the mining cart driver); Cabbage `aim7b-001` 3,671 (the cart driver) |

Every `trawlerhome` and `season7` file is clean, Coleslaw's and Cabbage's crews left aboard by an empty net (U154)
included, and so is every other `aim7` and `aim7b` chunk: the menus several deep of Tourist Trap, Legends Quest and
the Dig Site, the side-of-door branches of `DoorAction`, Eak the Mouse's uses on items and NPCs.

**Upstream bugs this round met** (`docs/upstream-bugs.md`, triaged in `docs/upstream-bugs-triage.md`), for the user:

- **U154, a Fishing Trawler trip that ends with an empty net** leaves its crew aboard: `endGame`'s branch for no
  fish is empty (FishingTrawler.java:309-332), so there is no message, no move ashore and the interface stays up;
  the barrel or Murphy's "take me back" gets them off. KEEP, by the user's rule for content bugs (no throw, and the
  archives' six trips home and nine lost at sea have no empty net); fastrsc keeps it, and `trawlerhome` on Coleslaw
  and Cabbage replays clean.
- **U155, Mice to Meet You's side quest** writes its stage with `store(key, n)`, a long, and reads it with `getInt`,
  which throws (EakTheMouse.java:211, :231, :249, :312; Death.java:382, :390, :396, :406): once it starts, Death's
  farm dialogue ends after its greeting and Eak's uses on rats and on Ester do nothing. FIX (it throws), done on
  `upfixes2`; `season7-001` replays clean at `9cd57d6` and diverges on the fix at the stage's first write (tick
  2459, the players' cache digest), as do eight files of earlier rounds on all four confs, where `::testreset` puts
  the player beside Death (`docs/upstream-bugs.md` U155).
- Also met: U131's lever throw, U132's flame wall NPE and U152's take in `aim7` chunks, U12's unanswered menus, U76's
  roam and its Mage Arena guard (as earlier rounds); and three throws only the harness reaches, not filed: an
  Auctioneer spawned on Preservation, which has no market (ActionSender.java:2296), Eak held without the event's key
  (EakTheMouse.java:607), and Tourist Trap's bet read after the next case's reset had cleared it, the bet's dialogue
  still in its delays (TouristTrap.java:393, :446; four times in `aim7b`).

**Round eight** (`11159a03b-5e5c7a8b1-explorer8` and `c00cb1d4e-5e5c7a8b1-season8`, their READMEs;
`docs/coverage.md`, "Round eight"): the explorer's `aim8` section on Preservation and Cabbage (the fights a quest
takes over, unequips, the target's own id test, the items a use's body picks by id, the place helpers), recorded on
fastrsc-reference `upfixes` (`11159a03b`), and `season8` on Cabbage with the seasonal events on, recorded on
fastrsc-reference `u155` (`c00cb1d4e`, U155's fix under `LOCKSTEP`): 54 files, 257,010 ticks. Each replays CLEAN
into its own reference jar under JaCoCo and plain, SAVED compared.

**At `b5d6898d`'s jar** (`main`, with its harness): **49 of 54 clean**, SAVED compared on each: Preservation 22 of 25,
Cabbage 24 of 26, `season8` 3 of 3. The five others stop where `upfixes`' fixes change what the player is sent, by
design:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| U132: the flame wall (boundaries 210 to 212) opened or investigated with Ungadulu away; fastrsc's spawned Ungadulu speaks ("You see a white clad figure in the midst of the flames", the player busy), where the reference's NPE in `ungaduluWallDialogue` (LegendsQuestUngadulu.java:681) ends the action | by design (upfixes) | 4 | LegendsQuestWallObjects.java:204-208, :213-218 | Preservation `aim8-009` tick 2,257 and `aim8-017` 2,329 (boundary 210 at 452,3703); Cabbage `aim8-010` 492 (211 at 456,3728) and `aim8-018` 1,008 (212 at 464,3721) |
| U38: the cat-growth trigger, which the reference fires without a kitten (its log has `Default.onCatGrowth` at tick 7,248) and which ends the player's NPC interaction; fastrsc fires it only with a kitten, so the mining cart driver keeps facing the player | by design (upfixes) | 1 | Player.java:1950-1958 | Preservation `aim8-002` tick 7,249 (Tourist Trap's cart driver, Ana in the cart) |

Every other file is clean: the retreats from San Tojalon, Irvig Senay, Ranalph Devere, Nezikchened, Ungadulu and
Nazastarool (their `onEscapeNpc`), the shortbow's attacks and Wind Strike on the Legends Quest NPCs, the gnome ballers
and Tourist Trap's mercenaries, the unequips, the Archaeological Expert given each find, the dig site's soil by rock pick at
each level, `DoorAction`'s doors by id, and every `season8` file (Ester, A Lumbridge Carol, Betty, A Bone to Pick,
and the side quest's three cases on `u155`).

**A file no replay reproduces, left out.** As first recorded, `aim8-010` on both confs used the Reset Crystal on Santa
(a row for `Santa.java:180`, his line for the crystal). The crystal is a staff item, and besides Santa's handler its
own plugin takes any NPC's use by staff (`ResetCrystal.java:72-74`; the reference's log has both run), printing the
NPC's UUID (`ResetCrystal.java:63`), which upstream draws from `UUID.randomUUID` when the NPC is made
(`Mob.java:167`). Neither the reference's own replay (Preservation tick 389, Cabbage 3,683) nor fastrsc's, whose
UUIDs come from a generator of the facade's own (§7.1), can reproduce it. The two chunks were recorded again with the
case left out (`-Dexplorer.skip`, bot `e12bbeccd`), and the corpus holds those.

**Upstream bugs this round met**, for the user: none new. The reference logged U132's NPE (5, the flame walls above),
the roam's "bound must be positive" (328, not filed, as in round six: only after the harness's teleport dragged a
fighting NPC out of its roam area), U76's Kolodion form summoned for no one asked by a spell (`MageArena.java:614`, 10; fastrsc's hand edit does not
block, §5.6), and Eak held without the event's key (`EakTheMouse.java:607`, 4, only the fixture gives him so).

**Round nine** (`e02c2be99-7acaa9b0d-explorer9`, its README; `docs/coverage.md`, "Round nine"). The explorer's
`aim9` section ran on Preservation and Cabbage:
- Ana with the slave robes worn;
- the heroes' kills fought by default;
- uses on the flame and ancient walls;
- the trowel on the soil;
- the robes taken off inside the cave;
- the Legends Quest gems dropped and taken.

`season9` ran on Cabbage with the seasonal events on (Death's door by its tile). OpenPK's `loc`, `bound`, `inv`,
`use`, `craft` and `cachestage` sections ran too. All were recorded on fastrsc-reference `upfixes` (`e02c2be99`,
which carries U155's fix): 53 files, 316,038 ticks. Each replays CLEAN into its reference jar under JaCoCo and plain,
SAVED compared.

**At `b4b49928`'s jar** (`main`, with its harness): **48 of 53 clean**, SAVED compared on each. Preservation is 11 of
14, Cabbage 14 of 15 (`season9` among them) and OpenPK 23 of 24. The five others stop where fastrsc's fixes change
what the player is sent, by design:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| U38: the cat-growth trigger. The reference fires it without a kitten (its log has `Default.onCatGrowth` the tick before each stop), and it ends the player's NPC interaction. fastrsc fires it only with a kitten, so the NPC keeps facing the player | by design | 3 | Player.java:1950-1958 | Preservation `aim9-006` tick 6,613 and `aim9-014` 17,047 (Tourist Trap's cart driver, Ana in the cart); Cabbage `aim9-009` 6,012 (NPC 912) |
| U13: the custom client's sleep word. The reference draws it one past its list and throws after setting the player asleep (its log: index 6,562 of 6,562), so it sends no sleep screen; fastrsc draws within the list and sends one | by design | 1 | CaptchaGenerator.java:83 | Preservation `aim9-013` tick 1,045 (the crude bed, 1162 at 460,3705, rested in: Sleeping.java:25) |
| U131: a Draynor Manor lever inspected before any pull. The reference's read of the unset key throws and shows nothing; fastrsc says the lever is up | by design | 1 | ErnestTheChicken.java:199-217 | OpenPK `loc-001` tick 997 (lever 124, as Uranium's `loc-001` in `b62470c93-b5794460b-explorer.zst`) |

Every other file is clean:
- Ana's talk with the robes worn;
- the robes taken off in the cave, and the mercenary's challenge;
- the heroes' kills at stage 8, with Nezikchened's `demonFight` and its summons;
- the flame wall's pure water and the ancient wall's runes (none with Ungadulu away, so U132 did not come up);
- the seven gems dropped and taken;
- the trowel at each level;
- Smelting's bars and counts;
- `season9` (Death's door at each stage of the side quest);
- OpenPK's sections but `loc-001`.

A trial recording of `aim9`'s first half, dropped for its fixture refusals (`docs/coverage.md`, "Round nine,
recorded"), replayed 10 of 11 clean here. It stopped at U152, the Staff of Armadyl taken at 540,3273 (tick 4,554).

**A file no replay reproduces, left out,** as in round eight. As first recorded, `aim9-007` on both confs used the
Reset Crystal on Santa, which prints the NPC's random UUID (`ResetCrystal.java:63`, `Mob.java:167`). The reference's
own replays stop there (Preservation tick 2,353, Cabbage 4,739), and so does fastrsc's. The chunk was recorded again
with the case left out, and the corpus holds that recording.

**Upstream bugs this round met**, for the user: none new.
- The reference logged the roam's "bound must be positive" (64, not filed).
- It logged these known rows:
  - U11's trowel rolls (13);
  - Eak held without the event's key (`EakTheMouse.java:608`, 4, also through Santa's `onUseNpc`);
  - U76's `kolodion_stage` read unset (4) and Kolodion forms summoned for no one (2);
  - Ernest's levers read unset (6, U131 above);
  - U12's unanswered menu (`CommunityInstructor.java:55`, 4);
  - U152's take check (3);
  - U13's sleep word (1, above).

**Round ten** (`e02c2be99-60634cda0-explorer10`, its README; `docs/coverage.md`, "Round ten"). The explorer's `aim10`
and `aim10b` sections ran on Preservation and Cabbage:
- the cave's scenery by its predicate's command (the boulders smashed, the crude bed searched);
- the beam's rope and the dig site's opened barrel and chests, put down by the case with `::cobject`;
- Gujuo at his stages;
- the mining slaves and the gate mercenary inside Tourist Trap's cave;
- the mercenaries' random search, repeated;
- the holy water thrown at Ungadulu;
- the students given their own rocks.

`season10` ran on Cabbage with the seasonal events on (Eak and the grapes). All were recorded on fastrsc-reference
`upfixes` (`e02c2be99`): 29 files, 446,103 ticks. Each replays CLEAN into its reference jar under JaCoCo and plain,
SAVED compared.

**At `e1255bbd`'s jar** (`main`, with its harness, on builders through `slot.sh`): **26 of 29 clean**, SAVED compared
on each. Preservation is 12 of 14, Cabbage 14 of 15 (`season10` and both `aim10b` files among them). The three others
stop at U38, by design:

| Cause | Kind | Files | Where | Examples |
|---|---|---:|---|---|
| U38: the cat-growth trigger. The reference fires it without a kitten (its log has `Default.onCatGrowth` on the tick of each stop, beside the talk), and it ends the player's NPC interaction. fastrsc fires it only with a kitten, so the player and the NPC keep facing as the talk set them | by design | 3 | Player.java:1950-1958 | Preservation `aim10-013` tick 1,039 and Cabbage `aim10-012` 16,748 (Captain Siad, the player's direction); Preservation `aim10-012` 4,146 (Irena's) |

Every other file is clean, the new paths among them:
- the cave's scenery, the beam's rope placed, climbed and snapped;
- Gujuo's stages;
- the slaves and the gate mercenary in the cave;
- the cart driver's guards called with no mercenary near: U187, which fastrsc fixes (Cabbage `aim10-001` at tick
  21,778, past that file's divergence at the guards called with one near, U187 too);
- the holy water;
- the placed totem pole read with no owner, which throws on the reference (`LegendsQuestGameObjects.java:760`; the
  staff's `::cobject` puts it down without one);
- the students' rocks;
- `season10`.

**Upstream bugs this round met**, for the user: one new, U187 (`docs/upstream-bugs.md`): Ana's cart driver calls the
guards with no mercenary within 15 tiles and the plugin throws on the null guard, the test being inverted
(`Tourist_Trap_Mechanism.java:895-901`), in Cabbage's `aim10-001`; fastrsc fixes it. The reference also logged the roam's "bound must be positive" (11, not
filed). The 2001scape probe met U87 for the first time (`docs/coverage.md`, "2001scape").

### 7.6 Unverified by the corpus

Built as upstream's bodies, with citations, but reached by no recording. A divergence in them shows only
when a new recording reaches them:
- every member listed under "Built over the engine's seams since" in §7.1, except the shop screen, the
  cupboards, `Point.inTouristTrapCave` and `changenpc`, which the corpus runs (`ColeslawBankTradeIT`,
  `QuestItemSourcesIT`, `ShopNpcCaptureIT`, `SkillCapeShopsIT`, `SkillerKitOnTheTabIT`,
  `ShieldOfArravSwarmIT`);
- the stat formulas (`addstat`'s cap at the same boost of the maximum, `substat`'s hits taken as damage
  with its splat, `healstat`'s scale on the maximum unless `HEALSTAT_ON_CURRENT_STAT`, each percent
  truncated), the multi-item `CarriedItems.remove` (all found before any removed; two of one unstacked item
  name the same last slot), `Bank.getRequiredSlots`, `getIcon`'s rank order;
- the events' tick semantics, which are the engine's `GameEvent`, and
  `SingleEvent` clearing `running` rather than calling `stop()`;
- `SPELL_LOC` (`Default` and `LegendsQuestDarkMetalGate` are its only plugins);
- of this round's (§7.1, "Since the merge of `main`" to "The engine's side"), all but what the corpus runs:
  the auction house's open and collection (`ColeslawAuction*` .88, .91, .93), the equipment tab's slots
  (`WornGearIT` .25, .171), the cannon (`CombatOdysseyIT` .107), the retreat (`CombatCampSweepIT`
  `lease1[uranium]`, `lease2[coleslaw]`), the cure poison protection (the other two `CombatCampSweepIT`
  leases), `changeleveldown` (`QuestItemSourcesIT` .210), `getRandom`, the gnome baller's check, `mez`,
  `setcoord` and `teleport`, the underground pass messages, `doTentDoor`, `doWallMovePlayer`, Rowdy,
  `AggroEvent` with BlackKnight's yell, the tutorial's end, `getSocial`'s global chat notice, `isChasing`,
  `getDeaths` and the restricted-item notice (`TransportEntryIT`'s leases). Unverified in particular: `GameStateEvent`,
  every draw an event takes off the task,
  `setLevelTo`, `setExperience` and their store writes, the census's jar order for the custom quests (no
  corpus world has custom quests), the `Formulae` rolls, the firemaking definitions, an NPC content makes,
  `shatter`.

Round three's corpus (§7.5) now runs, and fastrsc replays clean: the auction house's listing, purchase and
collection (`auction` on Coleslaw and Cabbage), the cannon to its 20-round end and its reset by a walk (`cannon`),
`HourlyEvent` past the next hour (`hourly`), and `delayedSpawnObject`'s full block on a depleting fishing spot
(`fishing` on Coleslaw and Cabbage).

Of the full-suite round's (§7.1, "Since the full-suite sweep"), each file a fix opened replays clean, but these
parts no file reaches: the arrow head and dart tip definitions, a `Path` past its 50 waypoints, `Npc.killedBy` with
no killer, the minigame rewards other than Bar Crawl's and the Mage Arena's, and the engine's `SilverlightEffect`
with the demon attacking.

Of `notbuilt2`'s (§7.1, "The other 'not built' members"), the facade corpus runs the staff commands, the retro
switch, the tutorial skip, the wine, the bankers, the pool, the points, the last tile, the woodcutting, mining,
fletching, firemaking, prayer and hits capes, the crowns of dew and of the items, and the Ironman tutors. No
recording reaches these: the other capes and crowns, `ObjectRemover` (the Mage Arena's god spells), `TimePoint` and
the progress bar's removal (harvesting on Death Island), the Ironman mode packet (behind `setIronMan`, `notbuilt1`'s),
`AppearanceRetroConverter` (a 38 client's NPC morph), the Discord webhooks, `isF2PLocation` (its one caller,
Admins.java:65-76, is never called) and an object's `getIndex`. `StringUtilTest` checks the address patterns,
`DiscordWebhooksTest` the webhooks.

Of fixes5's (§7.5), no file reaches: a rename's updates to the players online with the old name as a friend or an
ignore (`Friends.renamed`; no flow has one), the other worlds' account index after a rename (each learns it from
the store), the report's moderator mute, the black hole, and points converted with a full pack (the coins
dropped). A rename at login (UsernameChange.java:35, no staff player) is not built.

`PointTest` checks the Jagex coordinates and the location name's order against upstream's code.

### 7.7 Candidate deviations

Design §2: an upstream bug in player handling, sessions, persistence or item integrity (a dupe, a rollback, a race, a
client-triggerable crash) is fixed in fastrsc rather than reproduced, once approved; an authentic gameplay quirk is
kept. Content keeps porting faithfully and lists such a bug here, with its citations, for approval; an approved one
becomes a listed deviation in the facade or a codemod rule, never an edit of generated output.

Round three met four in player handling, listed with their citations in §7.5 ("Upstream bugs this round met"):
the OpenPK points' coin mint, the self-kick an invite to an unnamed party causes, `::clankick` throwing for every
member, and the custom parser's null sub-options skipping the sender's tick. The coin mint is refused, a deviation
decided by the lead under the user's dupe policy (design §2; the fifth fixes batch). The other three are kept as
upstream's.

None was met in the full-suite round. Looked at and not a bug: two players taking one pot's worth of flour in a
tick (PotFlour.java:26-76). Each walk-to checks the ground item is still there (ItemUseOnGroundItem.java:67,
GroundItemTake.java:65), and a player's plugin runs to its `unregisterItem` within that player's turn, before the
next player's walk-to is tried.

## 8. Decisions

The lead decided these on 2026-11-14 (design §2, §6); the user may overrule.

1. **Facade:** yes. It keeps upstream's names and behaviour, and a reshaped API can come later as
   proven-identical cleanups.
2. **Linger race:** the event retires on its own tick, live included. That is live's usual outcome:
   the game thread polls every 1 ms, and the race window is microseconds.
3. **Pristine codemod layer:** yes. Design §6 now says so.
