package fastrsc.server;

import static fastrsc.server.MapPlay.WAIT;
import static fastrsc.server.MapPlay.play;
import static fastrsc.server.MapPlay.waitFor;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Shop;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.CustomPackets;
import fastrsc.server.net.TestBotLink;
import fastrsc.server.net.TestMapLink;
import fastrsc.world.defs.SpellDef;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Play from the map against real worlds (docs/2026-11-24-world-map.md §7.8): the map one more controller of a character's
 * one session. A deliberate deviation (design §2, D-map-control).
 */
class MapControlLiveTest {

    private static final int COINS = 10;
    private static final int BRONZE_DAGGER = 62;
    private static final int BREAD = 138;

    /** The map starts a session and plays it: walk, take, wield, eat, the bank, a shop, and the logout. */
    static class FromTheMap {

        @Test
        void a_session_the_map_starts_plays_as_a_client_and_logs_out(@TempDir Path dir) throws Exception {
            try (MapPlay m = MapPlay.boot(dir, "mapplay", 1, Map.of())) {
                TestMapLink l = m.link();
                play(l, 0, 1, "Ann");
                waitFor(() -> m.online(1, "Ann"), "Ann logged in from the map");
                assertEquals(1, m.sessions("Ann"), "one game session");
                assertTrue(m.is(1, "Ann", p -> p.mapControlled), "a session the map started");

                int[] from = m.of(1, "Ann", p -> new int[] {p.x, p.y});
                l.command(0, CustomPackets.of().walk(from[0] + 3, from[1]).bytes());
                waitFor(() -> m.of(1, "Ann", p -> p.x == from[0] + 3 && p.y == from[1]), "walked three tiles east");

                int[] at = m.of(1, "Ann", p -> {
                    GroundItem g = new GroundItem(BRONZE_DAGGER, 1, false, p.usernameHash, m.server(1).world().gameTime(), p.x, p.y, null);
                    m.server(1).world().ground.add(g);
                    m.server(1).world().regions.add(g);
                    return new int[] {p.x, p.y};
                });
                l.command(0, CustomPackets.of().take(at[0], at[1], BRONZE_DAGGER).bytes());
                waitFor(() -> m.of(1, "Ann", p -> slot(p, BRONZE_DAGGER) >= 0), "the dagger taken");
                l.command(0, CustomPackets.of().equip(m.of(1, "Ann", p -> slot(p, BRONZE_DAGGER))).bytes());
                waitFor(() -> m.of(1, "Ann", p -> p.inventory.get(slot(p, BRONZE_DAGGER)).wielded), "the dagger wielded");

                boolean notes = m.on(1, () -> m.server(1).world().config.bank().wantBankNotes());
                assertTrue(m.is(1, "Ann", p -> {
                    p.inventory.add(new Item(COINS, 50, false, false));
                    p.accessingBank = true;
                    return true;
                }));
                l.command(0, CustomPackets.of().deposit(COINS, 30, notes).bytes());
                waitFor(() -> m.of(1, "Ann", p -> amount(p.bank, COINS) == 30 && amount(p.inventory, COINS) == 20), "30 coins banked");
                l.command(0, CustomPackets.of().withdraw(COINS, 10, notes).bytes());
                waitFor(() -> m.of(1, "Ann", p -> amount(p.bank, COINS) == 20 && amount(p.inventory, COINS) == 30), "10 withdrawn");
                l.command(0, CustomPackets.of().bankClose().bytes());
                waitFor(() -> m.of(1, "Ann", p -> !p.accessingBank), "the bank closed");

                fastrsc.server.player.Shops shops = m.shops(1);
                assertTrue(m.is(1, "Ann", p -> {
                    shops.setAccessingShop(p, new Shop(false, 1000, 100, 60, 2, new Shop.Stock(BREAD, 5)));
                    return true;
                }));
                l.command(0, CustomPackets.of().buy(BREAD, 5, 1).bytes());
                waitFor(() -> m.of(1, "Ann", p -> slot(p, BREAD) >= 0 && amount(p.inventory, COINS) < 30), "bread bought");

                l.command(0, CustomPackets.of().logout().bytes());
                assertEquals(new TestMapLink.Controlled(0, 2, 0), l.controlled(), "logged out: CONTROLLED 2, 0");
                waitFor(() -> !m.online(1, "Ann"), "Ann out of the world");
                waitFor(() -> m.sessions("Ann") == 0, "its session released by the final save");
                l.command(0, CustomPackets.of().walk(from[0], from[1]).bytes());
                play(l, 0, 1, "Ann");
                waitFor(() -> m.online(1, "Ann"), "the id free again: a new session from the map");
            }
        }
    }

    /** Two sessions the map started, of one link, playing with each other. */
    static class BetweenTwoSessions {

