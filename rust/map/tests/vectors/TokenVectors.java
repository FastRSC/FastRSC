import fastrsc.map.MapToken;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Writes the map tokens' vectors (token-vectors.txt): tokens signed by {@code MapToken.sign}, and tokens of every shape
 * read by {@code MapToken.verify} against keys 7 and 9, realm {@code r}, at second 1,000,000: each one taken, with what
 * it holds, or refused, with why. Run against the server's jar:
 *
 * <pre>java -cp fastrsc-server.jar rust/map/tests/vectors/TokenVectors.java &gt; rust/map/tests/vectors/token-vectors.txt</pre>
 *
 * Lines are tab-separated: {@code sign TOKEN} for a token signed (its fields in the line before, {@code fields ...});
 * {@code verify TOKEN OUTCOME}, the outcome {@code ok FIELDS}, {@code refused MESSAGE} or {@code failed CLASS}.
 */
public class TokenVectors {

    static final ObjectMapper M = JsonMapper.builder().build();
    static final byte[] K7 = "k".repeat(32).getBytes(StandardCharsets.UTF_8);
    static final byte[] K9 = new byte[32];
    static final long NOW = 1_000_000;

    static {
        for (int i = 0; i < 32; i++) {
            K9[i] = (byte) (i * 37 + 1);
        }
    }

    static String b64(byte[] b) {
        return Base64.getUrlEncoder().withoutPadding().encodeToString(b);
    }

    static byte[] mac(byte[] key, String s) throws Exception {
        Mac m = Mac.getInstance("HmacSHA256");
        m.init(new SecretKeySpec(key, "HmacSHA256"));
        return m.doFinal(s.getBytes(StandardCharsets.UTF_8));
    }

    /** A token of {@code payload}, as it is, signed by key {@code id}. */
    static String raw(String payload, long id, byte[] key) throws Exception {
        String head = "m1." + id + "." + b64(payload.getBytes(StandardCharsets.UTF_8));
        return head + "." + b64(mac(key, head));
    }

    static String fields(MapToken t) {
        return String.join("|", t.realm(), t.audience().wire, String.valueOf(t.login()), String.join(",", t.characters()),
                String.valueOf(t.group()), String.valueOf(t.chat()), String.valueOf(t.pms()), String.valueOf(t.details()),
                String.join(",", t.follows()), String.join(",", t.control()), String.valueOf(t.session()),
                String.valueOf(t.checkedMs()), String.valueOf(t.expires()));
    }

    static void verify(String token) {
        String outcome;
        try {
            MapToken t = MapToken.verify(token, "r", NOW, id -> id == 7 ? K7 : id == 9 ? K9 : null, M);
            outcome = "ok\t" + fields(t);
        } catch (MapToken.Refused e) {
            outcome = "refused\t" + e.getMessage();
        } catch (RuntimeException e) {
            outcome = "failed\t" + e.getClass().getSimpleName();
        }
        System.out.println("verify\t" + token + "\t" + outcome);
    }

