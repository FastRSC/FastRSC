package fastrsc.server.player;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.SkillTable;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.view.ViewUpdater;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What the global-message phase costs the game thread, in µs of CPU a tick: 1,500 players, 9 in 10 on the custom client
 * and the rest spread over the others, each ignoring 40 names, one in 20 with a colour of its own; 5 lines a tick of 60
 * characters from players picked at random. Each is the best of a few batches of ticks once compiled, the phase and
 * upstream's loop (a message encoded once a reader, {@link GlobalChatDeliveryTest#upstreamPhase}) in turn. Prints both;
 * tagged {@code soak}, so it runs only in {@code soakTest}. Needs {@code -Dfastrsc.dataRoot}.
 */
@Tag("soak")
class GlobalChatPhaseBench {

    private static final int PLAYERS = 1_500;
    private static final int LINES = 5;
    private static final int IGNORES = 40;
    private static final int TICKS = 1_000;
    private static final int ROUNDS = 5;
    private static final int[] OTHER_VERSIONS = {38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235};
    private static final java.lang.management.ThreadMXBean CPU = java.lang.management.ManagementFactory.getThreadMXBean();

    static volatile long sink;

    @Test
    void costPerTickOfTheGlobalMessagePhase() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("want_global_friend", "true"));
        SkillTable skills = SkillTable.of(world.config);
        SplittableRandom r = new SplittableRandom(5);
        List<Player> players = new ArrayList<>();
        for (int i = 0; i < PLAYERS; i++) {
            String name = "reader" + i;
            Player p = new Player(name, fastrsc.server.login.Logins.usernameToHash(name), skills.count(), 0);
            p.index = i;
            p.loggedIn = true;
            System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
            System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
            p.x = 120;
            p.y = 650;
            int version = r.nextInt(10) == 0 ? OTHER_VERSIONS[r.nextInt(OTHER_VERSIONS.length)] : 10010;
            ClientProfile.Family family = ClientProfile.Family.of(version);
            p.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
            switch (Codecs.framing(family)) {
                case CUSTOM -> {}
                case ISAAC -> p.out.authentic(new Isaac(new int[] {i, 1, 2, 3}), family);
                default -> p.out.plain(Codecs.framing(family), Codecs.generator(family, world));
            }
            if (r.nextInt(20) == 0) {
                p.cache.put("global_message_color", "@red@");
            }
            for (int k = 0; k < IGNORES; k++) {
                p.ignores.add(r.nextLong());
            }
            players.add(p);
        }
        WorldEntry entry = new WorldEntry(world, new ViewUpdater(world));
        Settings settings = Settings.read(fastrsc.world.config.ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, entry, i -> null, p -> true, p -> {});
        Friends friends = tick.packets().friends();
        friends.wire(new LocalBackbone(List.of(), h -> null), () -> players, false);
        GlobalChat chat = tick.packets().globalChat();
        String text = "x".repeat(60);
        long[] best = {Long.MAX_VALUE, Long.MAX_VALUE};
        for (int round = 0; round <= ROUNDS; round++) {
            for (int variant = 0; variant < 2; variant++) {
                long cpu = 0;
                for (int t = 0; t < TICKS; t++) {
                    for (int k = 0; k < LINES; k++) {
                        chat.add(players.get(r.nextInt(PLAYERS)), text);
                    }
                    long t0 = CPU.getCurrentThreadCpuTime();
                    if (variant == 0) {
                        chat.process(players);
                    } else {
                        GlobalChatDeliveryTest.upstreamPhase(world, entry, friends, chat, players, new int[2]);
                    }
                    cpu += CPU.getCurrentThreadCpuTime() - t0;
                    for (Player p : players) {
                        sink += p.out.take().length;
                    }
                }
                // Round 0 compiles.
                if (round > 0) {
                    best[variant] = Math.min(best[variant], cpu / TICKS);
                }
            }
        }
        System.out.printf("global chat phase, %d players, %d lines a tick: phase %.1f µs/tick, a message encoded once a reader %.1f µs/tick%n",
                PLAYERS, LINES, best[0] / 1e3, best[1] / 1e3);
    }
}
