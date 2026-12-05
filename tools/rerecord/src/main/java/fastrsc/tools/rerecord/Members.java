package fastrsc.tools.rerecord;

import static fastrsc.tools.rerecord.Hostile.p;

import fastrsc.harness.recording.Meta;
import fastrsc.tools.rerecord.Hostile.Client;
import fastrsc.tools.rerecord.Hostile.Driver;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;

/**
 * Sessions that reach the content facade's members a corpus did not: staff commands (possession, Lain, scenery morphs,
 * logout denial, IP bans and mutes, the yoptin screen), a retro client switching its version, the tutorial skip, wine
 * fermenting across zones, bankers' A* walk home and bank pin opt-out, OpenPK's pool and points, the last tile clicked,
 * and Coleslaw's skill capes, crowns and Ironman tutors. Recorded by {@link Hostile}'s driver against the reference jar,
 * each on the world it names, under its own overrides.
 *
 * <p>usage: Members [--data-root &lt;dir&gt;] &lt;base.rrec&gt; &lt;reference.jar&gt; &lt;out dir&gt; &lt;log dir&gt;
 * [scenario...]: the scenarios of the base's world, or those named; {@code --data-root} as {@link Hostile} takes it.
 */
public final class Members {

    private Members() {}

    record Scenario(String world, Map<String, String> overrides, Consumer<Driver> run) {}

    static final String LUMBRIDGE = "\"tp\":[122,647]";

    /**
     * The limits a Coleslaw bot's custom client sends (its login in the explorer's Coleslaw files): items to 1592, so the
     * capes and crowns reach it, which {@link Hostile}'s block, items to 1289, refuses.
     */
    static final String COLESLAW_LIMITS = "00e400000638000003190000050f000d002f11000500360018000000d50100060000000400000009"
            + "0000000e00310000002500050000063836330a";

    public static void main(String[] args) throws Exception {
        Rerecord.Args parsed = Rerecord.Args.of(args);
        String[] a = parsed.rest();
        Path base = Path.of(a[0]);
        Path jar = Path.of(a[1]);
        Path outDir = Files.createDirectories(Path.of(a[2]));
        Path logDir = Files.createDirectories(Path.of(a[3]));
        System.setProperty("openrsc.record", "true");
        System.setProperty("openrsc.record.digest", "true");
        Meta meta = fastrsc.harness.recording.Recording.scan(base).meta();
        String world = meta.leaseField("world");
        Map<String, Scenario> all = all();
        List<String> names = new ArrayList<>();
        for (int i = 4; i < a.length; i++) {
            names.add(a[i]);
        }
        if (names.isEmpty()) {
            all.forEach((name, s) -> {
                if (s.world().equals(world)) {
                    names.add(name);
                }
            });
        }
        Path dataRoot = Rerecord.dataRoot(Path.of(meta.dataRootPath()), parsed.dataRoot());
        Client235.Rsa rsa = Client235.Rsa.load(dataRoot);
        int failed = 0;
        for (String name : names) {
            Scenario s = all.get(name);
            if (s == null || !s.world().equals(world)) {
                throw new IllegalArgumentException("no scenario " + name + " on " + world + "; there are " + all.keySet());
            }
            Path out = outDir.resolve("Facade#" + name + ".rrec");
            try {
                Hostile.run(meta, dataRoot, jar, rsa, out, logDir.resolve(name), "Facade", name, s.overrides(), s.run());
                System.out.println("RECORDED " + out);
            } catch (RuntimeException e) {
                failed++;
                System.out.println("FAILED " + name + ": " + e);
                e.printStackTrace(System.out);
            }
        }
        System.exit(failed == 0 ? 0 : 1);
    }

