package fastrsc.harness.cli;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.Leases;
import fastrsc.harness.recording.Meta;
import fastrsc.harness.replay.DataRoots;
import fastrsc.harness.rrec.Layout;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.harness.rrec.RrecWriter;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

class CliTest {

    @TempDir
    Path dir;

    private record Run(int code, String out, String err) {}

    private static Run rrec(String... argv) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ByteArrayOutputStream err = new ByteArrayOutputStream();
        int code = Rrec.run(List.of(argv), new PrintStream(out, true, StandardCharsets.UTF_8),
                new PrintStream(err, true, StandardCharsets.UTF_8));
        return new Run(code, out.toString(StandardCharsets.UTF_8), err.toString(StandardCharsets.UTF_8));
    }

    private Path lease(String name, int changedTick) throws IOException {
        return Leases.oneClient(4, k -> Leases.frame(234, (int) k, k == changedTick ? 8 : 7))
                .write(dir.resolve(name), new RrecWriter.Options(Layout.CODEC_NONE, 0, 2, 1 << 20));
    }

    @Test
    void infoSummarisesALease() throws IOException {
        Run r = rrec("info", lease("a.rrec", -1).toString());
        assertEquals(0, r.code(), r.err());
        assertTrue(r.out().contains("ticks    0..4 (5 ended)"), r.out());
        assertTrue(r.out().contains("#0  bot  custom 10010  response 0  joined tick 1 index 1"), r.out());
        assertTrue(r.out().contains("chunks   4 (none ×4)"), r.out());
    }

    @Test
    void dumpPrintsRecordsAndFrames() throws IOException {
        Run r = rrec("dump", "--from", "2", "--to", "2", "--frames", lease("a.rrec", -1).toString());
        assertEquals(0, r.code(), r.err());
        assertTrue(r.out().contains("TICK_START"), r.out());
        assertTrue(r.out().contains("234 SEND_UPDATE_PLAYERS"), r.out());
        assertTrue(r.out().contains("187 WALK_TO_POINT"), r.out());
        assertTrue(r.out().lines().noneMatch(l -> l.startsWith("       3")), r.out());
    }

    @Test
    void diffExitsByWhetherTheyAgree() throws IOException {
        Path a = lease("a.rrec", -1);
        assertEquals(0, rrec("diff", a.toString(), lease("b.rrec", -1).toString()).code());
        Path json = dir.resolve("report.json");
        Run r = rrec("diff", "--json", json.toString(), a.toString(), lease("c.rrec", 3).toString());
        assertEquals(1, r.code());
        assertTrue(r.out().startsWith("DIVERGENCE at tick 3"), r.out());
        assertTrue(Files.readString(json).contains("\"kind\" : \"Bytes\""));
    }

    @Test
    void recompressRewritesInPlace() throws IOException {
        Path a = lease("a.rrec", -1);
        Run r = rrec("recompress", a.toString());
        assertEquals(0, r.code(), r.out() + r.err());
        try (RrecReader reader = RrecReader.open(a)) {
            assertTrue(reader.chunks().stream().allMatch(c -> c.codec() == Layout.CODEC_ZSTD));
            assertTrue(reader.hasFooter());
        }
        assertEquals(0, rrec("diff", a.toString(), lease("b.rrec", -1).toString()).code());
        try (var files = Files.list(dir)) {
            assertTrue(files.noneMatch(f -> f.getFileName().toString().contains(".tmp-")));
        }
    }

    @Test
    void recompressingADirectoryKeepsItsLayoutAndRewritesItsIndex() throws IOException {
        Path corpus = Files.createDirectories(dir.resolve("corpus/run1"));
        Path a = Files.move(lease("a.rrec", -1), corpus.resolve("a.rrec"));
        String rawSha = DataRoots.sha256(a);
        long rawBytes = Files.size(a);
        String skipped = "{\"skipped\":\"wall clock\",\"world\":\"uranium\"}";
        Files.writeString(corpus.resolve("index.jsonl"), "{\"name\":\"a\",\"recording\":{\"file\":\"" + a.toAbsolutePath()
                + "\",\"bytes\":" + rawBytes + ",\"sha256\":\"" + rawSha + "\",\"ticks\":5}}\n" + skipped + "\n");
        Path out = dir.resolve("corpus.zst");
        Run r = rrec("recompress", "--out", out.toString(), dir.resolve("corpus").toString());
        assertEquals(0, r.code(), r.out() + r.err());
        Path z = out.resolve("run1/a.rrec");
        try (RrecReader reader = RrecReader.open(z)) {
            assertTrue(reader.chunks().stream().allMatch(c -> c.codec() == Layout.CODEC_ZSTD));
        }
        assertEquals(0, rrec("diff", a.toString(), z.toString()).code(), "the same records");
        List<String> index = Files.readAllLines(out.resolve("run1/index.jsonl"));
        assertEquals(2, index.size());
        JsonNode rec = Meta.JSON.readTree(index.get(0)).get("recording");
        assertEquals(DataRoots.sha256(z), rec.get("sha256").asString());
        assertEquals(rawSha, rec.get("rawSha256").asString());
        assertEquals(Files.size(z), rec.get("bytes").asLong());
        assertEquals(rawBytes, rec.get("rawBytes").asLong());
        assertEquals(z.toAbsolutePath().toString(), rec.get("file").asString());
        assertEquals(5, rec.get("ticks").asInt());
        assertEquals(skipped, index.get(1));
        assertEquals(rawSha, DataRoots.sha256(a), "the source is left as it was");
        Run again = rrec("recompress", "--out", dir.resolve("again").toString(), out.toString());
        assertEquals(0, again.code(), again.out());
        JsonNode twice = Meta.JSON.readTree(Files.readAllLines(dir.resolve("again/run1/index.jsonl")).get(0));
        assertEquals(rawSha, twice.get("recording").get("rawSha256").asString(), "the raw file's hash stays the first one");
    }

    @Test
    void usageErrorsExitTwo() {
        assertEquals(2, rrec().code());
        assertEquals(2, rrec("verify", "x.rrec").code());
        assertEquals(2, rrec("nope").code());
    }
}
