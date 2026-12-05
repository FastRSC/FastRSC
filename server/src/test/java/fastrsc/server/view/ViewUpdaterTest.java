package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.Regions;
import java.util.LinkedHashSet;
import org.junit.jupiter.api.Test;

/** The view's integer and allocation-free forms against upstream's own arithmetic, over every case the world has. */
class ViewUpdaterTest {

    /** {@code Point.withinRange} as upstream computes it (Point.java:210-217). */
    private static boolean upstreamWithinRange(int x1, int y1, int x2, int y2, int radius) {
        int d = (int) Math.sqrt(Math.pow(x1 - x2, 2) + Math.pow(y1 - y2, 2));
        return d <= radius;
    }

    @Test
    void within_range_is_upstreams_truncated_distance() {
        for (int radius = -1; radius <= 40; radius++) {
            for (int dx = -300; dx <= 300; dx++) {
                for (int dy = -300; dy <= 300; dy++) {
                    assertEquals(upstreamWithinRange(dx, dy, 0, 0, radius), ViewUpdater.withinRange(dx, dy, 0, 0, radius),
                            dx + "," + dy + " r " + radius);
                }
            }
        }
        // The world's farthest tiles apart.
        assertEquals(upstreamWithinRange(0, 0, 1000, 4000, 4122), ViewUpdater.withinRange(0, 0, 1000, 4000, 4122));
        assertEquals(upstreamWithinRange(0, 0, 1000, 4000, 4123), ViewUpdater.withinRange(0, 0, 1000, 4000, 4123));
    }

    /** {@code RegionManager.getVisibleRegions} as the set upstream builds (RegionManager.java:119-160). */
    private static int[] upstreamVisibleRegions(int viewDistance, int x, int y) {
        int view = viewDistance << 3;
        int rx = x / 48;
        int ry = y / 48;
        int ox = x % 48;
        int oy = y % 48;
        int dx = ox <= view ? -1 : 48 - ox <= view ? 1 : 0;
        int dy = oy <= view ? -1 : 48 - oy <= view ? 1 : 0;
        int[] xs = dx == 0 ? new int[] {0} : new int[] {0, dx};
        int[] ys = dy == 0 ? new int[] {0} : new int[] {0, dy};
        LinkedHashSet<Integer> out = new LinkedHashSet<>();
        for (int mx : xs) {
            for (int my : ys) {
                int r = Regions.regionAt(rx + mx, ry + my);
                if (r >= 0) {
                    out.add(r);
                }
            }
        }
        return out.stream().mapToInt(Integer::intValue).toArray();
    }

    @Test
    void visible_regions_are_upstreams_in_its_order_on_every_tile() {
        for (int view : new int[] {1, 2, 3}) {
            for (int x = 0; x < 1200; x++) {
                for (int y = 0; y < 4000; y++) {
                    int[] want = upstreamVisibleRegions(view, x, y);
                    int[] got = ViewUpdater.visibleRegions(view, x, y);
                    if (want.length != got.length || !java.util.Arrays.equals(want, got)) {
                        assertArrayEquals(want, got, x + "," + y + " view " + view);
                    }
                }
            }
        }
    }

    /** The chat privacy test as upstream writes it, every term evaluated (GameStateUpdater.java:646-650). */
    private static boolean upstreamChatShown(fastrsc.server.model.player.Player viewer, fastrsc.server.model.player.Player speaker,
            boolean blockAll, boolean blockNone) {
        boolean friend = viewer.friends.containsKey(speaker.usernameHash);
        boolean ignoring = viewer.ignores.contains(speaker.usernameHash);
        return ((friend && !blockAll) || (!friend && blockNone)) && !ignoring || viewer.isMod() || speaker.isMod()
                || speaker.chat.recipient() != null;
    }

    @Test
    void chat_shown_is_upstreams_privacy_test_in_every_case() {
        int cases = 0;
        for (int privacy = 0; privacy <= 3; privacy++) {
            for (int bits = 0; bits < 64; bits++) {
                var viewer = new fastrsc.server.model.player.Player("viewer", 1, 18, 0);
                var speaker = new fastrsc.server.model.player.Player("speaker", 2, 18, 0);
                viewer.groupId = (bits & 1) != 0 ? 2 : 10;
                speaker.groupId = (bits & 2) != 0 ? 3 : 10;
                speaker.chat = fastrsc.server.model.Mob.ChatLine.typed("hi", (bits & 4) != 0 ? viewer : null, false);
                if ((bits & 8) != 0) {
                    viewer.friends.put(2L, "speaker");
                }
                if ((bits & 32) != 0) {
                    viewer.friends.put(7L, "another");
                }
                if ((bits & 16) != 0) {
                    viewer.ignores.add(2L);
                }
                if ((bits & 32) != 0) {
                    viewer.ignores.add(9L);
                }
                boolean blockAll = privacy == 2;
                boolean blockNone = privacy == 0;
                assertEquals(upstreamChatShown(viewer, speaker, blockAll, blockNone),
                        ViewUpdater.chatShown(viewer, speaker, blockAll, blockNone), "privacy " + privacy + ", case " + bits);
                cases++;
            }
        }
        assertEquals(256, cases);
    }
}
