package fastrsc.world.map;

import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.BoundaryDef;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.TileDef;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Path;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * {@code WorldLoader.loadWorld} ({@code io/WorldLoader.java:452-556}): the map files of a data root
 * into a {@link TileStore}, sector by sector, then the regions collapsed.
 *
 * <p>The sectors are written as upstream writes them, into the one coordinate space, and three of its
 * oddities follow from that:
 * <ul>
 *   <li>A plane is 944 rows but its sectors are loaded in twenty rows of 48, 960 rows in all
 *       ({@code WorldLoader.java:526-535}). Each plane's last sector row writes 16 rows into the next
 *       plane, which that plane's first sectors then overwrite; where the next plane has no sector, the
 *       spill stays, and the wall bits it sets on its neighbours stay too.</li>
 *   <li>A wall sets bits on the tile north or west of it, in whichever sector that tile is, and the
 *       bits survive unless a later sector rewrites that tile.</li>
 *   <li>Only regions 0 to 19 across and 0 to 79 down are checked for collapse
 *       ({@code WorldLoader.java:546-553}), so the column from x 960 and the rows from y 3840 never
 *       collapse.</li>
 * </ul>
 */
final class LandscapeLoader {

    /** {@code WorldLoader.ALLOWED_WALL_ID_TYPES}: wall ids a projectile passes. */
    private static final int[] ALLOWED_WALL_ID_TYPES = {5, 6, 14, 42, 63, 128, 229, 230};
    private static final int SIZE = WorldArea.TILES_PER_REGION;

    private final Path serverDir;
    private final ServerConfig config;
    private final Definitions defs;
    private final TileStore tiles;
    private JagArchive jag;
    private JagArchive mem;
    private JagArchive landJag;
    private JagArchive landMem;
    private ZipFile tileArchive;

    private LandscapeLoader(Path serverDir, ServerConfig config, Definitions defs, TileStore tiles) {
        this.serverDir = serverDir;
        this.config = config;
        this.defs = defs;
        this.tiles = tiles;
    }

    /** The landscape under {@code serverDir} (upstream's working directory) into {@code tiles}. */
    static void load(Path serverDir, ServerConfig config, Definitions defs, TileStore tiles) throws IOException {
        LandscapeLoader l = new LandscapeLoader(serverDir, config, defs, tiles);
        try {
            l.load();
        } finally {
            if (l.tileArchive != null) {
                l.tileArchive.close();
            }
        }
    }

    private void load() throws IOException {
        int basedMapData = config.game().basedMapData();
        if (!config.custom().wantCustomLandscape()) {
            boolean useBZip2 = basedMapData >= 28;
            Path maps = serverDir.resolve("conf/server/data/maps");
            Path fJag;
            Path fMem;
            Path fLandJag;
            Path fLandMem;
            if (basedMapData == 100) {
                fJag = maps.resolve("content4_ffffffffaaca2b0d");
                fMem = maps.resolve("content5_6a1d6b00");
                fLandJag = maps.resolve("content6_ffffffffe997514b");
                fLandMem = maps.resolve("content7_3fc5d9e3");
            } else {
                fJag = maps.resolve("maps" + basedMapData + ".jag");
                fMem = maps.resolve("maps" + basedMapData + ".mem");
                fLandJag = maps.resolve("land" + basedMapData + ".jag");
                fLandMem = maps.resolve("land" + basedMapData + ".mem");
            }
            jag = fJag.toFile().exists() ? JagArchive.open(fJag, useBZip2) : null;
            mem = fMem.toFile().exists() ? JagArchive.open(fMem, useBZip2) : null;
            landJag = fLandJag.toFile().exists() ? JagArchive.open(fLandJag, useBZip2) : null;
            landMem = fLandMem.toFile().exists() ? JagArchive.open(fLandMem, useBZip2) : null;
        }
        if (jag == null && mem == null) {
            String archive;
            if (config.game().memberWorld()) {
                archive = config.custom().wantCustomLandscape() ? "Custom_Landscape.orsc" : "Authentic_Landscape.orsc";
            } else {
                archive = "F2PLandscape.orsc";
            }
            tileArchive = new ZipFile(serverDir.resolve("conf/server/data").resolve(archive).toFile());
        }

        for (int lvl = 0; lvl < 4; lvl++) {
            int wildX = 2304;
            int wildY = 1776 - lvl * 944;
            for (int sx = 0; sx <= WorldArea.WIDTH - WorldArea.REGION_SIZE; sx += WorldArea.REGION_SIZE) {
                for (int sy = 0; sy < 944; sy += WorldArea.REGION_SIZE) {
                    int x = (sx + wildX) / WorldArea.REGION_SIZE;
                    int y = (sy + lvl * 944 + wildY) / WorldArea.REGION_SIZE;
                    loadSection(x, y, lvl, sx, sy + 944 * lvl);
                }
            }
        }

        for (int lvl = 0; lvl < 4; lvl++) {
            for (int sx = 0; sx < 20; sx++) {
                for (int sy = 0; sy < 20; sy++) {
                    int r = tiles.region(sx * WorldArea.REGION_SIZE, sy * WorldArea.REGION_SIZE + WorldArea.REGION_SIZE * 20 * lvl);
                    tiles.checkRegionValues(r);
                }
            }
        }
    }

