package bot;

import java.io.DataInputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

/**
 * The folder of the user's own files: the fastrsc launcher's {@code fastrsc.folder}, which its run
 * script sets to the folder it is in, else the working directory. Account files are in its {@code
 * accounts}, scripts of the user's own in its {@code scripts}: sources ({@code .java}, compiled
 * here by the Java IdleRSC runs on), compiled classes in their packages' folders ({@code
 * scripts/scripting/idlescript/My.class}), or jars of them. They are read once, at start ({@link
 * #define}), and defined in IdleRSC's own class loader, in the installed scripts' packages, so a
 * user's script reaches what a stock one does, package-private members included, and one named as
 * an installed script is used in its place. A loader defines a class once, so an edit takes at the
 * next start. What one session writes for itself (its cache, logs, the sleep word) stays in the
 * working directory.
 */
public final class UserFolder {
  public static final Path PATH = Paths.get(System.getProperty("fastrsc.folder", ""));
  public static final Path ACCOUNTS = PATH.resolve("accounts");
  public static final Path SCRIPTS = PATH.resolve("scripts");

  /** The launcher's login file in the folder: the world's address, the token's file. */
  public static final Path LOGIN_FILE = PATH.resolve("fastrsc-login.txt");

  /**
   * Where the sources are compiled: {@code .compiled/<sha256>}, the SHA-256 of the sources, the
   * classpath and the Java's version, so sources as they were are not compiled again, and two
   * sessions starting at once each compile apart, the first to finish kept.
   */
  private static final Path COMPILED = PATH.resolve(".compiled");

  private static List<Class<?>> defined = List.of();

  private UserFolder() {}

  /**
   * The launcher's token, read from the file the login file names ({@code token-file}) at each call,
   * so a renewed one is used; null when there is none. FastRSC's worlds take no other password.
   */
  public static String token() {
    try {
      if (!Files.isRegularFile(LOGIN_FILE)) return null;
      for (String line : Files.readAllLines(LOGIN_FILE, StandardCharsets.UTF_8)) {
        int eq = line.indexOf('=');
        if (!line.startsWith("#") && eq > 0 && line.substring(0, eq).trim().equals("token-file")) {
          String t = Files.readString(Paths.get(line.substring(eq + 1).trim())).trim();
          return t.isEmpty() ? null : t;
        }
      }
    } catch (IOException | RuntimeException e) {
      System.out.println("The launcher's token could not be read: " + e);
    }
    return null;
  }

  /** The user's classes {@link #define} defined, in the order defined. */
  public static synchronized List<Class<?>> defined() {
    return defined;
  }

  /**
   * The user's scripts compiled and defined in IdleRSC's class loader: run before any script class
   * is loaded (Main's first static initializer), since a class an installed one of its name was
   * loaded before cannot be defined. The jars first, then the classes in the folder, then the
   * compiled sources, a later one of a name in place of an earlier; each after its superclass and
   * interfaces among them. One that cannot be defined is left out, its reason printed.
   */
  public static synchronized void define() {
    if (!Files.isDirectory(SCRIPTS)) return;
    Map<String, byte[]> classes = new LinkedHashMap<>();
    try {
      for (Path jar : jars()) {
        try (JarFile j = new JarFile(jar.toFile())) {
          for (JarEntry e : Collections.list(j.entries())) {
            if (e.getName().endsWith(".class") && !e.getName().contains("META-INF")) {
              try (InputStream in = j.getInputStream(e)) {
                classes.put(name(e.getName()), in.readAllBytes());
              }
            }
          }
        }
      }
      read(SCRIPTS, classes);
      Path compiled = compile();
      if (compiled != null) read(compiled, classes);
    } catch (IOException | RuntimeException e) {
      System.out.println("Your scripts could not be read: " + e);
      return;
    }
    if (classes.isEmpty()) return;
    Method defineClass;
    try {
      defineClass =
          ClassLoader.class.getDeclaredMethod(
              "defineClass", String.class, byte[].class, int.class, int.class);
      defineClass.setAccessible(true);
    } catch (ReflectiveOperationException | RuntimeException e) {
      System.out.println(
          "Your scripts cannot be loaded: this IdleRSC is not allowed to (its jar's Add-Opens): " + e);
      return;
    }
    ClassLoader app = UserFolder.class.getClassLoader();
    List<Class<?>> done = new ArrayList<>();
    Map<String, Boolean> state = new LinkedHashMap<>();
    for (String name : classes.keySet()) {
      define(name, classes, state, app, defineClass, done);
    }
    defined = List.copyOf(done);
    if (!done.isEmpty()) System.out.println("Loaded " + done.size() + " class(es) of your scripts.");
  }

