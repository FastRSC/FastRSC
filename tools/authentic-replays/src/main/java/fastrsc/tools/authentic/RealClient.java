package fastrsc.tools.authentic;

import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * What a real 235 client received in one rscplus recording of a session on a local server (docs/real-client.md): every
 * server packet against upstream's 235 layout, the player and NPC lists as the client keeps them, and the player
 * updates' shape (catalogue P3 and P4 of docs/authentic-replays.md).
 *
 * <p>The client's lists: SEND_PLAYER_COORDS (191) and SEND_NPC_COORDS (79) carry the count the client holds, then an
 * entry per known mob, then the new ones; the next packet's count must be this one's less the removed plus the new.
 * A count that disagrees is a list the client and the server no longer share: the 255 cap's wrap at 256 shows here.
 *
 * <p>Usage: {@code RealClient <replay dir>...}; upstream's checkout, whose item definitions say which inventory entries
 * carry an amount, is {@code -Dupstream=<dir>}, by default {@code ~/projects/openrsc/openrsc-upstream}. With
 * {@code --jagex [archive root]} it reads every recording of Jagex's servers instead (section 1 of
 * docs/authentic-replays.md) for the same shapes in aggregate: how large a player update and how many players added in
 * one tick a real 235 client was ever sent.
 */
public final class RealClient {

    private RealClient() {}

    /** Upstream's group of each player update type, the order its packet writes them (GameStateUpdater.java:715-860). */
    private static int group(int type) {
        return switch (type) {
            case 0 -> 0;
            case 1, 6 -> 1;
            case 2 -> 2;
            case 3, 4 -> 3;
            case 5 -> 4;
            default -> 5;
        };
    }

    public static void main(String[] args) throws IOException {
        Defs defs = Defs.read(Path.of(System.getProperty("upstream", System.getProperty("user.home") + "/projects/openrsc/openrsc-upstream")));
        Layouts.stackable(defs::isStackable);
        if (args.length > 0 && args[0].equals("--jagex")) {
            jagex(Archive.root(args.length > 1 ? args[1] : System.getProperty("user.home") + "/projects/openrsc/authentic-replays"));
            return;
        }
        for (String a : args) {
            report(Replay.read(Path.of(a)));
        }
    }

    static void report(Replay r) {
        System.out.printf("# %s%n", r.dir);
        System.out.printf("format %d, revision %d, %d login(s), %d server and %d client packets, %.1f s%n", r.format, r.revision,
            r.keys.size(), r.server.size(), r.client.size(), r.lastFrame() / 50.0);
        System.out.printf("in:  %s%nout: %s%n", r.in, r.out);

        Map<String, Integer> fits = new TreeMap<>();
        List<String> misfits = new ArrayList<>();
        Map<String, Integer> opcodes = new TreeMap<>();
        for (Packet p : r.server) {
            Layouts.Check c = Layouts.check(p);
            fits.merge(c.fit().name(), 1, Integer::sum);
            opcodes.merge(p.name(), 1, Integer::sum);
            if (c.fit() != Layouts.Fit.EXACT && misfits.size() < 10) {
                misfits.add(String.format("  %.2f s %s (%d bytes): %s", p.seconds(), p.name(), p.payload().length, c.reason()));
            }
        }
        System.out.println("server layouts: " + fits);
        misfits.forEach(System.out::println);
        Map<String, Integer> clientFits = new TreeMap<>();
        Map<String, Integer> clientOps = new TreeMap<>();
        for (Packet p : r.client) {
            clientFits.merge(Layouts.check(p).fit().name(), 1, Integer::sum);
            clientOps.merge(p.name(), 1, Integer::sum);
        }
        System.out.println("client layouts: " + clientFits);
        System.out.println("server opcodes: " + opcodes);
        System.out.println("client opcodes: " + clientOps);

        lists(r);
        updates(r);
        System.out.println();
    }

