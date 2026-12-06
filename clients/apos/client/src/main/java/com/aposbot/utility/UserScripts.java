package com.aposbot.utility;

import com.aposbot.Constants;

import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;
import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.BasicFileAttributes;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/**
 * The user's script sources ({@code .java} files anywhere under {@link Constants#PATH_SCRIPT_SOURCE}, hidden folders
 * left out) compiled by the Java APOS runs on, into {@code .compiled/<sha256>} of the user's folder, the SHA-256 of the
 * sources, the classpath and the Java's version: sources as they were are not compiled again, and two sessions starting
 * at once each compile apart, the first to finish kept. A source that does not compile is left out, named on the
 * console (the launcher's log of the session) with its errors, and the rest compile without it. Read when the script
 * list opens and at each script started, so an edit takes at the next.
 */
public final class UserScripts {
	private static final Path COMPILED = Constants.PATH_USER.resolve(".compiled");

	/** In a compile's folder: what its compile printed of the sources left out, printed again when asked. */
	private static final String ERRORS = ".errors";

	/** The last compile that succeeded, used while the sources cannot be compiled at all. */
	private static Path lastGood;

	private UserScripts() {
	}

	/** {@link #compiled(boolean)}, quiet when the sources are as they last compiled. */
	public static Path compiled() {
		return compiled(false);
	}

	/**
	 * The folder of the user's sources compiled as they are now; null when there are none; while they cannot be
	 * compiled at all, the last that were. {@code report}: what was compiled said even when the sources are as they
	 * were, a source left out named again with its errors (Compile Scripts).
	 */
	public static synchronized Path compiled(final boolean report) {
		try {
			final List<Path> sources = sources();
			if (sources.isEmpty()) {
				if (report) {
					System.out.println("No script sources in " + Constants.PATH_SCRIPT_SOURCE.toAbsolutePath() + ".");
				}
				return null;
			}
			final String classpath = classpath();
			final Path out = COMPILED.resolve(sha256(sources, classpath));
			prune(out);
			if (Files.isDirectory(out)) {
				if (report) {
					final Path errors = out.resolve(ERRORS);
					if (Files.isRegularFile(errors)) {
						System.out.print(new String(Files.readAllBytes(errors), StandardCharsets.UTF_8));
					}
					System.out.println("Your scripts are compiled.");
				}
				return lastGood = out;
			}
			final JavaCompiler javac = ToolProvider.getSystemJavaCompiler();
			if (javac == null) {
				System.out.println("Your scripts' sources are not compiled: this Java has no compiler.");
				return null;
			}
			Files.createDirectories(COMPILED);
			final Path tmp = Files.createTempDirectory(COMPILED, ".compiling");
			try {
				final StringBuilder errors = new StringBuilder();
				final List<Path> compiled = compile(javac, sources, classpath, tmp, errors);
				System.out.print(errors);
				if (compiled == null) {
					System.out.println(lastGood == null ? "Your scripts' sources did not compile."
						: "Your scripts' sources did not compile: your scripts are as they last compiled.");
					return lastGood;
				}
				if (errors.length() > 0) {
					Files.write(tmp.resolve(ERRORS), errors.toString().getBytes(StandardCharsets.UTF_8));
				}
				try {
					Files.move(tmp, out, StandardCopyOption.ATOMIC_MOVE);
				} catch (final FileAlreadyExistsException e) {
					// another session compiled the same first
				} catch (final IOException e) {
					if (!Files.isDirectory(out)) {
						throw e;
					}
				}
				if (!compiled.isEmpty()) {
					System.out.println(compiled.size() == sources.size()
						? "Compiled your " + sources.size() + " script source(s)."
						: "Compiled " + compiled.size() + " of your " + sources.size() + " script source(s).");
				}
				return lastGood = out;
			} finally {
				delete(tmp);
			}
		} catch (final IOException | UncheckedIOException e) {
			System.out.println("Your scripts' sources could not be compiled: " + e);
			return null;
		}
	}

	/** The {@code .java} files under the scripts folder, but in its hidden folders. */
	private static List<Path> sources() throws IOException {
		final Path root = Constants.PATH_SCRIPT_SOURCE;
		final List<Path> sources = new ArrayList<>();
		if (!Files.isDirectory(root)) {
			return sources;
		}
		Files.walkFileTree(root, new SimpleFileVisitor<Path>() {
			@Override
			public FileVisitResult preVisitDirectory(final Path dir, final BasicFileAttributes attrs) {
				return !dir.equals(root) && dir.getFileName().toString().startsWith(".") ? FileVisitResult.SKIP_SUBTREE
					: FileVisitResult.CONTINUE;
			}

			@Override
			public FileVisitResult visitFile(final Path file, final BasicFileAttributes attrs) {
				if (attrs.isRegularFile() && file.getFileName().toString().endsWith(".java")) {
					sources.add(file);
				}
				return FileVisitResult.CONTINUE;
			}

			@Override
			public FileVisitResult visitFileFailed(final Path file, final IOException e) {
				return FileVisitResult.CONTINUE;
			}
		});
		sources.sort(null);
		return sources;
	}

