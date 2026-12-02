package fastrsc.launcher;

import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.AclEntry;
import java.nio.file.attribute.AclEntryPermission;
import java.nio.file.attribute.AclEntryType;
import java.nio.file.attribute.AclFileAttributeView;
import java.nio.file.attribute.PosixFilePermissions;
import java.nio.file.attribute.UserPrincipal;
import java.util.EnumSet;
import java.util.List;
import java.util.Properties;

/**
 * The machine token on disk (docs/launcher.md §5.1): one site's token, the machine's id and label, in a properties file
 * only its owner can read. On a POSIX system the directory is 0700 and the file 0600; on Windows the file's ACL names its
 * owner alone. A write goes to a new file in the same directory, made private before the token is in it, then moved over
 * the old one.
 */
final class MachineStore {

    /** A machine signed in: the site it is signed in to, its token, id and label. */
    record Machine(String site, String token, long id, String label) {}

    private final Path file;

    MachineStore(Path file) {
        this.file = file;
    }

    /** The machine signed in to {@code site}; null for none, or one of another site. */
    Machine load(String site) throws IOException {
        if (!Files.isRegularFile(file)) {
            return null;
        }
        Properties p = new Properties();
        try (Reader r = Files.newBufferedReader(file, StandardCharsets.UTF_8)) {
            p.load(r);
        }
        String s = p.getProperty("site");
        String token = p.getProperty("token");
        if (s == null || !s.equals(site) || token == null || token.isEmpty()) {
            return null;
        }
        long id;
        try {
            id = Long.parseLong(p.getProperty("machine", "0"));
        } catch (NumberFormatException e) {
            id = 0;
        }
        return new Machine(s, token, id, p.getProperty("label", ""));
    }

    void save(Machine m) throws IOException {
        Path dir = file.getParent();
        Files.createDirectories(dir);
        ownerOnly(dir, true);
        Path tmp = Files.createTempFile(dir, ".launcher", ".tmp");
        try {
            ownerOnly(tmp, false);
            Properties p = new Properties();
            p.setProperty("site", m.site());
            p.setProperty("token", m.token());
            p.setProperty("machine", String.valueOf(m.id()));
            p.setProperty("label", m.label());
            try (Writer w = Files.newBufferedWriter(tmp, StandardCharsets.UTF_8)) {
                p.store(w, "fastrsc launcher: this machine's sign-in. Keep it private.");
            }
            try {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
            }
        } finally {
            Files.deleteIfExists(tmp);
        }
    }

    void clear() throws IOException {
        Files.deleteIfExists(file);
    }

    /** {@code path} readable and writable by its owner alone (and enterable, for a directory). */
    static void ownerOnly(Path path, boolean directory) throws IOException {
        if (FileSystems.getDefault().supportedFileAttributeViews().contains("posix")) {
            Files.setPosixFilePermissions(path, PosixFilePermissions.fromString(directory ? "rwx------" : "rw-------"));
            return;
        }
        AclFileAttributeView acl = Files.getFileAttributeView(path, AclFileAttributeView.class);
        if (acl == null) {
            return;
        }
        UserPrincipal owner = Files.getOwner(path);
        AclEntry entry = AclEntry.newBuilder()
                .setType(AclEntryType.ALLOW)
                .setPrincipal(owner)
                .setPermissions(EnumSet.allOf(AclEntryPermission.class))
                .build();
        acl.setAcl(List.of(entry));
    }
}
