package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.net.ConnectException;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.NetworkInterface;
import java.net.Socket;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Where the realms' ports listen: 127.0.0.1 unless {@code --bind} or {@code FASTRSC_BIND} names another address, as the
 * container image's 0.0.0.0; and {@code FASTRSC_NO_UPDATE}, the image's too, turning the headless commands' updates off.
 */
class BindTest {

    @TempDir
    Path dir;

    private HttpServer site;
    private Tunnel tunnel;

    @BeforeEach
    void started() throws IOException {
        site = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        answer("/api/site", """
                {"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false}]}""");
        answer("/api/worlds", "[]");
        site.start();
        URI at = URI.create("http://127.0.0.1:" + site.getAddress().getPort());
        Places places = Places.of(Map.of(), "Linux", "amd64", "/h/u", dir.resolve("home"));
        tunnel = new Tunnel(new SiteApi(at, at), () -> null, MachineToken.load(places.folders().resolve(".token")),
                new Characters(places.folders()), line -> {});
        tunnel.refresh();
    }

    private void answer(String path, String json) {
        site.createContext(path, x -> {
            byte[] b = json.getBytes(StandardCharsets.UTF_8);
            x.getResponseHeaders().set("Content-Type", "application/json");
            x.sendResponseHeaders(200, b.length);
            x.getResponseBody().write(b);
            x.close();
        });
    }

    @AfterEach
    void stop() {
        tunnel.close();
        site.stop(0);
    }

    /** One of this machine's IPv4 addresses that is not loopback: what another machine, or a container's host, reaches. */
    private static InetAddress outside() throws IOException {
        for (NetworkInterface n : NetworkInterface.networkInterfaces().toList()) {
            if (n.isUp() && !n.isLoopback()) {
                for (InetAddress a : n.inetAddresses().toList()) {
                    if (a instanceof Inet4Address) {
                        return a;
                    }
                }
            }
        }
        throw new IOException("this machine has no IPv4 address but loopback: the test needs one");
    }

    private static void connect(InetAddress to, int port) throws IOException {
        try (Socket s = new Socket()) {
            s.connect(new InetSocketAddress(to, port), 2000);
        }
    }

    @Test
    void the_ports_are_on_loopback_alone_by_default() throws IOException {
        assertTrue(tunnel.listen(Map.of("kimchi", 0)).isEmpty());
        int port = tunnel.port("kimchi");
        connect(InetAddress.getLoopbackAddress(), port);
        InetAddress outside = outside();
        assertThrows(ConnectException.class, () -> connect(outside, port), "nothing but this machine reaches the port");
    }

    @Test
    void bound_on_every_interface_the_port_takes_connections_from_outside() throws IOException {
        tunnel.listenOn(InetAddress.ofLiteral("0.0.0.0"));
        assertTrue(tunnel.listen(Map.of("kimchi", 0)).isEmpty());
        int port = tunnel.port("kimchi");
        connect(InetAddress.getLoopbackAddress(), port);
        connect(outside(), port);
    }

    @Test
    void the_address_is_the_options_then_the_environments_then_loopback() {
        assertEquals(InetAddress.getLoopbackAddress(), Main.options(new String[0], Map.of()).bind());
        assertEquals(InetAddress.ofLiteral("0.0.0.0"), Main.options(new String[0], Map.of(Main.BIND_ENV, "0.0.0.0")).bind());
        assertEquals(InetAddress.getLoopbackAddress(), Main.options(new String[0], Map.of(Main.BIND_ENV, "")).bind());
        assertEquals(InetAddress.ofLiteral("::"),
                Main.options(new String[] {"--bind", "::"}, Map.of(Main.BIND_ENV, "0.0.0.0")).bind());
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class,
                () -> Main.options(new String[] {"--bind", "localhost"}, Map.of()), "an address, never a name looked up");
        assertTrue(e.getMessage().startsWith("--bind is an IP address"), e.getMessage());
        assertThrows(IllegalArgumentException.class, () -> Main.options(new String[0], Map.of(Main.BIND_ENV, "my-host")));
    }

    @Test
    void bind_is_an_option_after_the_command() {
        Main.Line line = Main.line(new String[] {"tunnel", "--bind", "0.0.0.0", "--no-update"});
        assertEquals("tunnel", line.command());
        assertEquals(List.of("--no-update"), line.words());
        assertEquals(InetAddress.ofLiteral("0.0.0.0"), Main.options(line.options(), Map.of()).bind());
    }

    @Test
    void the_image_turns_updates_off() {
        assertTrue(Main.options(new String[0], Map.of()).update());
        assertFalse(Main.options(new String[0], Map.of(Main.NO_UPDATE_ENV, "1")).update());
    }
}
