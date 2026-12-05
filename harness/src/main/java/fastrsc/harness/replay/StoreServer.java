package fastrsc.harness.replay;

import fastrsc.harness.deployment.LocalPostgres;
import java.io.IOException;
import java.nio.file.Path;
import java.util.List;
import java.util.jar.JarFile;
import java.util.jar.Manifest;

/**
 * The Postgres server a target's embedded worlds keep their rows on, one for every replay in this JVM: a jar that needs
 * one says so in its manifest ({@value #ATTRIBUTE}{@code : postgres}), and each of its worlds makes a scratch database
 * of its own there. The server is named to the targets through system properties, which every class loader reads
 * alike (fastrsc's {@code Embedded.STORE_PROPERTY} and {@code STORE_USER_PROPERTY}).
 */
public final class StoreServer implements AutoCloseable {

    public static final String ATTRIBUTE = "Embedded-Store";
    static final String HOST_PROPERTY = "fastrsc.store.host";
    static final String USER_PROPERTY = "fastrsc.store.user";

    private final LocalPostgres postgres;

    private StoreServer(LocalPostgres postgres) {
        this.postgres = postgres;
    }

    /** An embedded Postgres when any of {@code jars} asks for one, with the targets pointed at it; else null. */
    public static StoreServer forJars(List<Path> jars) throws IOException {
        boolean wanted = false;
        for (Path jar : jars) {
            wanted |= "postgres".equals(store(jar));
        }
        if (!wanted) {
            return null;
        }
        LocalPostgres pg = LocalPostgres.start();
        System.setProperty(HOST_PROPERTY, pg.host());
        System.setProperty(USER_PROPERTY, pg.user());
        return new StoreServer(pg);
    }

    /** The store {@code jar}'s manifest asks its host for, or null. */
    static String store(Path jar) throws IOException {
        try (JarFile f = new JarFile(jar.toFile(), false)) {
            Manifest m = f.getManifest();
            String v = m == null ? null : m.getMainAttributes().getValue(ATTRIBUTE);
            return v == null ? null : v.trim();
        }
    }

    public String url() {
        return postgres.url();
    }

    @Override
    public void close() {
        System.clearProperty(HOST_PROPERTY);
        System.clearProperty(USER_PROPERTY);
        postgres.close();
    }
}
