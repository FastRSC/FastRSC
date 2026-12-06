package fastrsc.backbone.social;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.social.StaffOrder;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * Staff changes across worlds, which upstream's one world has no counterpart for: an account change made on a world
 * reaches every world, whatever its realm, itself among them, at their next boundary, once each, a later version only;
 * its kick is the holding world's alone; a rename's change retires the old name from every world's account index,
 * and the name that replaces it in another case stays; a character made on a world reaches every other world's
 * staff index; an IP ban or mute reaches every other world of the deployment; and a message of a kind the jar does not
 * have is passed over.
 */
class StaffOrdersTest {

    /** An account change as a world received it: the world, the account, its version and its user's flags. */
    private static String brief(Object o) {
        Object[] a = (Object[]) o;
        StaffOrder.AccountChanged c = (StaffOrder.AccountChanged) a[1];
        StringBuilder b = new StringBuilder(a[0] + " " + c.state().username() + " v" + c.state().version());
        for (CharacterStore.Flag f : CharacterStore.Flag.values()) {
            if (c.state().flags().get(f) != null) {
                b.append(' ').append(f.key).append('=').append(c.state().flags().get(f));
            }
        }
        return b.toString();
    }

    @Test
    void an_order_reaches_the_realms_other_worlds_and_a_retired_name_leaves_every_index() {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "staff orders", Endpoint.Mode.STEPPED)) {
            SimWorld one = new SimWorld(d.register(1, "One", Fixtures.RADIUM, false));
            SimWorld two = new SimWorld(d.register(2, "Two", Fixtures.RADIUM, false));
            SimWorld three = new SimWorld(d.register(3, "Three", Fixtures.KIMCHI, false));
            List<SimWorld> worlds = List.of(one, two, three);
            Lockstep lockstep = new Lockstep(worlds);
            List<Object> applied = new ArrayList<>();
            for (SimWorld w : worlds) {
                w.backbone.staffReceiver(o -> applied.add(o instanceof StaffOrder.AccountChanged
                        ? new Object[] {w.node.number(), o} : w.node.number() + " " + o));
            }
            one.register("Alice").register("Bob");
            lockstep.steps(2);
            assertNotNull(three.backbone.account("alice"));
            // Each registration made the account's character in the other realm too, which every other world is told of.
            assertEquals(List.of("2 Alice kimchi", "2 Bob kimchi", "3 Alice kimchi", "3 Bob kimchi"), applied.stream()
                    .map(o -> o.toString().replaceAll("^(\\d+) CharacterMade\\[.*username=(\\w+),.*realm=(\\w+)\\]$", "$1 $2 $3"))
                    .sorted().toList());
            applied.clear();

            fastrsc.server.persist.CharacterStore.AccountState muted = one.store.changeAccount(new fastrsc.server.persist.CharacterStore.AccountChange(
                    "Alice", null, null, List.of(new fastrsc.server.persist.CharacterStore.FlagChange(
                            fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, -1L, fastrsc.server.persist.CharacterStore.FlagMode.SET)), false, null, "mute", null, null), null).join().made().orElseThrow();
            assertEquals(1, muted.version());
            assertEquals(List.of(), applied, "at the next boundary");
            lockstep.steps(2);
            // Every world, the one that made it among them: a kick of a session its own claim took is its own to apply.
            assertEquals(List.of("1 " + muted.username() + " v1 mute_expires=-1", "2 " + muted.username() + " v1 mute_expires=-1",
                    "3 " + muted.username() + " v1 mute_expires=-1"), applied.stream().map(StaffOrdersTest::brief).sorted().toList());

            // The same notification again, as a resync delivers it: passed over by its version.
            applied.clear();
            d.bus().announce(Message.of(Message.ALL_WORLDS, Wire.STAFF, Wire.staff(new Wire.Staff("",
                    new StaffOrder.AccountChanged(muted, null, 0, 0, false, List.of(), 1, false)))));
            lockstep.steps(2);
            assertEquals(List.of(), applied, "every world has seen it");

            // A ban's kick, of the session world 2 holds at epoch 4: world 2 alone takes the kick, and only at that epoch.
            applied.clear();
            fastrsc.server.persist.CharacterStore.AccountState banned = new fastrsc.server.persist.CharacterStore.AccountState(muted.id(),
                    "Alice", "", 10, 2, -1, muted.flags());
            d.bus().announce(Message.of(Message.EVERY_WORLD, Wire.STAFF, Wire.staff(new Wire.Staff("",
                    new StaffOrder.AccountChanged(banned, null, 2, 4, true, List.of(), 1, false)))));
            lockstep.steps(2);
            for (Object o : applied) {
                assertEquals(0, ((StaffOrder.AccountChanged) ((Object[]) o)[1]).heldWorld(), "no world holds Alice at epoch 4");
            }
            assertEquals(3, applied.size());

            // A rename's change: the old name leaves every index, the new one comes, in another case too.
            applied.clear();
            fastrsc.server.persist.CharacterStore.AccountState alicia = new fastrsc.server.persist.CharacterStore.AccountState(muted.id(),
                    "Alicia", "Alice", 10, 3, -1, muted.flags());
            d.bus().announce(Message.of(Message.EVERY_WORLD, Wire.STAFF, Wire.staff(new Wire.Staff("",
                    new StaffOrder.AccountChanged(alicia, "Alice", 0, 0, false, List.of(), 1, false)))));
            d.bus().announce(Message.of(Message.EVERY_WORLD, Wire.ACCOUNT, Wire.account(new Wire.Account("", "BOB", "", 10))));
            lockstep.steps(2);
            for (SimWorld w : worlds) {
                assertNull(w.backbone.account("alice"), "world " + w.node.number());
                assertEquals("Alicia", w.backbone.account("ALICIA").username());
                assertEquals("BOB", w.backbone.account("bob").username());
            }
            // The staff index's order of a character made: every other world's, whatever its realm, which reads it as of its
            // realm, as every world's index holds every identity (docs/account-changes.md §4.8).
            applied.clear();
            two.backbone.staffElsewhere(new StaffOrder.CharacterMade(5, "Dan", 10, "10.0.0.1", null, 7, 32, Fixtures.RADIUM));
            lockstep.steps(2);
            String dan = "CharacterMade[id=5, username=Dan, groupId=10, loginIp=10.0.0.1, creationIp=null, loginDate=7, totalLevel=32, realm="
                    + Fixtures.RADIUM + "]";
            assertEquals(List.of("1 " + dan, "3 " + dan), applied.stream().map(String::valueOf).sorted().toList());

            // An IP ban or mute is the deployment's, a deliberate deviation (design §2, D-ip-sanctions-shared): every other
            // world's, whatever its realm.
            applied.clear();
            one.backbone.staffElsewhere(new StaffOrder.IpSanctioned(false, "10.0.0.5", 60_000, StaffOrder.Listed.UNTOUCHED, 3, 1));
            one.backbone.staffElsewhere(new StaffOrder.IpSanctioned(true, "10.0.0.6", -1, StaffOrder.Listed.ADDED, 1, 1));
            one.backbone.staffElsewhere(new StaffOrder.IpSanctionsCleared(true, 2));
            one.backbone.staffElsewhere(new StaffOrder.IpSanctionsReloaded(false, 4));
            lockstep.steps(2);
            List<String> ip = List.of("IpSanctioned[mute=false, host=10.0.0.5, until=60000, list=UNTOUCHED, version=3, world=1]",
                    "IpSanctioned[mute=true, host=10.0.0.6, until=-1, list=ADDED, version=1, world=1]",
                    "IpSanctionsCleared[mute=true, version=2]", "IpSanctionsReloaded[mute=false, version=4]");
            assertEquals(java.util.stream.Stream.of(2, 3).flatMap(n -> ip.stream().map(o -> n + " " + o)).sorted().toList(),
                    applied.stream().map(String::valueOf).sorted().toList());

            // A kind, and an order, this jar does not have, as a world on a newer jar sends them: passed over, logged once
            // each kind, and what follows still applies.
            List<String> logged = new ArrayList<>();
            two.backbone.log(logged::add);
            applied.clear();
            for (int i = 0; i < 2; i++) {
                d.bus().announce(Message.of(Message.EVERY_WORLD, 99, new byte[] {1, 2, 3}));
                d.bus().announce(Message.of(Message.EVERY_WORLD, Wire.STAFF, new byte[] {0, 0, 77}));
            }
            d.bus().announce(Message.of(Message.EVERY_WORLD, Wire.STAFF, Wire.staff(new Wire.Staff("", new StaffOrder.IpSanctionsCleared(false, 0)))));
            lockstep.steps(2);
            assertEquals(List.of("1 IpSanctionsCleared[mute=false, version=0]", "2 IpSanctionsCleared[mute=false, version=0]",
                    "3 IpSanctionsCleared[mute=false, version=0]"),
                    applied.stream().map(String::valueOf).sorted().toList());
            assertEquals(2, logged.size(), logged.toString());
            assertTrue(logged.getFirst().startsWith("the bus: a message of kind 99 from world 0 is not one this jar knows"), logged.toString());
            for (SimWorld w : worlds) {
                w.store.close();
                w.node.close();
            }
        }
    }

    /**
     * An account change reads across two jar versions through a rolling upgrade: the fields this jar added (the held world
     * and epoch, the world that wrote it, the target's lines) follow the older jar's and are read only while bytes remain.
     * An older jar's change reads with its kick and no lines; an older jar reads this jar's kick where it always did, and a
     * change that only tells its target as no kick. A self-service logout's flag follows them all; a jar without it reads
     * the change as a kick. The sessions in other realms a kick also ends follow last; a jar without them reads none.
     * A deliberate deviation (design §2, D-self-service-logout).
     */
    @Test
    void an_account_change_reads_across_two_jar_versions() {
        CharacterStore.AccountState state = new CharacterStore.AccountState(7, "Alice", "", 10, 3, -1,
                new CharacterStore.UserFlags(-1L, 600_000L, false, true));
        String line = "@whi@You have been banned";
        StaffOrder.AccountChanged kick = new StaffOrder.AccountChanged(state, null, 2, 4, true, List.of(line), 1, true);
        byte[] bytes = Wire.staff(new Wire.Staff("", kick));
        assertEquals(kick, Wire.staff(bytes).order());
        StaffOrder.AccountChanged logOut = new StaffOrder.AccountChanged(state, null, 2, 4, true, List.of(), 1, false, true);
        byte[] logOutBytes = Wire.staff(new Wire.Staff("", logOut));
        assertEquals(logOut, Wire.staff(logOutBytes).order(), "a self-service logout");
        StaffOrder.AccountChanged both = new StaffOrder.AccountChanged(state, null, 2, 4, true, List.of(line), 1, true, false,
                List.of(new StaffOrder.Held(3, 9)));
        byte[] bothBytes = Wire.staff(new Wire.Staff("", both));
        assertEquals(both, Wire.staff(bothBytes).order(), "a kick of a session in each realm");
        assertEquals(kick, Wire.staff(java.util.Arrays.copyOf(bothBytes, bothBytes.length - 2 - 4 - 8)).order(),
                "a jar without the other realms' sessions reads none");
        // The other realms' sessions' count, two bytes, ends each change.
        assertEquals(new StaffOrder.AccountChanged(state, null, 2, 4, true, List.of(), 1, false),
                Wire.staff(java.util.Arrays.copyOf(logOutBytes, logOutBytes.length - 3)).order(),
                "a jar without the self-service logout reads a kick");
        assertEquals(new StaffOrder.AccountChanged(state, null, 2, 4, true, List.of(line), 1, false),
                Wire.staff(java.util.Arrays.copyOf(bytes, bytes.length - 4)).order(), "a change of a jar without the later unregister");
        // What follows the kick's epoch: the held world, its epoch, the writing world, the lines' count and the line,
        // whether a later unregister follows the kick, whether it is a self-service logout, and the other realms' count.
        int added = 4 + 8 + 4 + 2 + 2 + line.length() + 1 + 1 + 2;
        assertEquals(new StaffOrder.AccountChanged(state, null, 2, 4, true, List.of(), -1, false),
                Wire.staff(java.util.Arrays.copyOf(bytes, bytes.length - added)).order(), "an older jar's change");
        StaffOrder.AccountChanged told = new StaffOrder.AccountChanged(state, null, 2, 4, false, List.of(line), 1, false);
        byte[] toldBytes = Wire.staff(new Wire.Staff("", told));
        assertEquals(new StaffOrder.AccountChanged(state, null, 0, 0, false, List.of(), -1, false),
                Wire.staff(java.util.Arrays.copyOf(toldBytes, toldBytes.length - added)).order(), "what an older jar reads of it");
    }

    /**
     * An IP ban's, a clear's and a reload's version, and the ban's world, follow the fields an older jar reads, which reads
     * the order as before; an older jar's order reads with no version, which a world applies as it comes.
     * A deliberate deviation (design §2, D-ip-sanctions-shared).
     */
    @Test
    void an_ip_orders_version_reads_across_two_jar_versions() {
        StaffOrder.IpSanctioned ban = new StaffOrder.IpSanctioned(true, "10.0.0.5", 60_000, StaffOrder.Listed.UNTOUCHED, 9, 2);
        byte[] bytes = Wire.staff(new Wire.Staff("", ban));
        assertEquals(ban, Wire.staff(bytes).order());
        assertEquals(new StaffOrder.IpSanctioned(true, "10.0.0.5", 60_000, StaffOrder.Listed.UNTOUCHED, 0, 0),
                Wire.staff(java.util.Arrays.copyOf(bytes, bytes.length - 8 - 4)).order(), "an older jar's ban");
        for (StaffOrder o : List.of(new StaffOrder.IpSanctionsCleared(false, 10), new StaffOrder.IpSanctionsReloaded(true, 11))) {
            byte[] b = Wire.staff(new Wire.Staff("", o));
            assertEquals(o, Wire.staff(b).order());
            StaffOrder older = Wire.staff(java.util.Arrays.copyOf(b, b.length - 8)).order();
            assertEquals(o instanceof StaffOrder.IpSanctionsCleared ? new StaffOrder.IpSanctionsCleared(false, 0)
                    : new StaffOrder.IpSanctionsReloaded(true, 0), older, "an older jar's " + o);
        }
    }

    /**
     * A parked rename carries the staff member to tell once it is made, after the fields an older jar reads, which reads it
     * as before; one of an older jar's reads with nobody to tell. The line to that staff member reads as written.
     */
    @Test
    void a_parked_renames_issuer_reads_across_two_jar_versions() {
        CharacterStore.Rename r = new CharacterStore.Rename(5, "gus", "Gustav", "gus", 0, 0, 1_000, "admin1", "test");
        StaffOrder.RenameParked parked = new StaffOrder.RenameParked(r, 2, 7, List.of("told"), "admin1");
        byte[] bytes = Wire.staff(new Wire.Staff("", parked));
        assertEquals(parked, Wire.staff(bytes).order());
        assertEquals(new StaffOrder.RenameParked(r, 2, 7, List.of("told"), ""),
                Wire.staff(java.util.Arrays.copyOf(bytes, bytes.length - (2 + "admin1".length()))).order(), "an older jar's");
        StaffOrder.Told told = new StaffOrder.Told("admin1", List.of("@red@gus@whi@ was successfully renamed to @cya@Gustav"));
        assertEquals(told, Wire.staff(Wire.staff(new Wire.Staff("", told))).order());
    }
}
