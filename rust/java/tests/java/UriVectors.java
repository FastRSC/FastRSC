import java.io.IOException;
import java.io.PrintWriter;
import java.net.URI;
import java.net.URISyntaxException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;

/**
 * Writes {@code uri.txt}, the vectors of fastrsc-java's {@code uri} module, from this JDK's {@code java.net.URI}:
 * {@code java UriVectors.java <outdir>}. Each line is a string {@code new URI} was given and what came of it: {@code ok}
 * and its raw components, or {@code err} and the exception's message, reason and index. Fields are tab-separated and
 * written as {@code Vectors.esc} writes text; a null is a backslash and N.
 */
public final class UriVectors {

    private static final String[] FIXED = {
        "", "a", "/", "//", "///", "#", "?", "#f", "?q", "//h", "//h/", "//h:", "//h:80", "//h:/p", ":", "a:", "a:b",
        "1a:b", "a1+-.:b", "a_b:c", "http://", "http:///p", "http://h", "http://h:", "http://h:8080", "http://h:65536",
        "http://h:99999999999", "http://h:0080/p", "http://h:-1", "http://h:8a", "http://u@h", "http://u:p@h:1/x?y#z",
        "http://@h", "http://u@@h", "http://h@", "https://example.com", "https://Example.COM:443/", "https://ex_ample.com",
        "https://ex-ample.com", "https://-example.com", "https://example-.com", "https://example.com.", "https://.com",
        "https://a..b", "https://1example.com", "https://example.1com", "https://example.c1", "https://1.2.3.4",
        "https://1.2.3.4:5", "https://1.2.3", "https://1.2.3.4.5", "https://256.1.1.1", "https://001.002.003.004",
        "https://0001.1.1.1", "https://1.2.3.4a", "https://1.2.3.4.", "https://[::1]", "https://[::1]:8080/",
        "https://[1:2:3:4:5:6:7:8]", "https://[1:2:3:4:5:6:7:8:9]", "https://[1:2:3:4:5:6:7]", "https://[::]",
        "https://[1::2::3]", "https://[12345::]", "https://[::1.2.3.4]", "https://[::ffff:1.2.3.4]", "https://[1:2:3:4:5:6:1.2.3.4]",
        "https://[fe80::1%eth0]", "https://[fe80::1%]", "https://[fe80::1%e_t.h0]", "https://[fe80::1%e-th0]",
        "https://[::1", "https://::1]", "https://[]", "https://[g::1]", "https://[::1]x", "https://[::1]:x",
        "http://h/p q", "http://h/p%20q", "http://h/p%2", "http://h/p%zz", "http://h/%", "http://h?q=a b", "http://h#a#b",
        "http://h/\u00e9", "http://h\u00e9/", "http://h/\u00a0", "http://h/\u0080", "http://h/\u0081", "http://h/\u2028",
        "http://h/\u0000", "http://h/\ud83d\ude00", "http://h/[x]", "http://h/x]", "http://[h]", "http://h:80:90",
        "mailto:a@b.c", "urn:isbn:123", "news:comp.lang.java", "file:///etc/passwd", "file:/etc", "file://", "jar:file:/x!/y",
        "a:#", "a:?", "a://", "a:/", "a:%", "a:%41", "-a:b", "+a:b", ".a:b", "A:B", "z9+.-:x", "a b:c", "a:b c",
        "http://h:80/", "HTTP://H/", "http://h.example.com:65535", "http://h.example.com:2147483648", "http://u;p:q@h",
        "http://u%41@h", "http://u%4@h", "http://u[@h", "http://a$b", "http://a,b", "http://a;b", "http://a=b", "http://a+b",
        "http://a!b", "http://a~b", "http://a*b", "http://a'b", "http://a(b)", "http://a%41b", "http://a%b", "http://a%4",
        "//a$b", "//u@h:1", "//[::1]", "?a#b", "#a?b", "p?q#f", "./p", "../p", "p:q:r", "http://h/p?q?r", "http://h?#",
        "https://foo.example.org/api/auth/oauth/x/callback", "https://h:443?x", "http:/h", "http:h", "http:?q", "http:#f",
        "ws://127.0.0.1:43594/ws/radium", "wss://example.com/ws/a", "http://localhost", "http://localhost:", "http://h:/",
        "http://u:@h", "http://:p@h", "http://h:8080:", "https://ex ample.com", "https://example.com/a b",
    };

    private static final String PIECES = "abcxyzAZ0129-._~:/?#[]@!$&'()*+,;=% \u00e9\u00a0\u0080\u0081\u2028\t";

    public static void main(String[] args) throws IOException {
        List<String> cases = new ArrayList<>(List.of(FIXED));
        Random r = new Random(20261224);
        String[] schemes = {"http", "https", "ws", "a1", "1a", "", "x+y", "h_t"};
        String[] hosts = {"h", "example.com", "ex_ample.com", "1.2.3.4", "256.0.0.1", "[::1]", "[fe80::1%x]", "a-b", "-a",
            "a.", ".a", "1a", "a.1", "", "a b", "\u00e9x", "a%41", "a%4", "u@h", "u:p@h", "@h", "[1:2]"};
        String[] ports = {"", ":", ":80", ":65536", ":0", ":x", ":99999999999", ":8:9"};
        String[] paths = {"", "/", "/p", "/p q", "/%41", "/%4", "/\u00e9", "/a/b/c", "p", "/[x]", "/a:b", "/\u2028"};
        for (int i = 0; i < 3000; i++) {
            StringBuilder sb = new StringBuilder();
            String scheme = schemes[r.nextInt(schemes.length)];
            if (!scheme.isEmpty() || r.nextInt(4) == 0) {
                sb.append(scheme).append(':');
            }
            if (r.nextInt(5) != 0) {
                sb.append("//").append(hosts[r.nextInt(hosts.length)]).append(ports[r.nextInt(ports.length)]);
            }
            sb.append(paths[r.nextInt(paths.length)]);
            if (r.nextInt(3) == 0) {
                sb.append('?').append(noise(r, 4));
            }
            if (r.nextInt(4) == 0) {
                sb.append('#').append(noise(r, 4));
            }
            cases.add(sb.toString());
        }
        for (int i = 0; i < 2000; i++) {
            cases.add(noise(r, 1 + r.nextInt(14)));
        }
        Path out = Path.of(args[0]).resolve("uri.txt");
        try (PrintWriter w = new PrintWriter(Files.newBufferedWriter(out, StandardCharsets.US_ASCII))) {
            for (String c : cases) {
                try {
                    URI u = new URI(c);
                    w.println(String.join("\t", "ok", esc(c), esc(u.getScheme()), esc(u.getRawAuthority()),
                            esc(u.getRawUserInfo()), esc(u.getHost()), Integer.toString(u.getPort()), esc(u.getRawPath()),
                            esc(u.getRawQuery()), esc(u.getRawFragment()), esc(u.getRawSchemeSpecificPart()),
                            esc(u.toString())));
                } catch (URISyntaxException e) {
                    w.println(String.join("\t", "err", esc(c), esc(e.getMessage()), esc(e.getReason()),
                            Integer.toString(e.getIndex())));
                }
            }
        }
    }

    private static String noise(Random r, int n) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < n; i++) {
            sb.append(PIECES.charAt(r.nextInt(PIECES.length())));
        }
        return sb.toString();
    }

    static String esc(String s) {
        if (s == null) {
            return "\\N";
        }
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c > 0x20 && c < 0x7F && c != '\\' && c != '|') {
                sb.append(c);
            } else {
                sb.append(String.format("\\u%04x", (int) c));
            }
        }
        return sb.toString();
    }
}