    static Map<String, Scenario> all() {
        Map<String, Scenario> m = Hostile.ordered();
        m.put("stayin", new Scenario("uranium", Map.of(), Members::stayin));
        m.put("tutorial", new Scenario("uranium", Map.of("skip_tutorial_gives_items", "true"), Members::tutorial));
        m.put("possess", new Scenario("uranium", Map.of(), Members::possess));
        m.put("lain", new Scenario("uranium", Map.of(), Members::lain));
        m.put("morph", new Scenario("uranium", Map.of(), Members::morph));
        m.put("ipban", new Scenario("uranium", Map.of(), Members::ipban));
        m.put("wine", new Scenario("uranium", Map.of("fermented_wine", "true"), Members::wine));
        m.put("bankers", new Scenario("uranium", Map.of("want_bank_pins", "true"), Members::bankers));
        m.put("retro", new Scenario("uranium", Map.of("session_id_sender_timer", "640"), Members::retro));
        m.put("pool", new Scenario("openpk", Map.of(), Members::pool));
        m.put("pointsgp", new Scenario("openpk", Map.of(), Members::pointsgp));
        m.put("lasttile", new Scenario("openpk", Map.of(), Members::lasttile));
        m.put("capes", new Scenario("coleslaw", Map.of(), Members::capes));
        m.put("ironman", new Scenario("coleslaw", Map.of(), Members::ironman));
        return m;
    }

    static final int WALK_TO_POINT = Scenarios.WALK_TO_POINT;
    static final int MENU_ANSWER = Scenarios.MENU_ANSWER;

    static void walk(Client c, int x, int y) {
        c.send(WALK_TO_POINT, p().u16(x).u16(y).done());
    }

    static void answer(Client c, int option) {
        c.send(MENU_ANSWER, p().u8(option).done());
    }

    static void heartbeat(Driver d, int ticks, Client... clients) {
        for (int i = 0; i < ticks; i++) {
            if (i % 8 == 0) {
                for (Client c : clients) {
                    c.send(Scenarios.HEARTBEAT, new byte[0]);
                }
            }
            d.tick();
        }
    }

    /** Moderator.java:78-79, Player.java:822-824, :2095-2106: a moderator's logouts denied while active, then let through. */
    private static void stayin(Driver d) {
        Client m = d.loginAs("fstayin", LUMBRIDGE, 3);
        Client u = d.login("fstayinu", "\"tp\":[124,647]");
        u.command("stayin");
        d.tick(2);
        m.command("stayin");
        d.tick(2);
        walk(m, 125, 647);
        d.tick(4);
        m.logout();
        d.tick(4);
        m.logout();
        d.tick(2);
        heartbeat(d, 50, m, u);
        m.logout();
        d.tick(4);
        m = d.alive(m);
        m.command("testreset {\"reset\":false,\"group\":3}");
        d.tick(2);
        m.command("stayin");
        d.tick(2);
        m.command("stayin");
        d.tick(2);
        m.logout();
        d.tick(4);
    }

    /** RegularPlayer.java:1305-1312, Player.java:4105-4206: off the island with the tutorial's items, the global friend later. */
    private static void tutorial(Driver d) {
        Client a = d.login("ftutorial", "\"tp\":[215,745],\"inv\":[[87,1],[10,5]],\"bank\":[[166,1]],\"cache\":{\"tutorial\":1}");
        Client b = d.login("ftutorialb", "\"tp\":[216,745],\"inv\":[[349,1],[4,1]]");
        Client c = d.login("ftutorialc", LUMBRIDGE);
        c.command("skiptutorial");
        d.tick(2);
        a.command("skiptutorial");
        d.tick(2);
        b.command("skiptutorial");
        d.tick(3);
        a.command("skiptutorial");
        heartbeat(d, 30, a, b, c);
    }

    /** Event.java:520-595, Mob.java:479-527, the chat and blink of a possessor, a possessee leaving and coming back. */
    private static void possess(Driver d) {
        Client m = d.loginAs("fpossess", LUMBRIDGE, 1);
        Client a = d.login("fpossa", "\"tp\":[124,647]");
        Client b = d.login("fpossb", "\"tp\":[120,650],\"spawnNpc\":[[3,1,20]]");
        int chicken = d.npc(3, 120, 650);
        m.command("possess nobody");
        d.tick();
        m.command("possess fpossa");
        d.tick(2);
        walk(a, 130, 647);
        d.tick(8);
        m.chat("spirit speaking");
        d.tick(2);
        m.chat("::not a command");
        d.tick(2);
        m.command("pn");
        d.tick(3);
        m.command("pn 0");
        d.tick(3);
        m.command("pn x");
        d.tick();
        m.command("pr extra");
        d.tick(2);
        m.command("pr");
        d.tick(3);
        walk(b, 118, 652);
        d.tick(6);
        m.command("pnpc " + chicken);
        d.tick(3);
        m.chat("bawk");
        d.tick(3);
        m.command("pn");
        d.tick(2);
        m.send(Scenarios.BLINK, p().u16(126).u16(650).done());
        d.tick(3);
        a.send(Scenarios.BLINK, p().u16(125).u16(650).done());
        d.tick(2);
        m.command("possess fpossa");
        d.tick(2);
        a.logout();
        d.tick(6);
        a = d.login("fpossa", "\"tp\":[128,640]");
        d.tick(4);
        m.command("pnpc " + chicken);
        d.tick(2);
        b.command("testreset {\"reset\":false}");
        d.tick(2);
        m.command("possess fpossb");
        d.tick(2);
        m.logout();
        d.tick(4);
        heartbeat(d, 4, a, b);
    }

