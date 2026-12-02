package fastrsc.tools.authentic;

import java.io.BufferedWriter;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/**
 * Every recording as a timeline of what the player saw and did, one line per event, for searching the
 * archives by text: what was said, shown, asked and answered, what the player clicked, and what came of it.
 * Each line is tab-separated: the recording's ID, the time, the packet ({@code S} or {@code C} and its index in
 * its own stream, as {@code dump} and {@link Proof} count it), the session, the player's tile, the kind, the
 * text.
 *
 * <ul>
 *   <li>Server: a login's response, messages of the game, quest and inventory types ({@code MSG0},
 *       {@code MSG3}, {@code MSG7}, a colour sent apart put back in front), boxes, menus and their closing, NPC
 *       lines with the NPC's id and name, the player's own dialogue lines, inventory changes, experience gained,
 *       quests completed, a jump of more than 12 tiles, deaths, sleep, logouts, the system-update timer and the
 *       appearance screen.</li>
 *   <li>Client: every action with its target's name ({@link Context}) and the fields upstream's 235 layout
 *       reads from it ({@link Layouts}).</li>
 * </ul>
 *
 * <p>No chat, private message or name is written: player chat is never read, and a line whose text names a
 * player the recording showed (an NPC greeting the player by name, say) keeps its kind with the text dropped.
 * Usage: {@code Timeline <archive root> <upstream checkout> <out dir> [npcs]}; writes {@code timeline-0.tsv} to
 * {@code timeline-f.tsv}, by the ID's first hex digit. With {@code npcs}, each NPC coming into view is a line
 * too ({@code NPC_ADDED}, its id, name and tile).
 */
public final class Timeline {

    private static final int JUMP = 12;

    private final Defs defs;
    private final boolean npcs;

    private Timeline(Defs defs, boolean npcs) {
        this.defs = defs;
        this.npcs = npcs;
    }

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Defs defs = Defs.read(Path.of(args[1]));
        Layouts.stackable(defs::isStackable);
        Path out = Files.createDirectories(Path.of(args[2]));
        Timeline t = new Timeline(defs, args.length > 3 && args[3].equals("npcs"));
        List<Archive.Entry> entries = Archive.unique(Archive.entries(root));
        BufferedWriter[] shards = new BufferedWriter[16];
        for (int i = 0; i < 16; i++) {
            shards[i] = Files.newBufferedWriter(out.resolve("timeline-" + Integer.toHexString(i) + ".tsv"), StandardCharsets.UTF_8);
        }
        int[] done = {0, 0};
        Archive.each(entries, 4, res -> {
            if (res.replay() == null) {
                done[1]++;
                return;
            }
            List<String> lines = t.lines(res.entry().id(), res.replay());
            BufferedWriter w = shards[Character.digit(res.entry().id().charAt(2), 16)];
            try {
                for (String l : lines) {
                    w.write(l);
                    w.write('\n');
                }
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
            done[0]++;
        });
        for (BufferedWriter w : shards) {
            w.close();
        }
        System.out.println(done[0] + " recordings written, " + done[1] + " unreadable");
    }

    /** One line in the making: where it is, and its text, which is dropped if it names a player. */
    private record Line(int frame, boolean server, int index, int session, String tile, String kind, String text, boolean checked) {}

