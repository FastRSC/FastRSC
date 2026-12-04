package fastrsc.server.protocol;

import java.io.OutputStream;
import java.io.PrintStream;
import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/**
 * The reference server's jar in a class loader of its own, its protocol classes driven by reflection: the
 * parsers, the generator, the codec and the ciphers, none of the server booted. The player the parsers read is
 * allocated bare, with only what they read set: logged in or not, no duel, the three world flags.
 */
public final class Reference implements AutoCloseable {

    /**
     * The reference jar the differential tests compare against ({@code -Pserver.referenceJar}, else the build's default
     * path); null when there is none, which only the default may be: a named jar that is missing fails the task first.
     */
    public static Path jar() {
        String jar = System.getProperty("server.referenceJar", "");
        if (jar.isEmpty() || !Files.exists(Path.of(jar))) {
            return null;
        }
        if (!Files.isRegularFile(Path.of(jar))) {
            throw new IllegalStateException("server.referenceJar names " + jar + ", which is not a file");
        }
        return Path.of(jar);
    }

    private final URLClassLoader loader;

    /**
     * The jar's classes, the server's initialized: its static setup points {@code System.out} and {@code System.err} at
     * its logger, so they are put back, and {@code err} silenced while the reference runs, for the stack traces its
     * parsers print and recover from.
     */
    public Reference(Path jar) throws Exception {
        this.loader = new URLClassLoader(new URL[] {jar.toUri().toURL()}, ClassLoader.getPlatformClassLoader());
        PrintStream out = System.out;
        PrintStream err = System.err;
        Class.forName("com.openrsc.server.Server", true, loader);
        System.setOut(out);
        System.setErr(new PrintStream(OutputStream.nullOutputStream()));
        this.err = err;
    }

    private final PrintStream err;

    @Override
    public void close() throws java.io.IOException {
        System.setErr(err);
        loader.close();
    }

    public Class<?> type(String name) {
        try {
            return Class.forName(name, true, loader);
        } catch (ClassNotFoundException e) {
            throw new IllegalStateException(e);
        }
    }

    /** A public constructor of {@code cls} taking these arguments. */
    public Object make(String cls, Object... args) {
        Class<?> c = type(cls);
        for (Constructor<?> k : c.getConstructors()) {
            if (fits(k.getParameterTypes(), args)) {
                try {
                    return k.newInstance(args);
                } catch (InvocationTargetException e) {
                    throw unwrap(e);
                } catch (ReflectiveOperationException e) {
                    throw new IllegalStateException(e);
                }
            }
        }
        throw new IllegalArgumentException("no constructor of " + cls + " for " + args.length + " arguments");
    }

