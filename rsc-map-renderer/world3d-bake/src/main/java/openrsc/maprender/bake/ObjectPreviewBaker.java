package openrsc.maprender.bake;

import com.openrsc.client.entityhandling.defs.GameObjectDef;
import java.awt.Graphics2D;
import java.awt.Image;
import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.Consumer;
import openrsc.bot.render.ObjectSpriteRenderer;
import tools.jackson.databind.JsonNode;

/**
 * Bakes the inspector's preview of every scenery object into {@code object-previews.png} and {@code .json}: the
 * object, facing direction 0, drawn as {@code object-previews.json} beside this class says, one row per object id.
 * An object without a row gets no preview.
 *
 * <p>Each preview is cropped to its visible pixels and, when larger, scaled down smoothly to fit {@link #MAX_SIDE}.
 */
public final class ObjectPreviewBaker {

    /** A camera an object is drawn from: its pitch, in 1024ths of a turn, and its height scale, in 256ths. */
    public enum View {
        /** Nearly level, as a person standing before it sees it. */
        FRONT(1000, 256),
        /** The in-game camera's pitch. */
        ABOVE(912, 256),
        /** Straight down, as the 2D map draws it, its height squashed as the map's sprites are. */
        TOP(768, 64);

        final int pitch;
        final int ySquash;

        View(int pitch, int ySquash) {
            this.pitch = pitch;
            this.ySquash = ySquash;
        }
    }

    /** One object's preview: its view, and its turn, the camera's yaw in eighths of a turn (0 to 7). */
    public record Row(int id, String name, View view, int turn) {}

    private record Entry(int id, int x, int y, int w, int h) {}

    private record Index(List<Entry> entries) {}

    /** The longest side of a preview, in pixels. */
    static final int MAX_SIDE = 128;

    /** Past the highest object id the client's defs hold. */
    private static final int MAX_OBJECTS = 4000;

    private static final int ATLAS_WIDTH = 2048;
    private static final int PADDING = 1;

    /** {@code object-previews.json}'s bytes: a bake of other bytes is a bake of other previews. */
    public static byte[] tableJson() throws IOException {
        try (InputStream in = ObjectPreviewBaker.class.getResourceAsStream("object-previews.json")) {
            if (in == null) {
                throw new IOException("object-previews.json missing");
            }
            return in.readAllBytes();
        }
    }

    /**
     * The rows of {@code object-previews.json}.
     *
     * @throws IllegalArgumentException when a row names no view
     */
    public static List<Row> table() throws IOException {
        List<Row> rows = new ArrayList<>();
        for (JsonNode r : BakeJson.MAPPER.readTree(tableJson())) {
            rows.add(new Row(
                    r.path("id").asInt(-1),
                    r.path("name").asString(),
                    View.valueOf(r.path("view").asString().toUpperCase(Locale.ROOT)),
                    r.path("turn").asInt(-1)));
        }
        return rows;
    }

    /** The ids of every object with a model, ascending. */
    public static List<Integer> objectsWithModels(ObjectSpriteRenderer renderer) {
        List<Integer> ids = new ArrayList<>();
        for (int id = 0; id < MAX_OBJECTS; id++) {
            GameObjectDef def = renderer.defs().getObjectDef(id);
            if (def != null && def.id == id && renderer.hasModel(id)) {
                ids.add(id);
            }
        }
        return ids;
    }

    /** Bakes the table's previews into {@code outDir}, reading the client cache {@code cacheDir}. */
    public static void export(String cacheDir, File outDir, Consumer<String> log) throws IOException {
        export(cacheDir, List.of(Sheet.all(outDir.toPath())), log);
    }

    /**
     * Bakes the table's previews into each of {@code sheets}, each drawn once, reading the client cache
     * {@code cacheDir}; a sheet's ids are object ids.
     */
    public static void export(String cacheDir, List<Sheet> sheets, Consumer<String> log) throws IOException {
        List<Row> rows =
                table().stream().filter(r -> Sheet.anyTakes(sheets, r.id())).toList();
        bake(new ObjectSpriteRenderer(cacheDir), rows, sheets, "object-previews", log);
    }

