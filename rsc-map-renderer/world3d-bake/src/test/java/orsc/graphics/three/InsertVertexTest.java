package orsc.graphics.three;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * {@link RSModel#insertVertex} gives the vertex the client's search from the first vertex gives, whatever was added,
 * added again without a search, taken off or cleared before.
 */
class InsertVertexTest {

    @Test
    void findsTheFirstEqualVertexAsTheClientsSearchDoes() {
        Random random = new Random(5);
        for (int t = 0; t < 40; t++) {
            int cap = 50 + random.nextInt(3000);
            RSModel m = new RSModel(cap, 1);
            List<int[]> reference = new ArrayList<>();
            int spread = 1 + random.nextInt(40);
            for (int step = 0; step < 6000; step++) {
                int x = random.nextInt(spread) * 128;
                int y = -random.nextInt(spread);
                int z = random.nextInt(spread) * 128;
                int op = random.nextInt(1000);
                if (op < 900) {
                    assertEquals(
                            search(reference, cap, x, y, z), m.insertVertex(x, y, z), "model " + t + ", step " + step);
                } else if (op < 980) {
                    int got = m.insertVertex2(x, y, z);
                    int expected = reference.size() < cap ? reference.size() : -1;
                    if (expected >= 0) {
                        reference.add(new int[] {x, y, z});
                    }
                    assertEquals(expected, got, "added without a search");
                } else if (op < 995) {
                    int n = random.nextInt(5);
                    m.removeFacesAndOrVerts(n, -120, 0);
                    reference
                            .subList(Math.max(0, reference.size() - n), reference.size())
                            .clear();
                } else {
                    m.resetFaceVertHead(1);
                    reference.clear();
                }
                assertEquals(reference.size(), m.vertHead);
            }
        }
    }

    /** The client's search: the first equal vertex, else a new one while there is room, else -1. */
    private static int search(List<int[]> reference, int cap, int x, int y, int z) {
        for (int i = 0; i < reference.size(); i++) {
            int[] v = reference.get(i);
            if (v[0] == x && v[1] == y && v[2] == z) {
                return i;
            }
        }
        if (reference.size() >= cap) {
            return -1;
        }
        reference.add(new int[] {x, y, z});
        return reference.size() - 1;
    }
}
