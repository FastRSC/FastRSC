package orsc.graphics.three;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * The buildings of a {@link World}'s shown floor, whose roofs can be opened one building at a time. A building is a
 * run of tiles, joined side to side where no landscape wall blocks the way between them (a doorway joins, a wall two
 * buildings share does not), that are roofed or indoors on that floor; a tile is indoors where the client
 * hides its roofs for a player standing on it, its floor's overlay marked so (World.java:636 and mudclient.java:4945
 * at 273e630b6). Opening a building hides what the client hides for a player inside: the floor's roofs over it and
 * the walls and roofs of the two storeys above.
 *
 * <p>Made for the models the world holds when it is made; not safe for use by two threads at once.
 */
public final class Buildings {

    private static final int TILE = 128;
    private static final int INDOORS = CollisionFlag.OBJECT;

    private record Face(RSModel model, int face) {}

    private record Hidden(RSModel model, int face, int front, int back) {}

    private final int size;
    /** Each tile's building, {@code x * size + z}; -1 for none. */
    private final int[] building;
    /** Whether each tile is indoors, as {@link #building}. */
    private final boolean[] indoors;
    /** Each building's faces. */
    private final List<List<Face>> faces = new ArrayList<>();

    private final List<Hidden> hidden = new ArrayList<>();

    /** The buildings of {@code floor}, the floor {@code world} last loaded. */
    public Buildings(World world, int floor) {
        this.size = world.collisionFlags.length;
        this.building = new int[size * size];
        this.indoors = new boolean[size * size];
        Arrays.fill(building, -1);
        for (int x = 0; x < size; x++) {
            for (int z = 0; z < size; z++) {
                indoors[x * size + z] = (world.collisionFlags[x][z] & INDOORS) != 0;
            }
        }
        ArrayDeque<Integer> queue = new ArrayDeque<>();
        for (int x = 0; x < size; x++) {
            for (int z = 0; z < size; z++) {
                if (building[x * size + z] >= 0 || !inside(world, x, z)) {
                    continue;
                }
                int id = faces.size();
                faces.add(new ArrayList<>());
                building[x * size + z] = id;
                queue.add(x * size + z);
                while (!queue.isEmpty()) {
                    int t = queue.poll();
                    int tx = t / size;
                    int tz = t % size;
                    if (!world.wallBlocksLowerX(tx, tz)) {
                        join(world, queue, id, tx - 1, tz);
                    }
                    if (tx + 1 < size && !world.wallBlocksLowerX(tx + 1, tz)) {
                        join(world, queue, id, tx + 1, tz);
                    }
                    if (!world.wallBlocksLowerZ(tx, tz)) {
                        join(world, queue, id, tx, tz - 1);
                    }
                    if (tz + 1 < size && !world.wallBlocksLowerZ(tx, tz + 1)) {
                        join(world, queue, id, tx, tz + 1);
                    }
                }
            }
        }
        for (int f = floor; f <= floor + 2 && f < world.modelRoofGrid.length; f++) {
            collect(world.modelRoofGrid[f]);
            if (f > floor) {
                collect(world.modelWallGrid[f]);
            }
        }
    }

    /** The building whose roofs a player on tile {@code x, z} opens: -1 where the tile is not indoors. */
    public int indoorsAt(int x, int z) {
        if (x < 0 || z < 0 || x >= size || z >= size) {
            return -1;
        }
        return indoors[x * size + z] ? building[x * size + z] : -1;
    }

    /** Hides building {@code id}'s faces until {@link #closeAll}. */
    public void open(int id) {
        for (Face f : faces.get(id)) {
            RSModel m = f.model();
            int face = f.face();
            if (m.faceTextureFront[face] == Scene.TRANSPARENT && m.faceTextureBack[face] == Scene.TRANSPARENT) {
                continue;
            }
            hidden.add(new Hidden(m, face, m.faceTextureFront[face], m.faceTextureBack[face]));
            m.faceTextureFront[face] = Scene.TRANSPARENT;
            m.faceTextureBack[face] = Scene.TRANSPARENT;
        }
    }

    /** Shows every face {@link #open} hid. */
    public void closeAll() {
        for (Hidden h : hidden) {
            h.model().faceTextureFront[h.face()] = h.front();
            h.model().faceTextureBack[h.face()] = h.back();
        }
        hidden.clear();
    }

    private static boolean inside(World world, int x, int z) {
        return (world.collisionFlags[x][z] & INDOORS) != 0 || world.getWallRoof(x, z) > 0;
    }

    private void join(World world, ArrayDeque<Integer> queue, int id, int x, int z) {
        if (x < 0 || z < 0 || x >= size || z >= size || building[x * size + z] >= 0 || !inside(world, x, z)) {
            return;
        }
        building[x * size + z] = id;
        queue.add(x * size + z);
    }

    /** Files each face of {@code models} under the buildings of the tiles at its centre, both sides of an edge. */
    private void collect(RSModel[] models) {
        if (models == null) {
            return;
        }
        for (RSModel m : models) {
            if (m == null) {
                continue;
            }
            for (int face = 0; face < m.faceHead; face++) {
                int[] verts = m.faceIndices[face];
                int n = m.faceIndexCount[face];
                long sx = 0;
                long sz = 0;
                for (int k = 0; k < n; k++) {
                    sx += m.vertX[verts[k]];
                    sz += m.vertZ[verts[k]];
                }
                int cx = (int) (sx / n);
                int cz = (int) (sz / n);
                int last = -1;
                for (int dx = -1; dx <= 1; dx += 2) {
                    for (int dz = -1; dz <= 1; dz += 2) {
                        int x = Math.floorDiv(cx + dx, TILE);
                        int z = Math.floorDiv(cz + dz, TILE);
                        int id = x < 0 || z < 0 || x >= size || z >= size ? -1 : building[x * size + z];
                        if (id >= 0 && id != last) {
                            faces.get(id).add(new Face(m, face));
                            last = id;
                        }
                    }
                }
            }
        }
    }
}