    /** One sector's tiles, indexed {@code x * 48 + y}, as {@code io/Tile.java} holds them. */
    private static final class Sector {
        final byte[] elevation = new byte[SIZE];
        final byte[] overlay = new byte[SIZE];
        final byte[] horizontalWall = new byte[SIZE];
        final byte[] verticalWall = new byte[SIZE];
        final short[] diagonalWall = new short[SIZE];
    }

    private static boolean projectileClipAllowed(int wallId) {
        for (int allowed : ALLOWED_WALL_ID_TYPES) {
            if (allowed == wallId) {
                return true;
            }
        }
        return false;
    }

    /** {@code WorldLoader.loadSection} ({@code WorldLoader.java:337-450}). */
    private boolean loadSection(int sectionX, int sectionY, int height, int bigX, int bigY) throws IOException {
        Sector s;
        if (jag != null || mem != null || landJag != null || landMem != null) {
            int basedMapData = config.game().basedMapData();
            s = loadJagSector(sectionX, sectionY, height, basedMapData >= 28 && basedMapData <= 62);
            if (s == null) {
                return false;
            }
        } else {
            ZipEntry e = tileArchive.getEntry("h" + height + "x" + sectionX + "y" + sectionY);
            if (e == null) {
                return false;
            }
            s = unpack(e);
        }

        for (int y = 0; y < WorldArea.REGION_SIZE; y++) {
            for (int x = 0; x < WorldArea.REGION_SIZE; x++) {
                int bx = bigX + x;
                int by = bigY + y;
                if (!WorldArea.withinWorld(bx, by)) {
                    continue;
                }
                int index = x * WorldArea.REGION_SIZE + y;
                int tile = tiles.cell(bx, by);
                tiles.overlay[tile] = s.overlay[index];
                tiles.diagonalWall[tile] = s.diagonalWall[index];
                tiles.horizontalWall[tile] = s.horizontalWall[index];
                tiles.verticalWall[tile] = s.verticalWall[index];
                tiles.elevation[tile] = s.elevation[index];
                tiles.mask[tile] = 0;

                // The tile keeps overlay 250; only the sector's copy, which the checks below read, becomes 2
                // (WorldLoader.java:380-382).
                if ((s.overlay[index] & 0xff) == 250) {
                    s.overlay[index] = 2;
                }
                byte groundOverlay = s.overlay[index];
                if (groundOverlay > 0 && tileDef(groundOverlay - 1).objectType() != 0) {
                    tiles.orMask(tile, 0x40);
                }

                int verticalWall = s.verticalWall[index] & 0xFF;
                if (verticalWall > 0 && door(verticalWall - 1).unknown() == 0 && door(verticalWall - 1).doorType() != 0) {
                    tiles.orMask(tiles.cellOrThrow(bx, by), 1);
                    int south = tiles.cellOrThrow(bx, by - 1);
                    tiles.orMask(south, 4);
                    if (projectileClipAllowed(verticalWall)) {
                        projectile(tile);
                        projectile(south);
                    }
                }

                int horizontalWall = s.horizontalWall[index] & 0xFF;
                if (horizontalWall > 0 && door(horizontalWall - 1).unknown() == 0 && door(horizontalWall - 1).doorType() != 0) {
                    tiles.orMask(tile, 2);
                    int west = tiles.cellOrThrow(bx - 1, by);
                    tiles.orMask(west, 8);
                    if (projectileClipAllowed(horizontalWall)) {
                        projectile(tile);
                        projectile(west);
                    }
                }

                // Signed: a diagonal id of 48000 and up (a .loc file's) wraps negative and is ignored. The
                // projectile check reads the low byte of the raw value, not the wall id.
                int diagonalWalls = s.diagonalWall[index];
                if (diagonalWalls > 0 && diagonalWalls < 12000
                        && door(diagonalWalls - 1).unknown() == 0 && door(diagonalWalls - 1).doorType() != 0) {
                    tiles.orMask(tile, 0x20);
                    if (projectileClipAllowed(diagonalWalls & 0xFF)) {
                        projectile(tile);
                    }
                }
                if (diagonalWalls > 12000 && diagonalWalls < 24000
                        && door(diagonalWalls - 12001).unknown() == 0 && door(diagonalWalls - 12001).doorType() != 0) {
                    tiles.orMask(tile, 0x10);
                    if (projectileClipAllowed(diagonalWalls & 0xFF)) {
                        projectile(tile);
                    }
                }

                if (tiles.overlay[tile] == 2 || tiles.overlay[tile] == 11) {
                    projectile(tile);
                }
            }
        }
        return true;
    }

