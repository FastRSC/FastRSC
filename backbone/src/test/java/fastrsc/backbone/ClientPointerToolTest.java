package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.RsaKeyTool;
import fastrsc.server.login.RsaKeys;
import java.math.BigInteger;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyFactory;
import java.security.SecureRandom;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.RSAPublicKeySpec;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The client pointers of the example deployment in {@code deploy/} (docs/deploy.md), on a data root of upstream's
 * {@code connections.conf} and a fresh pair: every world for the custom client, Radium's alone for the authentic
 * clients, as Coleslaw's {@code custom_sprites} refuses them; no web client without TLS files.
 */
class ClientPointerToolTest {

    private static final Path DEPLOY = Path.of("..", "deploy");
    private static final String HOST = "game.example.org";

    @TempDir
    Path dir;

    private Path root;
    private RSAPublicKey key;

    @BeforeEach
    void dataRoot() throws Exception {
        root = dir.resolve("root");
        Files.createDirectories(root);
        try (var in = ClientPointerToolTest.class.getResourceAsStream("upstream/connections.conf")) {
            Files.copy(in, root.resolve("connections.conf"));
        }
        Files.writeString(root.resolve("globalrules.txt"), "");
        RsaKeyTool.generate(root, RsaKeyTool.BITS, new SecureRandom());
        key = RsaKeys.loadPublic(root);
    }

    /**
     * The example file pointed at the test's data root and the repo's confs; its password file is never read. With {@code
     * upstream_websocket=true} in {@code extra}, each world is given a WebSocket port of its own, 100 below its game port.
     */
    private Path example(String realm, String extra) throws Exception {
        String text = Files.readString(DEPLOY.resolve(realm + ".properties"))
                .replace("/srv/fastrsc/server", root.toString())
                .replace("/etc/fastrsc/" + realm + ".conf", DEPLOY.resolve(realm + ".conf").toAbsolutePath().toString());
        if (extra.contains("upstream_websocket=true")) {
            text = java.util.regex.Pattern.compile("server_port=(\\d+)").matcher(text)
                    .replaceAll(m -> m.group() + ", ws_server_port=" + (Integer.parseInt(m.group(1)) - 100));
        }
        Path copy = dir.resolve(realm + ".properties");
        Files.writeString(copy, text + extra);
        return copy;
    }

    private List<ClientPointerTool.Target> examples(String extra) throws Exception {
        List<DeploymentConfig.World> worlds = new ArrayList<>();
        for (String realm : List.of("radium", "kimchi")) {
            worlds.addAll(ClientPointerTool.read(example(realm, extra)).worlds());
        }
        return ClientPointerTool.targets(worlds);
    }

    @Test
    void the_examples_point_each_family_at_the_worlds_that_take_it() throws Exception {
        Path out = dir.resolve("out");
        List<String> report = ClientPointerTool.write(HOST, examples(""), out);
        assertEquals(10, report.size());
        assertEquals("world 1: rscplus, custom, old clients; no web client: no WebSocket listener (want_feature_websockets,"
                + " upstream_websocket and both TLS files)", report.getFirst());
        assertTrue(report.get(5).startsWith("world 1001: custom; "), report.get(5));

        try (Stream<Path> s = Files.list(out.resolve("rscplus/worlds"))) {
            assertEquals(List.of("01_1.ini", "02_2.ini", "03_3.ini", "04_4.ini", "05_5.ini"),
                    s.map(p -> p.getFileName().toString()).sorted().toList());
        }
        assertEquals("name=3\nurl=" + HOST + "\nport=43593\nservertype=1\nrsa_pub_key=" + key.getModulus() + "\nrsa_exponent=65537\n"
                + "hiscores_url=\nregistration_api_url=\nworld_population_url=\nserver_extension=\nworld_id=\ndownload_flag=\n",
                Files.readString(out.resolve("rscplus/worlds/03_3.ini")));

        for (int n : new int[] {1, 2, 3, 4, 5, 1001, 1002, 1003, 1004, 1005}) {
            assertEquals(HOST, Files.readString(out.resolve("custom/" + n + "/ip.txt")));
            assertEquals(String.valueOf(n < 1000 ? 43590 + n : 43600 + n % 1000), Files.readString(out.resolve("custom/" + n + "/port.txt")));
        }

        String web = Files.readString(out.resolve("web.txt"));
        assertFalse(web.contains("wss://"), web);
        assertTrue(web.contains("# 1005: no WebSocket listener\n"), web);

        String old = Files.readString(out.resolve("old-clients.txt"));
        String modulus = key.getModulus().toString(16);
        assertEquals(128, modulus.length());
        assertTrue(old.contains("\nworld 2\nWinRune       members=true address=" + HOST + " port=43592 version=2003 rsaExponent=65537"
                + " rsaModulus=" + key.getModulus() + "\nrsc-c         members " + HOST + " 43592 00010001 " + modulus + "\n"), old);
        assertFalse(old.contains("world 1001"), old);
        assertFalse(old.contains("#members"), "the old web builds need a WebSocket listener");

        String launcher = Files.readString(out.resolve("launcher.txt"));
        assertTrue(launcher.contains("ConfigCreator.java:33-70"), launcher);
        assertTrue(launcher.contains("\n1      43591  -          yes                any version\n"), launcher);
        assertTrue(launcher.contains("\n1005   43605  -          no                 any version\n"), launcher);
    }