    /** Event.java:599-656, Mob.java:529-596, PlayerModerator.java:84-87: serial and random Lain, observation, forgetting. */
    private static void lain(Driver d) {
        Client m = d.loginAs("flain", LUMBRIDGE, 1);
        Client a = d.login("flaina", "\"tp\":[124,647]");
        Client b = d.login("flainb", "\"tp\":[120,650]");
        Client c = d.login("flainc", "\"tp\":[126,652]");
        m.command("lain x");
        d.tick();
        m.command("lain 2 notaboolean");
        d.tick(2);
        m.command("lain 2 true");
        heartbeat(d, 12, a, b, c);
        m.command("weird");
        d.tick(3);
        m.command("lain 3 false");
        heartbeat(d, 14, a, b, c);
        m.command("reset");
        d.tick(3);
        m.command("lain");
        heartbeat(d, 12, a, b, c);
        b.logout();
        c.logout();
        heartbeat(d, 10, a);
        a.logout();
        heartbeat(d, 8);
        m.command("lain 1 false");
        heartbeat(d, 4);
        m.command("become lain");
        heartbeat(d, 8);
        m.command("weird");
        d.tick(2);
    }

    /** PlayerModerator.java:1179-1189, :1236-1252, Player.java:2961-2976, :4393-4405: a scenery that walks with its player. */
    private static void morph(Driver d) {
        Client a = d.loginAs("fmorph", LUMBRIDGE, 1);
        Client b = d.login("fmorphb", "\"tp\":[126,647]");
        Client u = d.login("fmorphu", "\"tp\":[124,645]");
        u.command("becomenpc logg");
        d.tick(2);
        a.command("becomenpc logg");
        d.tick(2);
        walk(a, 122, 651);
        d.tick(6);
        a.command("becomenpc kenix");
        d.tick(2);
        walk(a, 119, 651);
        d.tick(5);
        a.send(Scenarios.BLINK, p().u16(124).u16(652).done());
        d.tick(3);
        a.command("becomenpc logg 0 fmorphb");
        d.tick(2);
        walk(b, 128, 649);
        d.tick(5);
        a.command("becomenpc bunny");
        d.tick(2);
        walk(a, 121, 652);
        d.tick(4);
        a.command("becomenpc kenix");
        d.tick(2);
        a.command("becomenpc reset");
        d.tick(2);
        walk(a, 123, 650);
        d.tick(4);
        a.command("becomenpc logg");
        d.tick(2);
        a.logout();
        d.tick(4);
        heartbeat(d, 4, b, u);
    }

    /** SuperModerator.java:83-104, :500-702, :760-774: IP bans and mutes by literal, their reloads, the idle clean. */
    private static void ipban(Driver d) {
        Client a = d.loginAs("fipban", LUMBRIDGE, 1);
        Client s = d.loginAs("fipbans", "\"tp\":[124,647]", 2);
        a.command("ipban 10.1.2.3 5");
        d.tick(2);
        a.command("ipban 2001:db8::1 30");
        d.tick(2);
        a.command("banip 10.1.2.3 x");
        d.tick(2);
        a.command("syncipbans");
        d.tick(2);
        a.command("sip");
        d.tick(2);
        s.command("ipban 10.1.2.5 5000");
        d.tick(2);
        s.command("ipban 10.1.2.6 0");
        d.tick(2);
        s.command("ipban 10.1.2.7 -1");
        d.tick(2);
        s.command("ipban 10.1.2.8 15");
        d.tick(2);
        a.command("ipmute 10.1.2.4 5");
        d.tick(2);
        a.command("muteip fe80::1 10");
        d.tick(2);
        s.command("ipmute 10.1.2.9 0");
        d.tick(2);
        s.command("ipmute 10.1.2.9 -1");
        d.tick(2);
        s.command("ipmute 10.1.2.9 2000");
        d.tick(2);
        s.command("ipmute 10.1.2.9 20");
        d.tick(2);
        a.command("syncipmutes");
        d.tick(2);
        a.command("sipm");
        d.tick(2);
        a.command("cleanidle");
        d.tick(2);
        a.command("cleanidleconns 10.1.2.3");
        d.tick(2);
        s.command("cleanidleconnections");
        d.tick(2);
    }

