package fastrsc.content.api.util.rsc;

/** Upstream's {@code AppearanceRetroConverter} (com/openrsc/server/util/rsc/AppearanceRetroConverter.java). */
public class AppearanceRetroConverter {

    /** AppearanceRetroConverter.java:156-158: the 38 appearance of a modern id, the engine's map, 0 for none. */
    public static Integer convert(int modernId) {
        return fastrsc.server.protocol.rev38.ViewGenerator.retroAppearance(modernId);
    }
}
