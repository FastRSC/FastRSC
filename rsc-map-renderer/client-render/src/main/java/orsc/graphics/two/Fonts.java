package orsc.graphics.two;

public class Fonts {

    static byte[][] fontData = new byte[50][];
    static int[] inputFilterCharFontAddr;
    public static String inputFilterChars;
    static boolean[] fontAntiAliased =
            new boolean[] {false, false, false, false, false, false, false, false, false, false, false, false};
    private static int tmpFontDataHead = 0;

    static {
        Fonts.inputFilterChars =
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!\"\u00a3$%^&*()-_=+[{]};:'@#~,<.>/?\\|"
                        + " ";
        Fonts.inputFilterCharFontAddr = new int[256];
        for (int code = 0; code < 256; ++code) {
            int index = Fonts.inputFilterChars.indexOf(code);
            if (index == -1) {
                index = 74;
            }

            Fonts.inputFilterCharFontAddr[code] = index * 9;
        }
    }

    public static int addFont(byte bytes[]) {
        fontData[tmpFontDataHead] = bytes;
        return tmpFontDataHead++;
    }

    /** The client's fonts, by its library archive's names (mudclient.java:889-896). */
    private static final String[] FONTS = {
        "h11p.jf", "h12b.jf", "h12p.jf", "h13b.jf", "h14b.jf", "h16b.jf", "h20b.jf", "h24b.jf"
    };

    /** Reads the client's fonts from its library archive {@code library}, once for every surface: they are the same in every cache. */
    public static synchronized void load(byte[] library) {
        if (tmpFontDataHead > 0) {
            return;
        }
        for (String f : FONTS) {
            addFont(com.openrsc.data.DataOperations.loadData(f, 0, library));
        }
    }

    /** Whether the fonts are read. */
    public static synchronized boolean loaded() {
        return tmpFontDataHead > 0;
    }
}