    /** Player.java:1974-1979, WineFermentation.java:9-34: eighteen zone changes ferment a carried wine. */
    private static void wine(Driver d) {
        Client a = d.loginAs("fwine", "\"tp\":[122,647],\"inv\":[[180,1],[180,1]]", 1);
        Client b = d.loginAs("fwineb", "\"tp\":[124,647]", 1);
        for (int i = 0; i < 22; i++) {
            String tp = i % 2 == 0 ? "[122,505]" : "[122,647]";
            a.command("testreset {\"reset\":false,\"tp\":" + tp + "}");
            b.command("testreset {\"reset\":false,\"tp\":" + tp + "}");
            d.tick(2);
        }
        for (int i = 0; i < 18; i++) {
            a.command("testreset {\"reset\":false,\"tp\":" + (i % 2 == 0 ? "[200,647]" : "[122,647]") + "}");
            d.tick(2);
        }
        heartbeat(d, 2, b);
    }

    /**
     * Bankers.java:35-151, Npc.java:1143-1145, Mob.java:695-701, Functions.java:988-1080: a banker outside a bank walks home
     * by A*; the bank pin opt-out, refused and taken.
     */
    private static void bankers(Driver d) {
        Client a = d.loginAs("fbanker", "\"tp\":[122,647],\"spawnNpc\":[[95,4,20]]", 1);
        Client b = d.login("fbankerb", "\"tp\":[128,652],\"spawnNpc\":[[95,3,20]]");
        heartbeat(d, 16, a, b);
        int banker = d.npc(95, 122, 647);
        int other = d.npc(95, 128, 652);
        a.send(Scenarios.NPC_TALK_TO, p().u16(banker).done());
        d.tick(8);
        answer(a, 0);
        heartbeat(d, 12, a, b);
        b.send(Scenarios.NPC_TALK_TO, p().u16(other).done());
        d.tick(8);
        answer(b, 2);
        d.tick(4);
        answer(b, 3);
        heartbeat(d, 40, a, b);
        answer(b, 3);
        heartbeat(d, 12, a, b);
        a.send(Scenarios.NPC_TALK_TO, p().u16(banker).done());
        d.tick(8);
        answer(a, 2);
        d.tick(4);
        answer(a, 3);
        heartbeat(d, 40, a, b);
        answer(a, 1);
        heartbeat(d, 30, a, b);
        a.send(Scenarios.NPC_TALK_TO, p().u16(banker).done());
        heartbeat(d, 10, a, b);
        answer(a, 1);
        heartbeat(d, 16, a, b);
    }

    /** Admins.java:2860-2877, RegularPlayer.java:1276-1302, Player.setClientVersion: the yoptin screen and a 69 client's version. */
    private static void retro(Driver d) {
        Client admin = d.loginAs("fyoptin", LUMBRIDGE, 1);
        Client r = d.login69("fretro", "\"tp\":[124,647]", 10);
        admin.command("yoptin");
        d.tick(2);
        admin.command("yoptin nobody");
        d.tick(2);
        admin.command("yoptin fretro");
        d.tick(2);
        r.command("setversion");
        d.tick(2);
        r.command("setversion x");
        d.tick(2);
        r.command("setversion 100");
        d.tick(2);
        r.command("setversion 38");
        d.tick(2);
        admin.command("yoptin fretro");
        d.tick(2);
        walk69(r, 126, 649);
        d.tick(4);
        r.command("setversion 69");
        d.tick(2);
        admin.command("yoptin fretro");
        d.tick(2);
        admin.command("setversion 69");
        d.tick(2);
        r.logout();
        for (int i = 0; i < 20 && d.online("fretro"); i++) {
            d.tick();
        }
        r.close();
        d.tick();
        r = d.login69("fretro", "\"tp\":[124,647]", 10);
        admin.command("yoptin fretro");
        d.tick(2);
    }

