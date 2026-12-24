import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.player.LabCharacter;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.LiveEdits;
import fastrsc.server.staff.StaffEdit;
import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StoredEdits;
import java.io.PrintStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.Map;

/**
 * Runs a packet script, as {@link PacketVectors} does, with the staff edits' operations beside its own: an edit's JSON
 * object read ({@code LabCharacter.edit}) and written again, then made to a player in play by the world's own
 * {@code LiveEdits}, or to the player's row by the realm's {@code StoredEdits}, the row a stored character's. Each
 * answer is the edit's refusal or what it read, left and its line, then, for a player, every player's line and outbox
 * as {@link PacketVectors} writes them, and, for a row, the row it leaves. rust/server/tests/staff_edits.rs holds the
 * Rust port to it line by line.
 *
 * <p>{@code edit <player> <issuer's group> <own> <the edit's JSON, hex>}; {@code stored <player> <the edit's JSON,
 * hex>}; {@code staffrules capability=group ...}; {@code banking <player> <0|1>}. Content's check of the worn items against the
 * levels ({@code GameWorld.checkEquipment}) is a line naming its player.
 *
 * <p>From the checkout, on JDK 27, with the server's jar built ({@code :server:jar}): {@code javac -cp
 * server/build/libs/fastrsc-server.jar -d <classes> rust/server/tests/vectors/PacketVectors.java}, then {@code java
 * -XX:-ShowCodeDetailsInExceptionMessages -XX:-OmitStackTraceInFastThrow -cp
 * server/build/libs/fastrsc-server.jar:<classes> rust/server/tests/vectors/StaffEditVectors.java run <data root>
 * rust/server/tests/vectors/staff-edits-uranium.script > rust/server/tests/vectors/staff-edits-uranium.txt}, for each
 * staff-edits-*.script; the scripts are staff_edit_scripts.py's.
 */
public final class StaffEditVectors {
    static final HexFormat HEX = HexFormat.of();
    static PrintStream out;
    static LiveEdits live;
    static StoredEdits stored;
    static Method row;

    static String hex(String s) {
        return s == null ? "~" : s.isEmpty() ? "-" : HEX.formatHex(s.getBytes(StandardCharsets.UTF_8));
    }

    static String text(String hex) {
        return hex.equals("-") ? "" : new String(HEX.parseHex(hex), StandardCharsets.UTF_8);
    }

    /** The edit {@code hex} names, its JSON written again; null, with the refusal written, for none. */
    static StaffEdit read(String op, String hex) {
        StaffEdit e;
        try {
            e = LabCharacter.edit(text(hex));
        } catch (IllegalArgumentException bad) {
            out.println(op + " bad " + bad.getClass().getName() + " " + hex(bad.getMessage()));
            return null;
        } catch (RuntimeException bad) {
            out.println(op + " threw " + bad.getClass().getName());
            return null;
        }
        out.println(op + " json " + hex(e.json()) + " items=" + e.items());
        return e;
    }

    static void rules() throws Exception {
        var world = PacketVectors.world;
        var items = PacketVectors.packets.items();
        live = new LiveEdits(world, PacketVectors.packets, PacketVectors.actions);
        boolean uncapped = world.uncappedExperience;
        stored = new StoredEdits(world.image.definitions(), items.maxBankSize(), world.config.game().restrictItemId(),
                world.config.game().playerLevelLimit(), uncapped, StoredEdits.experienceCap(world.config, uncapped),
                world.config.game().wantFatigue(), !world.config.custom().wantOpenpkPoints(), world.skills.names(), items.wield());
        row = LiveEdits.class.getDeclaredMethod("row", Player.class);
        row.setAccessible(true);
        // Content's check of the worn items against the levels, which a world without content has none of: named here.
        world.checkEquipment = p -> out.println("check equipment p" + p.index);
    }

    static void slots(StringBuilder b, java.util.List<CharacterRow.Slot> l) {
        for (CharacterRow.Slot s : l) {
            b.append(s.slot()).append(':').append(s.id()).append('*').append(s.amount()).append(s.noted() ? "n" : "").append(s.wielded() ? "w" : "")
                    .append('.');
        }
    }

