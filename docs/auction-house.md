# fastrsc: the auction house shared by a realm's worlds

The user's requirement (2026-11-19): "The AH needs to be accessible from each cabbage world, and is shared between all
worlds. I'd expect it to just have its own database or something like that, which all worlds connect to." It is
Cabbage's house: the authentic realm has none (`deploy/authentic.conf`, `spawn_auction_npcs: false`). The first rule:
the house is no vector for duplicates or lost items. Paths are relative to the repo; `S/` is
`server/src/main/java/fastrsc/server/`, `B/` `backbone/src/main/java/fastrsc/backbone/`. Upstream cites `File.java:line`
at `273e630b6`; the market's tasks are in `content/market/task/`.

## 1. Upstream, one world

One thread per server runs the market every 50 ms (Market.java:143-152): the expiry check once a minute, every queued
task, the cache reloaded when the database's active count differs from its size, then the open requests. Each task reads
and writes the database itself, one statement at a time, and changes the player off the game thread.

| Task | What it does |
|---|---|
| Buy (BuyMarketItemTask.java:29-130) | Reads the listing (`getAuctionItem`, null once sold out: "This item is sold out!"); refuses an amount of 0 or less and the buyer's own listing; caps the amount at what is left; the price for each is the price over what is left, the price the amount times it (:48-53; fastrsc's is the amount's share of the price, rounded up, `D-auction-price-share`); refuses too few coins (:55-58) and a buyer no longer online (:60); adds the item to the inventory when it fits (a note when more than one of an unstackable, :65-74), else to the bank (:75-80), else refuses ("no space left"); takes the coins (:71, :77); tells the seller if online and saves them (:86-93); adds the seller's claim of the coins (:95); appends the buyer to `buyers`, sets what is left and its price, sold out at 0 (:96-108); updates the cache's entry in place (:110-115) and asks for a refresh |
| Sell (NewMarketItemTask.java:39-131) | Refuses coins and untradables, a price or amount under 1, a seller holding too few (noted or not, :53-56) or offline; takes the inventory's items of the id in order until the amount is met, the last perhaps part of a stack (:83-111); inserts the listing; on a database failure puts the items back and says so (:118-129); saves; refresh |
| Cancel (CancelMarketItemTask.java:27-74) | Reads the listing (nothing when sold out); refuses a canceller offline or neither the seller nor an admin; with room in the inventory marks it cancelled and puts what is left there (:44-51), else in the bank (:52-56), else refuses ("No space left"); saves; refresh |
| Collect (PlayerCollectItemsTask.java:27-58) | Reads the player's unclaimed claims; banks each while the bank can hold it, stopping at the first that does not ("Some items are still being held"); marks those claimed; no save |
| Moderator delete (ModeratorDeleteAuctionTask.java:26-56) | Sold out, and a claim of what is left for the seller, "Removed by" the moderator |
| Expiry (Market.java:75-107) | A claim of the amount first listed and sold out; unreachable, `TIME_LIMIT` being `Integer.MAX_VALUE` seconds (MarketItem.java:6) |
| Open (OpenMarketTask.java:19-42) | A clear, then the cache in chunks of 200 |
| Login (CollectibleItemsNotificationTask.java:23-40) | A box of the player's unclaimed claims |

The tables are `auctions` and `expired_auctions` (add_auctionhouse.sqlite), written by GameDatabase.java:640-743. fastrsc
runs the pass between ticks on the game thread (U10).

## 2. The core: one transaction per operation, the paid side held

Every operation that moves items (a buy, a sale, a cancel, a collection) is one transaction holding the listing or claim
rows it changes and its player's character row: the character as it stands, minus what it pays, plus what it gets. The
database only ever holds the state before the operation or after it. Its rows are read under their locks and the
operation decided on them, so two worlds can never act on one listing at once.