    /** A 69 client's walk, its x and y as shorts under the family's opcode. */
    private static void walk69(Client c, int x, int y) {
        c.write(Client69.frame(Client69.op("WALK_TO_POINT"), p().u16(x).u16(y).done()));
    }

    /**
     * MagicalPoolCustom.java:12-78, Player.java:3656-3658, :3710-3712: OpenPK's pool by Lumbridge (SceneryLocsOpenPk.json,
     * 127, 648) refused after a death, then taken.
     */
    private static void pool(Driver d) {
        Client a = d.loginAs("fpool", "\"tp\":[126,648],\"cache\":{\"last_death\":{\"long\":4102444800000}}", 1);
        Client b = d.login("fpoolb", "\"tp\":[126,649]");
        a.send(Scenarios.OBJECT_COMMAND, p().u16(127).u16(648).done());
        d.tick(6);
        a.command("testreset {\"reset\":false,\"tp\":[126,648],\"cache\":{\"last_death\":{\"long\":0}}}");
        d.tick(2);
        a.send(Scenarios.OBJECT_COMMAND, p().u16(127).u16(648).done());
        d.tick(6);
        answer(a, 2);
        d.tick(4);
        a.command("testreset {\"reset\":false,\"tp\":[126,648]}");
        d.tick(2);
        a.send(Scenarios.OBJECT_COMMAND, p().u16(127).u16(648).done());
        d.tick(6);
        answer(a, 12);
        d.tick(6);
        b.send(Scenarios.OBJECT_COMMAND, p().u16(127).u16(648).done());
        d.tick(6);
        answer(b, 1);
        d.tick(4);
    }

    /** PointsStore.java:61-82, ActionSender.showPointsToGp: the points-to-gold interface, and the shop. */
    private static void pointsgp(Driver d) {
        Client a = d.login("fpoints", "\"tp\":[122,647],\"spawnNpc\":[[55,1,20]]");
        int shopkeeper = d.npc(55, 122, 647);
        a.send(Scenarios.NPC_TALK_TO, p().u16(shopkeeper).done());
        d.tick(10);
        answer(a, 0);
        d.tick(6);
        a.send(Scenarios.NPC_TALK_TO, p().u16(shopkeeper).done());
        d.tick(10);
        answer(a, 1);
        d.tick(6);
        a.send(Scenarios.NPC_TALK_TO, p().u16(shopkeeper).done());
        d.tick(10);
        answer(a, 2);
        d.tick(6);
        a.send(Scenarios.SHOP_CLOSE, new byte[0]);
        d.tick(2);
    }

    /** PathValidation.java:637-660, WalkingQueue.java:29-60, Default.java:211-214, :247-250: facing the player walked onto. */
    private static void lasttile(Driver d) {
        Client a = d.login("flasta", "\"tp\":[122,647],\"inv\":[[10,100]]");
        Client b = d.login("flastb", "\"tp\":[126,647]");
        Client c = d.login("flastc", "\"tp\":[122,651],\"spawnNpc\":[[3,1,20]]");
        int chicken = d.npc(3, 122, 651);
        walk(a, 126, 647);
        d.tick(8);
        walk(b, 126, 651);
        d.tick(6);
        walk(a, 126, 651);
        d.tick(8);
        a.send(Scenarios.ITEM_DROP, p().u16(0).i32(10).done());
        d.tick(3);
        walk(b, 125, 651);
        walk(a, 125, 651);
        d.tick(1);
        a.send(Scenarios.GROUND_ITEM_TAKE, p().u16(126).u16(651).u16(10).done());
        d.tick(6);
        walk(a, 122, 651);
        d.tick(1);
        a.send(Scenarios.NPC_ATTACK, p().u16(chicken).done());
        d.tick(12);
        walk(c, 125, 651);
        d.tick(8);
    }

