package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.world.config.ConfSettings;
import java.io.File;
import java.lang.management.ManagementFactory;
import java.lang.management.MemoryPoolMXBean;
import java.lang.ref.WeakReference;
import java.lang.reflect.Method;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The JVM's memory reader listens to the collectors' beans, which live as long as the JVM: its feeds share one while any
 * is open, and the last to close takes the listeners off them. So a replay that loads the server in a class loader of
 * its own, its world's feed on, leaves nothing of that loader reachable once the feed is closed, and 150 of them in one
 * JVM keep the metaspace bounded.
 */
class JvmMemoryLoadersTest {

    @Test
    void one_hundred_and_fifty_fresh_loaders_reading_the_jvms_memory_are_all_let_go() throws Exception {
        URL[] classPath = classPath();
        MemoryPoolMXBean metaspace = ManagementFactory.getMemoryPoolMXBeans().stream().filter(p -> p.getName().equals("Metaspace"))
                .findFirst().orElseThrow();
        collect();
        long before = metaspace.getUsage().getUsed();
        List<WeakReference<ClassLoader>> loaders = new ArrayList<>();
        for (int i = 0; i < 150; i++) {
            loaders.add(new WeakReference<>(twoFeedsRead(classPath, i)));
        }
        int left = loaders.size();
        for (int k = 0; k < 20 && left > 0; k++) {
            collect();
            left = (int) loaders.stream().filter(r -> r.get() != null).count();
        }
        assertEquals(0, left, "loaders still reachable of 150");
        long grown = metaspace.getUsage().getUsed() - before;
        assertTrue(grown < 16L << 20, "the metaspace grew by " + (grown >> 20) + " MB over 150 loaders");
    }

    /** A world's feed of each of a JVM's two worlds, in a loader of their own: each takes the reader, reads, gives it back. */
    private static ClassLoader twoFeedsRead(URL[] classPath, int i) throws Exception {
        URLClassLoader loader = new URLClassLoader("replay-" + i, classPath, ClassLoader.getPlatformClassLoader());
        Class<?> c = Class.forName(JvmMemory.class.getName(), true, loader);
        Method acquire = c.getDeclaredMethod("acquire");
        Method release = c.getDeclaredMethod("release", c);
        Method read = c.getDeclaredMethod("read", long[].class);
        acquire.setAccessible(true);
        release.setAccessible(true);
        read.setAccessible(true);
        Object one = acquire.invoke(null);
        Object two = acquire.invoke(null);
        read.invoke(one, (Object) new long[5]);
        release.invoke(null, one);
        read.invoke(two, (Object) new long[5]);
        release.invoke(null, two);
        return loader;
    }

    /** A world's recorder holds the reader from its making; the feed's close gives it back. */
    @Test
    void a_feeds_close_gives_back_its_recorders_reader(@TempDir Path dir) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Path token = Files.writeString(dir.resolve("token"), "0123456789abcdef0123456789abcdef-feed\n");
        FeedSettings settings = FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "127.0.0.1:0", "world_feed_token_file",
                token.toString()))).orElseThrow();
        int users = JvmMemory.users();
        WorldFeed feed = WorldFeed.open(settings, new WorldFeed.Identity(7, "authentic", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {});
        feed.recorder(world);
        assertEquals(users + 1, JvmMemory.users());
        feed.close();
        assertEquals(users, JvmMemory.users());
    }

    private static URL[] classPath() throws Exception {
        List<URL> out = new ArrayList<>();
        for (String e : System.getProperty("java.class.path").split(File.pathSeparator)) {
            out.add(Path.of(e).toUri().toURL());
        }
        return out.toArray(URL[]::new);
    }

    private static void collect() throws InterruptedException {
        System.gc();
        Thread.sleep(20);
    }
}
