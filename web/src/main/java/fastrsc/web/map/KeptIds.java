package fastrsc.web.map;

import java.io.IOException;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import tools.jackson.core.JacksonException;
import tools.jackson.databind.ObjectMapper;

/**
 * The public ids of the logins in the worlds as a stopping service leaves them for the next, so a viewer's selection
 * outlives a restart of the map: the id state ({@link PublicIds.State}) and, per world, each login's feed key, id and
 * name hashed with {@code salt} (hex). A file of it is the next service's to read once and delete; one older than
 * {@link #KEPT_MS} is not taken back, since the longer the gap the likelier a login under the same name at the same
 * index is another.
 *
 * @param savedMs when it was saved, epoch ms
 */
record KeptIds(long savedMs, PublicIds.State ids, String salt, Map<Integer, List<ScopedPool.Kept>> worlds) {

    private static final Logger LOG = LoggerFactory.getLogger(KeptIds.class);

    /** How long after its saving a file is taken back: a restart's few seconds, with room. */
    static final long KEPT_MS = 5 * 60_000;

    /** These logins' ids with {@code ids} the id state, one taken after them: the state only moves on. */
    KeptIds withIds(PublicIds.State ids) {
        return new KeptIds(savedMs, ids, salt, worlds);
    }

    /** Writes {@code file} whole or not at all, readable by its owner alone. */
    void save(Path file, ObjectMapper mapper) throws IOException {
        Path dir = file.toAbsolutePath().getParent();
        Files.createDirectories(dir);
        Path tmp = Files.createTempFile(dir, file.getFileName().toString(), ".tmp");
        try {
            try {
                Files.setPosixFilePermissions(tmp, PosixFilePermissions.fromString("rw-------"));
            } catch (UnsupportedOperationException e) {
                // A file system without POSIX permissions keeps the directory's.
            }
            Files.write(tmp, mapper.writeValueAsBytes(this));
            try {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
            }
        } finally {
            Files.deleteIfExists(tmp);
        }
    }

    /**
     * {@code file}'s ids, deleting it: null when there is none, it is older than {@link #KEPT_MS} at {@code nowMs}, or
     * it does not read.
     */
    static @Nullable KeptIds take(Path file, ObjectMapper mapper, long nowMs) {
        if (Files.isDirectory(file.toAbsolutePath().getParent())) {
            sweep(file);
        }
        if (!Files.isRegularFile(file)) {
            return null;
        }
        try {
            KeptIds k = mapper.readValue(Files.readAllBytes(file), KeptIds.class);
            if (!k.whole()) {
                throw new IllegalArgumentException("a part missing");
            }
            if (k.savedMs() > nowMs || nowMs - k.savedMs() > KEPT_MS) {
                LOG.info(
                        "public ids saved at {} are too old to take back; every login is given a new one", k.savedMs());
                return null;
            }
            return k;
        } catch (IOException | JacksonException | IllegalArgumentException e) {
            LOG.warn("public ids in {} do not read; every login is given a new one", file, e);
            return null;
        } finally {
            try {
                Files.deleteIfExists(file);
            } catch (IOException e) {
                LOG.warn("public ids in {} could not be deleted", file, e);
            }
        }
    }

    /** Deletes what a service stopped while writing {@code file} left of it. */
    static void sweep(Path file) {
        Path dir = file.toAbsolutePath().getParent();
        String name = file.getFileName().toString();
        try (var left = Files.newDirectoryStream(dir, p -> {
            String n = p.getFileName().toString();
            return n.startsWith(name) && n.endsWith(".tmp");
        })) {
            for (Path p : left) {
                Files.deleteIfExists(p);
            }
        } catch (IOException e) {
            LOG.warn("what a stopped service left beside {} could not be deleted", file, e);
        }
    }

    /** Whether every part a file of it holds was read, the salt hex, each world's list there. */
    @SuppressWarnings("ConstantConditions")
    private boolean whole() {
        if (ids == null || salt == null || worlds == null || !salt.matches("([0-9a-f]{2})+")) {
            return false;
        }
        for (List<ScopedPool.Kept> k : worlds.values()) {
            if (k == null || k.stream().anyMatch(x -> x == null || x.nameHash() == null)) {
                return false;
            }
        }
        return true;
    }
}
