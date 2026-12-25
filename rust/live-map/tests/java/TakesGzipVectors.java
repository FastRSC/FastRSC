import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/**
 * Writes takes_gzip.txt, the vectors of live-map's {@code BakedFiles.takesGzip}: each case's {@code Accept-Encoding}
 * values, one per line after a {@code case} line, then what {@code BakedFiles.java:73} answers for them, or the simple
 * name of the exception it throws. The method's body is {@code BakedFiles.java:74-91} as it stands, over the values in
 * place of the request's {@code getHeaders}. {@code java rust/live-map/tests/java/TakesGzipVectors.java
 * rust/live-map/tests/vectors}, with the JDK the server runs.
 */
public final class TakesGzipVectors {

    static final List<List<String>> CASES = List.of(
            List.of(), List.of(""), List.of("gzip"), List.of("GZip"), List.of(" gzip "), List.of("deflate, gzip"),
            List.of("deflate", "gzip"), List.of("deflate"), List.of("gzip;q=0"), List.of("gzip;q=0.0"),
            List.of("gzip;q=0.000"), List.of("gzip;q=0.001"), List.of("gzip;q=1"), List.of("gzip; q=0"),
            List.of("gzip;q = 0"), List.of("gzip;q=.5"), List.of("gzip;q="), List.of("gzip;q=x"), List.of("gzip;q=0x"),
            List.of("gzip;q=1.2.3"), List.of("gzip;q=0;q=1"), List.of("gzip;q=1;q=0"), List.of("gzip;level=0"),
            List.of("gzip;Q=0"), List.of("gzip;q=0, gzip"), List.of("gzip, gzip;q=0"), List.of("x;q=0, gzip;q=0.5"),
            List.of(";"), List.of(";;"), List.of(" ; "), List.of("deflate, ;"), List.of("gzip, ;"), List.of(",gzip"),
            List.of(",,"), List.of("gzip;"), List.of("gzip;;q=0"), List.of("*"), List.of("x-gzip"), List.of("gzip\t"),
            List.of("\tgzip;q=0\t"), List.of("gzip;q=-0"), List.of("gzip;q=1e5"), List.of("gzip;q=0e5"),
            List.of("gzip;q=\u0660"), List.of("gzip;q=0.\u00a0"), List.of("gzip;q=."), List.of("gzip;q=..")
    );

    public static void main(String[] args) throws Exception {
        StringBuilder out = new StringBuilder();
        for (List<String> values : CASES) {
            out.append("case ").append(values.size()).append('\n');
            for (String v : values) {
                out.append(v.replace("\\", "\\\\").replace("\t", "\\t").replace("\u0660", "\\u0660")
                        .replace("\u00a0", "\\u00a0")).append('\n');
            }
            String answer;
            try {
                answer = Boolean.toString(takesGzip(values));
            } catch (RuntimeException e) {
                answer = e.getClass().getSimpleName();
            }
            out.append(answer).append('\n');
        }
        Path dir = Path.of(args[0]);
        Files.createDirectories(dir);
        Files.writeString(dir.resolve("takes_gzip.txt"), out.toString(), StandardCharsets.UTF_8);
    }

    static boolean takesGzip(List<String> headers) {
        for (String header : headers) {
            for (String coding : header.split(",")) {
                String[] parts = coding.trim().split(";");
                if (!parts[0].trim().equalsIgnoreCase("gzip")) {
                    continue;
                }
                boolean refused = false;
                for (int i = 1; i < parts.length; i++) {
                    String q = parts[i].trim().replace(" ", "");
                    if (q.startsWith("q=")
                            && Double.parseDouble("0" + q.substring(2).replaceAll("[^0-9.]", "")) == 0) {
                        refused = true;
                    }
                }
                return !refused;
            }
        }
        return false;
    }
}