        @Test
        void two_characters_trade_duel_cast_pray_chat_and_sleep(@TempDir Path dir) throws Exception {
            try (MapPlay m = MapPlay.boot(dir, "mapsocial", 1, Map.of())) {
                TestMapLink l = m.link();
                play(l, 0, 1, "Ann");
                play(l, 1, 1, "Ben");
                waitFor(() -> m.online(1, "Ann") && m.online(1, "Ben"), "both in the world");

                int ann = m.of(1, "Ann", p -> {
                    p.inventory.add(new Item(COINS, 100, false, false));
                    return p.index;
                });
                int ben = m.of(1, "Ben", p -> p.index);
                Thread.sleep(1_500);
                l.command(0, CustomPackets.of().tradeRequest(ben).bytes());
                l.command(1, CustomPackets.of().tradeRequest(ann).bytes());
                waitFor(() -> m.of(1, "Ann", p -> p.trade.active), "the trade open");
                l.command(0, CustomPackets.of().tradeOffer(COINS, 40).bytes());
                waitFor(() -> m.of(1, "Ann", p -> p.trade.offer.stream().anyMatch(i -> i.id == COINS && i.amount == 40)), "the coins offered");
                l.command(0, CustomPackets.of().tradeAccept().bytes());
                l.command(1, CustomPackets.of().tradeAccept().bytes());
                waitFor(() -> m.of(1, "Ann", p -> p.trade.accepted) && m.of(1, "Ben", p -> p.trade.accepted), "both accepted");
                l.command(0, CustomPackets.of().tradeConfirm().bytes());
                l.command(1, CustomPackets.of().tradeConfirm().bytes());
                waitFor(() -> m.of(1, "Ben", p -> amount(p.inventory, COINS) == 40), "Ben has the 40 coins");
                assertEquals(60, m.count(1, "Ann", p -> amount(p.inventory, COINS)));

                l.command(0, CustomPackets.of().duel(ben).bytes());
                waitFor(() -> m.of(1, "Ann", p -> p.duel.recipient != null && p.duel.recipient.index == ben), "a duel offered to Ben");

                int[] tele = m.on(1, () -> {
                    List<SpellDef> spells = m.server(1).world().image.definitions().spells();
                    for (int i = 0; i < spells.size(); i++) {
                        if (spells.get(i).name().equalsIgnoreCase("Varrock teleport")) {
                            return new int[] {i};
                        }
                    }
                    throw new AssertionError("no Varrock teleport");
                });
                int[] before = m.of(1, "Ann", p -> {
                    p.level[6] = 99;
                    p.maxLevel[6] = 99;
                    for (SpellDef.RuneCost r : m.server(1).world().image.definitions().spells().get(tele[0]).requiredRunes()) {
                        p.inventory.add(new Item(r.rune(), r.count(), false, false));
                    }
                    return new int[] {p.x, p.y};
                });
                l.command(0, CustomPackets.of().castOnSelf(tele[0]).bytes());
                waitFor(() -> m.of(1, "Ann", p -> Math.abs(p.y - before[1]) > 50), "Ann teleported to Varrock");

                l.command(1, CustomPackets.of().prayerOn(0).bytes());
                waitFor(() -> m.of(1, "Ben", p -> p.prayers[0]), "Ben prays");
                l.command(1, CustomPackets.of().prayerOff(0).bytes());
                waitFor(() -> m.of(1, "Ben", p -> !p.prayers[0]), "and stops");

                l.command(1, CustomPackets.of().chat("hello from the map").bytes());
                l.command(0, CustomPackets.of().packet(195, "Ben\n".getBytes(StandardCharsets.ISO_8859_1)).bytes());
                long benHash = fastrsc.server.login.Logins.usernameToHash("Ben");
                waitFor(() -> m.of(1, "Ann", p -> p.friends.containsKey(benHash)), "Ben on Ann's friends list");
                l.command(0, CustomPackets.of().privateMessage("Ben", "a private word").bytes());
                waitFor(() -> m.logged("hello from the map") && m.logged("a private word"), "Ben's chat and Ann's message to him, logged");

                // A sleeping bag's use is content's: the world puts Ben to sleep as it would.
                assertTrue(m.is(1, "Ben", p -> {
                    m.server(1).world().sleep.enterSleep(p);
                    return true;
                }));
                waitFor(() -> m.is(1, "Ben", p -> p.sleeping && p.sleepword != null), "Ben asleep, a word drawn");
                Thread.sleep(1_000);
                l.command(1, CustomPackets.of().sleepword(m.of(1, "Ben", p -> p.sleepword)).bytes());
                waitFor(() -> m.is(1, "Ben", p -> !p.sleeping), "Ben woken by the word");

                l.command(0, CustomPackets.of().logout().bytes());
                l.command(1, CustomPackets.of().logout().bytes());
                TestMapLink.Controlled a = l.controlled();
                TestMapLink.Controlled b = l.controlled();
                assertEquals(List.of(2, 2), List.of(a.state(), b.state()), "both logged out: " + a + ", " + b);
                waitFor(() -> !m.online(1, "Ann") && !m.online(1, "Ben"), "both out");
            }
        }
    }

