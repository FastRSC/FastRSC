package fastrsc.server.protocol;

import fastrsc.server.net.Frame;

/**
 * One family's parser: a frame into its record, as upstream's {@code PayloadParser.parse} reads it. Runs on the game
 * thread as the player's packets are processed (Player.java:2486-2514), since state at that moment decides three
 * opcodes.
 */
public interface Decoder {

    /**
     * The record, or null where upstream's parse returns null (nothing processed, a menu left open: Player.java:2515).
     *
     * @throws MalformedPacket where upstream's parse throws
     */
    Inbound decode(Frame f, ParseContext c);
}