    /**
     * Across Jagex's recordings: the largest player update (234) and the most appearances in one, the most players one
     * SEND_PLAYER_COORDS (191) added and the most it held, each with where it was seen; how many updates passed 4,000
     * and 5,000 bytes, the 235 client's packet buffer being 5,000 (rscplus's crash reports: "buffer length == 5000");
     * and, for every 191 that added {@value #BIG_ADD} or more players at once, the appearances and bytes of the updates
     * that followed it, which show how Jagex's server spread a crowd's appearances.
     */
    private static void jagex(Path root) throws IOException {
        List<Archive.Entry> entries = Archive.unique(Archive.entries(root));
        long[] counts = new long[5];
        int[] max = new int[4];
        String[] where = new String[4];
        int[] sizes = new int[12];
        List<String> bigAdds = new ArrayList<>();
        int[] bigAddsFollowed = new int[6];
        Archive.each(entries, 4, res -> {
            if (res.replay() == null) {
                return;
            }
            List<Packet> server = res.replay().server;
            for (int k = 0; k < server.size(); k++) {
                Packet p = server.get(k);
                if (p.connect() || (p.opcode() != 234 && p.opcode() != 191)) {
                    continue;
                }
                String at = Proof.cite(res.entry().id(), p.session(), k, p.frame());
                try {
                    if (p.opcode() == 234) {
                        counts[0]++;
                        int n = p.payload().length;
                        sizes[Math.min(11, n / 500)]++;
                        if (n > 4000) {
                            counts[1]++;
                        }
                        if (n > 5000) {
                            counts[2]++;
                        }
                        if (n > max[0]) {
                            max[0] = n;
                            where[0] = at;
                        }
                        int appearances = appearances(p);
                        if (appearances > max[1]) {
                            max[1] = appearances;
                            where[1] = at;
                        }
                    } else {
                        counts[3]++;
                        int[] c = coords(p);
                        if (c[2] > max[2]) {
                            max[2] = c[2];
                            where[2] = at;
                        }
                        if (c[0] - c[1] + c[2] > max[3]) {
                            max[3] = c[0] - c[1] + c[2];
                            where[3] = at;
                        }
                        if (c[2] >= BIG_ADD) {
                            bigAdds.add(bigAdd(server, k, c[2], bigAddsFollowed));
                        }
                    }
                } catch (RuntimeException e) {
                    counts[4]++;
                }
            }
        });
        System.out.printf("Jagex's recordings: %d replays, %d player updates (234), %d player positions (191), %d unreadable%n",
            entries.size(), counts[0], counts[3], counts[4]);
        System.out.printf("234 sizes by 500 bytes: %s; over 4000 bytes %d, over 5000 %d%n", java.util.Arrays.toString(sizes), counts[1],
            counts[2]);
        System.out.printf("largest 234: %d bytes (%s)%nmost appearances in one 234: %d (%s)%n", max[0], where[0], max[1], where[1]);
        System.out.printf("most players one 191 added: %d (%s)%nmost players held: %d (%s)%n", max[2], where[2], max[3], where[3]);
        System.out.printf("191s adding %d or more players: %d; followed by a 234 in the same session %d, by two or more %d; the first"
            + " 234's appearances %d to %d, bytes %d to %d%n", BIG_ADD, bigAdds.size(), bigAddsFollowed[0], bigAddsFollowed[1],
            bigAddsFollowed[2], bigAddsFollowed[3], bigAddsFollowed[4], bigAddsFollowed[5]);
        bigAdds.stream().sorted(java.util.Comparator.reverseOrder()).forEach(System.out::println);
    }

    /** A login or arrival among a crowd: this many players added in one SEND_PLAYER_COORDS. */
    private static final int BIG_ADD = 120;

    /**
     * The 191 at {@code k}, which added {@code added} players, and the appearances and bytes of up to eight 234s after it
     * in its session. {@code followed} gathers how many such 191s had one 234 after them and how many two or more, and
     * the range of the first one's appearances and bytes.
     */
    private static String bigAdd(List<Packet> server, int k, int added, int[] followed) {
        StringBuilder s = new StringBuilder(String.format("  added %3d; then", added));
        int seen = 0;
        for (int j = k + 1; j < server.size() && seen < 8; j++) {
            Packet u = server.get(j);
            if (u.connect()) {
                break;
            }
            if (u.opcode() != 234) {
                continue;
            }
            int appearances = appearances(u);
            int bytes = u.payload().length;
            if (seen == 0) {
                followed[0]++;
                boolean first = followed[0] == 1;
                followed[2] = first ? appearances : Math.min(followed[2], appearances);
                followed[3] = first ? appearances : Math.max(followed[3], appearances);
                followed[4] = first ? bytes : Math.min(followed[4], bytes);
                followed[5] = first ? bytes : Math.max(followed[5], bytes);
            } else if (seen == 1) {
                followed[1]++;
            }
            s.append(String.format(" %d/%dB", appearances, bytes));
            seen++;
        }
        return seen == 0 ? s.append(" no 234").toString() : s.toString();
    }

