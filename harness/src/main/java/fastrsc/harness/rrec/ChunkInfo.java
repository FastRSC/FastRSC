package fastrsc.harness.rrec;

/** Where a chunk lies in its file. {@code offset} is that of its codec byte. */
public record ChunkInfo(int index, long offset, int codec, int storedBytes, int rawBytes, int crc32) {

    public long end() {
        return offset + Layout.CHUNK_HEADER_BYTES + storedBytes;
    }
}
