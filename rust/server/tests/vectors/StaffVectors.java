import fastrsc.server.persist.StaffIndex;
import fastrsc.server.staff.SanctionReach;
import fastrsc.server.staff.StaffCommands;
import fastrsc.server.staff.StaffRules;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * Writes the vectors tests/staff.rs holds the Rust staff rules, commands, sanction reach and staff index to, from the
 * Java server's own classes: every name a staff plugin's branch takes, with a few it takes none of, against every
 * plugin, group, argument count and answer of the plugin's own test, under the default rules and under moved ones; and
 * the switches of the data root's conf, of an empty one, of one that turns commands off and of one that is refused.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/StaffVectors.java <data root> >
 * rust/server/tests/vectors/staff.txt}
 */
public final class StaffVectors {
    static final int[] GROUPS = {-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11};
    static final String[] PLUGINS = {"PlayerModerator", "Moderator", "SuperModerator", "Admins", "Event", "Development", "RegularPlayer"};
    static final String[] EXTRA = {"", "unknown", "defineslot5", "tpnpcs", "xtpnpc", "BAN", "follow", "testreset", "ban "};

    static Map<String, StaffRules> rules() {
        Map<String, StaffRules> out = new LinkedHashMap<>();
        out.put("default", StaffRules.DEFAULT);
        Map<StaffRules.Capability, Integer> moved = new EnumMap<>(StaffRules.Capability.class);
        moved.put(StaffRules.Capability.BAN, 1);
        moved.put(StaffRules.Capability.MUTE, 3);
        moved.put(StaffRules.Capability.KICK, 8);
        moved.put(StaffRules.Capability.MANAGE_RANKS, 0);
        moved.put(StaffRules.Capability.IP_SANCTIONS, 1);
        moved.put(StaffRules.Capability.BAN_RELATED, 0);
        moved.put(StaffRules.Capability.MANAGE_FILTER, 2);
        moved.put(StaffRules.Capability.SEE_PRIVATE, 8);
        out.put("moved", StaffRules.with(moved));
        Map<StaffRules.Capability, Integer> open = new EnumMap<>(StaffRules.Capability.class);
        for (StaffRules.Capability c : StaffRules.Capability.values()) {
            open.put(c, 8);
        }
        out.put("open", StaffRules.with(open));
        return out;
    }

    static Map<String, Map<String, String>> confs(Path dataRoot) {
        Map<String, Map<String, String>> out = new LinkedHashMap<>();
        out.put("data-root", ConfSettings.forServer(dataRoot, "default.conf").settings().values());
        out.put("empty", Map.of());
        Map<String, String> off = new TreeMap<>();
        off.put("staff_command_ban", "off");
        off.put("staff_command_possessnpc", " OFF ");
        off.put("staff_command_bank", "off");
        off.put("staff_command_defineslot", "Off");
        off.put("staff_command_teleport", "on");
        off.put("staff_command_setgroup", "off");
        off.put("staff_command_droptest", "off");
        off.put("staff_item_fluffs", "off");
        off.put("staff_item_biggum", "ON");
        off.put("staff_auction_delete", "off");
        off.put("server_name", "staff_command_kick");
        out.put("off", off);
        Map<String, String> bad = new TreeMap<>();
        bad.put("staff_command_tp", "off");
        bad.put("staff_command_BAN", "off");
        bad.put("staff_command_RHEL", "on");
        bad.put("staff_command_nothing", "on");
        bad.put("staff_command_", "on");
        bad.put("staff_command_kick", "maybe");
        bad.put("staff_command_grouptp", "off");
        bad.put("staff_command_quickbank", "off");
        bad.put("staff_item_wand", "off");
        bad.put("staff_item_biggum", "1");
        bad.put("staff_item_Fluffs", "off");
        bad.put("staff_auction_delete", "yes");
        out.put("bad", bad);
        out.put("bad-auction", Map.of("staff_auction_delete", ""));
        return out;
    }

    static String or(Object o) {
        return o == null ? "-" : o.toString();
    }

