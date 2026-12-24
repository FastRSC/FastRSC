package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.RsaKeys;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.reflect.Array;
import java.lang.reflect.RecordComponent;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyFactory;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.RSAPrivateKeySpec;
import java.security.spec.RSAPublicKeySpec;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;

/**
 * What the tests that write the Rust protocol layer's vectors share ({@code rust/server/tests/vectors/protocol}): a
 * value's text, the same for a record of either direction and for what the Rust tests make of theirs; the key pair the
 * security blocks are under; and the files' check, each held to its frozen copy, what this code makes always written
 * to {@code build/vectors-made/protocol}, to copy over the files when they are meant to change.
 *
 * <p>A value's text: an int, a long or a boolean as Java prints it; a string in double quotes, a quote and a backslash
 * after a backslash, any character outside 0x20 to 0x7e as {@code \}{@code uXXXX}; bytes as {@code x} and their hex;
 * null as {@code null}; an enum constant by its name; an array or a list in brackets, its values comma-separated; a
 * record as its simple name and its components' values in parentheses, in their order.
 */
public final class ProtocolVectors {

    private ProtocolVectors() {}

    private static final Path FROZEN = Path.of("../rust/server/tests/vectors/protocol");
    private static final Path MADE = Path.of("build/vectors-made/protocol");
    private static final HexFormat HEX = HexFormat.of();

    /** The pair the vectors' security blocks are enciphered under: a test's own, of 512 bits. */
    public static final BigInteger MODULUS = new BigInteger("916819421909830261341284430971450873880556851157737125017475290037511711393930542051"
            + "4216227605359626664964699572177036027722395435560292042753500052436129");
    public static final BigInteger EXPONENT = BigInteger.valueOf(65537);
    public static final BigInteger PRIVATE_EXPONENT = new BigInteger("47128689907564080861691153386632297008044432547496843011907357746118577"
            + "36110819698706628137081258189357260826731164309706134434926062636382976310995252645");

    public static RsaKeys keys() {
        try {
            KeyFactory f = KeyFactory.getInstance("RSA");
            return new RsaKeys((RSAPublicKey) f.generatePublic(new RSAPublicKeySpec(MODULUS, EXPONENT)),
                    (RSAPrivateKey) f.generatePrivate(new RSAPrivateKeySpec(MODULUS, PRIVATE_EXPONENT)));
        } catch (java.security.GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Holds {@code name} to its frozen copy, which is gzipped as {@code name.gz}: the texts are compared, not the files. */
    public static void check(String name, CharSequence out) throws IOException {
        byte[] made = out.toString().getBytes(StandardCharsets.UTF_8);
        Path now = Files.createDirectories(MADE).resolve(name + ".gz");
        try (OutputStream to = new GZIPOutputStream(Files.newOutputStream(now))) {
            to.write(made);
        }
        Path frozen = FROZEN.resolve(name + ".gz");
        assertTrue(Files.isRegularFile(frozen), frozen + " is missing: " + now + " is what this code makes");
        byte[] held;
        try (InputStream from = new GZIPInputStream(Files.newInputStream(frozen))) {
            held = from.readAllBytes();
        }
        assertTrue(Arrays.equals(made, held), frozen + " is not what this code makes now, " + now);
    }

    public static String hex(byte[] b) {
        return b.length == 0 ? "-" : HEX.formatHex(b);
    }

    public static String quote(String s) {
        StringBuilder out = new StringBuilder(s.length() + 2).append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '"' || c == '\\') {
                out.append('\\').append(c);
            } else if (c < 0x20 || c > 0x7e) {
                out.append(String.format("\\u%04x", (int) c));
            } else {
                out.append(c);
            }
        }
        return out.append('"').toString();
    }

    /** A value's text. */
    public static String text(Object v) {
        StringBuilder out = new StringBuilder();
        text(out, v);
        return out.toString();
    }

    private static void text(StringBuilder out, Object v) {
        if (v == null) {
            out.append("null");
        } else if (v instanceof String s) {
            out.append(quote(s));
        } else if (v instanceof Enum<?> e) {
            out.append(e.name());
        } else if (v instanceof byte[] b) {
            out.append('x').append(HEX.formatHex(b));
        } else if (v.getClass().isArray()) {
            out.append('[');
            for (int i = 0, n = Array.getLength(v); i < n; i++) {
                if (i > 0) {
                    out.append(',');
                }
                text(out, Array.get(v, i));
            }
            out.append(']');
        } else if (v instanceof List<?> l) {
            out.append('[');
            for (int i = 0; i < l.size(); i++) {
                if (i > 0) {
                    out.append(',');
                }
                text(out, l.get(i));
            }
            out.append(']');
        } else if (v instanceof Record r) {
            out.append(r.getClass().getSimpleName()).append('(');
            RecordComponent[] cs = r.getClass().getRecordComponents();
            for (int i = 0; i < cs.length; i++) {
                if (i > 0) {
                    out.append(',');
                }
                try {
                    text(out, cs[i].getAccessor().invoke(r));
                } catch (ReflectiveOperationException e) {
                    throw new IllegalStateException(e);
                }
            }
            out.append(')');
        } else if (v instanceof Integer || v instanceof Long || v instanceof Boolean || v instanceof Byte || v instanceof Short) {
            out.append(v);
        } else {
            throw new IllegalArgumentException("no text for a " + v.getClass());
        }
    }

    /** What a throw is in a vector: {@code !} and the exception's class; its message too for the protocol layer's own. */
    public static String thrown(RuntimeException e) {
        return e instanceof MalformedPacket ? "!" + e.getClass().getName() + ": " + e.getMessage() : "!" + e.getClass().getName();
    }
}
