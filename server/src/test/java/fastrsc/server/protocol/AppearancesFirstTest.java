package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.player.Player;
import java.nio.charset.StandardCharsets;
import java.util.HexFormat;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * An authentic client is sent every appearance before every other update, as Jagex's server sent them,
 * a deliberate deviation (design §2, U103): upstream writes them last (GameStateUpdater.java:714-831), and a 38
 * client's appearance packet after its other updates (:1038-1043). The other updates keep upstream's grouping by type
 * after them (catalogue P3). The custom client keeps upstream's order. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class AppearancesFirstTest {

    private static final HexFormat HEX = HexFormat.of();

    @ParameterizedTest
    @ValueSource(ints = {38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235, 10010})
    void appearances_come_first_to_an_authentic_client_and_last_to_the_custom_one(int version) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        ClientProfile profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        Player viewer = TestWorld.player(world, "viewer", 1, 120, 648);
        viewer.profile = profile;
        Player first = TestWorld.player(world, "appone", 0x101, 121, 648);
        Player second = TestWorld.player(world, "apptwo", 0x102, 122, 648);
        Player bubbler = TestWorld.player(world, "bubbler", 0x103, 123, 648);
        bubbler.actionBubble = 0x0B0B;
        Player speaker = TestWorld.player(world, "speaker", 0x104, 124, 648);
        speaker.chat = Mob.ChatLine.typed("Selling lobsters", null, false);
        Player hit = TestWorld.player(world, "hit", 0x105, 125, 648);
        hit.damageUpdate = 0x21;
        hit.level[3] = 0x22;
        hit.maxLevel[3] = 0x23;
        Player caster = TestWorld.player(world, "caster", 0x106, 126, 648);
        Player victim = TestWorld.player(world, "victim", 0x107, 127, 648);
        caster.projectile = new Mob.Projectile(victim, 2);

        ViewGenerator.PlayerUpdates u = new ViewGenerator.PlayerUpdates();
        u.bubbles.add(bubbler);
        u.chats.add(speaker);
        u.damages.add(hit);
        u.projectiles.add(caster);
        u.appearances.add(first);
        u.appearances.add(second);
        world.viewEpoch++;
        Outbox o = new Outbox();
        new ViewGenerators(world).of(profile).playerUpdates(o, viewer, u);
        String hex = HEX.formatHex(o.take());

        int appearances = Math.max(appearance(hex, first), appearance(hex, second));
        int bubble = at(hex, "0103000b0b");
        int chat = at(hex, "010401");
        int damage = at(hex, "010502212223");
        int projectile = at(hex, "01060400020107");
        String all = version + ": " + hex;
        assertTrue(Math.min(appearance(hex, first), appearance(hex, second)) >= 0, "both appearances sent, " + all);
        assertTrue(bubble >= 0 && bubble < chat && chat < damage && damage < projectile, "the others by type, " + all);
        if (profile.customClient()) {
            assertTrue(projectile < Math.min(appearance(hex, first), appearance(hex, second)), "upstream's order, " + all);
        } else {
            assertTrue(appearances < bubble, "every appearance first, " + all);
        }
    }

    /** Where {@code p}'s appearance is: its name as a 235 or custom client is sent it, else its username hash. */
    private static int appearance(String hex, Player p) {
        int byName = hex.indexOf(HEX.formatHex(p.username.getBytes(StandardCharsets.UTF_8)));
        if (byName >= 0) {
            return byName;
        }
        return hex.indexOf(String.format("%016x", p.usernameHash));
    }

    /** The first byte-aligned place {@code head} stands, -1 for none. */
    private static int at(String hex, String head) {
        for (int i = hex.indexOf(head); i >= 0; i = hex.indexOf(head, i + 1)) {
            if (i % 2 == 0) {
                return i;
            }
        }
        return -1;
    }
}
