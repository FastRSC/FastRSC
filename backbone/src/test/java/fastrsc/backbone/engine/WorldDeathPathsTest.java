package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.file.Path;
import java.time.Duration;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@link WorldDeathTest}'s cases for the paths that pass through a shop, a plugin, a spell, a party or an NPC's kill
 * (docs/item-integrity.md §4, rows 4, 5, 7, 9 and 14 to 16): the receiver leaves, the world is killed, and the item is
 * stored once. The two sides of each hand-over are saved together:
 * a deliberate deviation (design §2, D-handovers-saved-together).
 */
class WorldDeathPathsTest {

    private static final int PICKAXE = KilledWorld.BRONZE_PICKAXE;
    private static final int COINS = KilledWorld.COINS;
    private static final int AIR_RUNE = 33;
    private static final int LAW_RUNE = 42;
    private static final int CERTIFICATE = 61;
    private static final int CHRISTMAS_CRACKER = 575;
    /** The party hats a cracker on a world without custom sprites holds (ChristmasCracker.java:21-28). */
    private static final int[] PARTY_HATS = {576, 577, 578, 579, 580, 581};
    private static final int GNOME_BALL = 981;
    private static final int SHOPKEEPER = 55;
    private static final int SHOP_ASSISTANT = 83;
    private static final int GOBLIN = 62;
    private static final int TELEKINETIC_GRAB = 16;
    private static final int INTERFACE_OPTIONS = 199;
    private static final int PARTY = 12;
    private static final int PARTY_INVITE = 2;
    private static final int PARTY_ACCEPT = 3;
    private static final int EVENT_STAFF = 7;
    /** The chest the {@code seers} command puts up (Event.java:912). */
    private static final int SEERS_PARTY_CHEST = 18;
    private static final int IRON_MAN = 1;
    private static final int X = 120;
    private static final int Y = 648;

    /**
     * Row 14, on Coleslaw: Shield of Arrav's certificate used on another player, who leaves. The plugin takes the
     * hand-over only when one of the two is an iron man (ArravInvUseOnPlayer.java:15-17), and a character's mode is
     * read only on a world with the iron man NPCs (MySqlGameDatabase.java:593-597).
     */
    @Test
    void a_quest_items_hand_over_is_stored_once(@TempDir Path dir) throws Exception {
        usedOnAPlayer(dir, KilledWorld.COLESLAW, CERTIFICATE, IRON_MAN);
    }

    /** Row 14: a gnome ball thrown to another player, who leaves. */
    @Test
    void a_thrown_gnome_ball_is_stored_once(@TempDir Path dir) throws Exception {
        usedOnAPlayer(dir, KilledWorld.URANIUM, GNOME_BALL, 0);
    }

    private static void usedOnAPlayer(Path dir, KilledWorld.Kind kind, int item, int giversIronManMode) throws Exception {
        try (KilledWorld w = KilledWorld.of(dir, kind, "giver", "taker")) {
            w.give("giver", item, 1).at("taker", X + 1, Y);
            if (giversIronManMode != 0) {
                w.ironMan("giver", giversIronManMode);
            }
            w.boot();
            Client giver = w.logIn("giver");
            Client taker = w.logIn("taker");
            w.pass(Duration.ofSeconds(2));
            w.untilPackChanges(taker, "being handed item " + item, () -> w.useOnPlayer(giver, taker, 0));
            w.logOut(taker, "taker");
            assertEquals(1, w.stored("taker", item), "the taker's final save holds the item");
            w.kill();
            assertEquals(0, w.stored("giver", item), "the giver was saved without it with the taker");
            assertEquals(1, w.stored(item), "stored once");
        }
    }

