package openrsc.bot.core.world;

import static org.junit.jupiter.api.Assertions.assertEquals;

import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.Random;
import org.junit.jupiter.api.Test;

/** A line read in one go is the line the byte-by-byte read made, and leaves the buffer where it did. */
class ReadToNewlineTest {

    private static String byteByByte(ByteBuf body) {
        StringBuilder sb = new StringBuilder(16);
        while (body.isReadable()) {
            int b = body.readUnsignedByte();
            if (b == 10) {
                break;
            }
            sb.append((char) b);
        }
        return sb.toString();
    }

    @Test
    void randomBytesReadAsTheyDid() {
        Random rnd = new Random(1);
        for (int round = 0; round < 5_000; round++) {
            byte[] bytes = new byte[rnd.nextInt(60)];
            for (int i = 0; i < bytes.length; i++) {
                bytes[i] = (byte) (rnd.nextInt(8) == 0 ? 10 : rnd.nextInt(256));
            }
            int start = bytes.length == 0 ? 0 : rnd.nextInt(bytes.length + 1);
            ByteBuf a = Unpooled.wrappedBuffer(bytes).readerIndex(start);
            ByteBuf b = Unpooled.wrappedBuffer(bytes).readerIndex(start);
            while (a.isReadable() || b.isReadable()) {
                assertEquals(byteByByte(a), PacketDispatcher.readToNewline(b), "round " + round);
                assertEquals(a.readerIndex(), b.readerIndex(), "round " + round);
            }
            assertEquals("", PacketDispatcher.readToNewline(b));
        }
    }
}
