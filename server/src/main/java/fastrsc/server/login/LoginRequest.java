package fastrsc.server.login;

import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

/**
 * A custom client's login packet (LoginPacketHandler.java:476-570, the inauthentic branch): the
 * reconnect flag, the client version, the username, and the password, plain or in an RSA block, then
 * after the details block and the uid the client's limitations.
 *
 * @param arrival the order the pass handed it over in, behind the username in the batch's sort
 * @param limits the client's limitations as the packet gives them (LoginPacketHandler.java:509-535), null
 *     when it ends before them, as a client version past every known one leaves them
 * @param rev235 a 235 client's login block (LoginPacketHandler.java:145-233): its ISAAC keys and nonces; null for any
 *     other client
 * @param isaacKeys an ISAAC family's keys, from its login block; null for any other client
 * @param sessionId the session id a client of 93 to 177 logged in with (LoginPacketHandler.java:389); 0 for any other
 * @param uid a custom client's uid, which upstream reads and drops (LoginPacketHandler.java:506), for the login history
 *     alone; null for an authentic client
 */
public record LoginRequest(Session session, boolean reconnecting, int clientVersion, String username, String password, long arrival,
        ClientLimits limits, fastrsc.server.protocol.rev235.LoginBlock rev235, int[] isaacKeys, int sessionId, Long uid)
        implements ExecutorRequest {

    /**
     * A 235 client's login (LoginPacketHandler.java:196): authentic, reconnecting when the opcode was RELOGIN, the
     * username sanitized later as every login's is.
     */
    public static LoginRequest of235(Session session, boolean relogin, fastrsc.server.protocol.rev235.LoginBlock block,
            long arrival) {
        return new LoginRequest(session, relogin, block.version(), block.username(), block.password(), arrival, null, block,
                block.keys(), 0, null);
    }

    /**
     * A login of 178 to 204 (LoginPacketHandler.java:275): authentic, reconnecting when the opcode was RELOGIN, no
     * nonces.
     */
    public static LoginRequest ofLegacy(Session session, boolean relogin, fastrsc.server.protocol.rev203.LoginBlock block,
            long arrival) {
        return new LoginRequest(session, relogin, block.version(), block.username(), block.password(), arrival, null, null,
                block.keys(), 0, null);
    }

    /**
     * A login of 93 to 177 (LoginPacketHandler.java:365): authentic, reconnecting when the opcode was RELOGIN, no keys, the
     * session id the blocks were held to.
     */
    public static LoginRequest of177(Session session, boolean relogin, fastrsc.server.protocol.rev177.LoginBlock block, long arrival) {
        return new LoginRequest(session, relogin, block.version(), block.username(), block.password(), arrival, null, null, null,
                block.sessionId(), null);
    }

    /** A login of 14 to 92 (LoginPacketHandler.java:433): authentic, reconnecting when the opcode was RELOGIN, no keys. */
    public static LoginRequest ofRetro(Session session, boolean relogin, int version, String username, String password, long arrival) {
        return new LoginRequest(session, relogin, version, username, password, arrival, null, null, null, 0, null);
    }

    /**
     * {@code ClientLimitations}' fields the login packet sets (LoginPacketHandler.java:510-534), in its
     * order; the Android flag only when bytes are left after them.
     */
    public record ClientLimits(int maxAnimationId, int maxItemId, int maxNpcId, int maxSceneryId, int maxPrayerId, int maxSpellId,
            int maxSkillId, int maxRoofId, int maxTextureId, int maxTileId, int maxBoundaryId, int maxTeleBubbleId,
            int maxProjectileSprite, int maxSkinColor, int maxHairColor, int maxClothingColor, int maxQuestId, int numberOfSounds,
            int supportsModSprites, int maxDialogueOptions, int maxBankItems, String mapHash, boolean androidClient) {}

    /** The client's profile: its version's family, with a custom client's limits; null for a version of no family. */
    public fastrsc.server.protocol.ClientProfile profile() {
        return profileAs(clientVersion);
    }

    /** {@link #profile} as though the client were of {@code version}. */
    public fastrsc.server.protocol.ClientProfile profileAs(int version) {
        fastrsc.server.protocol.ClientProfile.LoginLimits l = limits == null ? fastrsc.server.protocol.ClientProfile.LoginLimits.NONE
                : new fastrsc.server.protocol.ClientProfile.LoginLimits(limits.maxItemId(), limits.maxNpcId(), limits.maxSceneryId(),
                        limits.maxBoundaryId(), limits.maxAnimationId(), limits.maxSkinColor(), limits.androidClient());
        return fastrsc.server.protocol.ClientProfile.of(version, l, session.connection.webSocket());
    }

    @Override
    public String orderKey() {
        return Logins.sanitize(username);
    }

    /**
     * Null where upstream's handler throws: a read past the packet's end, the uid's and the limitations' included (the
     * ByteBuf's IndexOutOfBoundsException, Packet.java:107-150), or an empty RSA block. The caller then closes the
     * connection unanswered, as the channel's exception handler does (RSCConnectionHandler.java:154-173).
     */
    public static LoginRequest parse(Session session, byte[] payload, RsaKeys keys, long arrival) {
        try {
            DataInputStream in = new DataInputStream(new ByteArrayInputStream(payload));
            boolean reconnecting = in.readByte() == 1;
            int clientVersion = in.readInt();
            String username = line(in).trim();
            String password = "";
            if (clientVersion < 10010 || clientVersion == 10069) {
                password = line(in).trim();
            } else {
                byte encryption = in.readByte();
                if (encryption == 0) {
                    password = line(in).trim();
                } else if (encryption == 1) {
                    byte[] block = new byte[in.readUnsignedShort()];
                    in.readFully(block);
                    byte[] login = keys.decrypt(block);
                    // The password block is always 20 characters, space padded; a shorter one is caught and logged, the
                    // password left empty (LoginPacketHandler.java:486-494).
                    if (login.length >= 20) {
                        password = new String(login, 0, 20, StandardCharsets.UTF_8).trim();
                    }
                    // The details block, which upstream decrypts only to log it (LoginPacketHandler.java:494-501): an empty
                    // one is a zero-length BigInteger, which throws (Crypto.java:88-91); any other decrypts.
                    int details = in.readUnsignedShort();
                    if (details == 0) {
                        return null;
                    }
                    in.skipNBytes(details);
                }
            }
            long uid = in.readLong();
            ClientLimits limits = null;
            if (in.available() > 0) {
                limits = new ClientLimits(in.readShort(), in.readInt(), in.readInt(), in.readInt(), in.readShort(), in.readShort(),
                        in.readUnsignedByte(), in.readShort(), in.readShort(), in.readShort(), in.readInt(), in.readUnsignedByte(),
                        in.readShort(), in.readInt(), in.readInt(), in.readInt(), in.readShort(), in.readInt(),
                        in.readUnsignedByte(), in.readUnsignedByte(), in.readInt(), line(in), false);
                if (in.available() > 0) {
                    limits = new ClientLimits(limits.maxAnimationId(), limits.maxItemId(), limits.maxNpcId(), limits.maxSceneryId(),
                            limits.maxPrayerId(), limits.maxSpellId(), limits.maxSkillId(), limits.maxRoofId(), limits.maxTextureId(),
                            limits.maxTileId(), limits.maxBoundaryId(), limits.maxTeleBubbleId(), limits.maxProjectileSprite(),
                            limits.maxSkinColor(), limits.maxHairColor(), limits.maxClothingColor(), limits.maxQuestId(),
                            limits.numberOfSounds(), limits.supportsModSprites(), limits.maxDialogueOptions(), limits.maxBankItems(),
                            limits.mapHash(), in.readUnsignedByte() != 0);
                }
            }
            return new LoginRequest(session, reconnecting, clientVersion, username, password, arrival, limits, null, null, 0, uid);
        } catch (IOException | RuntimeException e) {
            return null;
        }
    }

    /** {@code LoginPacketHandler.getString}: bytes up to a newline, each byte a char, sign included. */
    static String line(DataInputStream in) {
        StringBuilder b = new StringBuilder();
        try {
            while (in.available() > 0) {
                byte c = in.readByte();
                if (c == 10) {
                    break;
                }
                b.append((char) c);
            }
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
        return b.toString();
    }
}
