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
import java.util.List;
import java.util.Map;

/**
 * {@link Crowd}'s clients without its seeding, for the wire proof (examples/crowd_replay.rs is the Rust tool's):
 * {@code CrowdReplay --data-root <dir> --worlds <number>=<realm>:<conf>:<port> [--players 20] [--seed 1] [--mix …]
 * [--crowding 1.3] [--rate 2] --seconds <n>}.
 */
public final class CrowdReplay {

    private CrowdReplay() {}

    public static void main(String[] args) throws Exception {
        Map<String, String> opts = new HashMap<>();
        for (int i = 0; i + 1 < args.length; i += 2) {
            opts.put(args[i].replaceFirst("^--", ""), args[i + 1]);
        }
        Path root = Path.of(opts.get("data-root"));
        int players = Integer.parseInt(opts.getOrDefault("players", "20"));
        long seed = Long.parseLong(opts.getOrDefault("seed", "1"));
        double crowding = Double.parseDouble(opts.getOrDefault("crowding", "1.3"));
        double rate = Double.parseDouble(opts.getOrDefault("rate", "2"));
        long seconds = Long.parseLong(opts.get("seconds"));
        String hash = BCrypt.hashpw(Bench.PASSWORD, BCrypt.gensalt(10, fastrsc.server.rng.Streams.seeded(1).stream("bcrypt-salt", 0)));
        RsaKeys keys = RsaKeys.load(root);
        List<Population> pops = new ArrayList<>();
        for (String spec : opts.get("worlds").split(",")) {
            String[] p = spec.trim().split("[=:]");
            int number = Integer.parseInt(p[0]);
            String conf = p[2];
            ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(root.resolve("connections.conf")).read(root.resolve(conf)), root, conf);
            WorldImage image = WorldImage.build(root, config);
            Atlas atlas = new Atlas(image);
            SkillTable skills = SkillTable.of(config);
            Kit kit = new Kit(image.definitions(), skills, config.custom().wantEquipmentTab(), config.game().wantFatigue());
            NpcDef banker = image.definitions().npc(95);
            int bankerCommand = banker == null ? 0 : "bank".equalsIgnoreCase(banker.command1()) ? 1 : "bank".equalsIgnoreCase(banker.command2()) ? 2 : 0;
            Population.Rules rules = new Population.Rules(atlas, skills, kit.stackable(), config.bank().wantBankNotes(),
                    config.custom().wantDropX(), config.bank().rightClickBank(), config.custom().batchProgression(),
                    config.bank().wantCustomBanks(), bankerCommand, Wire.limitations(image.definitions(), skills.count()));
            Mix mix = new Mix(opts.getOrDefault("mix", Mix.DEFAULT), crowding, atlas);
            List<Mix.Plan> plans = mix.plans(players, seed * 31 + number);
            List<CharacterRow> rows = new ArrayList<>();
            for (int i = 0; i < players; i++) {
                rows.add(kit.row(Bench.account(number, i), hash, plans.get(i), seed * 1_000_003L + number * 10_007L + i));
            }
            Population pop = new Population("127.0.0.1", Integer.parseInt(p[3]), Bench.PASSWORD, 10010, keys.exponent(), keys.modulus(), rules,
                    "127." + (10 + number));
            pops.add(pop);
            Thread.ofPlatform().daemon().start(() -> {
                long start = System.nanoTime();
                try {
                    for (int i = 0; i < players && !pop.stopping(); i++) {
                        pop.add(new Client(pop, Bench.account(number, i), i, plans.get(i), rows.get(i).maxLevel(), seed + i));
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
        Thread.sleep(seconds * 1000);
        int n = 1;
        for (Population p : pops) {
            p.stop(2_000);
            System.out.println("crowd: stopped, world " + n++ + " port " + p.port + ": online " + p.online() + " of " + p.started() + ", logins "
                    + p.logins + ", refused " + p.refusals() + ", unanswered " + p.unanswered + ", lost " + p.disconnects + ", errors " + p.errors);
        }
        System.exit(0);
    }
}
