package fastrsc.tools.realmbake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import openrsc.mapbake.BakedTree;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.json.JsonMapper;

/** Files added to a bake: a new bake of its own hash, which a host opens, the one before it deleted or kept. */
class RebakeTest {

    @TempDir
    Path dir;

    /** A stand-in bake: each file a bake holds, its contents its path. */
    private BakedTree.Info bake(Path bakeDir) throws Exception {
        Path files = Files.createDirectories(bakeDir.resolve("staging"));
        for (String f : BakedTree.required(false)) {
            Path out = files.resolve(f);
            Files.createDirectories(out.getParent());
            Files.writeString(out, f);
        }
        String hash = BakedTree.hash(files);
        Files.move(files, bakeDir.resolve(hash));
        BakedTree.Info info = new BakedTree.Info(BakedTree.FORMAT, hash, "k", "k", null, "in", false, "2026-01-01T00:00:00Z");
        Files.write(bakeDir.resolve(BakedTree.INFO), JsonMapper.builder().build().writeValueAsBytes(info));
        return info;
    }

    @Test
    void theFilesGoIntoANewBakeAHostOpens() throws Exception {
        Path bakeDir = dir.resolve("bake");
        BakedTree.Info was = bake(bakeDir);
        Path wasm = Files.write(dir.resolve("nav.wasm"), new byte[] {0, 'a', 's', 'm'});
        Path walk = Files.write(dir.resolve("realm.walk"), new byte[4096]);
        String walked = NavFiles.walkFile("k");

        BakedTree.Info now = Rebake.add(
                bakeDir, Map.of(NavFiles.WASM, wasm, walked, walk), null, s -> {});

        assertNotEquals(was.hash(), now.hash());
        assertEquals(was.inputs(), now.inputs(), "of the same inputs");
        BakedTree tree = BakedTree.open(bakeDir);
        assertEquals(now.hash(), tree.hash());
        assertTrue(tree.file(NavFiles.WASM) != null);
        assertTrue(tree.file(NavFiles.WASM + ".gz") == null, "a module Cloudflare compresses itself");
        assertTrue(tree.file(walked + ".gz") != null, "the walker file, gzipped");
        assertTrue(tree.file("api/world/scenery.json") != null, "the bake's own files");
        assertFalse(Files.exists(bakeDir.resolve(was.hash())), "the bake without them, never served");
        try (var left = Files.list(bakeDir)) {
            assertEquals(2, left.count(), "bake.json and the bake");
        }

        assertEquals(
                now,
                Rebake.add(bakeDir, Map.of(NavFiles.WASM, wasm, walked, walk), null, s -> {}));
        Files.write(wasm, new byte[] {0, 'a', 's', 'n'});
        BakedTree.Info next = Rebake.add(bakeDir, Map.of(NavFiles.WASM, wasm), now.hash(), s -> {});
        assertNotEquals(now.hash(), next.hash());
        assertTrue(Files.isDirectory(bakeDir.resolve(now.hash())), "kept: a host may be serving it");
        assertEquals(next.hash(), BakedTree.open(bakeDir).hash());
    }
}
