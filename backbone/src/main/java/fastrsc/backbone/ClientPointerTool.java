package fastrsc.backbone;

import fastrsc.server.GameServer;
import fastrsc.server.login.RsaKeys;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.io.Reader;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.interfaces.RSAPublicKey;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;
import java.util.TreeMap;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * Writes what points each client family OpenRSC supports at a deployment's worlds into a new directory, from the
 * deployment's properties files and each world's conf and data root as it boots them. An RSC server sends no world list:
 * each client carries its own.
 *
 * <pre>
 * java -cp fastrsc-deployment.jar fastrsc.backbone.ClientPointerTool &lt;host&gt; &lt;out dir&gt; &lt;deployment.properties&gt;...
 * </pre>
 *
 * <ul>
 *   <li>{@code rscplus/worlds/NN_<name>.ini}: rscplus's world files, for Jagex's 235 client: host, port and the login key;
 *   <li>{@code custom/<world>/ip.txt}, {@code port.txt}: the custom client's, which takes the key from the server;
 *   <li>{@code web.txt}: the web client's {@code wss://} URL, or for a world serving its upgrade on a
 *       {@code ws_server_path} of its own, behind a proxy that routes it by path, that path alone: on the website's own
 *       origin, wherever the client's page is served;
 *   <li>{@code old-clients.txt}: the start parameters of the clients before 235: WinRune, rsc-c, the 177 and 38 web
 *       builds;
 *   <li>{@code launcher.txt}: what a fork of OpenRSC's launcher changes, with this deployment's values.
 * </ul>
 *
 * The authentic clients are pointed only at worlds that take them. Neither the database's password nor a world's private
 * key is read.
 */
public final class ClientPointerTool {

    private static final Pattern HOST = Pattern.compile("[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?");

    /**
     * A world as its clients reach it: its conf as it boots, its data root's public key, the path its WebSocket upgrade is
     * served on ({@code ws_server_path}), and whether it opens its own WebSocket port at all ({@code upstream_websocket}).
     */
    public record Target(DeploymentConfig.World world, ServerConfig config, RSAPublicKey key, String wsPath,
            boolean upstreamWebSocket) {

        int number() {
            return world.number();
        }

        int port() {
            return config.game().serverPort();
        }

        int wsPort() {
            return config.game().wsServerPort();
        }

        boolean members() {
            return config.game().memberWorld();
        }

        /**
         * Whether an authentic client logs in: with {@code custom_sprites} on, one of a version other than
         * {@code client_version}, a custom one's, is refused (LoginRequest.java:218-224).
         */
        boolean authentic() {
            return !config.custom().wantCustomSprites();
        }

        /** The custom client's version the world insists on, or 0 for any (LoginRequest.java:218-224). */
        int customVersion() {
            return config.game().enforceCustomClientVersion() ? config.game().clientVersion() : 0;
        }

        /**
         * Whether the world's own WebSocket listener starts: it needs {@code upstream_websocket} and both TLS files
         * ({@code GameServer.listenWebSocket}).
         */
        boolean webSocket() {
            return upstreamWebSocket && config.game().wantFeatureWebsockets() && !config.database().sslServerCertPath().isBlank()
                    && !config.database().sslServerKeyPath().isBlank();
        }

        BigInteger exponent() {
            return key.getPublicExponent();
        }

        BigInteger modulus() {
            return key.getModulus();
        }
    }

    private ClientPointerTool() {}

    public static void main(String[] args) throws Exception {
        if (args.length < 3) {
            System.err.println("usage: ClientPointerTool <host> <out dir> <deployment.properties>...");
            System.exit(2);
        }
        List<DeploymentConfig.World> worlds = new ArrayList<>();
        for (int i = 2; i < args.length; i++) {
            worlds.addAll(read(Path.of(args[i])).worlds());
        }
        try {
            for (String line : write(args[0], targets(worlds), Path.of(args[1]))) {
                System.out.println(line);
            }
        } catch (FileAlreadyExistsException | IllegalArgumentException e) {
            System.err.println(e.getMessage());
            System.exit(1);
        }
    }

    /** The file's worlds, without reading its database password file. */
    static DeploymentConfig read(Path file) throws IOException {
        Properties p = new Properties();
        try (Reader r = Files.newBufferedReader(file)) {
            p.load(r);
        }
        p.remove("database.password_file");
        return DeploymentConfig.of(p, file.toAbsolutePath().getParent());
    }