    /** A lost link holds the session the map started; a CONTROL takes it up again; with none, the activity time-out ends it. */
    static class Held {

        @Test
        void a_lost_link_holds_its_session_which_a_control_takes_up_and_the_time_out_ends(@TempDir Path dir) throws Exception {
            try (MapPlay m = MapPlay.boot(dir, "maphold", 1, Map.of())) {
                TestMapLink l = m.link();
                play(l, 0, 1, "Ann");
                waitFor(() -> m.online(1, "Ann"), "in the world");
                l.close();
                Thread.sleep(3_000);
                assertTrue(m.online(1, "Ann"), "held after its link is lost");
                TestMapLink again = m.link();
                play(again, 5, 1, "Ann");
                assertEquals(1, m.sessions("Ann"), "taken up, not a second login");
                int x = m.of(1, "Ann", p -> p.x);
                again.command(5, CustomPackets.of().walk(x + 1, m.of(1, "Ann", p -> p.y)).bytes());
                waitFor(() -> m.of(1, "Ann", p -> p.x == x + 1), "played again");
                again.close();
                waitFor(() -> !m.online(1, "Ann"), "the activity time-out ends the held session", Duration.ofSeconds(60));
            }
        }
    }

    /** A direct login takes over a session the map started, its controls moving to the session that follows. */
    static class TakenOver {

        @Test
        void a_launcher_login_on_the_same_world_takes_over_and_the_controls_follow(@TempDir Path dir) throws Exception {
            try (MapPlay m = MapPlay.boot(dir, "maptakeover", 1, Map.of())) {
                TestMapLink l = m.link();
                play(l, 0, 1, "Ann");
                waitFor(() -> m.online(1, "Ann"), "the map's session");
                Thread.sleep(4_000);
                TestBotLink launcher = m.launcher();
                launcher.open(0, 1, 10010, "Ann");
                TestBotLink.Opened opened = launcher.opened(0, Duration.ofSeconds(15));
                assertNotNull(opened, "answered once the map's session is out");
                assertEquals(BotWire.OK, opened.status(), "the launcher takes it over: " + opened);
                waitFor(() -> m.of(1, "Ann", p -> !p.mapControlled), "the launcher's session in the world");
                assertEquals(1, m.sessions("Ann"));
                int x = m.of(1, "Ann", p -> p.x);
                l.command(0, CustomPackets.of().walk(x + 2, m.of(1, "Ann", p -> p.y)).bytes());
                waitFor(() -> m.of(1, "Ann", p -> p.x == x + 2), "the map's control now controls the launcher's session");
                launcher.close();
            }
        }

        @Test
        void a_launcher_login_on_another_world_takes_over_and_the_control_ends_left(@TempDir Path dir) throws Exception {
            try (MapPlay m = MapPlay.boot(dir, "maptakeover2", 2, Map.of())) {
                TestMapLink l = m.link();
                play(l, 0, 1, "Ann");
                waitFor(() -> m.online(1, "Ann"), "the map's session on world 1");
                Thread.sleep(4_000);
                TestBotLink launcher = m.launcher();
                launcher.open(0, 2, 10010, "Ann");
                TestBotLink.Opened opened = launcher.opened(0, Duration.ofSeconds(15));
                assertNotNull(opened);
                assertEquals(BotWire.OK, opened.status(), "the launcher takes it over on world 2: " + opened);
                assertEquals(new TestMapLink.Controlled(0, 2, 1), l.controlled(), "the session left the world: CONTROLLED 2, 1");
                waitFor(() -> m.online(2, "Ann") && !m.online(1, "Ann"), "on world 2 alone");
                assertEquals(1, m.sessions("Ann"));
                launcher.close();
            }
        }
    }

    /** The map attaches to a session another client holds, beside that client, and never logs it out. */
    static class Attached {