  /** {@code name} defined after its supertypes among {@code classes}; whether it is. */
  private static boolean define(
      String name,
      Map<String, byte[]> classes,
      Map<String, Boolean> state,
      ClassLoader app,
      Method defineClass,
      List<Class<?>> done) {
    Boolean s = state.get(name);
    if (s != null) return s;
    state.put(name, false);
    byte[] b = classes.get(name);
    try {
      for (String sup : supertypes(b)) {
        if (classes.containsKey(sup) && !define(sup, classes, state, app, defineClass, done)) {
          System.out.println("Your " + name + " is left out: its " + sup + " is.");
          return false;
        }
      }
      done.add((Class<?>) defineClass.invoke(app, name, b, 0, b.length));
      state.put(name, true);
      return true;
    } catch (InvocationTargetException e) {
      System.out.println("Your " + name + " is left out: " + e.getCause());
    } catch (IOException | ReflectiveOperationException | RuntimeException e) {
      System.out.println("Your " + name + " is left out: " + e);
    }
    return false;
  }

  /** The class file's superclass and interfaces, binary names. */
  private static List<String> supertypes(byte[] b) throws IOException {
    DataInputStream in = new DataInputStream(new java.io.ByteArrayInputStream(b));
    if (in.readInt() != 0xCAFEBABE) throw new IOException("not a class file");
    in.readUnsignedShort();
    in.readUnsignedShort();
    int n = in.readUnsignedShort();
    String[] utf = new String[n];
    int[] classAt = new int[n];
    for (int i = 1; i < n; i++) {
      int tag = in.readUnsignedByte();
      switch (tag) {
        case 1 -> utf[i] = in.readUTF();
        case 7, 8, 16, 19, 20 -> classAt[i] = in.readUnsignedShort();
        case 15 -> {
          in.readUnsignedByte();
          in.readUnsignedShort();
        }
        case 3, 4, 9, 10, 11, 12, 17, 18 -> in.readInt();
        case 5, 6 -> {
          in.readLong();
          i++;
        }
        default -> throw new IOException("constant tag " + tag);
      }
    }
    in.readUnsignedShort();
    in.readUnsignedShort();
    List<String> out = new ArrayList<>();
    int sup = in.readUnsignedShort();
    if (sup != 0) out.add(utf[classAt[sup]].replace('/', '.'));
    int count = in.readUnsignedShort();
    for (int i = 0; i < count; i++) out.add(utf[classAt[in.readUnsignedShort()]].replace('/', '.'));
    return out;
  }

  /** The class files under {@code root} into {@code classes}, by binary name; no jars. */
  private static void read(Path root, Map<String, byte[]> classes) throws IOException {
    try (Stream<Path> s = Files.walk(root)) {
      for (Path p : s.filter(p -> p.toString().endsWith(".class")).sorted().toList()) {
        classes.put(name(root.relativize(p).toString().replace(File.separatorChar, '/')), Files.readAllBytes(p));
      }
    }
  }

  private static String name(String entry) {
    return entry.substring(0, entry.length() - ".class".length()).replace('/', '.');
  }

  private static List<Path> jars() throws IOException {
    try (Stream<Path> s = Files.list(SCRIPTS)) {
      return s.filter(p -> Files.isRegularFile(p) && p.getFileName().toString().endsWith(".jar"))
          .sorted()
          .collect(Collectors.toList());
    }
  }