The transaction also writes the players whose saves go with the player's (a trade's partner, a ground item's giver:
`D-joint-saves`), each as it stands, and every hand-over row each carries, an auction purchase's own among them
(`D-handover-rows`). An item handed over in the tick before the operation is then stored on both sides or neither, as
the joint save would store it; the save pass, which comes after the auction house's between ticks, would otherwise
write the player through the operation and its partner later. The group runs on the lowest of their characters' lanes
once the others reach its marker, as a joint save does. An operation is asked only while none of those players has one
the store has been asked for, so no row is written mid-operation; one asked meanwhile waits for the other to settle. A
partner whose own operation is itself still waiting to be asked (a return into a claim, which an answer starts) has
written nothing, so what that operation holds is in its last committed row: the partner is written as still holding
it, in its bank, and its operation is asked after. Waiting only on operations the store has means two partners' returns
never wait on each other. A partner whose session was lost alone is left out of a transaction that lands, as a joint
save's member is (`docs/item-integrity.md` §14.4): its answer line and its side of their hand-overs flagged in the
audit log. The audit log's lines for the operation go to its file before the store has it, as a save's do, under a
cluster number of their own.

The game thread never waits on Postgres (design §7), so live, the player plays on between the request and the answer.
What it pays is held aside until then (the lead's decision, 2026-11-19):

1. **Held items are invisible to everything else.** At the request a buy's coins, or a sale's items, leave the
   inventory into the player's escrow. No save writes them: the player's saves wait for the answer, its final save at a
   logout or a hop included (the hop waits on that save). Nothing reaches them: a trade, a stake, a drop, a deposit, a
   death's drop, another auction operation. A death in the window drops what the inventory holds, not them.
2. **A refusal returns them**, to their slots where free. Where the inventory has filled meanwhile, they go to the bank,
   else into a claim at the auctioneer: never the ground, never lost. Moving them into a claim is an operation of its
   own, the character and the claim in one transaction, held until it commits. Only two answers say nothing was
   written: a refusal (the operation's SQL found the rows changed, or a lock not given, inside the transaction, which
   rolled back) and the loss of the player's session (refused before the transaction, or found in it, which then
   writes nothing of the group). The hand-overs the operation carried go back to their players' next saves.
3. **Any other answer keeps them held** (the connection lost at the commit, or any failure that could have come after
   it, an `Error` from the driver included): each operation's transaction writes its
   mark (`auction_marks`: the character, the asking world instance, the operation's key), and the world asks the store
   every two seconds of game time whether it landed (`auctionLanded`), until the database answers. The store reads the
   mark under the character's row lock, so a commit still finishing on the server is waited for, as an unanswered save
   is settled from what is stored under that lock (`docs/item-integrity.md` §12). Landed, the operation is applied and
   the tables read again; not, the items return. The character's saves keep waiting meanwhile, so nothing else writes
   it, and a save sequence moved by another write (a cache write, the login stamp) cannot mislead the answer.
4. **A second auction operation of the player while one is in flight queues behind it**, in the order made, and runs
   on the player as it is then. In lockstep the answer comes in the same pass, so nothing queues there and the bytes
   are upstream's: queueing, not refusing, is the choice that keeps lockstep byte-identical.
5. **What a player sees live:** the paid side leaves at once, as upstream's does, and the bought side arrives with the
   answer, at the first drain of the world's inbox after it (`Handoff`), a few milliseconds later and before the next
   tick unless the database is slow. A tick later than upstream's task is live only: `D-auction-live`.

In lockstep and test mode (`Handoff.waits`) the answer comes at the request, before anything else runs: a buy's coins are
not held but taken after the item is added, upstream's order, so a replay's bytes are upstream's. Its character row is
then made from the player's with the operation applied to copies of its containers (`AuctionRows`), which a test-mode
world checks against the containers after the engine applies it.

What each operation's transaction does (`PgCharacterStore.auction`, under the character's lane after its earlier writes):