    List<String> lines(String id, Replay r) {
        Context context = new Context(defs);
        Set<String> names = new HashSet<>();
        List<Line> out = new ArrayList<>();
        int[] xp = new int[18];
        boolean statsKnown = false;
        boolean[] quests = new boolean[50];
        boolean questsKnown = false;
        List<Integer> inventory = new ArrayList<>();
        int self = -1;
        int px = -1;
        int py = -1;
        int ci = 0;
        Replay.Metadata m = r.metadata;
        out.add(new Line(0, true, 0, 0, "-", "RECORDING", "format " + r.format + ", " + r.keys.size() + " logins"
            + (m == null ? "" : ", " + m.lengthFrames() / 50 + " s, saved " + Instant.ofEpochMilli(m.savedMillis()).toString().substring(0, 10)), false));
        for (int at = 0; at < r.server.size(); at++) {
            Packet p = r.server.get(at);
            while (ci < r.client.size() && r.client.get(ci).frame() < p.frame()) {
                Packet c = r.client.get(ci);
                String action = context.client(c);
                client(out, c, ci, tile(px, py), action);
                ci++;
            }
            context.server(p);
            String tile = tile(px, py);
            if (p.connect()) {
                out.add(new Line(p.frame(), true, at, p.session(), tile, "LOGIN", "response " + (p.payload()[0] & 0xFF), false));
                statsKnown = false;
                questsKnown = false;
                inventory.clear();
                continue;
            }
            Payload d = p.read();
            try {
                switch (p.opcode()) {
                    case 25 -> self = d.u16();
                    case 191 -> {
                        d.startBits();
                        int x = d.bits(11);
                        int y = d.bits(13);
                        if (px >= 0 && Math.max(Math.abs(x - px), Math.abs(y - py)) > JUMP) {
                            out.add(new Line(p.frame(), true, at, p.session(), tile, "JUMP", "to " + x + "," + y, false));
                        }
                        px = x;
                        py = y;
                    }
                    case 79 -> {
                        if (!npcs || px < 0) {
                            break;
                        }
                        d.startBits();
                        int known = d.bits(8);
                        for (int k = 0; k < known; k++) {
                            if (d.bits(1) == 1) {
                                if (d.bits(1) == 0) {
                                    d.bits(3);
                                } else if (d.bits(2) != 3) {
                                    d.bits(2);
                                }
                            }
                        }
                        while (d.bitsLeft() >= 36) {
                            d.bits(12);
                            int dx = signed5(d.bits(5));
                            int dy = signed5(d.bits(5));
                            d.bits(4);
                            int npc = d.bits(10);
                            out.add(new Line(p.frame(), true, at, p.session(), tile, "NPC_ADDED",
                                npc + " " + defs.npcs.getOrDefault(npc, "?") + " at " + (px + dx) + "," + (py + dy), false));
                        }
                    }
                    case 131 -> {
                        int type = d.u8();
                        int info = d.u8();
                        String text = d.quoted();
                        if ((type == 0 || type == 3 || type == 7) && (info & 1) == 0) {
                            if ((info & 2) != 0) {
                                text = d.quoted() + text;
                            }
                            out.add(new Line(p.frame(), true, at, p.session(), tile, "MSG" + type, quote(text), true));
                        }
                    }
                    case 222, 89 -> out.add(new Line(p.frame(), true, at, p.session(), tile, "BOX", quote(d.quoted()), true));
                    case 245 -> {
                        int n = d.u8();
                        List<String> options = new ArrayList<>();
                        for (int i = 0; i < n; i++) {
                            options.add(quote(d.quoted()));
                        }
                        out.add(new Line(p.frame(), true, at, p.session(), tile, "MENU", String.join(" | ", options), true));
                    }
                    case 252 -> out.add(new Line(p.frame(), true, at, p.session(), tile, "MENU_CLOSE", "", false));
                    case 104 -> {
                        int n = d.u16();
                        for (int i = 0; i < n; i++) {
                            int index = d.u16();
                            int type = d.u8();
                            if (type == 1) {
                                d.u16();
                                String text = d.rscString();
                                int npc = context.npcId(index);
                                out.add(new Line(p.frame(), true, at, p.session(), tile, "NPC_SAYS",
                                    npc + " " + defs.npcs.getOrDefault(npc, "?") + ": " + quote(text), true));
                            } else {
                                d.skip(3);
                            }
                        }
                    }
                    case 234 -> {
                        int n = d.u16();
                        for (int i = 0; i < n; i++) {
                            int index = d.u16();
                            int type = d.u8();
                            switch (type) {
                                case 0 -> d.skip(2);
                                case 1 -> {
                                    d.u8();
                                    d.rscString();
                                }
                                case 2 -> d.skip(3);
                                case 3, 4 -> d.skip(4);
                                case 5 -> {
                                    d.u16();
                                    names.add(Dialogue.fold(d.quoted()));
                                    names.add(Dialogue.fold(d.quoted()));
                                    d.skip(d.u8());
                                    d.skip(6);
                                }
                                case 6 -> {
                                    String text = d.rscString();
                                    if (index == self) {
                                        out.add(new Line(p.frame(), true, at, p.session(), tile, "PLAYER_SAYS", quote(text), true));
                                    }
                                }
                                default -> throw new Layouts.Invalid("type " + type);
                            }
                        }
                    }
                    case 149 -> {
                        names.add(Dialogue.fold(d.quoted()));
                        names.add(Dialogue.fold(d.quoted()));
                    }
                    case 20, 172, 87 -> names.add(Dialogue.fold(d.quoted()));
                    case 120 -> {
                        names.add(Dialogue.fold(d.quoted()));
                        names.add(Dialogue.fold(d.quoted()));
                    }
                    case 53 -> {
                        inventory.clear();
                        int n = d.u8();
                        for (int i = 0; i < n; i++) {
                            int item = d.u16() & 0x7FFF;
                            if (defs.isStackable(item)) {
                                d.shortInt();
                            }
                            inventory.add(item);
                        }
                        out.add(new Line(p.frame(), true, at, p.session(), tile, "INVENTORY", n + " items", false));
                    }
                    case 90 -> {
                        int slot = d.u8();
                        int item = d.u16() & 0x7FFF;
                        String amount = defs.isStackable(item) && d.remaining() > 0 ? " x" + d.shortInt() : "";
                        if (slot < inventory.size()) {
                            inventory.set(slot, item);
                        } else if (slot == inventory.size()) {
                            inventory.add(item);
                        }
                        out.add(new Line(p.frame(), true, at, p.session(), tile, "INV_SET",
                            "slot " + slot + " " + item + " " + defs.items.getOrDefault(item, "?") + amount, false));
                    }
                    case 123 -> {
                        int slot = d.u8();
                        String was = "";
                        if (slot < inventory.size()) {
                            int item = inventory.remove(slot);
                            was = " " + item + " " + defs.items.getOrDefault(item, "?");
                        }
                        out.add(new Line(p.frame(), true, at, p.session(), tile, "INV_REMOVE", "slot " + slot + was, false));
                    }
                    case 156 -> {
                        d.skip(36);
                        for (int i = 0; i < 18; i++) {
                            int v = d.s32();
                            if (statsKnown && v > xp[i]) {
                                out.add(xp(p, at, tile, i, v - xp[i], v));
                            }
                            xp[i] = v;
                        }
                        statsKnown = true;
                    }
                    case 159, 33 -> {
                        int stat = d.u8();
                        if (p.opcode() == 159) {
                            d.skip(2);
                        }
                        int v = d.s32();
                        if (stat < 18) {
                            if (statsKnown && v > xp[stat]) {
                                out.add(xp(p, at, tile, stat, v - xp[stat], v));
                            }
                            xp[stat] = v;
                        }
                    }
                    case 5 -> {
                        for (int i = 0; i < 50 && !d.done(); i++) {
                            boolean done = d.u8() != 0;
                            if (questsKnown && done && !quests[i]) {
                                out.add(new Line(p.frame(), true, at, p.session(), tile, "QUEST_DONE", Integer.toString(i), false));
                            }
                            quests[i] = done;
                        }
                        questsKnown = true;
                    }
                    case 52 -> out.add(new Line(p.frame(), true, at, p.session(), tile, "SYSTEM_UPDATE", "timer " + d.u16(), false));
                    case 59, 83, 117, 84, 165, 183, 4, 42, 203, 137 ->
                        out.add(new Line(p.frame(), true, at, p.session(), tile, p.name().replaceFirst("^SEND_", ""), "", false));
                    case 101 -> out.add(new Line(p.frame(), true, at, p.session(), tile, "SHOP_OPEN", d.u8() + " items", false));
                    default -> { }
                }
            } catch (Payload.Overrun | Layouts.Invalid e) {
                continue;
            }
        }
        while (ci < r.client.size()) {
            Packet c = r.client.get(ci);
            client(out, c, ci, tile(px, py), context.client(c));
            ci++;
        }
        names.remove("");
        out.sort((a, b) -> a.frame != b.frame ? Integer.compare(a.frame, b.frame) : Boolean.compare(!a.server, !b.server));
        List<String> lines = new ArrayList<>(out.size());
        for (Line l : out) {
            String text = l.checked && mentions(l.text, names) ? "<dropped: names a player>" : l.text;
            lines.add(id + "\t" + Proof.time(l.frame) + "\t" + (l.server ? "S" : "C") + l.index + "\t" + l.session + "\t" + l.tile
                + "\t" + l.kind + "\t" + text.replace('\t', ' ').replace('\n', ' '));
        }
        return lines;
    }

