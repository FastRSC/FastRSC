package fastrsc.load;

import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.CharacterRow;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.NpcDef;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The load generator's players on a deployment another process runs and kills (the soak, docs/item-integrity.md §14.7):
 * {@code Crowd --db <jdbc url> --data-root <dir> --worlds <number>=<realm>:<conf>:<port>,… [--players 20] [--seed 1]
 * [--mix …] [--crowding 1.3] [--rate 2]}. Each world's accounts are seeded into the database as the bench seeds them,
 * then its clients log in at the rate and play until the standard input closes, each from a loopback address of its
 * own ({@code 127.<10 + world>.*}); a world that dies and comes back on its port is logged into again, as a lost
 * connection always is. Every 30 s, as play ends and once its clients are
 * stopped, a line per world: its clients online, logins, refusals by code, connections lost, errors.
 */
public final class Crowd {

    private Crowd() {}

    public static void main(String[] args) throws Exception {
        Map<String, String> opts = new HashMap<>();
        for (int i = 0; i + 1 < args.length; i += 2) {
            opts.put(args[i].replaceFirst("^--", ""), args[i + 1]);
        }
        String url = opts.get("db");
        Path root = Path.of(opts.get("data-root"));
        int players = Integer.parseInt(opts.getOrDefault("players", "20"));
        long seed = Long.parseLong(opts.getOrDefault("seed", "1"));
        double crowding = Double.parseDouble(opts.getOrDefault("crowding", "1.3"));
        double rate = Double.parseDouble(opts.getOrDefault("rate", "2"));
        String mixSpec = opts.getOrDefault("mix", Mix.DEFAULT);
        String hash = BCrypt.hashpw(Bench.PASSWORD, BCrypt.gensalt(10, fastrsc.server.rng.Streams.seeded(1).stream("bcrypt-salt", 0)));
        record Realm(Population.Rules rules, Kit kit, Mix mix) {}
        record World(int number, String realm, int port, Realm rules, List<Mix.Plan> plans, List<CharacterRow> rows) {}
        Map<String, Realm> byConf = new HashMap<>();
        List<World> worlds = new ArrayList<>();
        for (String spec : opts.get("worlds").split(",")) {
            String[] p = spec.trim().split("[=:]");
            int number = Integer.parseInt(p[0]);
            String conf = p[2];
            Realm r = byConf.get(conf);
            if (r == null) {
                ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(root.resolve("connections.conf")).read(root.resolve(conf)),
                        root, conf);
                WorldImage image = WorldImage.build(root, config);
                Atlas atlas = new Atlas(image);
                SkillTable skills = SkillTable.of(config);
                Kit kit = new Kit(image.definitions(), skills, config.custom().wantEquipmentTab(), config.game().wantFatigue());
                NpcDef banker = image.definitions().npc(95);
                int bankerCommand = banker == null ? 0 : "bank".equalsIgnoreCase(banker.command1()) ? 1 : "bank".equalsIgnoreCase(banker.command2()) ? 2 : 0;
                Population.Rules rules = new Population.Rules(atlas, skills, kit.stackable(), config.bank().wantBankNotes(),
                        config.custom().wantDropX(), config.bank().rightClickBank(), config.custom().batchProgression(),
                        config.bank().wantCustomBanks(), bankerCommand, Wire.limitations(image.definitions(), skills.count()));
                r = new Realm(rules, kit, new Mix(mixSpec, crowding, atlas));
                byConf.put(conf, r);
            }
            List<Mix.Plan> plans = r.mix().plans(players, seed * 31 + number);
            List<CharacterRow> rows = new ArrayList<>();
            for (int i = 0; i < players; i++) {
                rows.add(r.kit().row(Bench.account(number, i), hash, plans.get(i), seed * 1_000_003L + number * 10_007L + i));
            }
            worlds.add(new World(number, p[1], Integer.parseInt(p[3]), r, plans, rows));
        }
        List<Seed.Accounts> accounts = new ArrayList<>();
        for (World w : worlds) {
            accounts.add(new Seed.Accounts(w.realm(), w.rows()));
        }
        Seed.postgres(url, "postgres", accounts, 2);
        System.out.println("crowd: seeded " + players + " accounts on each of " + worlds.size() + " worlds");
        RsaKeys keys = RsaKeys.load(root);
        Map<World, Population> pops = new LinkedHashMap<>();
        for (World w : worlds) {
            Population pop = new Population("127.0.0.1", w.port(), Bench.PASSWORD, 10010, keys.exponent(), keys.modulus(), w.rules().rules(),
                    "127." + (10 + w.number()));
            pops.put(w, pop);
            Thread.ofPlatform().daemon().name("crowd ramp " + w.number()).start(() -> {
                long start = System.nanoTime();
                try {
                    for (int i = 0; i < players && !pop.stopping(); i++) {
                        pop.add(new Client(pop, Bench.account(w.number(), i), i, w.plans().get(i), w.rows().get(i).maxLevel(), seed + i));
                        long wait = (start + (long) ((i + 1) * 1e9 / rate) - System.nanoTime()) / 1_000_000;
                        if (wait > 0) {
                            Thread.sleep(wait);
                        }
                    }
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                }
            });
        }
        Thread status = Thread.ofPlatform().daemon().name("crowd status").start(() -> {
            try {
                while (true) {
                    Thread.sleep(30_000);
                    print("", pops);
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        });
        while (System.in.read() >= 0) {
            // the soak keeps the pipe open while the crowd is wanted
        }
        status.interrupt();
        print("playing, ", pops);
        for (Population p : pops.values()) {
            p.stop(20_000);
        }
        print("stopped, ", pops);
    }

    private static void print(String when, Map<?, Population> pops) {
        int n = 1;
        for (Population p : pops.values()) {
            System.out.println("crowd: " + when + "world " + n++ + " port " + p.port + ": online " + p.online() + " of " + p.started() + ", logins "
                    + p.logins + ", refused " + p.refusals() + ", unanswered " + p.unanswered + ", lost " + p.disconnects + ", errors " + p.errors);
        }
    }
}