| Operation | Rows read and locked | Refused when | Written |
|---|---|---|---|
| Buy | the listing | gone or sold out; the buyer's own; fewer left, or another price for the amount bought, than the buyer's world decided on (that world decides again on the rows the refusal returns) | the listing (what is left, its price less what was paid, `buyers`, sold out at 0), the seller's claim of the coins, the buyer |
| Sale | the realm's id book | never | the listing under the book's next id, the seller |
| Cancel | the listing | gone or sold out; another amount left | the listing cancelled and sold out, the canceller |
| Collect | the claims | any already claimed or not the player's | the claims claimed, the collector |
| Moderator delete, expiry | the listing | gone or sold out | sold out, the seller's claim of what is left; no character |
| A return into a claim | the realm's id book | never | the claim, the player; a failure keeps the items held and asks again two seconds later, never gives them back |

Each commits with its bus message of the rows it wrote (below). Ids come from `auction_book`, one past the largest
ever given per realm, upstream's `AUTOINCREMENT`. A purchase or a cancel refused as changed is decided once more on
the rows the refusal carries, which is upstream's capping of an amount past what is left; refused again, the purchase
says the item is sold out and the cancel refreshes the list.

Deviations: `D-auction-operations` (one transaction, the paid side held), `D-auction-live` (the bought side at the
answer, live), `D-auction-shared` (every world serving the house); U168 to U172 below.

## 3. What a world shows

Each world keeps the realm's rows in memory (`AuctionTables`), each with the version its last change gave it. They come
from the boot's load, from this world's own answers, and from the bus: every operation's transaction posts the rows it
wrote to every world (`Wire.AUCTION`), which each world applies at its next tick boundary, a row only over an older one.
A world joins the bus before it loads, so nothing posted between is missed.

The cache the open packet sends (`auctionItems`) follows upstream's rules: reloaded from the tables when the count of
active listings differs from its size; a purchase's listing updated in place, for another world's purchase as for
this world's. Every row the tables take, from the bus or from a refusal's rows, updates its cached listing in place,
sold out included, so a refusal's newer row is shown though the bus later brings the same version. A lost answer that
landed has the realm's rows read again, once a pass at most. An open window is not pushed anything, as upstream's is not: another world's change shows at the next
refresh after it arrives. The packets are upstream's. A seller online on another world is told of a sale there, with
upstream's two lines, at that world's next boundary.

**A world alone** (a realm of one world, a replay, a world on its own) has nothing arrive from elsewhere; its bytes are
as before. What differs with several worlds is `D-auction-shared`.

## 4. What goes

`market_owners`, `MarketOwned` and the owner check in every write; the importer's `marketOwnerUp`, so a carried account's
listings and claims go into the shared house under the book's ids, announced on the bus, whatever worlds are running;
`deploy/*.properties`' `spawn_auction_npcs=false` overrides (and the load bench's). The market rows that rode the save
pass (`MarketRows`, `marketJoint`, `Joint.market`) give way to the operations above.

**The importer** carries into the shared house by default (`D-import-auctions`). A realm whose conf has no auction house
(`spawn_auction_npcs` off, the authentic realm's) takes a carried account's rows into its bank, as `import_market = bank`
does, and says so. Only a source with the house's add-on tables holds such rows: a Coleslaw or Cabbage database (MySQL
or SQLite) or a website export of one. The authentic realm's sources run without the house: a real Uranium export has
none of its tables (`docs/backbone.md`, Real exports), and Preservation's conf has it off (preservation.conf:179), where
upstream's market is null. With `deploy/import.properties`' map, none reaches the bank case; it guards a Cabbage source
mapped to the authentic realm.

## 5. Outages and a world's death

- **Before the commit**: nothing is written; the paid side is held. A world that dies leaves the database as before
  the operation. One that lives cannot tell this from a lost answer, so it holds the items until the store says the
  operation did not land (§2, 3), then returns them with upstream's "There was a problem accessing the database %
  Please try again."
- **At the commit, its answer lost**: held until settled (§2, 3). A world that dies meanwhile leaves the database before
  or after, whichever it was.
- **After the commit**: the database holds the after; memory follows at the answer. A world that dies before then
  leaves the after.