    private static final Set<Integer> QUIET = Set.of(67, 216, 38, 218, 195, 167, 132, 241, 206, 45, 64, 111);

    private void client(List<Line> out, Packet c, int index, String tile, String action) {
        if (c.connect()) {
            out.add(new Line(c.frame(), false, index, c.session(), tile, "LOGIN", "", false));
            return;
        }
        if (c.scrubbed() || QUIET.contains(c.opcode())) {
            return;
        }
        String fields = Layouts.describe(c);
        String text = (action == null ? "" : action) + (fields == null || fields.isEmpty() ? "" : (action == null ? "" : " | ") + fields);
        out.add(new Line(c.frame(), false, index, c.session(), tile, c.name(), text, false));
    }

    private Line xp(Packet p, int at, String tile, int stat, int gained, int total) {
        return new Line(p.frame(), true, at, p.session(), tile, "XP", Inventory.SKILLS[stat] + " +" + gained + " (" + total + ")", false);
    }

    private static String tile(int x, int y) {
        return x < 0 ? "-" : x + "," + y;
    }

    private static int signed5(int v) {
        return v > 15 ? v - 32 : v;
    }

    private static String quote(String s) {
        return '"' + s + '"';
    }

    private static boolean mentions(String text, Set<String> names) {
        String f = Dialogue.fold(text);
        for (String n : names) {
            if (n.length() >= 3 && f.contains(n)) {
                return true;
            }
        }
        return false;
    }
}