    /** An instance of {@code cls} with no constructor run: every field its default. */
    public Object bare(String cls) {
        try {
            Class<?> factory = Class.forName("sun.reflect.ReflectionFactory");
            Object f = factory.getMethod("getReflectionFactory").invoke(null);
            Constructor<?> k = (Constructor<?>) factory.getMethod("newConstructorForSerialization", Class.class, Constructor.class)
                    .invoke(f, type(cls), Object.class.getDeclaredConstructor());
            return k.newInstance();
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    public Object enumValue(String cls, String name) {
        for (Object v : type(cls).getEnumConstants()) {
            if (((Enum<?>) v).name().equals(name)) {
                return v;
            }
        }
        throw new IllegalArgumentException(cls + "." + name);
    }

    /** {@code Unpooled.wrappedBuffer}: capacity the array's length, read from its start. */
    public Object buffer(byte[] b) {
        return callStatic("io.netty.buffer.Unpooled", "wrappedBuffer", (Object) b);
    }

    public static byte[] readable(Object byteBuf) {
        int n = (int) call(byteBuf, "readableBytes");
        byte[] out = new byte[n];
        call(byteBuf, "getBytes", call(byteBuf, "readerIndex"), out);
        return out;
    }

    /**
     * The packet upstream's decoder hands a 235 client's frame to the parser (RSCProtocolDecoder.java:158-224): below
     * 160 its buffer holds the opcode byte too, read past, so {@code getLength} is one more than the payload.
     */
    public Object packet235(int opcode, byte[] payload) {
        if (payload.length + 1 < 160) {
            byte[] withOpcode = new byte[payload.length + 1];
            withOpcode[0] = (byte) opcode;
            System.arraycopy(payload, 0, withOpcode, 1, payload.length);
            Object buf = buffer(withOpcode);
            call(buf, "readByte");
            return make("com.openrsc.server.net.Packet", opcode, buf);
        }
        return make("com.openrsc.server.net.Packet", opcode, buffer(payload.clone()));
    }

    /** A custom client's packet as its decoder hands it on: the payload alone. */
    public Object packetCustom(int opcode, byte[] payload) {
        return make("com.openrsc.server.net.Packet", opcode, buffer(payload.clone()));
    }

    /** A player as the parsers read it: logged in or not, no duel, the world's notes, drop-X and equipment-tab flags. */
    public Object player(boolean loggedIn, boolean bankNotes, boolean dropX, boolean equipmentTab) {
        Object config = bare("com.openrsc.server.ServerConfiguration");
        set(config, "WANT_BANK_NOTES", bankNotes);
        set(config, "WANT_DROP_X", dropX);
        set(config, "WANT_EQUIPMENT_TAB", equipmentTab);
        Object server = bare("com.openrsc.server.Server");
        set(server, "config", config);
        Object world = bare("com.openrsc.server.model.world.World");
        set(world, "server", server);
        Object player = bare("com.openrsc.server.model.entity.player.Player");
        set(player, "world", world);
        set(player, "loggedIn", loggedIn);
        set(player, "duel", bare("com.openrsc.server.model.entity.player.Duel"));
        return player;
    }

    public static Field field(Class<?> c, String name) {
        for (Class<?> k = c; k != null; k = k.getSuperclass()) {
            try {
                Field f = k.getDeclaredField(name);
                f.setAccessible(true);
                return f;
            } catch (NoSuchFieldException e) {
                // the superclass, then
            }
        }
        throw new IllegalArgumentException(c.getName() + " has no field " + name);
    }

    public static Object get(Object o, String name) {
        try {
            return field(o.getClass(), name).get(o);
        } catch (IllegalAccessException e) {
            throw new IllegalStateException(e);
        }
    }

    public static void set(Object o, String name, Object value) {
        try {
            field(o.getClass(), name).set(o, value);
        } catch (IllegalAccessException e) {
            throw new IllegalStateException(e);
        }
    }

    public static void setStatic(Class<?> c, String name, Object value) {
        try {
            field(c, name).set(null, value);
        } catch (IllegalAccessException e) {
            throw new IllegalStateException(e);
        }
    }

    public static Object call(Object target, String method, Object... args) {
        return invoke(target.getClass(), target, method, args);
    }

    public Object callStatic(String cls, String method, Object... args) {
        return invoke(type(cls), null, method, args);
    }

    private static Object invoke(Class<?> c, Object target, String name, Object[] args) {
        for (Class<?> k = c; k != null; k = k.getSuperclass()) {
            for (Method m : k.getDeclaredMethods()) {
                if (m.getName().equals(name) && (target != null || Modifier.isStatic(m.getModifiers())) && fits(m.getParameterTypes(), args)) {
                    try {
                        m.setAccessible(true);
                        return m.invoke(target, args);
                    } catch (InvocationTargetException e) {
                        throw unwrap(e);
                    } catch (IllegalAccessException e) {
                        throw new IllegalStateException(e);
                    }
                }
            }
        }
        throw new IllegalArgumentException("no method " + name + " of " + c.getName() + " for " + args.length + " arguments");
    }

    private static boolean fits(Class<?>[] types, Object[] args) {
        if (types.length != args.length) {
            return false;
        }
        for (int i = 0; i < types.length; i++) {
            Class<?> t = box(types[i]);
            if (args[i] != null && !t.isInstance(args[i])) {
                return false;
            }
            if (args[i] == null && types[i].isPrimitive()) {
                return false;
            }
        }
        return true;
    }

    private static Class<?> box(Class<?> t) {
        if (!t.isPrimitive()) {
            return t;
        }
        return switch (t.getName()) {
            case "int" -> Integer.class;
            case "boolean" -> Boolean.class;
            case "byte" -> Byte.class;
            case "short" -> Short.class;
            case "long" -> Long.class;
            case "char" -> Character.class;
            case "float" -> Float.class;
            default -> Double.class;
        };
    }

    /** What a reference call threw, as the reference threw it. */
    public static final class Thrown extends RuntimeException {
        Thrown(Throwable cause) {
            super(cause.toString(), cause);
        }
    }

    private static RuntimeException unwrap(InvocationTargetException e) {
        return new Thrown(e.getCause());
    }

    /**
     * Where two values differ, field by field through the reference's own classes, lists and arrays, but for the
     * fields named in {@code ignored}; empty when they are equal.
     */
    public static List<String> differences(Object a, Object b, java.util.Set<String> ignored) {
        List<String> out = new ArrayList<>();
        compare("", a, b, ignored, out);
        return out;
    }

    private static void compare(String path, Object a, Object b, java.util.Set<String> ignored, List<String> out) {
        if (a == null || b == null) {
            if (a != b) {
                out.add(path + ": " + show(a) + " vs " + show(b));
            }
            return;
        }
        if (a.getClass() != b.getClass()) {
            out.add(path + ": " + a.getClass().getName() + " vs " + b.getClass().getName());
            return;
        }
        if (a.getClass().isArray()) {
            int n = Array.getLength(a);
            if (n != Array.getLength(b)) {
                out.add(path + ": length " + n + " vs " + Array.getLength(b));
                return;
            }
            for (int i = 0; i < n; i++) {
                compare(path + "[" + i + "]", Array.get(a, i), Array.get(b, i), ignored, out);
            }
            return;
        }
        if (a instanceof List<?> la) {
            List<?> lb = (List<?>) b;
            if (la.size() != lb.size()) {
                out.add(path + ": size " + la.size() + " vs " + lb.size());
                return;
            }
            for (int i = 0; i < la.size(); i++) {
                compare(path + "[" + i + "]", la.get(i), lb.get(i), ignored, out);
            }
            return;
        }
        if (a.getClass().getName().startsWith("com.openrsc.") && !a.getClass().isEnum()) {
            for (Class<?> k = a.getClass(); k != null && k != Object.class; k = k.getSuperclass()) {
                for (Field f : k.getDeclaredFields()) {
                    if (Modifier.isStatic(f.getModifiers()) || ignored.contains(k.getSimpleName() + "." + f.getName())) {
                        continue;
                    }
                    f.setAccessible(true);
                    try {
                        compare(path + "." + f.getName(), f.get(a), f.get(b), ignored, out);
                    } catch (IllegalAccessException e) {
                        throw new IllegalStateException(e);
                    }
                }
            }
            return;
        }
        if (!Objects.equals(a, b)) {
            out.add(path + ": " + show(a) + " vs " + show(b));
        }
    }

    private static String show(Object o) {
        return o instanceof String s ? '"' + s + '"' : String.valueOf(o);
    }
}