- **Another world dying** changes nothing here: no operation spans two worlds' memory.
- **A stop** waits up to ten seconds for the operations in flight and applies their answers before the final saves, and
  for what the answers start: a purchase or a cancel decided again, a return into a claim, a task that waited behind
  one. A player whose operation is still unsettled then is not saved, nor is any player whose saves go with its, as the
  operation's transaction writes them all; the database keeps them before it or after it, and the stop's `ALERT` names
  them. They are not asked again: nothing settles once the stop has given up.
- **A logout or a hop** waits for the operation: the client is told it is logged out at once, as upstream tells it
  (Player.java:2721), but the final save and the session's release come after the answer, so another world answers
  "already logged in" until then and loads the character as the operation left it.

## 6. Tests

**The conservation invariant** is `AuctionLedger` (`backbone/src/testFixtures/java/fastrsc/backbone/testing/`): every
item id's count across every character's inventory, equipment and bank, what an operation holds aside, every listing's
amount left that is not sold out and every claim not collected. Each test below holds it after each step, and in the
database once every player has logged out.

| Case | Test |
|---|---|
| every operation, across worlds | `SharedAuctionTest#a_sale_cancel_and_collect_across_worlds_store_each_item_once` |
| two or more worlds racing for one listing | `SharedAuctionTest#two_worlds_racing_for_the_last_of_a_listing_make_one_sale`; `AuctionStoreTest#two_worlds_buying_the_last_of_a_listing_make_one_sale` (20 rounds) |
| a lost or unknown answer, and runs of them | `SharedAuctionTest#a_lost_answer_holds_what_was_paid_until_the_store_says_whether_it_landed`; `AuctionStoreTest#a_run_of_lost_answers_after_the_commit_is_told_landed` |
| a database outage mid-operation | `AuctionStoreTest#an_outage_before_the_commit_is_told_not_landed`; the not-landed half of the lost-answer test above |
| a world killed at every point of an operation | `AuctionOperationDeathTest` (`#killed_while_it_waits_is_stored_before`, `#killed_after_its_commit_is_stored_after`, a subclass per operation) (sale, purchase, cancel, collection; waiting on a row and just after the commit) |
| unknown answers, then the world killed while held | `AuctionDeathTest#a_run_of_lost_answers_then_a_death_leaves_the_before_or_the_after` |
| a relog or a hop mid-operation | `SharedAuctionTest#a_logout_and_a_hop_mid_operation_wait_for_its_answer` |
| held items out of reach: saves, a joint save, a second operation | `SharedAuctionTest#what_an_operation_holds_is_out_of_reach_until_it_answers` |
| a death while held | `AuctionDeathTest#a_death_while_coins_are_held_drops_none_of_them` |
| a refusal with the inventory filled, then the bank | `SharedAuctionTest#a_refused_sale_returns_its_items_to_the_bank_or_a_claim_when_the_inventory_filled` |
| a randomized mix from several worlds, seeded (`-Dauction.seed`) | `SharedAuctionTest#mixed_operations_from_both_worlds_keep_every_item` |
| two partners' purchases that both end in a return into a claim: both settle, both log out | `SharedAuctionTest#two_partners_purchases_that_both_end_in_a_return_both_settle` |
| a partner whose session was lost alone, left out and flagged | `AuditLogLiveTest#an_auction_operation_that_lands_without_a_partner_flags_the_partners_side` |
| a hand-over then an operation in one pass, the partner in its transaction; killed at each point, the partner counted | `SharedAuctionTest#a_hand_over_then_an_operation_in_one_pass_write_both_players_in_its_transaction` (the auction house's pass before the save pass, as between ticks); `AuctionDeathTest#a_hand_over_then_an_operation_in_one_pass_are_stored_together` (live, where a save pass most often comes between); `AuctionStoreTest#an_operation_writes_the_players_its_saves_go_with_in_its_one_transaction` |
| operations decided on rows another world changed, decided again | `SharedAuctionTest#operations_decided_on_rows_another_world_changed_are_decided_again` (two purchases of two from three, the second capped at one; a cancel after a purchase; a collection of claims collected elsewhere) |
| a refusal's rows in the window | `SharedAuctionTest#a_refusal_shows_the_rows_it_read_in_the_window` |
| an unknown answer with the database up: held, saves held | `SharedAuctionTest#an_unknown_answer_with_the_database_up_holds_what_was_paid_and_the_saves` |
| whether it landed: the row lock, this instance's mark | `AuctionStoreTest#whether_an_operation_landed_is_read_under_the_characters_lock_from_this_instances_mark` |
| a clean stop: follow-ups settled; no one saved half | `SharedAuctionTest#a_clean_stop_settles_what_an_answer_starts_before_the_final_saves`; `#a_clean_stop_saves_no_one_whose_saves_go_with_an_unsettled_operation` |
| hostile packets, in a test-mode world | `AuctionPacketsLiveTest#every_auction_packets_hostile_forms_move_nothing_they_should_not` (§7) |
| one transaction with the character: a listing, a purchase, a collection, a cancel, a return into a claim | `SaveFaultsLiveTest#an_auction_operations_rows_commit_with_its_players_character` |
| refusals, the book, the bus | `AuctionStoreTest` |
| the importer's carry into a shared house, and a realm without one | `ImporterTest#a_coleslaw_characters_auction_house_is_carried_into_its_realms`, `#auction_rows_go_to_the_bank_of_a_realm_with_no_auction_house` |

Lockstep and test mode: the engine's containers after an operation are checked against the copies its transaction
wrote (`Market.check`). A mismatch stops the pass (`Market.Mismatch`, which the pass's catch lets through), so a
lockstep host's tick fails and a test-mode world logs it; `AuctionPacketsLiveTest` runs every operation in a test-mode
world and fails on it. The shakeout corpus replays clean.

## 7. Hostile input

Every auction packet, as `docs/hardening.md` treats packets (`AuctionPacketsLiveTest`, a Cabbage world over a real
socket): purchases of 0, -1 and `Integer.MIN_VALUE` ("Invalid amount") and `Integer.MAX_VALUE` (capped at what is left);
sales of amounts and prices of 0, negative and `MIN_VALUE` (refused with upstream's lines), of coins, of ids with no
definition (the task fails alone, the player stays), of more than is held (nothing); noted, stackable and unstackable
sales of part of what is held; an item gone between the request and its task (nothing listed); a price near
`int`'s limit for two, bought whole; purchase and cancel ids that do not exist, are gone, or are another's (upstream's
answers, and the mismatch logged); a player's moderator delete; two purchases in one write (the second refused by the
exchange wait) and purchases across ticks (run in order, the last of a listing sold once); a collection whose coins pass
a bank stack's limit (a second stack). A purchase's price cannot pass `int`: it is the listing's price times the amount
over what is left, worked in a `long` and rounded up, so at most the listing's price, an `int`.

From upstream's market tasks and `docs/upstream-bugs.md`:

- **U170** (high, refused): the house's options test no trade or duel, so a player can list an item it offered after
  confirming, and the trade's end takes the other side's whole offer for nothing (PlayerTradeHandler.java:375-415). A
  buy, a sale or a cancel is refused in a trade or a duel, at the packet and when its task runs.
- **U172** (low, fixed): the sale's loop sums in an `int` (NewMarketItemTask.java:83-103), which wraps past 2^31-1 and
  takes more than it lists. The sum is a `long`.
- **U169** (medium, fixed): a sale the database refuses returns new items (NewMarketItemTask.java:118-127), a stackable
  one at a time and anything else as one unnoted item of the whole amount, so notes and several slots come back as one
  slot of many unstackables. fastrsc returns each item as it was taken.
- **U168** (low, unreachable, fixed): an expiry's claim is the amount first listed (Market.java:82-83).
- **U10** (kept fixed): the coins counted and taken off the game thread; here the count and the hold are one step.
- Upstream's own races between worlds do not arise in upstream, which has one world per database; they are what §2
  closes: the listing locked, the decision taken on it.
- **D-auction-price-share** (fixed): a purchase's price for each is the price over what is left, rounded down, and
  what is left is repriced at it (BuyMarketItemTask.java:52-53, :100-101), so a listing priced below its amount sells
  for nothing and a first purchase of one fixes the rounded-down price for the rest. A purchase costs its share of the
  listing's price, the price times the amount over what is left, rounded up, and the listing's price loses what was
  paid: a whole listing costs its price, an item never nothing, and parts add up to the price, which is what the seller
  is paid. Refusing a listing below a coin an item was the other choice; it leaves the repricing, which a buyer of one
  item turns against any listing whose amount does not divide its price, and it refuses sales upstream takes. The
  share keeps the operation as §2 has it: decided on the listing as locked, refused as changed when the share the
  buyer's world decided on is not the store's, and no larger than the listing's price.
- **D-auction-staff-cancel** (fixed): an admin's cancel of another's listing gives the admin its items
  (CancelMarketItemTask.java:38-51). It is a moderator's delete: the items to the seller's claims, behind
  `staff_auction_delete`.
- **D-auction-bounds** (bounded): a seller may list any number of items (NewMarketItemTask.java:35-131), each sent
  whole in every open of the house (OpenMarketTask.java:19-42); a listing's `buyers` grows an entry a purchase
  (BuyMarketItemTask.java:96-98), the whole row on the bus each time; and every open queued sends the house again
  (Market.java:124-129). `buyers` keeps its last whole entries within 2,000 characters, and a player waiting for an open
  in a pass gets one. A seller may list any number, as upstream, unless `auction_max_listings` is set (a high value such
  as 1,000 is the backstop against abuse should it be needed), nor more of one item id, noted or not, than
  `auction_max_listings_per_item` where that is set.

## 8. Nothing lost at the edges

| Case | Where it goes | Test |
|---|---|---|
| a cancel or a purchase with the inventory full | the bank, as upstream's (CancelMarketItemTask.java:52-56, BuyMarketItemTask.java:75-80) | `SharedAuctionTest#a_sale_cancel_and_collect_across_worlds_store_each_item_once` |
| live, the containers changed before the answer | where the transaction put it if it still fits, else the inventory or the bank (several of an unstackable as a note), else a claim; the box says where | `SharedAuctionTest#a_purchase_answered_after_the_containers_filled_goes_where_there_is_room` |
| an item the inventory cannot take (past `restrict_item_id` or the client's highest item) | the bank, else a claim: upstream's inventory add drops it to the ground (Inventory.java:103-121), U171 | `AuctionPacketsLiveTest#an_item_the_client_cannot_show_goes_to_the_bank` |
| a collection with the bank full | left as claims, upstream's "Some items are still being held" (PlayerCollectItemsTask.java:42-44); a stack past `int`'s limit opens a second | `SharedAuctionTest#a_refused_sale_returns_its_items_to_the_bank_or_a_claim_when_the_inventory_filled`; `AuctionPacketsLiveTest` |
| a refusal with room | each item back in its slot as taken, a note as a note, part of a stack onto it (U169) | `SharedAuctionTest#a_refused_sale_puts_each_item_back_in_its_slot_as_it_was_taken` |
| a refusal with the inventory filled meanwhile | the bank | `SharedAuctionTest#a_refused_sale_returns_its_items_to_the_bank_or_a_claim_when_the_inventory_filled` |
| the same with the bank full too | a claim at the auctioneer, "Returned", the character and the claim in one transaction | the same test |
| a seller offline | the sale's claim waits at a banker, as upstream's, collected on any world | `SharedAuctionTest#a_sale_cancel_and_collect_across_worlds_store_each_item_once` |
| a seller on another world | the claim as above; told over the bus | the same test |
| a return into a claim the store refuses | held, asked again two seconds later; one with an unknown answer, held until settled, then asked again if it did not land; never the ground | not driven: no refusal reaches a return, whose SQL refuses nothing; the unknown answer's path is the one `SharedAuctionTest#an_unknown_answer_with_the_database_up_holds_what_was_paid_and_the_saves` drives for a sale |
