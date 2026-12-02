package fastrsc.world.quests;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The quest list packet a fresh character gets at world entry, built from {@link QuestList}, against
 * the frames the reference sent in the corpus.
 */
class QuestPacketTest {

    @TempDir
    Path dir;

    /** Uranium's and Coleslaw's quest lists differ in {@code want_custom_quests} alone. */
    private ServerConfig config(boolean customQuests) {
        return ConfigParser.parse(new ConfSettings(Map.of("want_custom_quests", String.valueOf(customQuests))), dir, "test.conf");
    }

    /**
     * {@code ActionSender.sendQuestInfo} with every stage 0, a player's stage when it has none
     * ({@code ActionSender.java:1158-1178}, {@code Player.java:1419-1424}), written by
     * {@code PayloadCustomGenerator} ({@code :335-345}) and framed for the custom client: the frame's
     * length, its opcode, the payload ({@code RSCProtocolEncoderMain.java:37-45}).
     */
    private static byte[] frame(QuestList list) throws IOException {
        ByteArrayOutputStream payload = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(payload);
        out.writeByte(0);
        out.writeByte(list.quests().size());
        for (Quest q : list.quests()) {
            out.writeInt(q.id());
            out.writeInt(0);
            // PacketBuilder.writeString: String.getBytes() in the default charset, then a line feed
            // (PacketBuilder.java:166-170). Every name is ASCII.
            out.write(q.name().getBytes(StandardCharsets.UTF_8));
            out.writeByte(10);
        }
        ByteArrayOutputStream frame = new ByteArrayOutputStream();
        DataOutputStream f = new DataOutputStream(frame);
        f.writeShort(payload.size() + 3);
        f.writeByte(5);
        payload.writeTo(f);
        return frame.toByteArray();
    }

    private static byte[] recorded(String resource) throws IOException {
        try (InputStream in = QuestPacketTest.class.getResourceAsStream(resource)) {
            StringBuilder hex = new StringBuilder();
            for (String line : new String(in.readAllBytes(), StandardCharsets.US_ASCII).split("\n")) {
                if (!line.startsWith("#")) {
                    hex.append(line.replace(" ", ""));
                }
            }
            return HexFormat.of().parseHex(hex);
        }
    }

    @Test
    void uraniumMatchesTheRecordedFrame() throws IOException {
        assertArrayEquals(recorded("send-quests-uranium.hex"), frame(QuestList.registered(config(false))));
    }

    @Test
    void coleslawMatchesTheRecordedFrame() throws IOException {
        assertArrayEquals(recorded("send-quests-coleslaw.hex"), frame(QuestList.registered(config(true))));
    }
}
