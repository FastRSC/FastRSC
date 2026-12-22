package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.function.IntPredicate;
import java.util.stream.Collectors;
import org.junit.jupiter.api.Test;

/**
 * A hosted seat's records (docs/hosted-engine.md §3) carry what the custom client reads of the same events, over every
 * {@link Outbound} record: the generator tests' cases at the custom client's version, and the custom client's own
 * records beside them, each written by the custom {@link fastrsc.server.protocol.custom.Generator} and read as the
 * custom client reads it, and written by {@link HostedGenerator} and read as a record (both {@link HostedFacts}). A
 * sample of each kind goes to {@code hosted-record-vectors.txt}, which the engine's reader is held to
 * ({@code engine/src/link/records.rs}); {@code FASTRSC_HOSTED_VECTORS=write} in the environment writes it again.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedGeneratorTest {

    private static final int CUSTOM_VERSION = 10009;
    /** Which items stack, for the samples: the generator's amounts are made to agree with it (see {@link #served}). */
    private static final IntPredicate STACKS = id -> id % 3 == 1;
    private static final String VECTORS = "hosted-record-vectors.txt";
    /** The samples of each kind the vector file keeps. */
    private static final int PER_KIND = 6;

    /** The records the custom client is sent nothing for, and the hosted seat neither. */
    private static final Set<Class<?>> NOT_SENT = Set.of(Outbound.Yoptin.class, Outbound.WelcomeInfo.class,
            Outbound.PlaySound.class, Outbound.TickEnd.class);

    @Test
    void every_outbound_record_has_samples() {
        Set<String> sampled = samples().stream().map(o -> o.getClass().getSimpleName()).collect(Collectors.toCollection(TreeSet::new));
        Set<String> all = Arrays.stream(Outbound.class.getPermittedSubclasses()).map(Class::getSimpleName)
                .collect(Collectors.toCollection(TreeSet::new));
        all.removeAll(sampled);
        assertEquals(Set.of(), all, "records with no sample");
    }

    @Test
    void each_record_carries_what_the_custom_client_reads_of_its_packet() {
        int compared = 0;
        for (Outbound p : samples()) {
            List<String> custom;
            try {
                custom = customFacts(p);
            } catch (RuntimeException e) {
                throw new AssertionError(p + ": " + e.getMessage(), e);
            }
            if (p instanceof Outbound.Built b && !hostedBuilt(b.opcode())) {
                assertThrows(IllegalStateException.class, () -> hosted(p), "a built " + b.opcode() + " no record maps");
                assertTrue(custom.isEmpty(), "a view packet " + b.opcode());
                continue;
            }
            List<HostedFacts.Frame> frames = hosted(p);
            if (NOT_SENT.contains(p.getClass())) {
                assertEquals(List.of(), frames, p + " is not sent to a hosted seat");
                continue;
            }
            List<String> facts = frames.stream().map(HostedFacts::hosted).toList();
            assertEquals(custom, facts, String.valueOf(p));
            compared++;
        }
        assertTrue(compared > 1000, compared + " compared");
    }

    @Test
    void the_engines_reader_is_held_to_the_vectors() throws IOException {
        String want = vectors();
        if ("write".equals(System.getenv("FASTRSC_HOSTED_VECTORS"))) {
            Path file = Path.of("src/test/resources/fastrsc/server/protocol", VECTORS);
            Files.writeString(file, want);
            return;
        }
        try (InputStream in = HostedGeneratorTest.class.getResourceAsStream(VECTORS)) {
            assertEquals(want, new String(in.readAllBytes(), StandardCharsets.UTF_8),
                    "the vectors as written: FASTRSC_HOSTED_VECTORS=write writes them again");
        }
    }

    /** Each hosted record kind's samples, at most {@link #PER_KIND}, spread over its samples: name, the record, its fact. */
    private static String vectors() {
        Map<Integer, List<String[]>> byKind = new LinkedHashMap<>();
        for (Outbound p : samples()) {
            if (p instanceof Outbound.Built b && !hostedBuilt(b.opcode())) {
                continue;
            }
            for (HostedFacts.Frame f : hosted(p)) {
                byte[] record = record(f);
                byKind.computeIfAbsent(f.op(), k -> new ArrayList<>()).add(new String[] {HexFormat.of().formatHex(record),
                        HostedFacts.hosted(f)});
            }
        }
        StringBuilder b = new StringBuilder();
        b.append("# A hosted seat's records, name TAB the record (u16 size, u8 kind, fields) in hex TAB its fact as\n");
        b.append("# HostedFacts renders it: HostedGeneratorTest writes them, the engine's link::records reads them.\n");
        new TreeSet<>(byKind.keySet()).forEach(kind -> {
            List<String[]> all = byKind.get(kind);
            List<String[]> distinct = new ArrayList<>(all.stream().collect(Collectors.toMap(s -> s[0], s -> s, (x, y) -> x,
                    LinkedHashMap::new)).values());
            int n = Math.min(PER_KIND, distinct.size());
            for (int i = 0; i < n; i++) {
                String[] s = distinct.get(n == 1 ? 0 : i * (distinct.size() - 1) / (n - 1));
                b.append(HostedFacts.name(kind).toLowerCase(java.util.Locale.ROOT)).append('-').append(i).append('\t')
                        .append(s[0]).append('\t').append(s[1]).append('\n');
            }
        });
        return b.toString();
    }

    private static byte[] record(HostedFacts.Frame f) {
        byte[] r = new byte[f.body().length + 3];
        r[0] = (byte) (r.length >> 8);
        r[1] = (byte) r.length;
        r[2] = (byte) f.op();
        System.arraycopy(f.body(), 0, r, 3, f.body().length);
        return r;
    }

    private static boolean hostedBuilt(int opcode) {
        return Set.of(36, 59, 83, 117, 133, 135, 136, 137, 194, 203, 224, 232, 252).contains(opcode);
    }

    private static List<HostedFacts.Frame> hosted(Outbound p) {
        Outbox o = new Outbox();
        o.plain(Codecs.Framing.CUSTOM, HostedGenerator.INSTANCE);
        o.send(p);
        return HostedFacts.frames(o.take());
    }

    private static List<String> customFacts(Outbound p) {
        Outbox o = new Outbox();
        o.send(p);
        boolean notes = switch (p) {
            case Outbound.TradeItems t -> t.notes();
            case Outbound.TradeConfirm t -> t.theirNotes();
            case Outbound.DuelOpponentItems d -> d.notes();
            case Outbound.DuelConfirm d -> d.notes();
            default -> false;
        };
        HostedFacts.Reading at = new HostedFacts.Reading(STACKS, notes);
        List<String> out = new ArrayList<>();
        for (HostedFacts.Frame f : HostedFacts.frames(o.take())) {
            out.addAll(HostedFacts.custom(f, at));
        }
        return out;
    }

    /** The samples: the generator tests' cases for the custom client, and the records no other client is sent. */
    static List<Outbound> samples() {
        List<Outbound> out = new ArrayList<>();
        for (GeneratorCases.Case c : new GeneratorCases(null, CUSTOM_VERSION).build()) {
            if (c.parts() != null) {
                c.parts().forEach(part -> out.add(part.mine()));
            }
            if (c.mine() != null) {
                out.add(c.mine());
            }
        }
        out.addAll(customOnly());
        return out.stream().map(HostedGeneratorTest::served).filter(p -> p != null).toList();
    }

    /**
     * {@code p} as the server makes it: an item's amount above 0 just where the item stacks or is noted, its id below
     * 32768; a trade's two offers noted alike, as one world sends them. Null for a sample no server sends.
     */
    private static Outbound served(Outbound p) {
        return switch (p) {
            case Outbound.Inventory i -> new Outbound.Inventory(i.items().stream().map(HostedGeneratorTest::shown).toList());
            case Outbound.InventoryAfterWithdraw w -> new Outbound.InventoryAfterWithdraw(
                    new Outbound.Inventory(w.inventory().items().stream().map(HostedGeneratorTest::shown).toList()));
            case Outbound.InventoryUpdateItem u -> u.item().id() == 0 && u.item().amount() == 0 ? u
                    : new Outbound.InventoryUpdateItem(u.slot(), shown(u.item()));
            case Outbound.TradeConfirm t when t.theirNotes() != t.myNotes() -> null;
            case Outbound.SleepFatigue f -> new Outbound.SleepFatigue(f.serverFatigue(),
                    fastrsc.server.player.Sleep.fatigueBytes(f.serverFatigue()));
            default -> p;
        };
    }

    private static Outbound.Shown shown(Outbound.Shown s) {
        int id = s.id() & 0x7FFF;
        boolean sent = STACKS.test(id) || s.noted();
        return new Outbound.Shown(id, sent ? Math.max(s.amount(), 1) : 0, s.noted(), s.wielded());
    }

    /** The custom client's own records, and the built packets a seat is sent, over a few values each. */
    private static List<Outbound> customOnly() {
        List<Outbound> out = new ArrayList<>();
        String[] names = {"", "Zezima", "naïve €", "y".repeat(300)};
        for (boolean b : new boolean[] {false, true}) {
            out.add(new Outbound.OnBlackHole(b));
            out.add(new Outbound.ExperienceToggle(b));
        }
        for (int v : new int[] {0, 1, 3, 255}) {
            out.add(new Outbound.CombatStyle(v));
            out.add(new Outbound.ExpShared(v * 257));
        }
        for (int v : new int[] {0, 1, 31, 32, 600, 41942}) {
            out.add(new Outbound.SystemUpdate(v, v * 50 / 32));
        }
        out.add(new Outbound.AuctionClear());
        out.add(new Outbound.AuctionChunk(List.of()));
        out.add(new Outbound.AuctionChunk(List.of(new Outbound.AuctionListing(7, 10, 5000, 3, true, "Zezima", 48),
                new Outbound.AuctionListing(-1, 1277, 1, Integer.MAX_VALUE, false, "naïve €", 0))));
        for (String n : names) {
            out.add(new Outbound.PartyInvitation(n, "The " + n));
            out.add(new Outbound.ClanInvitation(n, "Clan " + n));
            out.add(new Outbound.IgnoreRenamed(n, "Old", true));
            out.add(new Outbound.IgnoreRenamed("New", n, false));
            out.add(new Outbound.KillAnnouncement(n, "Bob", 3));
        }
        out.add(new Outbound.PartyLeave());
        out.add(new Outbound.ClanLeave());
        out.add(new Outbound.PartyInfo("Zezima", true, List.of()));
        out.add(new Outbound.PartyInfo("Bob", false, List.of(new Outbound.PartyRow("Bob", 1, true, 10, 12, 30, 0, 0, 1, 2, 0, 1, 1234L),
                new Outbound.PartyRow("naïve €", 0, false, 255, 255, 126, 1, 1, 0, 2, 1, 0, -1L))));
        out.add(new Outbound.PartySettings(0, 1, 2, true, false));
        out.add(new Outbound.PartyList(List.of()));
        out.add(new Outbound.PartyList(List.of(new Outbound.PartyListed(3, 2, 1, 40), new Outbound.PartyListed(65535, 255, 0, -1))));
        out.add(new Outbound.ClanInfo("Clan", "CL", "Zezima", true, List.of()));
        out.add(new Outbound.ClanInfo("Clan", "", "Bob", false, List.of(new Outbound.ClanRow("Bob", 1, true),
                new Outbound.ClanRow("naïve €", 0, false))));
        out.add(new Outbound.ClanSettings(2, 1, 0, false, true));
        out.add(new Outbound.ClanList(List.of(new Outbound.ClanListed(1, "Clan", "CL", 5, 1, 100),
                new Outbound.ClanListed(2, "", "", 0, 0, 0))));
        for (int[] k : new int[][] {{0, -1, 0}, {1234, 51, 7}, {Integer.MAX_VALUE, 0, -1}}) {
            out.add(new Outbound.NpcKills(k[0], k[1], k[2]));
        }
        for (long v : new long[] {0, 1, Long.MAX_VALUE, -1}) {
            out.add(new Outbound.OpenPkPoints(v));
        }
        out.add(new Outbound.UnlockedAppearances(new boolean[0]));
        out.add(new Outbound.UnlockedAppearances(new boolean[] {true, false, true, true, false, false, true, false, true}));
        out.add(new Outbound.Equipment(0, List.of()));
        out.add(new Outbound.Equipment(3, List.of(new int[] {0, 1277, 0}, new int[] {4, 10, 500}, new int[] {12, 13, 1})));
        out.add(new Outbound.EquipmentUpdate(4, 0xFFFF, 0));
        out.add(new Outbound.EquipmentUpdate(4, 1277, 0));
        out.add(new Outbound.EquipmentUpdate(13, 10, 1_000_000));
        List<Outbound.Shown> pack = new ArrayList<>();
        List<Outbound.Shown> worn = new ArrayList<>();
        for (int i = 0; i < 30; i++) {
            pack.add(i % 4 == 0 ? null : i % 4 == 1 ? new Outbound.Shown(10, 25 + i, false, false)
                    : i % 4 == 2 ? new Outbound.Shown(1277, 0, false, false) : new Outbound.Shown(546, 3, true, false));
        }
        for (int i = 0; i < 14; i++) {
            worn.add(i % 3 == 0 ? null : i % 3 == 1 ? new Outbound.Shown(1277, 0, false, true) : new Outbound.Shown(10, 7, false, true));
        }
        out.add(new Outbound.BankPreset(0, pack, worn));
        out.add(new Outbound.BankPreset(1, java.util.Collections.nCopies(30, null), java.util.Collections.nCopies(14, null)));
        out.add(new Outbound.InventoryAfterWithdraw(new Outbound.Inventory(List.of(new Outbound.Shown(10, 5, false, false),
                new Outbound.Shown(1277, 0, false, true)))));
        List<Outbound.Offered> theirs = List.of(new Outbound.Offered(10, 100, false), new Outbound.Offered(546, 2, true));
        List<Outbound.Offered> mine = List.of(new Outbound.Offered(1277, 1, false));
        out.add(new Outbound.TradeItems(theirs, mine, true));
        out.add(new Outbound.TradeConfirm("Bob", theirs, true, mine, true));
        out.add(new Outbound.DuelOpponentItems(theirs, true));
        out.add(new Outbound.DuelConfirm("Bob", theirs, mine, true, new boolean[] {true, false, false, true}));
        out.add(new Outbound.Built(59, new byte[0]));
        out.add(new Outbound.Built(83, new byte[0]));
        out.add(new Outbound.Built(117, new byte[] {1, 2, 3, (byte) 0xFF}));
        out.add(new Outbound.Built(117, new byte[0]));
        for (int op : new int[] {137, 194, 203, 224, 232, 252}) {
            out.add(new Outbound.Built(op, new byte[0]));
        }
        out.add(new Outbound.Built(36, new byte[] {1, 2, (byte) -3}));
        out.add(new Outbound.Built(36, new byte[] {0, (byte) -16, 15}));
        out.add(new Outbound.Built(135, new byte[] {1}));
        out.add(new Outbound.Built(135, new byte[] {0}));
        out.add(new Outbound.Built(133, new byte[] {6, 0}));
        out.add(new Outbound.Built(133, new byte[] {6, 1, 0, 40, 1, 2, 9, 1}));
        out.add(new Outbound.Built(133, new byte[] {6, 1, (byte) 0xFF, (byte) 0xFF, 0, 0, 0, 0}));
        out.add(new Outbound.Built(133, new byte[] {6, 2}));
        out.add(new Outbound.Built(136, new byte[] {0, 0}));
        java.io.ByteArrayOutputStream online = new java.io.ByteArrayOutputStream();
        online.writeBytes(new byte[] {0, 3});
        for (String[] p : new String[][] {{"Alice", "Lumbridge"}, {"naïve €", ""}}) {
            online.writeBytes((p[0] + "\n").getBytes(StandardCharsets.UTF_8));
            online.writeBytes(new byte[] {0, 0, 0, 2});
            online.writeBytes((p[1] + "\n").getBytes(StandardCharsets.UTF_8));
        }
        out.add(new Outbound.Built(136, online.toByteArray()));
        return out;
    }
}
