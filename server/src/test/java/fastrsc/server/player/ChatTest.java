package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.ops.OpsEvent;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class ChatTest {

    /** A 216 payload the bot sent in PlayerChatIT, and the line both players were shown. */
    @Test
    void a_recorded_line_deciphers_and_cases_as_upstream_showed_it() {
        byte[] payload = {0x13, 0x06, (byte) 0xc3, 0x3f, 0x23, (byte) 0xd7, 0x28, 0x3d, 0x06, 0x77, (byte) 0xe4, (byte) 0xad, 0x00};
        String line = ChatCipher.decode(payload);
        assertEquals("Ahoy from the swarm", Chat.upperCaseAllFirst(Chat.stripBadCharacters(line)));
    }

    @Test
    void a_payload_that_runs_out_is_cabbage() {
        assertEquals("Cabbage", ChatCipher.decode(new byte[] {0x13, 0x06}));
        assertEquals("Cabbage", ChatCipher.decode(new byte[0]));
    }

    @Test
    void casing_follows_upperCaseAllFirst() {
        assertEquals("Hello. world! ok? yes", Chat.upperCaseAllFirst("hello. world! ok? yes"));
        assertEquals("Hello.World", Chat.upperCaseAllFirst("hello.world"));
        assertEquals("@Red@hi There", Chat.upperCaseAllFirst("@red@hi There"));
        assertEquals("Hi There", Chat.upperCaseAllFirst("HI THERE"));
        assertEquals("123 !", Chat.upperCaseAllFirst("123 !"));
        assertThrows(ArrayIndexOutOfBoundsException.class, () -> Chat.upperCaseAllFirst(""));
    }

    @Test
    void characters_outside_the_chat_set_become_spaces() {
        assertEquals("a b£", Chat.stripBadCharacters("a\tb£"));
    }

    /**
     * Baby mode on a world with no Discord service , a deliberate deviation (design §2, U108): upstream's handler tells the player
     * its two lines, then calls the absent service (ChatHandler.java:41-43), and the exception logs the player out
     * (PayloadProcessorManager.java:167-168, Player.java:2522-2524). fastrsc goes on as upstream does with a service: the
     * player stays, its line muted, shown to staff alone, and the event goes to the world's sink.
     */
    @Test
    void a_baby_mode_line_on_a_world_without_discord_keeps_its_player() throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)).override(Map.of("baby_mode_level_threshold", "100")), dataRoot, conf);
        assertFalse(fastrsc.server.ops.DiscordWebhooks.wanted(config.discord()), "no Discord service");
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 1_794_618_000_000L,
                config.game().gameTick());
        List<OpsEvent> events = new ArrayList<>();
        world.opsEvents = events::add;
        Player p = new Player("newcomer", 4243, world.skills.count(), 0);
        p.x = 122;
        p.y = 647;
        p.loggedIn = true;
        System.arraycopy(world.skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        System.arraycopy(world.skills.minLevels(), 0, p.level, 0, p.level.length);
        assertTrue(p.totalLevel() < 100);

        new Chat(world).handle(p, "hello there");

        String told = new String(p.out.take(), StandardCharsets.ISO_8859_1);
        assertTrue(told.contains("Sorry, but someone we banned for breaking our rules is actively throwing a tantrum right now."));
        assertTrue(told.contains("New accounts are not allowed to speak until they've reached 100 total level during this time."));
        assertFalse(p.unregisterRequested, "not logged out");
        assertEquals(fastrsc.server.model.Mob.ChatLine.typed("Hello there", null, true), p.chat, "the line kept, muted");
        assertEquals(1, events.size());
        OpsEvent.BabyModeFiltered e = (OpsEvent.BabyModeFiltered) events.getFirst();
        assertEquals("newcomer", e.player());
        assertEquals("public chat", e.context());
        assertEquals("hello there", e.typed());
    }
}
