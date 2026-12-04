package fastrsc.server.protocol;

import fastrsc.server.protocol.rev203.Revision;

/** Each family's decoder, generator, view generator and opcode check: the protocol layer's one test of the family. */
public final class Codecs {

    private Codecs() {}

    /**
     * {@code isPossiblyValid}, which the decoder asks of an ISAAC family's frame with a one-byte length and decodes it
     * again on false (RSCProtocolDecoder.java:180-214). {@code length} counts the opcode.
     */
    public interface OpcodeCheck extends fastrsc.server.net.FrameReader.OpcodeCheck {
        @Override
        boolean possiblyValid(int opcode, int length);
    }

    /**
     * A family's framing once its player joins, as {@code authenticClient} selects it (RSCProtocolDecoder.java:147-340,
     * RSCProtocolEncoderMain.java:37-151): the custom client's u16 frames; from 183 the authentic frames with ISAAC
     * opcodes; from 93 to 182 the same frames with clear opcodes; from 14 to 92 a u16 length that counts the opcode and
     * the payload both ways.
     */
    public enum Framing { CUSTOM, ISAAC, CLEAR, U16 }

    public static Framing framing(ClientProfile.Family family) {
        return switch (family) {
            case CUSTOM -> Framing.CUSTOM;
            case R38, R69 -> Framing.U16;
            case R115, R140, R177 -> Framing.CLEAR;
            default -> Framing.ISAAC;
        };
    }

    /**
     * A family's framing on a bot channel (docs/bot-transport.md §12.2), which has no ISAAC: its own, but an ISAAC family's
     * frames with their opcodes in the clear, as 93 to 182 frame them. A deliberate deviation (design §2, D-bot-transport).
     */
    public static Framing channelFraming(ClientProfile.Family family) {
        Framing f = framing(family);
        return f == Framing.ISAAC ? Framing.CLEAR : f;
    }

    public static Decoder decoder(ClientProfile.Family family) {
        return switch (family) {
            case CUSTOM -> fastrsc.server.protocol.custom.Parser.INSTANCE;
            case R235 -> fastrsc.server.protocol.rev235.Parser.INSTANCE;
            case R196, R198, R199, R201, R202, R203 -> fastrsc.server.protocol.rev203.Parser.of(Revision.of(family));
            case R115, R140, R177 -> fastrsc.server.protocol.rev177.Parser.of(fastrsc.server.protocol.rev177.Revision.of(family));
            case R38, R69 -> fastrsc.server.protocol.rev69.Parser.INSTANCE;
        };
    }

    /**
     * The family's generator. Only 69's reads {@code world}, whose item definitions make its inventory
     * (Payload69Generator.java:239-251): for 69 it may not be null, for any other family it may.
     */
    public static Generator generator(ClientProfile.Family family, fastrsc.server.model.GameWorld world) {
        return switch (family) {
            case CUSTOM -> fastrsc.server.protocol.custom.Generator.INSTANCE;
            case R235 -> fastrsc.server.protocol.rev235.Generator.INSTANCE;
            case R196, R198, R199, R201, R202, R203 -> fastrsc.server.protocol.rev203.Generator.of(Revision.of(family));
            case R115, R140, R177 -> fastrsc.server.protocol.rev177.Generator.of(fastrsc.server.protocol.rev177.Revision.of(family));
            case R69 -> fastrsc.server.protocol.rev69.Generator.of(java.util.Objects.requireNonNull(world,
                    "a 69 generator reads the world's item definitions"));
            case R38 -> fastrsc.server.protocol.rev38.Generator.INSTANCE;
        };
    }

    public static ViewGenerator viewGenerator(ClientProfile.Family family, fastrsc.server.model.GameWorld world) {
        return switch (family) {
            case CUSTOM -> new fastrsc.server.protocol.custom.ViewGenerator(world);
            case R235 -> new fastrsc.server.protocol.rev235.ViewGenerator(world);
            case R196, R198, R199, R201, R202, R203 -> new fastrsc.server.protocol.rev203.ViewGenerator(world, Revision.of(family));
            case R115, R140, R177 -> new fastrsc.server.protocol.rev203.ViewGenerator(world,
                    fastrsc.server.protocol.rev177.Revision.of(family).layout());
            case R69 -> new fastrsc.server.protocol.rev203.ViewGenerator(world, fastrsc.server.protocol.rev69.Revision.layout());
            case R38 -> new fastrsc.server.protocol.rev38.ViewGenerator(world);
        };
    }

    /**
     * The check of an ISAAC family's decoder (RSCProtocolDecoder.java:189-204): 235's or the 175 table above 204, then each
     * of 196 to 203 its own; null for a family it does not frame with ISAAC.
     */
    public static OpcodeCheck opcodeCheck(ClientProfile.Family family) {
        return switch (family) {
            case R235 -> fastrsc.server.protocol.rev235.Validity::possiblyValid;
            case R196, R198, R199, R201, R202, R203 -> {
                Revision r = Revision.of(family);
                yield (opcode, length) -> fastrsc.server.protocol.rev203.Parser.possiblyValid(r, opcode, length);
            }
            default -> null;
        };
    }
}