    /**
     * SkillCapes.java:9-75, EnchantedCrowns.java:19-142 and their callers: a cape or crown on each skiller, its roll on the
     * wearer's stream (Woodcutting.java:115-119, :204; Mining.java:253-282; Fletching.java:273; Firemaking.java:92, :189;
     * Bones.java:59; Eating.java:462).
     */
    private static void capes(Driver d) {
        d.limits = COLESLAW_LIMITS;
        Client wc = d.login("fcapewc", "\"tp\":[110,645],\"stats\":99,\"worn\":[[1525,1],[1512,1]],\"inv\":[[87,1]],\"addScenery\":[[0,110,646]]");
        Client mine = d.login("fcapemine", "\"tp\":[114,645],\"stats\":99,\"worn\":[[1377,1],[1509,1]],\"inv\":[[156,1]],\"addScenery\":[[100,114,646]]");
        Client fletch = d.login("fcapefl", "\"tp\":[118,645],\"stats\":99,\"worn\":[[1376,1]],\"inv\":[[13,1],[14,1],[14,1],[14,1],[14,1]]");
        Client fire = d.loginAs("fcapefm", "\"tp\":[122,640],\"stats\":99,\"worn\":[[1520,1]],\"inv\":[[166,1],[14,1],[14,1],[14,1]]", 1);
        Client pray = d.login("fcapepr", "\"tp\":[126,645],\"stats\":99,\"worn\":[[1523,1]],\"inv\":[[20,1],[20,1],[20,1],[20,1],[20,1]]");
        Client hits = d.login("fcapehp", "\"tp\":[130,645],\"stats\":99,\"worn\":[[1522,1]],\"cur\":{\"hits\":3},\"inv\":[[546,1],[546,1],[546,1]]");
        wc.send(Scenarios.OBJECT_COMMAND, p().u16(110).u16(646).done());
        mine.send(Scenarios.OBJECT_COMMAND, p().u16(114).u16(646).done());
        fletch.send(Scenarios.ITEM_USE_ITEM, p().u16(0).u16(1).done());
        fire.send(Scenarios.ITEM_DROP, p().u16(1).i32(1).done());
        pray.send(Scenarios.ITEM_COMMAND, p().u16(0).i32(5).u8(0).done());
        hits.send(Scenarios.ITEM_COMMAND, p().u16(0).i32(1).u8(0).done());
        d.tick(2);
        fire.send(Scenarios.GROUND_ITEM_USE_ITEM, p().u16(122).u16(640).u16(0).u16(14).done());
        d.tick(2);
        answer(fletch, 0);
        heartbeat(d, 30, wc, mine, fletch, fire, pray, hits);
        hits.send(Scenarios.ITEM_COMMAND, p().u16(0).i32(1).u8(0).done());
        fire.command("testreset {\"reset\":false,\"tp\":[124,638]}");
        d.tick(2);
        fire.send(Scenarios.ITEM_DROP, p().u16(1).i32(1).done());
        d.tick(2);
        fire.send(Scenarios.GROUND_ITEM_USE_ITEM, p().u16(124).u16(638).u16(0).u16(14).done());
        d.tick(4);
        hits.send(Scenarios.ITEM_COMMAND, p().u16(0).i32(1).u8(0).done());
        heartbeat(d, 40, wc, mine, fletch, fire, pray, hits);
        wc.send(Scenarios.OBJECT_COMMAND, p().u16(110).u16(646).done());
        mine.send(Scenarios.OBJECT_COMMAND, p().u16(114).u16(646).done());
        heartbeat(d, 60, wc, mine, fletch, fire, pray, hits);
    }

    /** IronMan.java:44-170, ActionSender.sendIronManInterface: the tutors' mode review. */
    private static void ironman(Driver d) {
        d.limits = COLESLAW_LIMITS;
        Client a = d.login("fironman", "\"tp\":[122,647],\"spawnNpc\":[[799,1,20]]");
        int tutor = d.npc(799, 122, 647);
        a.send(Scenarios.NPC_TALK_TO, p().u16(tutor).done());
        d.tick(10);
        answer(a, 1);
        d.tick(4);
        a.send(Scenarios.NPC_TALK_TO, p().u16(tutor).done());
        d.tick(10);
        answer(a, 3);
        d.tick(6);
    }
}