    private void projectile(int cell) {
        tiles.setFlag(cell, TileStore.PROJECTILE_ALLOWED, true);
        tiles.setFlag(cell, TileStore.ORIGINAL_PROJECTILE_ALLOWED, true);
    }

    /** Upstream dereferences a missing definition here, which fails the world's load. */
    private TileDef tileDef(int id) {
        TileDef d = defs.tile(id);
        if (d == null) {
            throw new IllegalStateException("no tile definition " + id);
        }
        return d;
    }

    private BoundaryDef door(int id) {
        BoundaryDef d = defs.boundary(id);
        if (d == null) {
            throw new IllegalStateException("no boundary definition " + id);
        }
        return d;
    }

    /** The bytes of a sector's tiles, and the sector they are read into: one each, every sector read in turn. */
    private final byte[] sectorBytes = new byte[10 * SIZE];
    private final Sector archived = new Sector();

    /** {@code Sector.unpack}: ten bytes a tile ({@code io/Tile.java:42-56}), the bytes past them unread. */
    private Sector unpack(ZipEntry e) throws IOException {
        byte[] raw = sectorBytes;
        int read;
        try (InputStream in = tileArchive.getInputStream(e)) {
            read = in.readNBytes(raw, 0, raw.length);
        }
        if (read < raw.length) {
            // Upstream logs the IOException and then dereferences the missing sector (WorldLoader.java:356-370).
            throw new IOException("sector " + e.getName() + " too short: " + read);
        }
        Sector s = archived;
        for (int i = 0, at = 0; i < SIZE; i++, at += 10) {
            s.elevation[i] = raw[at];
            s.overlay[i] = raw[at + 2];
            s.horizontalWall[i] = raw[at + 4];
            s.verticalWall[i] = raw[at + 5];
            // The low half of a big-endian int.
            s.diagonalWall[i] = (short) ((raw[at + 8] & 0xff) << 8 | (raw[at + 9] & 0xff));
        }
        return s;
    }

