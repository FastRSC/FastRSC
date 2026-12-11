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

    /** Each family's ops: what its client may ever send. */
    private static final java.util.Map<ClientProfile.Family, java.util.Set<Inbound.Op>> OPS = new java.util.EnumMap<>(ClientProfile.Family.class);

    static {
        for (ClientProfile.Family f : ClientProfile.Family.values()) {
            java.util.Set<Inbound.Op> ops = switch (f) {
                case CUSTOM -> fastrsc.server.protocol.custom.Parser.ops();
                case R235 -> fastrsc.server.protocol.rev235.Parser.ops();
                default -> {
                    java.util.Set<Inbound.Op> s = java.util.EnumSet.noneOf(Inbound.Op.class);
                    for (int opcode = 0; opcode < 256; opcode++) {
                        Inbound.Op o = switch (f) {
                            case R196, R198, R199, R201, R202, R203 -> Revision.of(f).op(opcode);
                            case R115, R140, R177 -> fastrsc.server.protocol.rev177.Revision.of(f).op(opcode);
                            default -> fastrsc.server.protocol.rev69.Revision.op(opcode);
                        };
                        if (o != null) {
                            s.add(o);
                        }
                    }
                    yield s;
                }
            };
            OPS.put(f, java.util.Collections.unmodifiableSet(ops));
        }
    }

    /**
     * Whether a client of {@code family} ever sends {@code op}: a map control's command is handled only then
     * (docs/2026-11-24-world-map.md §7.8). A deliberate deviation (design §2, D-map-control).
     */
    public static boolean sends(ClientProfile.Family family, Inbound.Op op) {
        return OPS.get(family).contains(op);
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
     * How a family's stream of frames reads, as a map link's owner seed tells the page (docs/2026-11-24-world-map.md
     * §7.5): its framing ({@link #FRAMES_CUSTOM}, {@link #FRAMES_AUTHENTIC}, {@link #FRAMES_U16}: the bytes before any
     * ISAAC encoding, so 93 and up alike); its view encoding ({@link #VIEW_CUSTOM}, {@link #VIEW_AUTHENTIC} of 69 to 204
     * under these opcodes and widths, {@link #VIEW_235}, {@link #VIEW_RETRO} of 38); the view packets' opcodes in the
     * order of {@link #opcodes}, 255 for none; the viewer's own x width (y two more), an added NPC's index and id widths;
     * and the code player and NPC chat lines are in ({@link #CHAT_LINE} to {@link #CHAT_CIPHER}).
     * A deliberate deviation (design §2, D-map-link).
     *
     * @param opcodes player coordinates, NPC coordinates, player updates, NPC updates, scenery, boundaries, ground items,
     *     location clears, retro player clears, retro NPC clears, retro appearances, teleport bubbles
     * @param maxScenery the highest scenery id the family's generator writes, -1 for any; and so {@code maxBoundary},
     *     {@code maxItem}
     */
    public record StreamLayout(int framing, int view, int[] opcodes, int ownXBits, int npcIndexBits, int npcIdBits,
            int playerChat, int npcChat, int maxScenery, int maxBoundary, int maxItem) {}

    public static final int FRAMES_CUSTOM = 0;
    public static final int FRAMES_AUTHENTIC = 1;
    public static final int FRAMES_U16 = 2;
    public static final int VIEW_CUSTOM = 0;
    public static final int VIEW_AUTHENTIC = 1;
    public static final int VIEW_235 = 2;
    public static final int VIEW_RETRO = 3;
    /** The custom client's text ended by a newline. */
    public static final int CHAT_LINE = 0;
    /** A byte of the length, then the text. */
    public static final int CHAT_TEXT = 1;
    /** A byte of the length, then the nibble code ({@link ChatCompression}). */
    public static final int CHAT_NIBBLES = 2;
    /** A byte of the length, then 115's word code. */
    public static final int CHAT_WORDS = 3;
    /** {@link ChatCipher}'s smart count, then the cipher. */
    public static final int CHAT_CIPHER = 4;

    public static StreamLayout streamLayout(ClientProfile.Family family) {
        int bubble = bubbleOpcode(family);
        int[] modern = {191, 79, 234, 104, 48, 91, 99, 211, 255, 255, 255, bubble};
        return switch (family) {
            case CUSTOM -> new StreamLayout(FRAMES_CUSTOM, VIEW_CUSTOM, modern, 11, 12, 10, CHAT_LINE, CHAT_LINE, -1, -1, -1);
            case R235 -> new StreamLayout(FRAMES_AUTHENTIC, VIEW_235, modern, 11, 12, 10, CHAT_CIPHER, CHAT_CIPHER, -1, -1, -1);
            case R38 -> {
                fastrsc.server.protocol.rev203.ViewGenerator.Layout l = fastrsc.server.protocol.rev38.Revision.layout();
                yield new StreamLayout(FRAMES_U16, VIEW_RETRO, opcodes(l, fastrsc.server.protocol.rev38.Revision.REMOVE_WORLD_PLAYER,
                        fastrsc.server.protocol.rev38.Revision.REMOVE_WORLD_NPC, fastrsc.server.protocol.rev38.Revision.UPDATE_PLAYERS_RETRO,
                        bubble), l.ownXBits(), l.npcIndexBits(), 8, CHAT_TEXT, CHAT_TEXT, l.maxScenery(), l.maxBoundary(), l.maxItem());
            }
            case R69 -> authentic(FRAMES_U16, fastrsc.server.protocol.rev69.Revision.layout(), CHAT_TEXT, bubble);
            case R115 -> authentic(FRAMES_AUTHENTIC, fastrsc.server.protocol.rev177.Revision.R115.layout(), CHAT_WORDS, bubble);
            case R140, R177 -> authentic(FRAMES_AUTHENTIC, fastrsc.server.protocol.rev177.Revision.of(family).layout(), CHAT_NIBBLES,
                    bubble);
            case R196, R198, R199, R201, R202, R203 -> authentic(FRAMES_AUTHENTIC,
                    fastrsc.server.protocol.rev203.ViewGenerator.Layout.of(Revision.of(family)), CHAT_NIBBLES, bubble);
        };
    }

    /** The opcode a teleport bubble ({@link Outbound.TeleBubble}) goes out to the family as; 255 for none sent. */
    private static int bubbleOpcode(ClientProfile.Family family) {
        Outbound bubble = new Outbound.TeleBubble(false, 0, 0);
        int op = family == ClientProfile.Family.R69 ? fastrsc.server.protocol.rev69.Revision.wireOf(bubble.opcode())
                : generator(family, null).opcode(bubble);
        return op < 0 ? 255 : op;
    }

    private static StreamLayout authentic(int framing, fastrsc.server.protocol.rev203.ViewGenerator.Layout l, int chat, int bubble) {
        return new StreamLayout(framing, VIEW_AUTHENTIC, opcodes(l, 255, 255, 255, bubble), l.ownXBits(), l.npcIndexBits(),
                l.npcIdBits(), chat, l.npcChatAsText() ? CHAT_TEXT : chat, l.maxScenery(), l.maxBoundary(), l.maxItem());
    }

    private static int[] opcodes(fastrsc.server.protocol.rev203.ViewGenerator.Layout l, int removePlayers, int removeNpcs,
            int retroAppearances, int bubble) {
        return new int[] {l.playerCoords(), l.npcCoords(), l.updatePlayers(), l.updateNpc(), l.scenery(), l.boundaries(),
            l.groundItems(), l.clearLocations(), removePlayers, removeNpcs, retroAppearances, bubble};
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