    public static void main(String[] args) throws Exception {
        List<MapToken> signed = List.of(
                new MapToken("r", MapToken.Audience.PUBLIC, null, List.of(), -1, false, false, false, List.of(), null, 0,
                        NOW + 60),
                new MapToken("r", MapToken.Audience.OWNER, "bob", List.of("Bob", "Bob Two"), -1, false, false, false,
                        List.of(), List.of("Bob"), "sess1", 999_000_000L, NOW + 120),
                new MapToken("r", MapToken.Audience.STAFF, "mod", List.of("Mod Al"), 3, true, false, true,
                        List.of("*"), List.of(), "sess2", 5, NOW + 150),
                new MapToken("r", MapToken.Audience.STAFF, "mod", List.of(), 1, false, true, false,
                        List.of("Zed", "x y"), List.of("Mod Al"), "s", 0, NOW),
                new MapToken("r", MapToken.Audience.SITE, null, List.of(), -1, false, false, false, List.of(), null, 0,
                        NOW + 1),
                new MapToken("other", MapToken.Audience.PUBLIC, null, List.of(), -1, false, false, false, List.of(), null,
                        0, NOW + 1),
                new MapToken("r", MapToken.Audience.PUBLIC, null, List.of(), -1, false, false, false, List.of(), null, 0,
                        NOW - 1),
                new MapToken("r", MapToken.Audience.PUBLIC, null, List.of(), -1, false, false, false, List.of(), null, 0,
                        NOW + 151),
                new MapToken("r", MapToken.Audience.OWNER, null, List.of("A"), -1, false, false, false, List.of(), null,
                        0, NOW + 10),
                new MapToken("r", MapToken.Audience.PUBLIC, "x\u00e9\"\\", List.of("\u4e2d"), -1, false, false, false,
                        List.of(), null, 0, NOW + 10),
                new MapToken("r", MapToken.Audience.OWNER, "o", List.of(), -1, false, false, false, List.of(),
                        List.of("A"), null, 0, NOW + 10));
        List<String> tokens = new ArrayList<>();
        for (MapToken t : signed) {
            for (long id : new long[] {7, 9}) {
                String s = MapToken.sign(t, id, id == 7 ? K7 : K9, M);
                System.out.println("fields\t" + id + "\t" + fields(t));
                System.out.println("sign\t" + s);
                tokens.add(s);
            }
        }
        for (String s : tokens) {
            verify(s);
        }
        String good = tokens.get(2);
        String[] p = good.split("\\.");
        List<String> odd = new ArrayList<>(List.of(
                "", "m1", "m1.", "m1.7", "m1.7.", "m1.7..", "x1.7.a.b", "m1.7.a.b.c", "m1.x.a.b", "m1.8." + p[2] + "." + p[3],
                "m1.+7." + p[2] + "." + p[3], "m1.07." + p[2] + "." + p[3], "m1.-7." + p[2] + "." + p[3],
                "m1.99999999999999999999." + p[2] + "." + p[3], "m1.7." + p[2] + "." + p[3] + "A",
                "m1.7." + p[2] + "A." + p[3], "m1.7." + p[2] + "." + p[3] + "=", "m1.7." + p[2] + "." + p[3].substring(1),
                "m1.7." + p[2] + "." + "!" + p[3].substring(1), "m1.9." + p[2] + "." + p[3], "m1.\u0667." + p[2] + "." + p[3],
                "m1.7." + p[2] + "." + p[3] + "x".repeat(9000)));
        odd.add(raw("{\"r\":\"r\",\"a\":\"nobody\",\"e\":" + NOW + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"public\",\"e\":\"" + NOW + "\"}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"public\",\"e\":" + NOW + ".9}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"public\"}", 7, K7));
        odd.add(raw("not json", 7, K7));
        odd.add(raw("", 7, K7));
        odd.add(raw("[1,2]", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"owner\",\"l\":\"x\",\"c\":[1,true,null,\"y\"],\"e\":" + NOW + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"owner\",\"l\":\"x\",\"c\":[[1]],\"e\":" + NOW + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"owner\",\"l\":[],\"e\":" + NOW + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"owner\",\"l\":null,\"e\":" + NOW + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"staff\",\"l\":7,\"g\":\"3\",\"rd\":[1,\"true\",0],\"e\":" + NOW + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"staff\",\"l\":7,\"g\":3.9,\"rd\":{\"0\":true},\"f\":\"*\",\"e\":" + NOW + "}", 7, K7));
        odd.add(raw("{\"r\":5,\"a\":\"public\",\"e\":" + NOW + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"public\",\"s\":\"q\",\"k\":\"12\",\"ctl\":[\"A\"],\"e\":" + NOW + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"public\",\"e\":" + NOW + ",\"e\":" + (NOW - 5) + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"public\",\"e\":" + (NOW + 150) + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"public\",\"e\":" + (NOW + 151) + "}", 7, K7));
        odd.add(raw("{\"r\":\"r\",\"a\":\"public\",\"e\":99999999999999999999}", 7, K7));
        for (String s : odd) {
            verify(s);
        }
    }
}
