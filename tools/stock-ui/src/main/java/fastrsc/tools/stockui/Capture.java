package fastrsc.tools.stockui;

/**
 * The scene the bake has the client's own surface draw into {@code capture.png}, and web/frontend's
 * {@code stock/surface.test.ts} draws again with the page's port: each of the primitives the stock GUI uses, over an
 * opaque ground, in this order. The two must stay the same scene.
 */
final class Capture {

    static final int WIDTH = 512;
    static final int HEIGHT = 346;

    /** The primitives, as the client names them. */
    interface Client {
        void box(int x, int y, int w, int h, int colour) throws Exception;

        void boxAlpha(int x, int y, int w, int h, int colour, int alpha) throws Exception;

        void border(int x, int w, int y, int h, int colour) throws Exception;

        void gradient(int x, int y, int w, int h, int top, int bottom) throws Exception;

        void sprite(String location, int x, int y) throws Exception;

        void spriteAlpha(String location, int x, int y, int alpha) throws Exception;

        /** An item's sprite with its masks, scaled into {@code w} by {@code h}, as the inventory draws one. */
        void item(int id, int x, int y, int w, int h) throws Exception;

        void string(String s, int x, int y, int colour, int font) throws Exception;

        /** {@code setClip}, in its order. */
        void clip(int left, int right, int bottom, int top) throws Exception;

        /** {@code drawMinimapSprite}, in its order: the sprite turned and scaled round {@code x}, {@code y}. */
        void minimapSprite(String location, int y, int x, int scale, int rotation) throws Exception;

        /** {@code drawMinimapSprite} of a sprite without shifts, as the minimap's terrain is one. */
        void minimapPixels(int[] pixels, int w, int h, int y, int x, int scale, int rotation) throws Exception;

        void circle(int x, int y, int radius, int colour, int alpha) throws Exception;

        void pixel(int x, int y, int colour) throws Exception;
    }

    static final int[] ITEMS = {10, 1277, 373, 546, 33, 197, 0, 1, 81, 117, 1289, 207};

    /** The size of the minimap's terrain sprite ({@code World.java:891}). */
    static final int TERRAIN = 285;

    /** A sprite of {@link #TERRAIN} square without shifts, a column in seven of it 0, for the terrain's drawing. */
    static int[] pattern() {
        int[] p = new int[TERRAIN * TERRAIN];
        for (int y = 0; y < TERRAIN; y++) {
            for (int x = 0; x < TERRAIN; x++) {
                p[y * TERRAIN + x] = x % 7 == 3
                        ? 0
                        : (((x * 13) & 255) << 16) | (((y * 11) & 255) << 8) | (((x + y) * 3) & 255);
            }
        }
        return p;
    }

    static void draw(Client c) throws Exception {
        c.box(0, 0, WIDTH, HEIGHT, 0x203040);
        c.boxAlpha(4, 4, 120, 40, 0xb5b5b5, 128);
        c.boxAlpha(60, 24, 120, 40, 0xff0000, 160);
        c.border(8, 50, 8, 35, 0);
        c.gradient(200, 4, 11, 60, 0x0e0e3e, 0x7272b0);
        c.sprite("GUI:21", 220, 4);
        c.sprite("GUI:1", 264, 4);
        c.spriteAlpha("GUI:0", 264, 40, 128);
        c.sprite("GUIutil:0", 470, 80);
        for (int f = 0; f < 8; f++) {
            c.string("Bank @red@Close ~150~window @gre@1,063 £ x", 4, 92 + f * 22, f == 3 ? 0 : 0xffff00, f);
        }
        for (int i = 0; i < ITEMS.length; i++) {
            c.item(ITEMS[i], 4 + i * 42, 270, 48, 32);
            c.item(ITEMS[i], 4 + i * 42, 306, 33, 23);
        }
        c.minimapSprite("GUI:21", -6, 8, 128, 37);
        c.minimapSprite("GUI:21", 340, 300, 128, 200);
        c.minimapSprite("GUI:2", 40, 380, 200, 250);
        c.minimapSprite("GUI:22", 120, 480, 256, 90);
        c.minimapSprite("GUI:24", 300, 240, 384, 20);
        c.clip(340, 496, 252, 100);
        c.box(340, 100, 156, 152, 0);
        c.minimapPixels(pattern(), TERRAIN, TERRAIN, 183, 413, 192, 37);
        c.pixel(400, 150, 0xffff00);
        c.pixel(399, 150, 0xffff00);
        c.pixel(340, 120, 0x00ffff);
        c.pixel(339, 120, 0x00ffff);
        c.pixel(496, 130, 0xff0000);
        c.pixel(495, 251, 0xff0000);
        c.pixel(495, 252, 0xff0000);
        c.circle(418, 176, 2, 0xffffff, 255);
        c.circle(494, 200, 5, 0xff00ff, 255);
        c.minimapSprite("GUI:21", 119, 359, 128, 200);
        c.clip(0, WIDTH, HEIGHT, 0);
        c.circle(30, 250, 9, 0xff8000, 128);
        c.circle(508, 342, 6, 0x00ff00, 255);
        c.circle(1, 1, 4, 0x0000ff, 128);
        c.minimapPixels(pattern(), TERRAIN, TERRAIN, 60, 150, 64, 100);
    }

    private Capture() {}
}
