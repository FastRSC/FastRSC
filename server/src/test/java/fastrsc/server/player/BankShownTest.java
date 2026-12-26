package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.view.ViewUpdater;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * An authentic client is shown its bank's first 255 items, the custom client every one, and each slot a client shows
 * holds the item the bank holds there, a deliberate deviation (design §2, U258). Needs {@code -Dfastrsc.dataRoot}.
 */
class BankShownTest {

    private static final int BANK_OPEN = 42;
    private static final int BANK_UPDATE = 249;

    private static ClientProfile profile(int version) {
        return ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
    }

    /** The frames of an outbox in the custom framing (a u16 of the frame's own size, the opcode, the payload). */
    private static List<byte[]> frames(Outbox o) {
        byte[] b = o.take();
        List<byte[]> out = new ArrayList<>();
        for (int at = 0; at < b.length; ) {
            int size = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
            out.add(java.util.Arrays.copyOfRange(b, at + 2, at + size));
            at += size;
        }
        return out;
    }

    /** {@code items}' updates applied as a 177 or 235 client applies them to its bank of 256 slots. */
    private static final class ClientBank {
        final List<int[]> slots = new ArrayList<>();

        void read(List<byte[]> frames) {
            for (byte[] f : frames) {
                int op = f[0] & 0xFF;
                if (op == BANK_OPEN) {
                    slots.clear();
                    int count = f[1] & 0xFF;
                    int at = 3;
                    for (int i = 0; i < count; i++) {
                        int id = (f[at] & 0xFF) << 8 | f[at + 1] & 0xFF;
                        int[] amount = amount(f, at + 2);
                        slots.add(new int[] {id, amount[0]});
                        at = amount[1];
                    }
                    assertEquals(f.length, at, "the bank packet holds the items its count says");
                } else if (op == BANK_UPDATE) {
                    int slot = f[1] & 0xFF;
                    int id = (f[2] & 0xFF) << 8 | f[3] & 0xFF;
                    int amount = amount(f, 4)[0];
                    assertTrue(slot < 255, "an update of slot " + slot + ", past what the client is shown");
                    if (amount == 0) {
                        slots.remove(slot);
                    } else if (slot < slots.size()) {
                        slots.set(slot, new int[] {id, amount});
                    } else {
                        assertEquals(slots.size(), slot, "an update adds at the end");
                        slots.add(new int[] {id, amount});
                    }
                }
            }
        }

        /** {@code writeUnsignedShortInt}'s value at {@code at}, and where it ends. */
        private static int[] amount(byte[] f, int at) {
            int hi = f[at] & 0xFF;
            if (hi < 128) {
                return new int[] {hi << 8 | f[at + 1] & 0xFF, at + 2};
            }
            int v = (hi & 0x7F) << 24 | (f[at + 1] & 0xFF) << 16 | (f[at + 2] & 0xFF) << 8 | f[at + 3] & 0xFF;
            return new int[] {v, at + 4};
        }

        /** Whether the client shows the bank's first slots, each the item the bank holds there. */
        void shows(List<Item> bank, int n) {
            assertEquals(Math.min(n, bank.size()), slots.size(), "the client shows the bank's first " + n);
            for (int i = 0; i < slots.size(); i++) {
                assertEquals(bank.get(i).id, slots.get(i)[0], "slot " + i + "'s item");
                assertEquals(bank.get(i).amount, slots.get(i)[1], "slot " + i + "'s amount");
            }
        }
    }

    /**
     * A 235 client with 300 items banked is shown the first 255; a withdraw empties slots among them and the next one
     * comes in, a deposit past them and a withdraw of one past them send nothing, and nothing is lost on the way.
     */
    @Test
    void anAuthenticClientIsShownItsBanksFirst255Items() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", java.util.Map.of("want_custom_banks", "true"));
        Items items = new Items(world, new WorldEntry(world, new ViewUpdater(world)));
        Player p = TestWorld.player(world, "banker", 1, 120, 648);
        p.profile = profile(235);
        p.out.plain(Codecs.Framing.CUSTOM, Codecs.generator(ClientProfile.Family.R235, null));
        List<Integer> ids = new ArrayList<>();
        for (int id = 1; ids.size() < 301; id++) {
            ids.add(id);
        }
        for (int i = 0; i < 300; i++) {
            p.bank.add(new Item(ids.get(i), 10 + i, false, false));
        }
        ClientBank client = new ClientBank();
        items.showBank(p);
        client.read(frames(p.out));
        client.shows(p.bank, 255);

        assertTrue(items.bankRemove(p, ids.get(10), 20, true), "slot 10 taken whole");
        client.read(frames(p.out));
        client.shows(p.bank, 255);
        assertEquals(ids.get(255), client.slots.get(254)[0], "the first item past the client's slots comes into its last");

        assertTrue(items.bankRemove(p, ids.get(3), 5, true), "slot 3 taken in part");
        client.read(frames(p.out));
        client.shows(p.bank, 255);

        assertTrue(items.bankRemove(p, ids.get(280), 1, true), "an item past the client's slots, taken by its id");
        assertEquals(0, frames(p.out).size(), "nothing sent of a slot the client is not shown");
        client.shows(p.bank, 255);

        assertTrue(items.bankAdd(p, ids.get(300), 7, true), "a deposit of an item new to the bank");
        assertEquals(0, frames(p.out).size(), "it goes past the client's slots, unsent");
        assertEquals(ids.get(300), p.bank.getLast().id, "and stays in the bank");
        long stored = 0;
        for (Item b : p.bank) {
            stored += b.amount;
        }
        long want = 7 - 20 - 5 - 1;
        for (int i = 0; i < 300; i++) {
            want += 10 + i;
        }
        assertEquals(want, stored, "nothing lost or made");

        Player custom = TestWorld.player(world, "custom", 2, 120, 648);
        custom.profile = profile(10010);
        custom.bank.addAll(p.bank);
        items.showBank(custom);
        byte[] open = frames(custom.out).stream().filter(f -> (f[0] & 0xFF) == BANK_OPEN).findFirst().orElseThrow();
        assertEquals(custom.bank.size(), (open[1] & 0xFF) << 8 | open[2] & 0xFF, "the custom client is shown every item");
    }
}
