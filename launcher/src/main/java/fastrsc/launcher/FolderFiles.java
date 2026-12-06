package fastrsc.launcher;

import fastrsc.server.login.RsaKeys;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The two files the launcher owns in {@code ~/FastRSC}, each rewritten whenever its content differs, edits and all.
 * {@link Places#README_FILE}: how a client, a bot or a script of the user's uses the launcher, for a person or a coding
 * agent, the same on every machine. {@link Places#LAUNCHER_FILE}: this machine's values the readme refers to (the
 * realms' ports and folders, the token's file, the login key, the version), as JSON, which a script and an agent both
 * read with no library. Neither holds the token.
 */
final class FolderFiles {

    private FolderFiles() {}

    /** The readme's text, the resource the launcher writes as it is. */
    static final String README = "folder-readme.md";

    static byte[] readme() throws IOException {
        return resource(README);
    }

    /**
     * A realm as the values file gives it: its key, whether its worlds take the authentic clients, its port, and whether
     * the launcher that wrote the file holds that port.
     */
    record Realm(String key, boolean authentic, int port, boolean listening) {}

    /** The values file's text. */
    static String values(String version, Path folders, Path tokenFile, RsaKeys rsa, List<Realm> realms) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("_written_by", "the FastRSC launcher, at each start and whenever a value changes: edits are replaced."
                + " " + Places.README_FILE + " beside it says what each value is.");
        o.put("launcher_version", version);
        o.put("folder", folders.toAbsolutePath().normalize().toString());
        o.put("token_file", tokenFile.toAbsolutePath().normalize().toString());
        o.put("host", ClientConfigs.HOST);
        o.put("rsa_exponent", rsa.exponent().toString());
        o.put("rsa_modulus", rsa.modulus().toString());
        List<Object> list = new java.util.ArrayList<>();
        for (Realm r : realms) {
            String key = r.key().toLowerCase(Locale.ROOT);
            Map<String, Object> m = new LinkedHashMap<>();
            m.put("key", key);
            m.put("name", key.isEmpty() ? key : key.substring(0, 1).toUpperCase(Locale.ROOT) + key.substring(1));
            m.put("folder", Places.realmFolder(key));
            m.put("port", (long) r.port());
            m.put("listening", r.listening());
            m.put("api", "http://" + ClientConfigs.HOST + ":" + r.port());
            m.put("authentic_clients", r.authentic());
            list.add(m);
        }
        o.put("realms", list);
        return Json.pretty(o) + "\n";
    }

    /** {@code b} written over {@code f} unless it holds that already: whether it was. */
    static boolean writeChanged(Path f, byte[] b) throws IOException {
        if (Files.isRegularFile(f) && java.util.Arrays.equals(Files.readAllBytes(f), b)) {
            return false;
        }
        write(f, b);
        return true;
    }

    private static byte[] resource(String name) throws IOException {
        try (InputStream in = FolderFiles.class.getResourceAsStream(name)) {
            if (in == null) {
                throw new IOException(name + " is not in the launcher");
            }
            return in.readAllBytes();
        }
    }

    /** {@code b} over {@code f} at once, by a temporary file beside it moved over. */
    private static void write(Path f, byte[] b) throws IOException {
        Path dir = Files.createDirectories(f.toAbsolutePath().getParent());
        Path tmp = Files.createTempFile(dir, ".launcher", ".tmp");
        try {
            Files.write(tmp, b);
            try {
                Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING);
            }
        } finally {
            Files.deleteIfExists(tmp);
        }
    }
}
