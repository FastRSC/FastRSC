package fastrsc.load;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.CharacterRow;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;

/**
 * The load tool's deterministic parts, as text the Rust port prints the same way (tests/parity.rs): a realm's atlas, its
 * players' plans under two mixes, their seeded rows, and the bytes of the login and of each action's frame.
 * {@code LoadDump <data root> <conf>}.
 */
public final class LoadDump {

    private LoadDump() {}

    static final String[] MIXES = {Mix.DEFAULT, "fight=3,talk=2,wander=2,idle=1,mine=1,fish=1,chop=1,stall=1,pickpocket=1"};
    static final long[] SEEDS = {1, 2, 31 + 7, -5};

    public static void main(String[] args) throws Exception {
        Path root = Path.of(args[0]);
        String conf = args[1];
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(root.resolve("connections.conf")).read(root.resolve(conf)), root, conf);
        WorldImage image = WorldImage.build(root, config);
        Atlas a = new Atlas(image);
        StringBuilder b = new StringBuilder();
        b.append("summary\n").append(a.summary());
        for (var e : a.sites.entrySet()) {
            b.append(e.getKey()).append(' ').append(e.getValue().size()).append('\n');
            for (Atlas.Site s : e.getValue()) {
                site(b, s);
            }
        }
        b.append("towns\n");
        for (Atlas.Site s : a.towns) {
            site(b, s);
        }
        b.append("bankers ").append(new TreeSet<>(a.bankers)).append('\n');
        b.append("homes ").append(a.homes).append('\n');
        for (int i = 0; i < a.routes.size(); i++) {
            b.append("routes ").append(i);
            for (var r : a.routes.get(i).entrySet()) {
                b.append(' ').append(r.getKey()).append('=').append(java.util.Arrays.toString(r.getValue()));
            }
            b.append('\n');
        }
        SkillTable skills = SkillTable.of(config);
        Kit kit = new Kit(image.definitions(), skills, config.custom().wantEquipmentTab(), config.game().wantFatigue());
        for (String spec : MIXES) {
            for (double crowding : new double[] {1.0, 1.3}) {
                Mix mix = new Mix(spec, crowding, a);
                for (long seed : SEEDS) {
                    List<Mix.Plan> plans = mix.plans(60, seed);
                    b.append("plans ").append(spec).append(' ').append(crowding).append(' ').append(seed).append('\n');
                    b.append(Mix.summary(plans));
                    for (int i = 0; i < plans.size(); i++) {
                        Mix.Plan p = plans.get(i);
                        b.append(i).append(' ').append(p.activity()).append(' ').append(p.kind()).append(' ').append(p.site().name())
                                .append(' ').append(p.partner()).append('\n');
                        row(b, kit.row("w" + seed + "p" + i, "hash", p, seed * 1_000_003L + i));
                    }
                }
            }
        }
        byte[] limits = Wire.limitations(image.definitions(), skills.count());
        b.append("limits ").append(hex(limits)).append('\n');
        RsaKeys keys = RsaKeys.load(root);
        b.append("login ").append(hex(Wire.login("w1p0", "password1", 10010, keys.exponent(), keys.modulus(), limits))).append('\n');
        b.append("login ").append(hex(Wire.login("Some Body", "a longer pass", 10010, keys.exponent(), keys.modulus(), limits))).append('\n');
        int[] path = {Grid.pack(120, 648), Grid.pack(121, 648), Grid.pack(122, 649), Grid.pack(125, 652), Grid.pack(124, 660)};
        b.append("walk ").append(hex(Wire.walk(path, 0, 5))).append(' ').append(hex(Wire.walk(path, 2, 4))).append('\n');
        b.append("walkTo ").append(hex(Wire.walkTo(122, 3005))).append('\n');
        b.append("short ").append(hex(Wire.shortPayload(4321))).append('\n');
        b.append("tile ").append(hex(Wire.tile(300, 400))).append('\n');
        b.append("take ").append(hex(Wire.take(300, 400, 10))).append('\n');
        b.append("item ").append(hex(Wire.itemCommand(3, 1))).append('\n');
        b.append("drop ").append(hex(Wire.drop(4, 7, true))).append(' ').append(hex(Wire.drop(4, 7, false))).append('\n');
        b.append("deposit ").append(hex(Wire.deposit(10, 1000, true))).append(' ').append(hex(Wire.deposit(10, 1000, false))).append('\n');
        b.append("offer ").append(hex(Wire.offer(new int[] {10, 20, 30}, new int[] {1, 2, 3}, 2))).append('\n');
        b.append("frame ").append(hex(Wire.frame(Wire.CHAT, new byte[] {1, 2, 3}))).append('\n');
        System.out.print(b);
    }

    private static void site(StringBuilder b, Atlas.Site s) {
        b.append("  ").append(s.kind()).append(' ').append(s.name()).append(' ').append(s.start()).append(' ').append(s.bankTile())
                .append(' ').append(s.rank()).append(' ').append(java.util.Arrays.toString(s.toBank())).append(' ')
                .append(java.util.Arrays.toString(s.fromBank())).append('\n');
        for (Atlas.Target t : s.targets()) {
            b.append("    ").append(t.tile()).append(' ').append(t.id()).append(' ').append(t.command()).append(' ').append(t.level()).append('\n');
        }
    }

    private static void row(StringBuilder b, CharacterRow r) {
        b.append("  ").append(r.username()).append(' ').append(r.password()).append(' ').append(r.groupId()).append(' ').append(r.x())
                .append(',').append(r.y()).append(' ').append(r.createdAt()).append(' ').append(r.lastLogin()).append(' ').append(r.lastIp())
                .append(' ').append(r.fatigue()).append(' ').append(r.combatStyle()).append(' ').append(r.questPoints()).append('\n');
        b.append("  level ").append(java.util.Arrays.toString(r.level())).append(" max ").append(java.util.Arrays.toString(r.maxLevel()))
                .append(" xp ").append(java.util.Arrays.toString(r.xp())).append('\n');
        b.append("  inventory ").append(slots(r.inventory())).append('\n');
        b.append("  equipment ").append(slots(r.equipment())).append('\n');
        b.append("  bank ").append(slots(r.bank())).append('\n');
        b.append("  cache");
        for (var e : r.cache().entrySet()) {
            b.append(' ').append(e.getKey()).append('=').append(e.getValue());
        }
        b.append("\n  quests ").append(r.quests()).append(" kills ").append(r.kills()).append('\n');
        var ap = r.appearance();
        b.append("  appearance ").append(ap.hairColour()).append(' ').append(ap.topColour()).append(' ').append(ap.trouserColour()).append(' ')
                .append(ap.skinColour()).append(' ').append(ap.headSprite()).append(' ').append(ap.bodySprite()).append(' ').append(ap.male()).append('\n');
        var c = r.counts();
        var s = r.settings();
        b.append("  counts ").append(c.pkKills()).append(' ').append(c.pkDeaths()).append(' ').append(c.npcKills()).append(" settings ")
                .append(s.blockChat()).append(' ').append(s.blockPrivate()).append(' ').append(s.blockTrade()).append(' ').append(s.blockDuel())
                .append(' ').append(s.cameraAuto()).append(' ').append(s.oneMouse()).append(' ').append(s.soundOff()).append('\n');
        var im = r.ironMan();
        b.append("  ironman ").append(im == null ? "null" : im.mode() + " " + im.restriction() + " " + im.hcDeath()).append(" friends ")
                .append(r.friends().size()).append(" ignores ").append(r.ignores().size()).append(" presets ")
                .append(r.presets() == null ? "null" : String.valueOf(r.presets().size())).append(" caps ")
                .append(java.util.Arrays.toString(r.expCaps())).append('\n');
    }

    private static String slots(List<CharacterRow.Slot> l) {
        StringBuilder b = new StringBuilder();
        for (CharacterRow.Slot s : l) {
            b.append(' ').append(s.slot()).append(':').append(s.id()).append('x').append(s.amount()).append(s.noted() ? "n" : "")
                    .append(s.wielded() ? "w" : "");
        }
        return b.toString();
    }

    private static String hex(byte[] b) {
        return HexFormat.of().formatHex(b);
    }
}
