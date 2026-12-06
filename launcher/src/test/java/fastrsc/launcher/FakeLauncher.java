package fastrsc.launcher;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.ChannelFrames;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.LinkedBlockingQueue;
import openrsc.botlink.BotLink;
import openrsc.botlink.Channel;
import openrsc.botlink.LinkPool;

/**
 * A launcher's backend for a test: one realm ({@code kimchi}) of worlds 1 (busy), 2 and 3 (full), the user's characters
 * Wren and Robin, a token, the characters' files in a folder, and a world JVM's link that records what it is sent.
 * bot-link's own tests hold the link itself to the wire.
 */
final class FakeLauncher implements GameSession.Backend, HttpApi.Backend {

    static final String TOKEN = "abcdefghij0123456789";
    static final String REALM = "kimchi";

    final MachineToken token;
    final Characters characters;
    final RsaKeys rsa = Tunnel.launcherKeys();
    final FakeLink link = new FakeLink();
    final List<String> log = new CopyOnWriteArrayList<>();
    /** How many times a client's {@code ::world} told the launcher it wrote a world. */
    final java.util.concurrent.atomic.AtomicInteger worldsSet = new java.util.concurrent.atomic.AtomicInteger();
    volatile Directory directory;

    FakeLauncher(Path dir) throws IOException {
        Path file = dir.resolve(".token");
        java.nio.file.Files.writeString(file, TOKEN + "\n");
        token = MachineToken.load(file);
        characters = new Characters(dir);
        List<SiteApi.World> worlds = List.of(new SiteApi.World(1, "Kimchi", "Kimchi 1", true, 120, false),
                new SiteApi.World(2, "Kimchi", "Kimchi 2", true, 30, false), new SiteApi.World(3, "Kimchi", "Kimchi 3", true, 2000, true));
        List<SiteApi.WorldLink> addresses = List.of(new SiteApi.WorldLink(1, "Kimchi", "tcp://127.0.0.1:1"),
                new SiteApi.WorldLink(2, "Kimchi", "tcp://127.0.0.1:1"),
                new SiteApi.WorldLink(3, "Kimchi", "tcp://127.0.0.1:1"));
        SiteApi.Me me = new SiteApi.Me("user", "box", List.of(new SiteApi.Character("Wren", "Kimchi", 3, 32, null),
                new SiteApi.Character("Robin", "Kimchi", 3, 32, 2)), addresses);
        directory = new Directory(List.of(new SiteApi.Realm("kimchi", "Kimchi", false)), worlds, me);
        characters.ensure(REALM, directory.characterNames(REALM));
    }

    @Override
    public boolean tokenMatches(String offered) {
        return token.matches(offered);
    }

    @Override
    public Directory directory() {
        return directory;
    }

    @Override
    public Characters characters() {
        return characters;
    }

    @Override
    public RsaKeys rsa() {
        return rsa;
    }

    @Override
    public byte[] configs(String realm) {
        return ChannelFrames.withKey(FakeLink.CONFIGS, rsa.exponent(), rsa.modulus());
    }

    @Override
    public GameSession.Carried open(String address, BotLink.OpenRequest r, Channel.Receiver receiver,
            LinkPool.Managed.Listener listener) throws IOException {
        return link.open(r, receiver, listener);
    }

    @Override
    public void log(String line) {
        log.add(line);
    }

    @Override
    public void worldSet() {
        worldsSet.incrementAndGet();
    }

    /** A world JVM's link: each OPEN answered with {@link #status} and {@link #code}, each channel's bytes kept. */
    static final class FakeLink {
        /** A configs frame as a world sends it: a u16 length counting itself, opcode 19, its settings, the key, two more. */
        static final byte[] CONFIGS;

        static {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            b.write(0);
            b.write(0);
            b.write(19);
            b.writeBytes("Kimchi\n".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            b.write(1);
            b.writeBytes("65537\n99999999999\n".getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            b.write(7);
            b.write(8);
            CONFIGS = b.toByteArray();
            CONFIGS[0] = (byte) (CONFIGS.length >> 8);
            CONFIGS[1] = (byte) CONFIGS.length;
        }

        record Open(int world, int version, String username, long uid, byte[] limits) {}

        volatile BotLink.Status status = BotLink.Status.OK;
        volatile int code = 0;
        final LinkedBlockingQueue<Open> opens = new LinkedBlockingQueue<>();
        final LinkedBlockingQueue<byte[]> sent = new LinkedBlockingQueue<>();
        /** The users of the channels closed. */
        final LinkedBlockingQueue<String> closed = new LinkedBlockingQueue<>();
        /** The last channel's receiver: what the server sends it. */
        volatile Channel.Receiver channel;
        /** The last channel's listener: what the link tells of it. */
        volatile LinkPool.Managed.Listener listener;

        GameSession.Carried open(BotLink.OpenRequest r, Channel.Receiver to, LinkPool.Managed.Listener told)
                throws BotLink.OpenRefused {
            opens.add(new Open(r.world(), r.version(), r.username(), r.uid(), r.limits()));
            if (status != BotLink.Status.OK) {
                throw new BotLink.OpenRefused(r.username(), status, code);
            }
            channel = to;
            listener = told;
            int answer = code;
            return new GameSession.Carried() {
                @Override
                public int code() {
                    return answer;
                }

                @Override
                public void send(byte[] b, int off, int n) {
                    sent.add(java.util.Arrays.copyOfRange(b, off, off + n));
                }

                @Override
                public void close() {
                    closed.add(r.username());
                }
            };
        }

        List<byte[]> drain() {
            List<byte[]> out = new ArrayList<>();
            sent.drainTo(out);
            return out;
        }
    }
}