    /**
     * Under {@code upstream_websocket: false}, the examples', no world opens a WebSocket port of its own however its TLS
     * files are set, so none has the web clients.
     */
    @Test
    void a_world_of_upstream_websocket_off_has_no_web_client_with_its_tls_files() throws Exception {
        Path out = dir.resolve("out");
        String tls = "\nrealm.radium.overrides = ssl_server_cert_path=/etc/fastrsc/tls/fullchain.pem,"
                + " ssl_server_key_path=/etc/fastrsc/tls/privkey.pem\n";
        ClientPointerTool.write(HOST, examples(tls), out);
        String web = Files.readString(out.resolve("web.txt"));
        assertFalse(web.contains("wss://"), web);
        assertTrue(web.contains("# 1: no WebSocket listener\n"), web);
    }

    @Test
    void a_world_with_its_tls_files_has_the_web_clients() throws Exception {
        Path out = dir.resolve("out");
        String tls = "\nrealm.radium.overrides = ssl_server_cert_path=/etc/fastrsc/tls/fullchain.pem,"
                + " ssl_server_key_path=/etc/fastrsc/tls/privkey.pem, upstream_websocket=true\n";
        ClientPointerTool.write(HOST, examples(tls), out);
        String web = Files.readString(out.resolve("web.txt"));
        assertTrue(web.contains("\n1 wss://" + HOST + ":43491/\n"), web);
        assertTrue(web.contains("\n5 wss://" + HOST + ":43495/\n"), web);
        assertTrue(web.contains("# 1001: no WebSocket listener\n"), web);
        String old = Files.readString(out.resolve("old-clients.txt"));
        assertTrue(old.contains("\n177 web       #members," + HOST + ",43494,65537," + key.getModulus() + "\n38 web        #members,"
                + HOST + ",43494\n"), old);
    }

    @Test
    void a_world_served_on_a_path_of_its_own_is_that_path_on_the_pages_origin() throws Exception {
        Path out = dir.resolve("out");
        String tls = "\nrealm.radium.overrides = ssl_server_cert_path=/etc/fastrsc/tls/fullchain.pem,"
                + " ssl_server_key_path=/etc/fastrsc/tls/privkey.pem, ws_server_path=/ws/radium, upstream_websocket=true\n";
        ClientPointerTool.write(HOST, examples(tls), out);
        String web = Files.readString(out.resolve("web.txt"));
        assertTrue(web.contains("\n1 /ws/radium\n"), web);
        assertTrue(web.contains("# 1001: no WebSocket listener\n"), web);
    }

    @Test
    void a_pair_a_live_world_refuses_is_refused() throws Exception {
        BigInteger openrsc = new BigInteger("7112866275597968156550007489163685737528267584779959617759901583041864787078477876689003422509099353805015"
                + "177703670715380710894892460637136582066351659813");
        byte[] der = KeyFactory.getInstance("RSA").generatePublic(new RSAPublicKeySpec(openrsc, BigInteger.valueOf(65537))).getEncoded();
        Files.writeString(root.resolve("client.pem"), "-----BEGIN PUBLIC KEY-----\n" + Base64.getMimeEncoder().encodeToString(der)
                + "\n-----END PUBLIC KEY-----\n");
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> examples(""));
        assertTrue(e.getMessage().startsWith("world 1's data root holds OpenRSC's own live key"), e.getMessage());
    }

    @Test
    void a_directory_with_files_or_a_world_twice_is_refused() throws Exception {
        Path out = dir.resolve("out");
        Files.createDirectories(out);
        Files.writeString(out.resolve("web.txt"), "kept\n");
        assertThrows(FileAlreadyExistsException.class, () -> ClientPointerTool.write(HOST, examples(""), out));
        assertEquals("kept\n", Files.readString(out.resolve("web.txt")));

        List<DeploymentConfig.World> twice = new ArrayList<>(ClientPointerTool.read(example("radium", "")).worlds());
        twice.addAll(ClientPointerTool.read(example("radium", "")).worlds());
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> ClientPointerTool.targets(twice));
        assertEquals("world 1 is in two of the files", e.getMessage());
    }
}