    /** {@code rows}' previews as {@code <name>.png} and {@code <name>.json} in {@code outDir}. */
    static void bake(ObjectSpriteRenderer renderer, List<Row> rows, File outDir, String name, Consumer<String> log)
            throws IOException {
        bake(renderer, rows, List.of(Sheet.all(outDir.toPath())), name, log);
    }

    private record Drawn(int id, BufferedImage img) {}

    private static void bake(
            ObjectSpriteRenderer renderer, List<Row> rows, List<Sheet> sheets, String name, Consumer<String> log)
            throws IOException {
        List<Drawn> drawn = new ArrayList<>();
        List<Integer> empty = new ArrayList<>();
        for (Row row : rows) {
            BufferedImage img = preview(renderer, row);
            if (img == null) {
                empty.add(row.id());
            } else {
                drawn.add(new Drawn(row.id(), img));
            }
        }
        for (Sheet sheet : sheets) {
            Files.createDirectories(sheet.dir());
            write(
                    drawn.stream().filter(d -> sheet.only().test(d.id())).toList(),
                    (int) empty.stream().filter(sheet.only()::test).count(),
                    sheet.dir().toFile(),
                    name,
                    log);
        }
    }

    private static void write(List<Drawn> sheetDrawn, int empty, File outDir, String name, Consumer<String> log)
            throws IOException {
        List<Drawn> drawn = new ArrayList<>(sheetDrawn);
        drawn.sort((a, b) -> b.img().getHeight() - a.img().getHeight());
        List<Entry> entries = new ArrayList<>();
        int penX = PADDING;
        int penY = PADDING;
        int shelfH = 0;
        for (Drawn d : drawn) {
            int w = d.img().getWidth();
            int h = d.img().getHeight();
            if (penX + w + PADDING > ATLAS_WIDTH) {
                penX = PADDING;
                penY += shelfH + PADDING;
                shelfH = 0;
            }
            entries.add(new Entry(d.id(), penX, penY, w, h));
            penX += w + PADDING;
            shelfH = Math.max(shelfH, h);
        }
        BufferedImage atlas =
                new BufferedImage(ATLAS_WIDTH, Math.max(1, penY + shelfH + PADDING), BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = atlas.createGraphics();
        for (int i = 0; i < drawn.size(); i++) {
            g.drawImage(drawn.get(i).img(), entries.get(i).x(), entries.get(i).y(), null);
        }
        g.dispose();
        entries.sort((a, b) -> a.id() - b.id());
        BakePng.write(atlas, new File(outDir, name + ".png"));
        BakeJson.MAPPER.writeValue(new File(outDir, name + ".json"), new Index(entries));
        log.accept(name + ": " + entries.size() + " objects, " + atlas.getHeight() + " px tall"
                + (empty > 0 ? ", " + empty + " drew nothing" : "") + " -> " + outDir);
    }

    /** {@code row}'s object drawn as it says, cropped, at most {@link #MAX_SIDE} on a side; null when it draws nothing. */
    static BufferedImage preview(ObjectSpriteRenderer renderer, Row row) {
        ObjectSpriteRenderer.Sprite s =
                renderer.render(row.id(), 0, row.view().pitch, row.turn() * 128, row.view().ySquash);
        if (s == null) {
            return null;
        }
        BufferedImage img = s.image();
        int side = Math.max(img.getWidth(), img.getHeight());
        if (side <= MAX_SIDE) {
            return img;
        }
        int w = Math.max(1, img.getWidth() * MAX_SIDE / side);
        int h = Math.max(1, img.getHeight() * MAX_SIDE / side);
        BufferedImage out = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = out.createGraphics();
        g.drawImage(img.getScaledInstance(w, h, Image.SCALE_AREA_AVERAGING), 0, 0, null);
        g.dispose();
        return out;
    }

    private ObjectPreviewBaker() {}
}
