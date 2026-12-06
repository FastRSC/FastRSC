package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import java.io.BufferedInputStream;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.IntStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What a player's connection was handed before the server closes it reaches the client first, then the logout confirm,
 * then the end of the stream: at a kick, whose logout is written alone and the channel closed behind it
 * (ActionSender.java:1130-1153), however far behind the client is, so long as it takes it all before the logout's close is
 * forced 2.5 s on (World.java:895-916), and at a world stop, which logs everyone out first
 * (World.java:432-437), for a client that keeps up. Before a kick the client reads nothing, and more is handed over than
 * both sockets' buffers hold, so part of it waits in the transport. Needs {@code -Dfastrsc.dataRoot=<a data root>}.
 */
class FlushAtCloseLiveTest {

    private static final int MESSAGE = 131;
    private static final int LOGOUT_CONFIRM = 4;
    private static final Pattern NUMBERED = Pattern.compile("queued (\\d{6}) ");
    /** Messages a tick: about 2.9 MB, under the transport's bound of 4 MiB waiting. */
    private static final int A_TICK = 40_000;

    @Test
    void a_kick_sends_what_was_queued_before_it_then_the_logout_then_closes(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("kicked", 10, 120, 648));
                Socket s = loggedIn(world, "kicked")) {
            int queued = backlog(world, "kicked");
            world.call(() -> {
                player(world, "kicked").unregister(Player.Force.FORCED);
                return null;
            });
            List<Integer> numbers = new ArrayList<>();
            assertEquals(LOGOUT_CONFIRM, readToEnd(s, numbers), "the logout confirm last");
            assertEquals(IntStream.range(0, queued).boxed().toList(), numbers, "every message queued before it, in order");
        }
    }

    /** At a stop a client that keeps up gets every message, then the logout confirm, then the end of the stream. */
    @Test
    void a_world_stop_sends_a_client_that_keeps_up_everything_then_the_logout_then_closes(@TempDir Path dir) throws Exception {
        LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("stayer", 10, 120, 648));
        try (Socket s = loggedIn(world, "stayer")) {
            List<Integer> numbers = new ArrayList<>();
            CompletableFuture<Integer> last = reading(s, numbers);
            int queued = backlog(world, "stayer");
            world.close();
            assertEquals(LOGOUT_CONFIRM, last.get(20, TimeUnit.SECONDS), "the logout confirm last");
            assertEquals(IntStream.range(0, queued).boxed().toList(), numbers, "every message queued before it, in order");
        } finally {
            world.close();
        }
    }

    /**
     * A stop closes the transport once its saves are done, as before, so a client further behind than it reads by then
     * loses what is still waiting: the tail alone, what it gets still in order, and the logout confirm only after every
     * message.
     */
    @Test
    void a_world_stop_leaves_a_client_far_behind_what_was_queued_in_order_up_to_where_it_is_cut(@TempDir Path dir)
            throws Exception {
        LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("behind", 10, 120, 648));
        try (Socket s = loggedIn(world, "behind")) {
            int queued = backlog(world, "behind");
            List<Integer> numbers = new ArrayList<>();
            CompletableFuture<Integer> last = reading(s, numbers);
            world.close();
            int lastOpcode = last.get(20, TimeUnit.SECONDS);
            assertEquals(IntStream.range(0, numbers.size()).boxed().toList(), numbers, "the messages in order, none skipped");
            assertTrue(lastOpcode != LOGOUT_CONFIRM || numbers.size() == queued, "the logout confirm only after every message");
        } finally {
            world.close();
        }
    }

    private static CompletableFuture<Integer> reading(Socket s, List<Integer> numbers) {
        return CompletableFuture.supplyAsync(() -> {
            try {
                return readToEnd(s, numbers);
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** A custom client logged in, which reads nothing yet. */
    private static Socket loggedIn(LiveWorld world, String name) throws Exception {
        Socket s = new Socket("127.0.0.1", world.server.port());
        s.setTcpNoDelay(true);
        s.setSoTimeout(15_000);
        DataInputStream in = new DataInputStream(s.getInputStream());
        in.readFully(new byte[4]);
        s.getOutputStream().write(world.loginFrame(name));
        int answer = in.read();
        assertTrue((answer & 0x40) != 0, name + " logged in: " + answer);
        LiveWorld.waitFor(() -> world.online(name) != null, name + " in the world");
        return s;
    }

    private static Player player(LiveWorld world, String name) {
        return world.server.world().onlinePlayer.apply(Logins.usernameToHash(name));
    }

    /**
     * Numbered messages for the player, about 2 MB more than the kernel's largest send buffer, over ticks of
     * {@link #A_TICK}; each tick's flush hands them to the connection before the next, since a logout drops what is still
     * in the player's frames. How many.
     */
    private static int backlog(LiveWorld world, String name) throws Exception {
        long sendBuffer = 4L << 20;
        Path wmem = Path.of("/proc/sys/net/ipv4/tcp_wmem");
        if (Files.isReadable(wmem)) {
            // In one read: the file ends after a read that took part of it.
            try (java.io.BufferedReader r = Files.newBufferedReader(wmem)) {
                sendBuffer = Long.parseLong(r.readLine().trim().split("\\s+")[2]);
            }
        }
        int n = (int) ((sendBuffer + (2L << 20)) / 72);
        for (int from = 0; from < n; from += A_TICK) {
            int start = from;
            int end = Math.min(n, from + A_TICK);
            world.call(() -> {
                Player p = player(world, name);
                for (int i = start; i < end; i++) {
                    p.send(new Outbound.ServerMessage(0, 0, String.format("queued %06d ", i) + "-".repeat(48)));
                }
                return null;
            });
            world.ticks(2);
        }
        return n;
    }

    /**
     * The whole custom frames to the end of the stream: the numbered messages' numbers in arrival order; the last whole
     * frame's opcode. A stop that cuts a client off ends its stream wherever the kernel's send buffer ends, a frame's
     * middle too, and a close with bytes still unread on the server's side resets the connection: either ends the frames.
     */
    private static int readToEnd(Socket s, List<Integer> numbers) throws IOException {
        DataInputStream d = new DataInputStream(new BufferedInputStream(s.getInputStream(), 1 << 16));
        int last = -1;
        while (true) {
            int opcode;
            byte[] payload;
            try {
                int length = d.readUnsignedShort();
                opcode = d.readUnsignedByte();
                payload = new byte[length - 3];
                d.readFully(payload);
            } catch (EOFException | java.net.SocketException e) {
                return last;
            }
            if (opcode == MESSAGE) {
                Matcher m = NUMBERED.matcher(new String(payload, StandardCharsets.ISO_8859_1));
                if (m.find()) {
                    numbers.add(Integer.parseInt(m.group(1)));
                }
            }
            last = opcode;
        }
    }
}