    /** The appearances (type 5) in one SEND_UPDATE_PLAYERS. */
    private static int appearances(Packet p) {
        Payload q = p.read();
        int entriesIn = q.u16();
        int appearances = 0;
        for (int i = 0; i < entriesIn; i++) {
            q.u16();
            int type = q.u8();
            switch (type) {
                case 0 -> q.u16();
                case 1 -> {
                    q.u8();
                    q.rscString();
                }
                case 2 -> q.skip(3);
                case 3, 4 -> q.skip(4);
                case 5 -> {
                    q.u16();
                    q.quoted();
                    q.quoted();
                    q.skip(q.u8());
                    q.skip(6);
                    appearances++;
                }
                case 6 -> q.rscString();
                default -> throw new IllegalStateException("type " + type);
            }
        }
        return appearances;
    }

    /** One SEND_PLAYER_COORDS: the count of known players, how many of them it removes, and how many it adds. */
    private static int[] coords(Packet p) {
        Payload q = p.read();
        q.startBits();
        q.bits(11);
        q.bits(13);
        q.bits(4);
        int known = q.bits(8);
        int removed = 0;
        for (int i = 0; i < known; i++) {
            if (q.bits(1) == 0) {
                continue;
            }
            if (q.bits(1) == 0) {
                q.bits(3);
            } else if (q.bits(2) == 3) {
                removed++;
            } else {
                q.bits(2);
            }
        }
        int added = 0;
        while (q.bitsLeft() >= 25) {
            q.bits(11);
            q.bits(5);
            q.bits(5);
            q.bits(4);
            added++;
        }
        return new int[] {known, removed, added};
    }

    /** The player and NPC lists as the client keeps them, packet by packet. */
    private static void lists(Replay r) {
        for (int op : new int[] {191, 79}) {
            int expected = -1;
            int session = -1;
            int packets = 0;
            int maxKnown = 0;
            int maxNew = 0;
            int maxHeld = 0;
            int disagreements = 0;
            List<String> first = new ArrayList<>();
            for (Packet p : r.server) {
                if (p.connect() || p.opcode() != op) {
                    continue;
                }
                if (p.session() != session) {
                    session = p.session();
                    expected = 0;
                }
                packets++;
                Payload q = p.read();
                q.startBits();
                if (op == 191) {
                    q.bits(11);
                    q.bits(13);
                    q.bits(4);
                }
                int known = q.bits(8);
                int removed = 0;
                for (int i = 0; i < known; i++) {
                    if (q.bits(1) == 0) {
                        continue;
                    }
                    if (q.bits(1) == 0) {
                        q.bits(3);
                    } else if (q.bits(2) == 3) {
                        removed++;
                    } else {
                        q.bits(2);
                    }
                }
                int added = 0;
                // A new player is its index (11 bits), offsets (5, 5) and sprite (4); a new NPC its index (12), offsets,
                // sprite and type (10).
                int width = op == 191 ? 25 : 36;
                while (q.bitsLeft() >= width) {
                    q.bits(op == 191 ? 11 : 12);
                    q.bits(5);
                    q.bits(5);
                    q.bits(4);
                    if (op == 79) {
                        q.bits(10);
                    }
                    added++;
                }
                if (known != expected) {
                    disagreements++;
                    if (first.size() < 5) {
                        first.add(String.format("  %.2f s: count %d, the client holds %d", p.seconds(), known, expected));
                    }
                }
                maxKnown = Math.max(maxKnown, known);
                maxNew = Math.max(maxNew, added);
                expected = known - removed + added;
                maxHeld = Math.max(maxHeld, expected);
            }
            System.out.printf("%s: %d packets, largest count %d, most added at once %d, most held %d, counts that disagree with the"
                + " client's list %d%n", op == 191 ? "players (191)" : "npcs (79)", packets, maxKnown, maxNew, maxHeld, disagreements);
            first.forEach(System.out::println);
        }
    }