    /** {@code WorldLoader.loadJAGSector} ({@code WorldLoader.java:50-335}). */
    private Sector loadJagSector(int sectionX, int sectionY, int height, boolean altFormat) {
        String mapName = "m" + height + sectionX / 10 + sectionX % 10 + sectionY / 10 + sectionY % 10;
        byte[] terrainHeight = new byte[SIZE];
        byte[] wallsEastWest = new byte[SIZE];
        byte[] wallsNorthSouth = new byte[SIZE];
        int[] wallsDiagonal = new int[SIZE];
        byte[] tileDecoration = new byte[SIZE];
        int lastVal = 0;

        if (jag == null) {
            // Upstream reads the maps archive unchecked (WorldLoader.java:65), whichever archive made it come here.
            throw new IllegalStateException("no maps archive for map data " + config.game().basedMapData());
        }
        JagArchive.Reader jmFile = jag.unpack(mapName + ".jm");
        JagArchive.Reader datFile = jag.unpack(mapName + ".dat");
        JagArchive.Reader heiFile = landJag == null ? null : landJag.unpack(mapName + ".hei");
        JagArchive.Reader locFile = jag.unpack(mapName + ".loc");
        if (mem != null && config.game().memberWorld()) {
            JagArchive.Reader memberJm = mem.unpack(mapName + ".jm");
            JagArchive.Reader memberDat = mem.unpack(mapName + ".dat");
            JagArchive.Reader memberHei = landMem == null ? null : landMem.unpack(mapName + ".hei");
            if (memberDat != null) {
                datFile = memberDat;
            }
            if (memberJm != null) {
                jmFile = memberJm;
            }
            if (memberHei != null) {
                heiFile = memberHei;
            }
        }
        if (jmFile == null && datFile == null) {
            return null;
        }

        if (datFile != null) {
            if (altFormat) {
                for (int i = 0; i < SIZE; ) {
                    int val = datFile.readUnsignedByte();
                    if (val < 128) {
                        wallsEastWest[i++] = (byte) val;
                    } else {
                        for (int k = 0; k < val - 128; k++) {
                            wallsEastWest[i++] = 0;
                        }
                    }
                }
                for (int i = 0; i < SIZE; ) {
                    int val = datFile.readUnsignedByte();
                    if (val < 128) {
                        wallsNorthSouth[i++] = (byte) val;
                    } else {
                        for (int k = 0; k < val - 128; k++) {
                            wallsNorthSouth[i++] = 0;
                        }
                    }
                }
                for (int i = 0; i < SIZE; ) {
                    int val = datFile.readUnsignedByte();
                    if (val < 128) {
                        wallsDiagonal[i++] = val;
                    } else {
                        for (int k = 0; k < val - 128; k++) {
                            wallsDiagonal[i++] = 0;
                        }
                    }
                }
                for (int i = 0; i < SIZE; ) {
                    int val = datFile.readUnsignedByte();
                    if (val < 128) {
                        wallsDiagonal[i++] = val + 12000;
                    } else {
                        i += val - 128;
                    }
                }
                skipRuns(datFile);
                for (int i = 0; i < SIZE; ) {
                    int val = datFile.readUnsignedByte();
                    if (val < 128) {
                        tileDecoration[i++] = (byte) val;
                    } else {
                        for (int k = 0; k < val - 128; k++) {
                            tileDecoration[i++] = 0;
                        }
                    }
                }
                skipRuns(datFile);
            } else {
                for (int i = 0; i < SIZE; i++) {
                    wallsEastWest[i] = datFile.readByte();
                }
                for (int i = 0; i < SIZE; i++) {
                    wallsNorthSouth[i] = datFile.readByte();
                }
                for (int i = 0; i < SIZE; i++) {
                    wallsDiagonal[i] = datFile.readUnsignedByte();
                }
                for (int i = 0; i < SIZE; i++) {
                    int val = datFile.readUnsignedByte();
                    if (val > 0) {
                        wallsDiagonal[i] = val + 12000;
                    }
                }
                skipRuns(datFile);
                lastVal = 0;
                for (int tile = 0; tile < SIZE; ) {
                    int val = datFile.readUnsignedByte();
                    if (val < 128) {
                        tileDecoration[tile++] = (byte) val;
                        lastVal = val;
                    } else {
                        for (int k = 0; k < val - 128; k++) {
                            tileDecoration[tile++] = (byte) lastVal;
                        }
                    }
                }
                skipRuns(datFile);
            }
        } else {
            for (int tile = 0; tile < SIZE; tile++) {
                tileDecoration[tile] = 0;
                if (height == 0) {
                    tileDecoration[tile] = -6;
                }
                if (height == 3) {
                    tileDecoration[tile] = 8;
                }
            }
            if (locFile != null) {
                for (int tile = 0; tile < SIZE; ) {
                    int val = locFile.readUnsignedByte();
                    if (val < 128) {
                        wallsDiagonal[tile++] = val + 48000;
                    } else {
                        tile += val - 128;
                    }
                }
            }
        }

        if (heiFile != null) {
            for (int tile = 0; tile < SIZE; ) {
                int val = heiFile.readUnsignedByte();
                if (val < 128) {
                    terrainHeight[tile++] = (byte) val;
                    lastVal = val;
                }
                if (val >= 128) {
                    for (int k = 0; k < val - 128; k++) {
                        terrainHeight[tile++] = (byte) lastVal;
                    }
                }
            }
            lastVal = 64;
            for (int tileY = 0; tileY < 48; tileY++) {
                for (int tileX = 0; tileX < 48; tileX++) {
                    lastVal = terrainHeight[tileX * 48 + tileY] + lastVal & 0x7f;
                    terrainHeight[tileX * 48 + tileY] = (byte) (lastVal * 2);
                }
            }
            // The colour runs that follow only feed groundTexture, which upstream never keeps; they are
            // still read so a malformed file fails where upstream's does.
            lastVal = 0;
            byte[] terrainColour = new byte[SIZE];
            for (int tile = 0; tile < SIZE; ) {
                int val = heiFile.readUnsignedByte();
                if (val < 128) {
                    terrainColour[tile++] = (byte) val;
                    lastVal = val;
                }
                if (val >= 128) {
                    for (int k = 0; k < val - 128; k++) {
                        terrainColour[tile++] = (byte) lastVal;
                    }
                }
            }
        }

        if (jmFile != null) {
            int val = 0;
            for (int i = 0; i < SIZE; i++) {
                val = val + jmFile.readUnsignedByte();
                terrainHeight[i] = (byte) val;
            }
            for (int i = 0; i < SIZE; i++) {
                jmFile.readUnsignedByte();
            }
            for (int i = 0; i < SIZE; i++) {
                wallsEastWest[i] = jmFile.readByte();
            }
            for (int i = 0; i < SIZE; i++) {
                wallsNorthSouth[i] = jmFile.readByte();
            }
            for (int i = 0; i < SIZE; i++) {
                wallsDiagonal[i] = jmFile.readUnsignedByte() * 256 + jmFile.readUnsignedByte();
            }
            for (int i = 0; i < SIZE; i++) {
                jmFile.readByte();
            }
            for (int i = 0; i < SIZE; i++) {
                tileDecoration[i] = jmFile.readByte();
            }
            for (int i = 0; i < SIZE; i++) {
                jmFile.readByte();
            }
        }

        Sector s = new Sector();
        for (int i = 0; i < SIZE; i++) {
            s.elevation[i] = terrainHeight[i];
            s.diagonalWall[i] = (short) wallsDiagonal[i];
            s.verticalWall[i] = wallsNorthSouth[i];
            s.horizontalWall[i] = wallsEastWest[i];
            s.overlay[i] = tileDecoration[i];
        }
        return s;
    }

    /**
     * A run-length block upstream decodes into a field it never keeps (the roof, or the tile direction):
     * read through, with the same bounds failure as upstream's fill would have.
     */
    private static void skipRuns(JagArchive.Reader in) {
        for (int i = 0; i < SIZE; ) {
            int val = in.readUnsignedByte();
            if (val < 128) {
                i++;
            } else {
                if (i + (val - 128) > SIZE) {
                    throw new ArrayIndexOutOfBoundsException(SIZE);
                }
                i += val - 128;
            }
        }
    }
}
