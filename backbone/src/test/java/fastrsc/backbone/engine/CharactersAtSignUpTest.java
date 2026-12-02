package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.Users;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * An account made on the website has its character from the start, and its first login is a registered character's
 * first login: over real sockets, the same name logs in on two fresh deployments, once made as the game's registration
 * makes it ({@code Logins.makeAccount}'s store call, never logged in) and once made on the website with its game
 * password set after, and every frame of its first seconds but the view's (whose NPCs move with the wall clock) is the
 * same, the appearance screen and the starter items among them (LoginPacketHandler.java:219-221, WorldEntry.send). Runs
 * only with {@code -Dfastrsc.dataRoot}.
 */
class CharactersAtSignUpTest {

    private static final String NAME = "Newbie";
    /** The custom client's view frames (custom.ViewGenerator): positions and sprites, which the wall clock moves. */
    private static final Set<Integer> VIEW = Set.of(213, 191, 79, 234, 104, 48, 91, 99, 211);
    private static final int APPEARANCE_SCREEN = 59;
    private static final int INVENTORY = 53;

    @Test
    void a_website_accounts_first_login_is_a_registered_characters(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        RsaKeys keys = RsaKeys.load(root);

        String registered = Pg.fresh();
        register(registered, root);
        List<String> asRegistered;
        try (Worlds worlds = Worlds.boot(Deployed.config(registered, root, dir.resolve("a"), 1))) {
            asRegistered = firstLogin(worlds.worlds().getFirst().server().port(), keys);
        }

        String website = Pg.fresh();
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(website, root, dir.resolve("b"), 1).store(w, "the deployment");
        }
        List<String> asSignedUp;
        try (Worlds worlds = Worlds.boot(Deployed.config(website, root, dir.resolve("b"), 1));
                Operator op = Operator.open(config, dir)) {
            Users users = op.accounts().users();
            Users.SignedIn in = users.signIn(new Users.Proved("discord", "123456789", "newbie", "Newbie", ""));
            users.createAccount(in.user(), NAME, "10.0.0.1");
            assertEquals(1, Pg.one(website, "SELECT count(*) FROM characters c JOIN accounts a ON a.id = c.account_id"
                    + " JOIN realms r ON r.id = c.realm WHERE a.username = '" + NAME + "' AND r.name = '" + Fixtures.AUTHENTIC
                    + "' AND c.last_login_ws = 0"), "the character made with the account, never logged in");
            users.setGamePassword(in.user(), Deployed.PASSWORD, null);
            asSignedUp = firstLogin(worlds.worlds().getFirst().server().port(), keys);
        }

        assertTrue(asRegistered.contains(APPEARANCE_SCREEN + ":"), "a registered character's first login opens the appearance screen");
        assertTrue(asRegistered.stream().anyMatch(f -> f.startsWith(INVENTORY + ":") && !f.equals(INVENTORY + ":00")),
                "and is given the starter items");
        assertEquals(String.join("\n", asRegistered), String.join("\n", asSignedUp));
    }

    /** The account as the game's registration makes it ({@code Logins.makeAccount}): the players table's row, never logged in. */
    private static void register(String url, Path root) throws Exception {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(root.resolve("connections.conf")).read(root.resolve(Deployed.CONF)),
                root, Deployed.CONF);
        SkillTable skills = SkillTable.of(config);
        String hash = BCrypt.hashpw(Deployed.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (Deployment d = Fixtures.pg(url, "registration", Endpoint.Mode.STEPPED);
                WorldNode node = d.register(90, "Setup", Fixtures.AUTHENTIC, false);
                PgCharacterStore store = new PgCharacterStore(node, null, 1)) {
            store.create(new NewCharacter(NAME, hash, "10.0.0.1", "0.0.0.0", 10, 216, 451, System.currentTimeMillis() / 1000, 0,
                    skills.minLevels().clone(), skills.newXp())).join();
        }
    }

    /** The login's answer and every frame of its first five seconds but the view's, each as its opcode and hex payload. */
    private static List<String> firstLogin(int port, RsaKeys keys) throws Exception {
        List<String> frames = new ArrayList<>();
        try (Client c = Client.connect(port, NAME)) {
            c.sendLogin(Deployed.PASSWORD, keys);
            int answer = c.answer();
            frames.add("answer " + answer);
            assertEquals(0x40, answer & 0x40, "logged in");
            c.await(f -> {
                if (!VIEW.contains(f.opcode())) {
                    frames.add(f.opcode() + ":" + HexFormat.of().formatHex(f.payload()));
                }
                return false;
            }, Duration.ofSeconds(5));
            assertTrue(c.logOut(Duration.ofSeconds(20)), "logged out");
        }
        return frames;
    }
}