    /** SEND_UPDATE_PLAYERS (234): sizes, types, upstream's grouping, the appearance ids and the second name. */
    private static void updates(Replay r) {
        int viewer = -1;
        int packets = 0;
        int entries = 0;
        int maxEntries = 0;
        int maxBytes = 0;
        int over5000 = 0;
        int mixed = 0;
        int outOfGroupOrder = 0;
        int appearanceAfterOther = 0;
        int multiAppearance = 0;
        int multiAppearanceOneId = 0;
        int viewerIdChecked = 0;
        int viewerIdMatched = 0;
        int appearances = 0;
        int truncated = 0;
        int packetsOver64 = 0;
        int ownAppearanceId = -1;
        Map<Integer, Integer> types = new TreeMap<>();
        java.util.Set<Integer> idsSeen = new java.util.TreeSet<>();
        // P3: a chat from a player whose appearance, and so whose name, the client has not been sent yet. The client
        // shows that chat with no name; when the appearance follows in the same packet, upstream's type order is why.
        java.util.Set<Integer> named = new java.util.HashSet<>();
        int session = -1;
        int unnamedChats = 0;
        int unnamedChatsNamedLater = 0;
        List<String> unnamedAt = new ArrayList<>();
        for (Packet p : r.server) {
            if (p.connect()) {
                continue;
            }
            if (p.session() != session) {
                session = p.session();
                named.clear();
            }
            if (p.opcode() == 25) {
                viewer = p.read().u16();
                continue;
            }
            if (p.opcode() != 234) {
                continue;
            }
            packets++;
            maxBytes = Math.max(maxBytes, p.payload().length);
            if (p.payload().length > 5000) {
                over5000++;
            }
            Payload q = p.read();
            int n = q.u16();
            entries += n;
            maxEntries = Math.max(maxEntries, n);
            int lastGroup = -1;
            boolean ordered = true;
            boolean other = false;
            boolean appearanceLate = false;
            java.util.Set<Integer> kinds = new java.util.HashSet<>();
            java.util.Set<Integer> ids = new java.util.HashSet<>();
            int appearanceEntries = 0;
            int viewerEntryId = -1;
            List<Integer> chatsUnnamed = new ArrayList<>();
            for (int i = 0; i < n; i++) {
                int index = q.u16();
                int type = q.u8();
                types.merge(type, 1, Integer::sum);
                kinds.add(group(type));
                if (group(type) < lastGroup) {
                    ordered = false;
                }
                lastGroup = Math.max(lastGroup, group(type));
                if (type == 5) {
                    appearanceLate |= other;
                } else {
                    other = true;
                }
                switch (type) {
                    case 0 -> q.u16();
                    case 1 -> {
                        q.u8();
                        q.rscString();
                        if (!named.contains(index)) {
                            chatsUnnamed.add(index);
                        }
                    }
                    case 2 -> q.skip(3);
                    case 3, 4 -> q.skip(4);
                    case 5 -> {
                        named.add(index);
                        int id = q.u16();
                        ids.add(id);
                        idsSeen.add(id);
                        String name = q.quoted();
                        String second = q.quoted();
                        if (second.length() == 1 && name.length() > 1) {
                            truncated++;
                        }
                        q.skip(q.u8());
                        q.skip(6);
                        appearanceEntries++;
                        appearances++;
                        if (index == viewer) {
                            viewerEntryId = id;
                            ownAppearanceId = id;
                        }
                    }
                    case 6 -> q.rscString();
                    default -> throw new IllegalStateException("player update type " + type + " at " + p.seconds() + " s");
                }
            }
            unnamedChats += chatsUnnamed.size();
            for (int index : chatsUnnamed) {
                if (named.contains(index)) {
                    unnamedChatsNamedLater++;
                    if (unnamedAt.size() < 5) {
                        unnamedAt.add(String.format("%.2f s (player %d)", p.seconds(), index));
                    }
                }
            }
            if (kinds.size() > 1) {
                mixed++;
            }
            if (!ordered) {
                outOfGroupOrder++;
            }
            if (appearanceLate) {
                appearanceAfterOther++;
            }
            if (appearanceEntries >= 2) {
                multiAppearance++;
                if (ids.size() == 1) {
                    multiAppearanceOneId++;
                }
            }
            if (appearanceEntries >= 65) {
                packetsOver64++;
            }
            if (viewerEntryId >= 0 && appearanceEntries >= 2) {
                viewerIdChecked++;
                if (ids.size() == 1) {
                    viewerIdMatched++;
                }
            }
        }
        System.out.printf("player updates (234): %d packets, %d entries, most in one %d, largest %d bytes, over 5000 bytes %d%n", packets,
            entries, maxEntries, maxBytes, over5000);
        System.out.printf("  entries by type %s; packets with more than one kind %d, out of upstream's type order %d, with an"
            + " appearance after another entry %d%n", types, mixed, outOfGroupOrder, appearanceAfterOther);
        System.out.printf("  appearances %d; packets with two or more %d, of which every entry carries one id %d; with the viewer's own"
            + " entry among two or more %d, all of them its id %d; ids seen %s, the viewer's last %d%n", appearances,
            multiAppearance, multiAppearanceOneId, viewerIdChecked, viewerIdMatched, idsSeen, ownAppearanceId);
        System.out.printf("  packets with 65 or more appearances %d; appearances whose second name is one character %d%n", packetsOver64,
            truncated);
        System.out.printf("  chats from a player the client had no name for %d, of which its appearance came later in the same packet %d"
            + "%s%n", unnamedChats, unnamedChatsNamedLater, unnamedAt.isEmpty() ? "" : ": " + unnamedAt);
    }
}