        @Test
        void the_map_and_a_launcher_play_one_session_and_two_links_control_it_at_once(@TempDir Path dir) throws Exception {
            try (MapPlay m = MapPlay.boot(dir, "mapattach", 1, Map.of())) {
                TestBotLink launcher = m.launcher();
                launcher.open(0, 1, 10010, "Ann");
                assertEquals(BotWire.OK, launcher.opened(0, WAIT).status());
                launcher.open(1, 1, 69, "Ben");
                assertEquals(BotWire.OK, launcher.opened(1, WAIT).status());
                waitFor(() -> m.online(1, "Ann") && m.online(1, "Ben"), "the launcher's sessions");

                TestMapLink a = m.link();
                TestMapLink b = m.link();
                play(a, 0, 1, "Ann");
                play(b, 3, 1, "Ann");
                assertEquals(1, m.sessions("Ann"), "attached, no second session");
                assertFalse(m.is(1, "Ann", p -> p.mapControlled), "still the launcher's session");

                int[] at = m.of(1, "Ann", p -> new int[] {p.x, p.y});
                launcher.drain(0);
                a.command(0, CustomPackets.of().walk(at[0] + 2, at[1]).bytes());
                waitFor(() -> m.of(1, "Ann", p -> p.x == at[0] + 2), "the map walks the launcher's character");
                assertNotNull(launcher.frame(0, Duration.ofSeconds(5)), "and the launcher's client is sent what follows");
                b.command(3, CustomPackets.of().walk(at[0], at[1]).bytes());
                launcher.packet(0, CustomPackets.WALK, (byte) (at[0] >> 8), (byte) at[0], (byte) (at[1] >> 8), (byte) at[1]);
                waitFor(() -> m.of(1, "Ann", p -> p.x == at[0]), "the second link's command and the launcher's own, in turn");

                play(a, 1, 1, "Ben");
                boolean notes = m.on(1, () -> m.server(1).world().config.bank().wantBankNotes());
                int[] ben = m.of(1, "Ben", p -> {
                    p.inventory.add(new Item(COINS, 50, false, false));
                    p.accessingBank = true;
                    return new int[] {p.x, p.y};
                });
                a.command(1, CustomPackets.of().deposit(COINS, 5, notes).walk(ben[0] + 1, ben[1]).bytes());
                waitFor(() -> m.of(1, "Ben", p -> p.x == ben[0] + 1), "69's own op, a walk, handled from the map");
                assertEquals(0, m.count(1, "Ben", p -> amount(p.bank, COINS)), "a bank deposit, an op 69 never sends, dropped");

                a.close();
                b.close();
                Thread.sleep(2_000);
                assertTrue(m.online(1, "Ann") && m.online(1, "Ben"), "the map's loss logs out no session of the launcher's");
                launcher.close();
            }
        }
    }

    /** A website session's end ends its links' controls, logging out a session the map started that nothing else controls. */
    static class Revoked {

        @Test
        void the_session_end_signs_out_the_map_and_a_renewal_without_the_right_ends_its_control(@TempDir Path dir)
                throws Exception {
            try (MapPlay m = MapPlay.boot(dir, "maprevoke", 1, Map.of())) {
                TestBotLink launcher = m.launcher();
                launcher.open(0, 1, 10010, "Cat");
                assertEquals(BotWire.OK, launcher.opened(0, WAIT).status());
                waitFor(() -> m.online(1, "Cat"), "the launcher's session in the world");
                TestMapLink l = m.link();
                play(l, 0, 1, "Ann");
                play(l, 1, 1, "Ben");
                play(l, 2, 1, "Cat");
                waitFor(() -> m.online(1, "Ann") && m.online(1, "Ben") && m.online(1, "Cat"), "all three in the world");

                l.control(TestMapLink.TOKEN, new BotWire.Out(512).str(m.token(List.of("Ann", "Cat"))));
                assertEquals(new TestMapLink.Controlled(1, 2, 2), l.controlled(), "Ben's right gone with the renewal");
                waitFor(() -> !m.online(1, "Ben"), "the session the map started for Ben logged out");

                assertTrue(m.accounts.endSessionOf(m.user, m.site.id(), "revoked by its user"));
                TestMapLink.Controlled first = l.controlled();
                TestMapLink.Controlled second = l.controlled();
                assertEquals(List.of(2, 2), List.of(first.code(), second.code()), "signed out: " + first + ", " + second);
                assertEquals(BotWire.SESSION_REJECTED, l.error());
                waitFor(() -> !m.online(1, "Ann"), "Ann's session, the map's alone, logged out");
                Thread.sleep(2_000);
                assertTrue(m.online(1, "Cat"), "the launcher's session stays");
                assertNull(m.of(1, "Ben", p -> p));
                launcher.close();
            }
        }
    }

    private static int slot(Player p, int id) {
        for (int i = 0; i < p.inventory.size(); i++) {
            if (p.inventory.get(i).id == id) {
                return i;
            }
        }
        return -1;
    }

    private static int amount(fastrsc.server.model.player.ItemList items, int id) {
        int n = 0;
        for (int i = 0; i < items.size(); i++) {
            if (items.get(i).id == id) {
                n += items.get(i).amount;
            }
        }
        return n;
    }
}