    /**
     * Row 16: a pickaxe put in the Seers party hall's chest, which a member of staff has switched on, appears on the
     * hall's floor as nobody's; another takes it and leaves.
     */
    @Test
    void a_party_chests_item_is_stored_once(@TempDir Path dir) throws Exception {
        try (KilledWorld w = KilledWorld.with(dir, "host", "giver", "taker")) {
            // The chest stands at 495, 467 downstairs (Event.java:907).
            w.give("giver", PICKAXE, 1).group("host", EVENT_STAFF).at("host", 493, 468).at("giver", 494, 467).at("taker", 493, 466).boot();
            Client host = w.logIn("host");
            Client giver = w.logIn("giver");
            Client taker = w.logIn("taker");
            w.pass(Duration.ofSeconds(2));
            w.command(host, "seers");
            w.heard(host, "has been enabled");
            // The item lands on a tile of the hall drawn at random (SeersPartyChest.java:57-64); the chest stands
            // between the taker and some of them.
            w.scenery(SEERS_PARTY_CHEST, 495, 467);
            w.untilPackChanges(giver, "putting the pickaxe in the chest", () -> w.useOnScenery(giver, 495, 467, 0));
            w.fetch(taker, PICKAXE);
            w.logOut(taker, "taker");
            assertEquals(1, w.stored("taker", PICKAXE), "the taker's final save holds the pickaxe");
            w.kill();
            assertEquals(0, w.stored("giver", PICKAXE), "the giver was saved without it with the taker");
            assertEquals(1, w.stored(PICKAXE), "stored once");
        }
    }

