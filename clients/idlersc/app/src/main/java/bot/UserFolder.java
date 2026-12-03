package bot;

import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.List;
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
 * scripts/scripting/idlescript/My.class}), or jars of them; one named as an installed script is
 * used in its place. They are read again whenever the folder has changed, so an edit takes at the
 * script's next start. What one session writes for itself (its cache, logs, the sleep word) stays
 * in the working directory.
 */
public final class UserFolder {
  public static final Path PATH = Paths.get(System.getProperty("fastrsc.folder", ""));
  public static final Path ACCOUNTS = PATH.resolve("accounts");
  public static final Path SCRIPTS = PATH.resolve("scripts");

  /**
   * Where the sources are compiled: {@code .compiled/<sha256>}, the SHA-256 of the sources, the
   * classpath and the Java's version, so sources as they were are not compiled again, and two
   * sessions starting at once each compile apart, the first to finish kept.
   */
  private static final Path COMPILED = PATH.resolve(".compiled");

  private static String seen;
  private static URL[] urls = new URL[0];
  private static URLClassLoader loader = loader(urls);

  private UserFolder() {}

  /** The user's scripts' folders and jars as they are now; none when there are none. */
  public static synchronized URL[] scriptUrls() {
    refresh();
    return urls.clone();
  }

  /**
   * A loader of the user's scripts as they are now, over the installed ones: a script class ({@code
   * scripting.*}) the user's folder holds is the user's, though the install has one of that name;
   * every other class is the install's. A new one once the folder has changed.
   */
  public static synchronized URLClassLoader scriptLoader() {
    refresh();
    return loader;
  }

  private static void refresh() {
    try {
      String now = fingerprint();
      if (now.equals(seen)) return;
      List<URL> u = new ArrayList<>();
      Path compiled;
      try {
        compiled = compile();
      } catch (CompileFailed e) {
        // The scripts as they last compiled stay until the sources compile again.
        seen = now;
        return;
      }
      if (compiled != null) u.add(compiled.toAbsolutePath().toUri().toURL());
      if (Files.isDirectory(SCRIPTS)) {
        u.add(SCRIPTS.toAbsolutePath().toUri().toURL());
        for (Path p : jars()) u.add(p.toAbsolutePath().toUri().toURL());
      }
      urls = u.toArray(new URL[0]);
      loader = loader(urls);
      seen = now;
    } catch (IOException | UncheckedIOException e) {
      System.out.println("Your scripts could not be read: " + e);
    }
  }

  private static URLClassLoader loader(URL[] urls) {
    return new URLClassLoader(urls, UserFolder.class.getClassLoader()) {
      @Override
      protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
        if (!name.startsWith("scripting.")) {
          return super.loadClass(name, resolve);
        }
        synchronized (getClassLoadingLock(name)) {
          Class<?> c = findLoadedClass(name);
          if (c == null) {
            try {
              c = findClass(name);
            } catch (ClassNotFoundException e) {
              return super.loadClass(name, resolve);
            }
          }
          if (resolve) {
            resolveClass(c);
          }
          return c;
        }
      }
    };
  }

  private static List<Path> jars() throws IOException {
    try (Stream<Path> s = Files.list(SCRIPTS)) {
      return s.filter(p -> Files.isRegularFile(p) && p.getFileName().toString().endsWith(".jar"))
          .sorted()
          .collect(Collectors.toList());
    }
  }

  /** Each file of {@link #SCRIPTS}, its path, size and time: what tells the folder has changed. */
  private static String fingerprint() throws IOException {
    if (!Files.isDirectory(SCRIPTS)) return "";
    StringBuilder b = new StringBuilder();
    try (Stream<Path> s = Files.walk(SCRIPTS)) {
      for (Path p : (Iterable<Path>) s.filter(Files::isRegularFile).sorted()::iterator) {
        b.append(SCRIPTS.relativize(p))
            .append(' ')
            .append(Files.size(p))
            .append(' ')
            .append(Files.getLastModifiedTime(p).toMillis())
            .append('\n');
      }
    }
    return b.toString();
  }

  /** Sources that do not compile, their errors printed. */
  private static final class CompileFailed extends Exception {
    private static final long serialVersionUID = 1L;
  }

  /**
   * The sources compiled as they are now; null when there are none; {@link CompileFailed} when they
   * do not compile. A compile more than a day old is deleted, which no session started since uses.
   */
  private static Path compile() throws IOException, CompileFailed {
    if (!Files.isDirectory(SCRIPTS)) return null;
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
            "Your scripts' sources did not compile: their scripts are as they last compiled.");
        throw new CompileFailed();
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
