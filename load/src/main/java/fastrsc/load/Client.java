package fastrsc.load;

import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.OutputStream;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.util.SplittableRandom;

/**
 * One player on the custom client's protocol, on one virtual thread: it logs in, then reads what the server sends into
 * its {@link View} and, once a tick (on each player update), lets its activity act on it. A login refused or left
 * unanswered (past the login executor's cap) is tried again; a connection lost logs in again.
 */
final class Client implements Runnable {

    final Population pop;
    final String name;
    final int number;
    final Mix.Plan plan;
    final SplittableRandom random;
    final boolean sampled;
    /** {@code -Dload.trace=<account numbers>}: those clients print what they parse and send. */
    private final boolean traced;
    final View view;
    volatile boolean online;
    /** This client's server index while online, for a trading partner to find it by. */
    volatile int serverIndex = -1;
    private OutputStream out;
    private Act act;
    private long nextChat;
    private long nextBeat;
    private long nextStyle;

    private final int[] levels;

    Client(Population pop, String name, int number, Mix.Plan plan, int[] levels, long seed) {
        this.pop = pop;
        this.levels = levels;
        this.name = name;
        this.number = number;
        this.plan = plan;
        this.random = new SplittableRandom(seed);
        this.sampled = number % Population.SAMPLE == 0;
        this.traced = java.util.Arrays.asList(System.getProperty("load.trace", "").split(",")).contains(Integer.toString(number));
        this.view = new View(pop.rules.stackable(), pop.rules.notes());
    }

    @Override
    public void run() {
        try {
            while (!pop.stopping()) {
                try (Socket socket = pop.localNet == null ? new Socket(pop.host, pop.port)
                        : new Socket(pop.host, pop.port, java.net.InetAddress.getByName(pop.localNet + "." + number / 250 + "." + (number % 250 + 1)), 0)) {
                    socket.setTcpNoDelay(true);
                    // Long enough for a login executor behind on its queue: a client that gives up and tries again
                    // only adds to it.
                    socket.setSoTimeout(30_000);
                    DataInputStream in = new DataInputStream(new BufferedInputStream(socket.getInputStream(), 4096));
                    out = new BufferedOutputStream(socket.getOutputStream(), 512);
                    in.readFully(new byte[4]);
                    long asked = System.nanoTime();
                    out.write(Wire.login(name, pop.password, pop.clientVersion, pop.exponent, pop.modulus, pop.rules.limitations()));
                    out.flush();
                    int response;
                    try {
                        response = in.read();
                    } catch (SocketTimeoutException e) {
                        pop.unanswered.incrementAndGet();
                        continue;
                    }
                    if (response < 0 || (response & 0x40) == 0) {
                        pop.refused(response);
                        Thread.sleep(2000 + random.nextInt(2000));
                        continue;
                    }
                    pop.loggedIn(System.nanoTime() - asked);
                    socket.setSoTimeout(120_000);
                    online = true;
                    try {
                        play(in);
                    } catch (EOFException | SocketTimeoutException e) {
                        // closed or silent: log in again
                    } finally {
                        online = false;
                        serverIndex = -1;
                    }
                    if (pop.stopping()) {
                        return;
                    }
                    pop.disconnects.incrementAndGet();
                } catch (IOException e) {
                    pop.errors.incrementAndGet();
                }
                Thread.sleep(1000 + random.nextInt(2000));
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    /** Frames until the connection closes or the population stops: each parsed into the view, an act per tick. */
    private void play(DataInputStream in) throws IOException {
        byte[] buf = new byte[1024];
        long now = System.nanoTime();
        nextChat = now + ms(random.nextInt(5_000, 60_000));
        nextBeat = now + ms(5000);
        nextStyle = now + ms(random.nextInt(30_000, 300_000));
        act = Act.of(this);
        boolean loggingOut = false;
        while (true) {
            int length = in.readUnsignedShort();
            if (length < 3) {
                throw new IOException("frame length " + length);
            }
            int body = length - 2;
            int opcode = in.readUnsignedByte();
            int payload = body - 1;
            pop.bytesIn.add(length);
            if (parsed(opcode)) {
                if (buf.length < payload) {
                    buf = new byte[Math.max(payload, buf.length * 2)];
                }
                in.readFully(buf, 0, payload);
                view.frame(opcode, buf, 0, payload);
                if (traced && opcode != 191 && opcode != 79) {
                    System.out.println(name + " t" + view.tick + " @" + view.x + "," + view.y + " recv " + opcode + " (" + payload + " B)"
                            + (opcode == 131 ? " " + view.message : ""));
                }
                if (opcode == 25) {
                    serverIndex = view.index;
                } else if (opcode == 131) {
                    act.heard(view.message);
                    if (sampled) {
                        pop.message(act.label() + ": " + (view.messageType == 6 && view.message.isEmpty()
                                ? "(trade request)" : view.message));
                    }
                } else if (opcode == 191 && !loggingOut) {
                    if (pop.stopping()) {
                        send(Wire.LOGOUT, new byte[0]);
                        loggingOut = true;
                    } else {
                        tick();
                    }
                    out.flush();
                } else if (opcode == 4) {
                    return;
                }
            } else {
                in.skipNBytes(payload);
            }
        }
    }

    private static boolean parsed(int opcode) {
        return switch (opcode) {
            case 4, 25, 191, 79, 99, 53, 90, 123, 156, 159, 245, 252, 42, 203, 101, 137, 92, 97, 20, 128, 83, 117, 84, 131 -> true;
            default -> false;
        };
    }

    private void tick() throws IOException {
        if (!view.placed) {
            return;
        }
        long now = System.nanoTime();
        pop.inView[view.inView].increment();
        if (pop.still()) {
            beat(now);
            return;
        }
        act.tick();
        if (now >= nextChat) {
            send(Wire.CHAT, fastrsc.server.protocol.ChatCipher.encode(Act.LINES[random.nextInt(Act.LINES.length)]));
            pop.did("chat");
            nextChat = now + ms(random.nextInt(30_000, 120_000));
        }
        if (now >= nextStyle) {
            send(Wire.COMBAT_STYLE, new byte[] {(byte) random.nextInt(4)});
            nextStyle = now + ms(random.nextInt(120_000, 600_000));
        }
        beat(now);
    }

    private void beat(long now) throws IOException {
        if (now >= nextBeat) {
            send(Wire.HEARTBEAT, new byte[0]);
            nextBeat = now + ms(5000);
        }
    }

    /** The account's level in a skill, as seeded. */
    int level(String skill) {
        int i = pop.rules.skills().index(skill);
        return i < 0 ? 1 : levels[i];
    }

    Act act() {
        return act;
    }

    /** Another activity from the next tick on. */
    void replace(Act next) {
        act = next;
    }

    void send(int opcode, byte[] payload) throws IOException {
        if (traced && opcode != Wire.HEARTBEAT) {
            System.out.println(name + " t" + view.tick + " @" + view.x + "," + view.y + " send " + opcode + " "
                    + java.util.HexFormat.of().formatHex(payload) + " [" + act.label() + ", npcs " + view.npcCount + "]");
        }
        out.write(Wire.frame(opcode, payload));
        pop.sent.increment();
    }

    private static long ms(long ms) {
        return ms * 1_000_000;
    }
}