    /**
     * Row 4, on Coleslaw: in a party whose leader shares loot a member's drop is every member's at once
     * (GroundItem.java:107-130); another member takes it and leaves.
     */
    @Test
    void a_drop_in_a_loot_sharing_party_is_stored_once(@TempDir Path dir) throws Exception {
        try (KilledWorld w = KilledWorld.of(dir, KilledWorld.COLESLAW, "giver", "taker")) {
            w.give("giver", PICKAXE, 1).boot();
            Client giver = w.logIn("giver");
            Client taker = w.logIn("taker");
            w.pass(Duration.ofSeconds(4));
            byte[] index = KilledWorld.shorts(w.index(taker));
            giver.send(INTERFACE_OPTIONS, (byte) PARTY, (byte) PARTY_INVITE, index[0], index[1], (byte) 'p', (byte) '\n', (byte) 'p', (byte) '\n');
            for (int i = 0; i < 10 && taker.seen.heard("has joined the party") == null; i++) {
                w.pass(Duration.ofSeconds(2));
                taker.send(INTERFACE_OPTIONS, (byte) PARTY, (byte) PARTY_ACCEPT);
            }
            w.heard(taker, "has joined the party");
            w.command(giver, "shareloot");
            w.heard(taker, "Loot Sharing has been @gre@Enabled");
            w.drop(giver, 0);
            w.takeUntilTaken(taker, X, Y, PICKAXE);
            w.logOut(taker, "taker");
            assertEquals(1, w.stored("taker", PICKAXE), "the taker's final save holds the pickaxe");
            w.kill();
            assertEquals(0, w.stored("giver", PICKAXE), "the dropper was saved without it with the taker");
            assertEquals(1, w.stored(PICKAXE), "stored once");
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class Telegrab {
        /** Row 5: another's drop, once it is public, taken by Telekinetic Grab from the next tile; the caster leaves. */
        @Test
        void a_telegrabbed_drop_is_stored_once(@TempDir Path dir) throws Exception {
            try (KilledWorld w = KilledWorld.with(dir, "giver", "caster")) {
                w.give("giver", PICKAXE, 1).give("caster", AIR_RUNE, 1).give("caster", LAW_RUNE, 1).skill("caster", KilledWorld.MAGIC, 40, 40)
                        .at("caster", X + 1, Y).boot();
                Client giver = w.logIn("giver");
                Client caster = w.logIn("caster");
                w.pass(Duration.ofSeconds(4));
                w.drop(giver, 0);
                // A player's drop is its own for 64 s of game time (GroundItem.java:129, :165); then anyone's.
                w.pass(Duration.ofSeconds(70));
                w.untilPackChanges(caster, "grabbing the pickaxe", () -> w.castOnGroundItem(caster, TELEKINETIC_GRAB, X, Y, PICKAXE));
                w.logOut(caster, "caster");
                assertEquals(1, w.stored("caster", PICKAXE), "the caster's final save holds the pickaxe");
                w.kill();
                assertEquals(0, w.stored("giver", PICKAXE), "the dropper was saved without it with the caster");
                assertEquals(1, w.stored(PICKAXE), "stored once");
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class PluginTake {
        private static final int FLOUR = 23;
        private static final int POT = 135;
        private static final int POT_OF_FLOUR = 136;

        /**
         * Row 17: flour another player has just dropped, still its own, taken by a plugin: a pot used on it takes it
         * away and gives a pot of flour. The taker leaves; the kill finds the flour stored once, as the pot of flour.
         * The plugin's take is linked as the engine's is, a deliberate deviation (design §2, D-handovers-saved-together).
         */
        @Test
        void flour_another_dropped_taken_in_a_pot_is_stored_once(@TempDir Path dir) throws Exception {
            try (KilledWorld w = KilledWorld.with(dir, "giver", "taker")) {
                w.give("giver", FLOUR, 1).give("taker", POT, 1).at("taker", X + 1, Y).boot();
                Client giver = w.logIn("giver");
                Client taker = w.logIn("taker");
                w.pass(Duration.ofSeconds(4));
                w.drop(giver, 0);
                w.pass(Duration.ofSeconds(2));
                w.untilPackChanges(taker, "a pot used on the flour", () -> w.useOnGroundItem(taker, X, Y, 0, FLOUR));
                w.logOut(taker, "taker");
                assertEquals(1, w.stored("taker", POT_OF_FLOUR), "the taker's final save holds the pot of flour");
                w.kill();
                assertEquals(0, w.stored("giver", FLOUR), "the dropper was saved without the flour with the taker");
                assertEquals(1, w.stored(FLOUR) + w.stored(POT_OF_FLOUR), "stored once");
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class PrizesAndResales {
        /**
         * Row 15: a cracker pulled with a player at another address, who leaves. Which of the two gets the hat is the
         * world's draw, so either way: the cracker and a hat are never both stored.
         */
        @Test
        void a_cracker_is_not_stored_with_its_prize(@TempDir Path dir) throws Exception {
            try (KilledWorld w = KilledWorld.with(dir, "puller", "other")) {
                w.give("puller", CHRISTMAS_CRACKER, 1).at("other", X + 1, Y).boot();
                Client puller = w.logIn("puller");
                Client other = w.logIn("other", "127.0.0.2");
                w.pass(Duration.ofSeconds(2));
                for (int i = 0; i < 10 && puller.seen.heard("prize") == null; i++) {
                    w.useOnPlayer(puller, other, 0);
                    w.pass(Duration.ofSeconds(4));
                }
                w.heard(puller, "prize");
                w.logOut(other, "other");
                w.kill();
                long hats = 0;
                for (int hat : PARTY_HATS) {
                    hats += w.stored(hat);
                }
                assertEquals(1, w.stored(CHRISTMAS_CRACKER) + hats, "the cracker or its hat, " + puller.seen.heard("prize") + ": stored once");
            }
        }

        /** Row 9: one sells to Lumbridge's general store, another buys it and leaves; the seller's autosave is minutes away. */
        @Test
        void a_shops_resale_is_stored_once(@TempDir Path dir) throws Exception {
            try (KilledWorld w = KilledWorld.with(dir, "seller", "buyer")) {
                // Inside the store, where either keeper opens Lumbridge's stock (GeneralStore.java:116-119).
                w.give("seller", PICKAXE, 1).give("seller", PICKAXE, 1).give("buyer", COINS, 100).at("seller", 134, 641)
                        .at("buyer", 135, 641).boot();
                Client seller = w.logIn("seller");
                Client buyer = w.logIn("buyer");
                w.pass(Duration.ofSeconds(2));
                w.talk(seller, SHOPKEEPER, 0, KilledWorld.SHOP);
                w.talk(buyer, SHOP_ASSISTANT, 0, KilledWorld.SHOP);
                // Stock the store does not keep goes down by one each restock, every 20 ticks at 640 ms (GeneralStore.java:52,
                // Shop.java:72-100): one pickaxe sold could be gone at a restock between the sale and the buy, a tick or two
                // later. Two sold leave one for the buy across the one restock those few ticks can hold.
                w.untilPackChanges(seller, "selling a pickaxe", () -> w.sell(seller, PICKAXE));
                w.untilPackChanges(seller, "selling the other pickaxe", () -> w.sell(seller, PICKAXE));
                w.untilPackChanges(buyer, "buying a pickaxe", () -> w.buy(buyer, PICKAXE));
                w.logOut(buyer, "buyer");
                assertEquals(1, w.stored("buyer", PICKAXE), "the buyer's final save holds the pickaxe");
                w.kill();
                assertEquals(0, w.stored("seller", PICKAXE), "the seller was saved without either with the buyer");
                assertEquals(1, w.stored(PICKAXE), "stored once");
            }
        }

        /**
         * Row 9 with two sellers: each sells a pickaxe, another buys one and leaves. The buyer is saved with the seller
         * whose sale it took (the first's, or the second's when a restock let the first's go), not with the other, whose
         * pickaxe was still the shop's: the kill leaves that one stored with its pickaxe,
         * a deliberate deviation (design §2, D-handovers-saved-together).
         */
        @Test
        void a_shops_resale_is_saved_with_the_seller_it_took_from_alone(@TempDir Path dir) throws Exception {
            try (KilledWorld w = KilledWorld.with(dir, "first", "second", "buyer")) {
                w.give("first", PICKAXE, 1).give("second", PICKAXE, 1).give("buyer", COINS, 100).at("first", 134, 641)
                        .at("second", 134, 641).at("buyer", 135, 641).boot();
                Client first = w.logIn("first");
                Client second = w.logIn("second", "127.0.0.2");
                Client buyer = w.logIn("buyer", "127.0.0.3");
                w.pass(Duration.ofSeconds(2));
                w.talk(first, SHOPKEEPER, 0, KilledWorld.SHOP);
                w.talk(second, SHOP_ASSISTANT, 0, KilledWorld.SHOP);
                w.talk(buyer, SHOPKEEPER, 0, KilledWorld.SHOP);
                w.untilPackChanges(first, "the first selling its pickaxe", () -> w.sell(first, PICKAXE));
                w.untilPackChanges(second, "the second selling its pickaxe", () -> w.sell(second, PICKAXE));
                w.untilPackChanges(buyer, "buying a pickaxe", () -> w.buy(buyer, PICKAXE));
                w.logOut(buyer, "buyer");
                assertEquals(1, w.stored("buyer", PICKAXE), "the buyer's final save holds the pickaxe");
                w.kill();
                assertEquals(1, w.stored("first", PICKAXE) + w.stored("second", PICKAXE),
                        "the seller taken from saved without its pickaxe with the buyer, the other as it was");
                assertEquals(2, w.stored(PICKAXE), "each stored once");
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class DeathToAnNpc {
        /**
         * Row 7: a player killed by a goblin leaves its coins on the ground as nobody's; another takes them and leaves.
         * The taker's levels keep the goblins off it. The victim at one hit still wins about one fight in twelve; its one
         * hit is its maximum too, so no restoration raises it meanwhile. A goblin it kills may drop coins of its own,
         * which the taker sees in time as well: the taker takes the coins where the victim died.
         */
        @Test
        void the_coins_of_a_death_to_an_npc_are_stored_once(@TempDir Path dir) throws Exception {
            try (KilledWorld w = KilledWorld.with(dir, "victim", "taker")) {
                w.give("victim", COINS, 1000).at("victim", 116, 632).at("taker", 115, 632).skill("victim", KilledWorld.HITS, 1, 1);
                for (int skill : new int[] {KilledWorld.ATTACK, KilledWorld.DEFENSE, KilledWorld.STRENGTH, KilledWorld.HITS}) {
                    w.skill("taker", skill, 99, 99);
                }
                w.boot();
                Client victim = w.logIn("victim");
                Client taker = w.logIn("taker");
                w.pass(Duration.ofSeconds(2));
                for (int i = 0; i < 20 && !victim.seen.died(); i++) {
                    w.attackNpc(victim, w.npc(victim, GOBLIN));
                    w.pass(Duration.ofSeconds(8));
                }
                w.died(victim);
                w.fetch(taker, COINS, victim.seen.diedX(), victim.seen.diedY());
                w.logOut(taker, "taker");
                assertEquals(1000, w.stored("taker", COINS), "the taker's final save holds the coins");
                w.kill();
                assertEquals(0, w.stored("victim", COINS), "the dead player was saved without its coins with the taker");
                assertEquals(1000, w.stored(COINS), "stored once");
            }
        }
    }
}