    /** Each world's conf and public key, by number; a world in two files, or on a pair a live world refuses, is refused. */
    public static List<Target> targets(List<DeploymentConfig.World> worlds) throws IOException {
        TreeMap<Integer, Target> byNumber = new TreeMap<>();
        for (DeploymentConfig.World w : worlds) {
            if (byNumber.containsKey(w.number())) {
                throw new IllegalArgumentException("world " + w.number() + " is in two of the files");
            }
            fastrsc.world.config.ConfSettings raw = GameServer.confs(w.dataRoot(), w.conf(), w.overrides());
            ServerConfig config = ConfigParser.parse(raw, w.dataRoot(), w.conf());
            RSAPublicKey key = RsaKeys.loadPublic(w.dataRoot());
            String known = RsaKeys.knownPublic(key.getModulus());
            if (known != null) {
                throw new IllegalArgumentException("world " + w.number() + "'s data root holds " + known
                        + ", which a live world refuses: make its pair with RsaKeyTool generate");
            }
            byNumber.put(w.number(), new Target(w, config, key, fastrsc.server.Settings.wsServerPath(raw),
                    fastrsc.server.net.BotSettings.read(raw).upstreamWebSocket()));
        }
        return List.copyOf(byNumber.values());
    }

    /** Writes the pointers for {@code host} into {@code out}, new or empty; returns a line a world saying what it got. */
    public static List<String> write(String host, List<Target> targets, Path out) throws IOException {
        if (!HOST.matcher(host).matches()) {
            throw new IllegalArgumentException("the host is a name or an IPv4 address: " + host);
        }
        if (Files.exists(out)) {
            try (Stream<Path> s = Files.list(out)) {
                if (s.findAny().isPresent()) {
                    throw new FileAlreadyExistsException(out + " has files already; the pointers go into a new or empty directory");
                }
            }
        }
        Files.createDirectories(out.resolve("rscplus/worlds"));
        List<String> report = new ArrayList<>();
        int rscplus = 0;
        for (Target t : targets) {
            List<String> got = new ArrayList<>();
            if (t.authentic()) {
                rscplus++;
                String name = (rscplus < 10 ? "0" : "") + rscplus + "_" + t.world().name() + ".ini";
                ascii(out.resolve("rscplus/worlds").resolve(name), rscplusWorld(host, t));
                got.add("rscplus");
            }
            Path custom = out.resolve("custom").resolve(String.valueOf(t.number()));
            Files.createDirectories(custom);
            ascii(custom.resolve("ip.txt"), host);
            ascii(custom.resolve("port.txt"), String.valueOf(t.port()));
            got.add("custom");
            if (t.webSocket()) {
                got.add("web");
            }
            if (t.authentic()) {
                got.add("old clients");
            }
            report.add("world " + t.number() + ": " + String.join(", ", got)
                    + (t.webSocket() ? "" : "; no web client: no WebSocket listener (want_feature_websockets, upstream_websocket"
                    + " and both TLS files)"));
        }
        ascii(out.resolve("web.txt"), web(host, targets));
        ascii(out.resolve("old-clients.txt"), oldClients(host, targets));
        ascii(out.resolve("launcher.txt"), launcher(host, targets));
        return report;
    }

    /**
     * rscplus's keys (rscplus {@code World.java:38-49}), as its own world files hold them; {@code servertype}'s bit 1 is
     * members ({@code JConfig.java:226}).
     */
    static String rscplusWorld(String host, Target t) {
        return "name=" + t.world().name() + "\n"
                + "url=" + host + "\n"
                + "port=" + t.port() + "\n"
                + "servertype=" + (t.members() ? 1 : 0) + "\n"
                + "rsa_pub_key=" + t.modulus() + "\n"
                + "rsa_exponent=" + t.exponent() + "\n"
                + "hiscores_url=\n"
                + "registration_api_url=\n"
                + "world_population_url=\n"
                + "server_extension=\n"
                + "world_id=\n"
                + "download_flag=\n";
    }

    static String web(String host, List<Target> targets) {
        StringBuilder b = new StringBuilder("""
                # The web client (the custom client compiled to JavaScript): a world's server, as ?server=<url> on the
                # client's page or window.OPENRSC.server. A world has one where its WebSocket listener starts:
                # want_feature_websockets and upstream_websocket on and both TLS files set (ssl_server_cert_path,
                # ssl_server_key_path). A world
                # with a ws_server_path of its own is that path, on the origin of the page the client is served from.
                """);
        for (Target t : targets) {
            b.append(t.webSocket() ? t.number() + " " + wss(host, t) + "\n" : "# " + t.number() + ": no WebSocket listener\n");
        }
        return b.toString();
    }