    public static void main(String[] args) {
        PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        Set<String> names = new LinkedHashSet<>();
        for (StaffCommands.Branch b : StaffCommands.BRANCHES) {
            names.addAll(b.names());
        }
        names.addAll(List.of(EXTRA));
        out.println("keys " + String.join(",", StaffCommands.KEYS));
        for (String key : StaffCommands.KEYS) {
            out.println("home " + key + " " + StaffCommands.home(key));
        }
        try {
            StaffCommands.home("tp");
        } catch (IllegalArgumentException e) {
            out.println("home tp refused " + e.getMessage());
        }
        for (String plugin : PLUGINS) {
            String full = StaffCommands.PLUGINS + plugin;
            StringBuilder mask = new StringBuilder();
            for (int g : GROUPS) {
                mask.append(StaffCommands.reaches(full, g) ? '1' : '0');
            }
            out.println("plugin " + plugin + " " + mask);
            for (String name : names) {
                out.println("key " + plugin + " [" + name + "] " + or(StaffCommands.keyOf(full, name)) + " "
                        + or(StaffCommands.capability(full, name)));
            }
        }
        // A simple name is no plugin's class name.
        out.println("key bare " + or(StaffCommands.keyOf("Moderator", "ban")) + " " + StaffCommands.reaches("Moderator", 3));
        for (Map.Entry<String, StaffRules> r : rules().entrySet()) {
            StaffRules rules = r.getValue();
            out.println("rules " + r.getKey() + " " + rules);
            for (StaffRules.Capability c : StaffRules.Capability.values()) {
                StringBuilder mask = new StringBuilder();
                for (int g : GROUPS) {
                    mask.append(rules.allows(g, c) ? '1' : '0');
                }
                out.println("capability " + r.getKey() + " " + c.key() + " " + rules.minGroup(c) + " " + mask + " "
                        + StaffRules.Capability.ofKey(c.key()));
            }
            for (int g : GROUPS) {
                List<String> held = new ArrayList<>();
                for (StaffRules.Capability c : rules.held(g)) {
                    held.add(c.key());
                }
                out.println("held " + r.getKey() + " " + g + " " + rules.staff(g) + " " + String.join(",", held));
            }
            for (String plugin : PLUGINS) {
                String full = StaffCommands.PLUGINS + plugin;
                for (String name : names) {
                    for (int words = 0; words <= 2; words++) {
                        StringBuilder mask = new StringBuilder();
                        for (int g : GROUPS) {
                            mask.append(StaffCommands.reaches(rules, full, name, words, g, false) ? '1' : '0');
                            mask.append(StaffCommands.reaches(rules, full, name, words, g, true) ? '1' : '0');
                        }
                        out.println("reaches " + r.getKey() + " " + plugin + " [" + name + "] " + words + " " + mask);
                    }
                }
            }
            for (String name : names) {
                for (int words = 0; words <= 2; words += 2) {
                    StringBuilder mask = new StringBuilder();
                    for (int g : GROUPS) {
                        mask.append(StaffCommands.reached(rules, g, name, words) ? '1' : '0');
                    }
                    out.println("reached " + r.getKey() + " [" + name + "] " + words + " " + mask);
                }
            }
        }
        for (Object[] bad : new Object[][] {{StaffRules.Capability.BAN, 5}, {StaffRules.Capability.SEARCH, 10},
                {StaffRules.Capability.AUCTION, -1}}) {
            try {
                StaffRules.with(Map.of((StaffRules.Capability) bad[0], (Integer) bad[1]));
            } catch (IllegalArgumentException e) {
                out.println("rules refused " + e.getMessage());
            }
        }
        try {
            StaffRules.Capability.ofKey("BAN");
        } catch (IllegalArgumentException e) {
            out.println("capability refused " + e.getMessage());
        }
        for (Map.Entry<String, Map<String, String>> conf : confs(Path.of(args[0])).entrySet()) {
            StaffCommands switches;
            try {
                switches = StaffCommands.read(new ConfSettings(conf.getValue()));
            } catch (ConfigException e) {
                out.println("read " + conf.getKey() + " refused " + e.getMessage());
                continue;
            }
            out.println("read " + conf.getKey() + " [" + switches.describe() + "] off=" + String.join(",", switches.offKeys()) + " items="
                    + String.join(",", switches.itemsOff()) + " auction=" + switches.auctionDelete());
            for (String item : new String[] {"resetcrystal", "superchisel", "fluffs", "biggum", "partychest"}) {
                out.println("item " + conf.getKey() + " " + item + " " + switches.itemOn(item));
            }
            try {
                switches.itemOn("wand");
            } catch (IllegalArgumentException e) {
                out.println("item " + conf.getKey() + " refused " + e.getMessage());
            }
            for (String plugin : PLUGINS) {
                String full = StaffCommands.PLUGINS + plugin;
                for (String name : names) {
                    String off = switches.off(full, name);
                    if (off != null) {
                        out.println("off " + conf.getKey() + " " + plugin + " [" + name + "] " + off);
                    }
                }
            }
        }
        long now = 1_750_000_000_000L;
        long[] stored = {-1, 0, now - 1, now + 1, now + 1_440 * 60_000L, now + 1_440 * 60_000L + 1, now + 10_080 * 60_000L,
                now + 10_080 * 60_000L + 1, Long.MAX_VALUE};
        long[] ends = {-1, 0, now, now + 1000, now + 1_440 * 60_000L + 1, now + 10_080 * 60_000L + 1, Long.MAX_VALUE};
        for (SanctionReach.Kind kind : SanctionReach.Kind.values()) {
            out.println("line " + kind + " " + SanctionReach.line("a player", kind));
            StringBuilder spares = new StringBuilder();
            for (int g : GROUPS) {
                spares.append(SanctionReach.spares(kind, g) ? '1' : '0');
            }
            out.println("spares " + kind + " " + spares);
            for (int g : GROUPS) {
                StringBuilder mask = new StringBuilder();
                for (long s : stored) {
                    for (long e : ends) {
                        mask.append(SanctionReach.refused(kind, g, s, e, now) ? '1' : '0');
                    }
                    mask.append(' ');
                }
                out.println("refused " + kind + " " + g + " " + mask.toString().strip());
            }
        }
        for (int staff : GROUPS) {
            StringBuilder mask = new StringBuilder();
            for (int target : GROUPS) {
                mask.append(SanctionReach.protects(staff, target) ? '1' : '0');
            }
            out.println("protects " + staff + " " + mask);
        }
        long[] laters = {-1, 0, 1, now, Long.MAX_VALUE, Long.MIN_VALUE};
        for (long a : laters) {
            for (long b : laters) {
                out.println("later " + a + " " + b + " " + SanctionReach.later(a, b));
            }
        }
        StaffIndex index = new StaffIndex(List.of(
                new StaffIndex.Entry(7, "Zed Two", 10, 0, "1.1.1.1", "2.2.2.2", 5, 30, null, null),
                new StaffIndex.Entry(3, "al_ice", 3, -1, "1.1.1.1", "2.2.2.2", 5, 30, 9L, null),
                new StaffIndex.Entry(5, "Al%ce", 1, 0, null, null, 0, 0, null, 4L),
                new StaffIndex.Entry(9, "\u00c9lan", 10, 0, "", "", 0, 0, null, null),
                new StaffIndex.Entry(4, "bob", 8, 0, "", "", 0, 0, null, null)));
        String[] patterns = {"zed two", "ZED TWO", "zed_two", "Zed.Two", "al_ice", "AL%", "al%ce", "%", "_o_", "%b", "b%b", "bo", "",
                "\u00e9lan", "\u00c9LAN", "_lan", "%e", "al\\_ice", "a%i%e", "%%o%%"};
        index.renamed(4, "Bobby");
        index.renamed(99, "nobody");
        index.put(new StaffIndex.Entry(3, "Alice", 3, -1, "1.1.1.1", "2.2.2.2", 5, 30, 9L, null));
        for (String p : patterns) {
            StaffIndex.Entry like = index.like(p);
            StaffIndex.Entry lower = index.lowerEquals(p);
            StaffIndex.Entry exact = index.exact(p);
            StringBuilder all = new StringBuilder();
            for (StaffIndex.Entry e : index.allLike(p)) {
                all.append(e.id).append(',');
            }
            out.println("index [" + p + "] like=" + (like == null ? "-" : like.id) + " lower=" + (lower == null ? "-" : lower.id)
                    + " exact=" + (exact == null ? "-" : exact.id) + " all=" + all + " fold=" + StaffIndex.fold(p));
        }
        StringBuilder scan = new StringBuilder();
        for (StaffIndex.Entry e : index.scan()) {
            scan.append(e.id).append(':').append(e.username).append(':').append(e.mute(0)).append(':').append(e.mute(1)).append(',');
        }
        out.println("scan " + scan);
        out.flush();
    }
}