  /**
   * The sources compiled; null when there are none or they do not compile, their errors printed. A
   * compile more than a day old is deleted, which no session started since uses.
   */
  private static Path compile() throws IOException {
    List<Path> sources;
    try (Stream<Path> s = Files.walk(SCRIPTS)) {
      sources =
          s.filter(p -> Files.isRegularFile(p) && p.getFileName().toString().endsWith(".java"))
              .sorted()
              .collect(Collectors.toList());
    }
    if (sources.isEmpty()) return null;
    List<String> cp = new ArrayList<>(List.of(System.getProperty("java.class.path")));
    cp.add(SCRIPTS.toAbsolutePath().toString());
    for (Path p : jars()) cp.add(p.toAbsolutePath().toString());
    String classpath = String.join(File.pathSeparator, cp);
    Path out = COMPILED.resolve(sha256(sources, classpath));
    prune(out);
    if (Files.isDirectory(out)) return out;
    JavaCompiler javac = ToolProvider.getSystemJavaCompiler();
    if (javac == null) {
      System.out.println("Your scripts' sources are not compiled: this Java has no compiler.");
      return null;
    }
    Files.createDirectories(COMPILED);
    Path tmp = Files.createTempDirectory(COMPILED, ".compiling");
    try {
      DiagnosticCollector<JavaFileObject> d = new DiagnosticCollector<>();
      boolean ok;
      try (StandardJavaFileManager files =
          javac.getStandardFileManager(d, null, StandardCharsets.UTF_8)) {
        List<String> options =
            List.of(
                "-d", tmp.toString(), "-cp", classpath, "-encoding", "UTF-8", "-proc:none",
                "-nowarn");
        ok =
            javac
                .getTask(null, files, d, options, null, files.getJavaFileObjectsFromPaths(sources))
                .call();
      }
      for (Diagnostic<? extends JavaFileObject> x : d.getDiagnostics()) {
        if (x.getKind() == Diagnostic.Kind.ERROR) {
          String where =
              x.getSource() == null ? "" : x.getSource().getName() + ":" + x.getLineNumber() + ": ";
          System.out.println(where + x.getMessage(null));
        }
      }
      if (!ok) {
        System.out.println(
            "Your scripts' sources did not compile: the scripts in them are left out.");
        return null;
      }
      try {
        Files.move(tmp, out, StandardCopyOption.ATOMIC_MOVE);
      } catch (FileAlreadyExistsException e) {
        // another session compiled the same first
      } catch (IOException e) {
        if (!Files.isDirectory(out)) throw e;
      }
      System.out.println("Compiled your " + sources.size() + " script source(s).");
      return out;
    } finally {
      delete(tmp);
    }
  }

  private static String sha256(List<Path> sources, String classpath) throws IOException {
    MessageDigest md;
    try {
      md = MessageDigest.getInstance("SHA-256");
    } catch (NoSuchAlgorithmException e) {
      throw new IllegalStateException(e);
    }
    md.update(
        (System.getProperty("java.version") + "\n" + classpath + "\n")
            .getBytes(StandardCharsets.UTF_8));
    for (Path p : sources) {
      md.update((SCRIPTS.relativize(p) + "\n").getBytes(StandardCharsets.UTF_8));
      md.update(Files.readAllBytes(p));
    }
    return HexFormat.of().formatHex(md.digest());
  }

  private static void prune(Path keep) throws IOException {
    if (!Files.isDirectory(COMPILED)) return;
    long dayAgo = System.currentTimeMillis() - 86_400_000L;
    try (Stream<Path> s = Files.list(COMPILED)) {
      for (Path p : s.collect(Collectors.toList())) {
        if (!p.equals(keep) && Files.getLastModifiedTime(p).toMillis() < dayAgo) {
          try {
            delete(p);
          } catch (IOException e) {
            // another session's, or in use: left for the next
          }
        }
      }
    }
  }

  private static void delete(Path dir) throws IOException {
    if (!Files.exists(dir)) return;
    try (Stream<Path> s = Files.walk(dir)) {
      for (Path p : s.sorted(Comparator.reverseOrder()).collect(Collectors.toList())) {
        Files.deleteIfExists(p);
      }
    }
  }
}