    private static String wss(String host, Target t) {
        return t.wsPath().equals("/") ? "wss://" + host + ":" + t.wsPort() + "/" : t.wsPath();
    }

    static String oldClients(String host, List<Target> targets) {
        StringBuilder b = new StringBuilder("""
                # The clients before 235 that OpenRSC supports, each world's start parameters; only the worlds that take an
                # authentic client. The 38 client sends its password in plain text and takes no key.
                #   WinRune, as OpenRSC's launcher starts it (ClientLauncher.java:243-247): its arguments.
                #   rsc-c: a 177 build's arguments, and the options.ini lines both builds read (key in hexadecimal).
                #   The 177 and 38 web builds (mudclient177-deob-teavm, mudclient38-deob-teavm): the page's #fragment. They
                #   connect over WebSocket, wss:// from an https page; only where the world has a WebSocket listener.
                """);
        for (Target t : targets) {
            if (!t.authentic()) {
                continue;
            }
            String members = t.members() ? "members" : "free";
            String exponent = hex(t.exponent());
            String modulus = hex(t.modulus());
            b.append("\nworld ").append(t.number()).append('\n');
            b.append("WinRune       members=").append(t.members()).append(" address=").append(host).append(" port=").append(t.port())
                    .append(" version=2003 rsaExponent=").append(t.exponent()).append(" rsaModulus=").append(t.modulus()).append('\n');
            b.append("rsc-c         ").append(members).append(' ').append(host).append(' ').append(t.port()).append(' ')
                    .append(exponent).append(' ').append(modulus).append('\n');
            b.append("options.ini   server = ").append(host).append(" | port = ").append(t.port()).append(" | rsa_exponent = ")
                    .append(exponent).append(" | rsa_modulus = ").append(modulus).append('\n');
            if (t.webSocket()) {
                b.append("177 web       #").append(members).append(',').append(host).append(',').append(t.wsPort()).append(',')
                        .append(t.exponent()).append(',').append(t.modulus()).append('\n');
                b.append("38 web        #").append(members).append(',').append(host).append(',').append(t.wsPort()).append('\n');
            }
        }
        return b.toString();
    }

    /** rsc-c's form of a key number: hexadecimal, zero-padded to a multiple of eight digits (rsc-c README.md, usage). */
    static String hex(BigInteger n) {
        String h = n.toString(16);
        return "0".repeat((8 - h.length() % 8) % 8) + h;
    }

    static String launcher(String host, List<Target> targets) {
        StringBuilder b = new StringBuilder("""
                # What a fork of OpenRSC's launcher (PC_Launcher) changes to point at this deployment. Its servers are
                # compiled in, one button a server and no world list; a fork gives each realm a world chooser, or a button
                # a world.
                #
                # ConfigCreator.java:33-70   createPreservationConfig, createUraniumConfig, create2001scapeConfig write
                #                            rscplus world files for game.openrsc.com with OpenRSC's own key: instead, one
                #                            a world, as rscplus/worlds/ here.
                # ClientUpdater.java:35-43   the files those are written to, 01_RSC Preservation.ini and 02_RSC Uranium.ini:
                #                            rscplus/worlds/'s names.
                # ClientLauncher.java:18-176 each server's launch: the custom client's host and port (setOpenRSCClientEndpoint,
                #                            :44, :62, :87, :129, :171), as custom/<world>/; WinRune's port (:51, :94, :154)
                #                            and key (:244), as old-clients.txt; the web client's page (:55, :103, :163),
                #                            opened with web.txt's ?server=.
                # WorldPopulations.java:51   the players online, read from rsc.vet: fastrsc serves no such page.
                # MainWindow.java            the server cards (Preservation, Uranium, Cabbage, Coleslaw, 2001scape, OpenPK).
                #
                # world  TCP    WebSocket  authentic clients  custom client
                """);
        for (Target t : targets) {
            b.append(String.format("%-6d %-6d %-10s %-18s %s%n", t.number(), t.port(), t.webSocket() ? String.valueOf(t.wsPort()) : "-",
                    t.authentic() ? "yes" : "no", t.customVersion() == 0 ? "any version" : "version " + t.customVersion()));
        }
        b.append("\nhost ").append(host).append('\n');
        return b.toString();
    }

    private static void ascii(Path file, String text) throws IOException {
        Files.writeString(file, text, StandardCharsets.US_ASCII);
    }
}
