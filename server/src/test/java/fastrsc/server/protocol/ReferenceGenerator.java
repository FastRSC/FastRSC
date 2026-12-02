package fastrsc.server.protocol;

import java.io.ByteArrayOutputStream;
import java.lang.reflect.Array;
import java.util.HexFormat;

/**
 * The reference's generator for one authentic version ({@code Payload<version>Generator}) and its encoder: what a case of
 * {@link GeneratorCases} comes to on the wire, the struct generated for a player of that version and put through
 * {@code RSCProtocolEncoder} on a Netty channel holding the cipher of {@code keys}.
 */
public final class ReferenceGenerator {

    private final Reference ref;
    private final int version;
    private final int[] keys;
    private final Object generator;
    private final Object player;
    /**
     * fastrsc's generator for the version, one that frames without ISAAC, where {@link Codecs#generator}'s is not the one to
     * test: 69's, which reads item definitions.
     */
    private Generator mineGenerator;

    public ReferenceGenerator(Reference ref, int version, int[] keys) {
        this.ref = ref;
        this.version = version;
        this.keys = keys.clone();
        this.generator = ref.make("com.openrsc.server.net.rsc.generators.impl.Payload" + version + "Generator");
        this.player = ref.player(true, false, false, false);
        Reference.set(player, "clientVersion", version);
    }

    public Object generator() {
        return generator;
    }

    /** Has {@link #mine} send through {@code g}, for a version that frames without ISAAC. */
    public ReferenceGenerator mineThrough(Generator g) {
        if (Codecs.framing(ClientProfile.Family.of(version)) == Codecs.Framing.ISAAC) {
            throw new IllegalArgumentException(version + " frames with ISAAC");
        }
        this.mineGenerator = g;
        return this;
    }

    public Object player() {
        return player;
    }

    /** The bytes the reference sends for the case on a fresh channel. */
    public byte[] theirs(GeneratorCases.Case c) {
        Object channel = channel();
        if (c.parts() == null) {
            return encode(channel, generate(c));
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (GeneratorCases.Case part : c.parts()) {
            out.writeBytes(encode(channel, generate(part)));
        }
        return out.toByteArray();
    }

    /** The bytes fastrsc's outbox sends for the case, the family's framing under the same keys; null where it throws. */
    public byte[] mine(GeneratorCases.Case c) {
        try {
            Outbox o = mineGenerator != null ? plainOutbox(version, mineGenerator) : outbox(version, keys);
            o.send(c.mine());
            return o.take();
        } catch (RuntimeException e) {
            return null;
        }
    }

    /** An outbox in the framing of a client of {@code version}, an ISAAC family's under {@code keys}. */
    public static Outbox outbox(int version, int[] keys) {
        Outbox o = new Outbox();
        ClientProfile.Family family = ClientProfile.Family.of(version);
        Codecs.Framing framing = Codecs.framing(family);
        if (framing == Codecs.Framing.ISAAC) {
            o.authentic(new Isaac(keys), family);
        } else if (framing != Codecs.Framing.CUSTOM) {
            o.plain(framing, Codecs.generator(family, null));
        }
        return o;
    }

    /** An outbox in the framing of a client of {@code version}, which frames without ISAAC, its frames written by {@code g}. */
    public static Outbox plainOutbox(int version, Generator g) {
        Outbox o = new Outbox();
        o.plain(Codecs.framing(ClientProfile.Family.of(version)), g);
        return o;
    }

    /** The reference's packet for a case of one packet, null when its generator makes none. */
    public Object generate(GeneratorCases.Case c) {
        if (c.opcode().equals(GeneratorCases.NOTHING)) {
            return null;
        }
        if (c.struct() == null) {
            return rawPacket(Integer.parseInt(c.opcode()), c.mine() instanceof Outbound.Built b ? b.payload() : new byte[0]);
        }
        Object s = ref.make(c.struct());
        c.fill().accept(s);
        Reference.call(s, "setOpcode", ref.enumValue("com.openrsc.server.net.rsc.enums.OpcodeOut", c.opcode()));
        return Reference.call(generator, "generate", s, player);
    }

    /** A packet of these bytes, as the reference sends its tick end (reference Player.java:2611). */
    private Object rawPacket(int opcode, byte[] payload) {
        Object b = ref.make("com.openrsc.server.net.PacketBuilder", opcode);
        Reference.call(b, "writeBytes", (Object) payload);
        return Reference.call(b, "toPacket");
    }

    /** An embedded channel of the reference's encoder, its attachment a client of the version with a fresh cipher pair. */
    public Object channel() {
        Object handlers = Array.newInstance(ref.type("io.netty.channel.ChannelHandler"), 1);
        Array.set(handlers, 0, ref.make("com.openrsc.server.net.RSCProtocolEncoder"));
        Object channel = ref.make("io.netty.channel.embedded.EmbeddedChannel", handlers);
        Object att = ref.make("com.openrsc.server.net.ConnectionAttachment");
        Reference.call(Reference.get(att, "authenticClient"), "set", (short) version);
        Object in = ref.make("com.openrsc.server.login.ISAACCipher");
        Reference.call(in, "setKeys", (Object) keys.clone());
        Object out = ref.make("com.openrsc.server.login.ISAACCipher");
        Reference.call(out, "setKeys", (Object) keys.clone());
        Reference.call(Reference.get(att, "ISAAC"), "set", ref.make("com.openrsc.server.net.rsc.ISAACContainer", in, out));
        Object key = Reference.get(ref.bare("com.openrsc.server.net.RSCProtocolEncoderMain"), "attachment");
        Reference.call(Reference.call(channel, "attr", key), "set", att);
        return channel;
    }

    public static byte[] encode(Object channel, Object packet) {
        if (packet == null) {
            return new byte[0];
        }
        Reference.call(channel, "writeOutbound", (Object) new Object[] {packet});
        Object buf = Reference.call(channel, "readOutbound");
        return buf == null ? new byte[0] : Reference.readable(buf);
    }

    public static String hex(byte[] b) {
        if (b == null) {
            return "a throw";
        }
        if (b.length == 0) {
            return "nothing";
        }
        return b.length > 48 ? HexFormat.of().formatHex(b, 0, 48) + "... (" + b.length + " B)" : HexFormat.of().formatHex(b);
    }
}