    /** What an edit can change of a row. */
    static String shown(CharacterRow r) {
        StringBuilder b = new StringBuilder("at=" + r.x() + "," + r.y() + " fat=" + r.fatigue() + " qp=" + r.questPoints() + " lv=");
        for (int i = 0; i < r.level().length; i++) {
            b.append(r.level()[i]).append('/').append(r.maxLevel()[i]).append('/').append(r.xp()[i]).append(',');
        }
        b.append(" inv=");
        slots(b, r.inventory());
        b.append(" eq=");
        slots(b, r.equipment());
        b.append(" bank=");
        slots(b, r.bank());
        b.append(" cache=");
        for (Map.Entry<String, Object> e : r.cache().entrySet()) {
            b.append(hex(e.getKey())).append('=').append(e.getValue().getClass().getSimpleName().charAt(0)).append(hex(e.getValue().toString()))
                    .append(',');
        }
        b.append(" quests=");
        for (Map.Entry<Integer, Integer> e : r.quests().entrySet()) {
            b.append(e.getKey()).append('=').append(e.getValue()).append(',');
        }
        return b.toString();
    }

    static void edit(String[] a) {
        StaffEdit e = read("edit", a[4]);
        if (e == null) {
            return;
        }
        Player p = PacketVectors.p(a[1]);
        try {
            LiveEdits.Made m = live.apply(p, new StaffOrder.CharacterEdit("request", 1, 1, 0, p.databaseId, p.username, "Staff",
                    Integer.parseInt(a[2]), a[3].equals("1"), e));
            out.println(m.refused() != null ? "edit refused " + hex(m.refused())
                    : "edit made " + hex(m.before()) + " " + hex(m.after()) + " " + hex(m.line()));
        } catch (RuntimeException bug) {
            out.println("edit threw " + bug.getClass().getName());
        }
        PacketVectors.dump();
    }

    static void stored(String[] a) throws Exception {
        StaffEdit e = read("stored", a[2]);
        if (e == null) {
            return;
        }
        try {
            StoredEdits.Result r = stored.apply((CharacterRow) row.invoke(null, PacketVectors.p(a[1])), e);
            out.println(r.refused() != null ? "stored refused " + hex(r.refused())
                    : "stored made " + hex(r.before()) + " " + hex(r.after()) + " " + hex(r.line()));
            if (r.next() != null) {
                out.println("row " + shown(r.next()));
            }
        } catch (RuntimeException bug) {
            out.println("stored threw " + bug.getClass().getName());
        }
    }

    static void staffRules(String[] a) {
        Map<StaffRules.Capability, Integer> min = new java.util.EnumMap<>(StaffRules.Capability.class);
        for (int i = 1; i < a.length; i++) {
            min.put(StaffRules.Capability.ofKey(a[i].substring(0, a[i].indexOf('='))), Integer.parseInt(a[i].substring(a[i].indexOf('=') + 1)));
        }
        PacketVectors.world.staffRules = StaffRules.with(min);
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        PacketVectors.out = out;
        // The world's log, each line without its "[name] tick n: ".
        System.setErr(new PrintStream(new java.io.OutputStream() {
            private final java.io.ByteArrayOutputStream line = new java.io.ByteArrayOutputStream();

            @Override
            public void write(int b) {
                if (b != '\n') {
                    line.write(b);
                    return;
                }
                String text = line.toString(StandardCharsets.UTF_8);
                line.reset();
                int at = text.indexOf("] tick ");
                out.println("log " + (at < 0 ? text : text.substring(text.indexOf(": ", at) + 2)));
            }
        }, true, StandardCharsets.UTF_8));
        Path dataRoot = Path.of(args[1]);
        for (String line : Files.readAllLines(Path.of(args[2]))) {
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            out.println("> " + line);
            String[] a = line.split(" ");
            switch (a[0]) {
                case "edit" -> edit(a);
                case "stored" -> {
                    try {
                        stored(a);
                    } catch (InvocationTargetException e) {
                        throw new IllegalStateException(e.getCause());
                    }
                }
                case "staffrules" -> staffRules(a);
                case "banking" -> PacketVectors.p(a[1]).accessingBank = a[2].equals("1");
                default -> {
                    PacketVectors.exec(dataRoot, a);
                    if (a[0].equals("world")) {
                        rules();
                    }
                }
            }
        }
        out.flush();
        System.exit(0);
    }
}