	/** bot.jar, its libraries, the user's compiled scripts and the installed ones: what a script may build on. */
	private static String classpath() throws IOException {
		final List<String> cp = new ArrayList<>();
		cp.add(Constants.PATH_INSTALL.resolve("bot.jar").toAbsolutePath().toString());
		final Path lib = Constants.PATH_LIB;
		if (Files.isDirectory(lib)) {
			try (Stream<Path> s = Files.list(lib)) {
				s.filter(p -> p.getFileName().toString().endsWith(".jar")).sorted()
					.forEach(p -> cp.add(p.toAbsolutePath().toString()));
			}
		}
		cp.add(Constants.PATH_SCRIPT.toAbsolutePath().toString());
		cp.add(Constants.PATH_SCRIPT_INSTALLED.toAbsolutePath().toString());
		return String.join(File.pathSeparator, cp);
	}

	/**
	 * The sources compiled into {@code out}, those with errors left out and the rest compiled again until they do:
	 * the sources compiled; null when an error names no source. Each error and each source left out into
	 * {@code errors}, a line each.
	 */
	private static List<Path> compile(final JavaCompiler javac, final List<Path> sources, final String classpath,
									  final Path out, final StringBuilder errors) throws IOException {
		final List<Path> left = new ArrayList<>(sources);
		while (!left.isEmpty()) {
			final DiagnosticCollector<JavaFileObject> d = new DiagnosticCollector<>();
			final boolean ok;
			try (StandardJavaFileManager files = javac.getStandardFileManager(d, null, StandardCharsets.UTF_8)) {
				final Iterable<? extends JavaFileObject> units =
					files.getJavaFileObjectsFromFiles(left.stream().map(Path::toFile).collect(Collectors.toList()));
				final List<String> options = Arrays.asList("-d", out.toString(), "-cp", classpath, "-encoding",
					"UTF-8", "-proc:none", "-nowarn");
				ok = javac.getTask(null, files, d, options, null, units).call();
			}
			if (ok) {
				return left;
			}
			final Set<Path> failed = new TreeSet<>();
			boolean unplaced = false;
			for (final Diagnostic<? extends JavaFileObject> x : d.getDiagnostics()) {
				if (x.getKind() != Diagnostic.Kind.ERROR) {
					continue;
				}
				if (x.getSource() == null) {
					unplaced = true;
					errors.append(x.getMessage(null)).append('\n');
				} else {
					final Path at = new File(x.getSource().toUri()).toPath().normalize();
					for (final Path p : left) {
						if (p.toAbsolutePath().normalize().equals(at)) {
							failed.add(p);
						}
					}
					errors.append(x.getSource().getName()).append(':').append(x.getLineNumber()).append(": ")
						.append(x.getMessage(null)).append('\n');
				}
			}
			if (unplaced || !left.removeAll(failed)) {
				return null;
			}
			for (final Path p : failed) {
				errors.append(Constants.PATH_SCRIPT_SOURCE.relativize(p)).append(" did not compile.\n");
			}
			delete(out);
			Files.createDirectories(out);
		}
		return left;
	}

	private static String sha256(final List<Path> sources, final String classpath) throws IOException {
		final MessageDigest md;
		try {
			md = MessageDigest.getInstance("SHA-256");
		} catch (final NoSuchAlgorithmException e) {
			throw new IllegalStateException(e);
		}
		md.update((System.getProperty("java.version") + "\n" + classpath + "\n").getBytes(StandardCharsets.UTF_8));
		for (final Path p : sources) {
			md.update((Constants.PATH_SCRIPT_SOURCE.relativize(p) + "\n").getBytes(StandardCharsets.UTF_8));
			md.update(Files.readAllBytes(p));
		}
		final StringBuilder b = new StringBuilder();
		for (final byte x : md.digest()) {
			b.append(String.format("%02x", x));
		}
		return b.toString();
	}

	/** A compile more than a day old deleted, which no session started since uses. */
	private static void prune(final Path keep) throws IOException {
		if (!Files.isDirectory(COMPILED)) {
			return;
		}
		final long dayAgo = System.currentTimeMillis() - 86_400_000L;
		try (Stream<Path> s = Files.list(COMPILED)) {
			for (final Path p : s.collect(Collectors.toList())) {
				if (!p.equals(keep) && Files.getLastModifiedTime(p).toMillis() < dayAgo) {
					try {
						delete(p);
					} catch (final IOException e) {
						// another session's, or in use: left for the next
					}
				}
			}
		}
	}

	private static void delete(final Path dir) throws IOException {
		if (!Files.exists(dir)) {
			return;
		}
		try (Stream<Path> s = Files.walk(dir)) {
			for (final Path p : s.sorted(Comparator.reverseOrder()).collect(Collectors.toList())) {
				Files.deleteIfExists(p);
			}
		}
	}
}
