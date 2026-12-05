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
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/**
 * The user's script sources ({@link Constants#PATH_SCRIPT_SOURCE}, {@code .java} files) compiled by the Java APOS runs on,
 * into {@code script/.compiled/<sha256>} of the user's folder, the SHA-256 of the sources, the classpath and the Java's
 * version: sources as they were are not compiled again, and two sessions starting at once each compile apart, the
 * first to finish kept. Sources that do not compile leave the scripts as they last compiled, their errors on the
 * console (the launcher's log of the session). Read at each script started, so an edit takes at the next.
 */
public final class UserScripts {
	private static final Path COMPILED = Constants.PATH_SCRIPT.resolveSibling(".compiled");

	/** The last compile that succeeded, used while the sources do not compile. */
	private static Path lastGood;

	private UserScripts() {
	}

	/** The folder of the user's sources compiled as they are now; null when there are none; while they do not compile, the last that did. */
	public static synchronized Path compiled() {
		try {
			final List<Path> sources = sources();
			if (sources.isEmpty()) {
				return null;
			}
			final String classpath = classpath();
			final Path out = COMPILED.resolve(sha256(sources, classpath));
			prune(out);
			if (Files.isDirectory(out)) {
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
				if (!compile(javac, sources, classpath, tmp)) {
					return lastGood;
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
				System.out.println("Compiled your " + sources.size() + " script source(s).");
				return lastGood = out;
			} finally {
				delete(tmp);
			}
		} catch (final IOException | UncheckedIOException e) {
			System.out.println("Your scripts' sources could not be compiled: " + e);
			return null;
		}
	}

	private static List<Path> sources() throws IOException {
		final Path root = Constants.PATH_SCRIPT_SOURCE;
		if (!Files.isDirectory(root)) {
			return new ArrayList<>();
		}
		try (Stream<Path> s = Files.walk(root)) {
			return s.filter(p -> Files.isRegularFile(p) && p.getFileName().toString().endsWith(".java")).sorted()
				.collect(Collectors.toList());
		}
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

	private static boolean compile(final JavaCompiler javac, final List<Path> sources, final String classpath, final Path out)
		throws IOException {
		final DiagnosticCollector<JavaFileObject> d = new DiagnosticCollector<>();
		try (StandardJavaFileManager files = javac.getStandardFileManager(d, null, StandardCharsets.UTF_8)) {
			final Iterable<? extends JavaFileObject> units =
				files.getJavaFileObjectsFromFiles(sources.stream().map(Path::toFile).collect(Collectors.toList()));
			final List<String> options = Arrays.asList("-d", out.toString(), "-cp", classpath, "-encoding", "UTF-8",
				"-proc:none", "-nowarn");
			final boolean ok = javac.getTask(null, files, d, options, null, units).call();
			for (final Diagnostic<? extends JavaFileObject> x : d.getDiagnostics()) {
				if (x.getKind() == Diagnostic.Kind.ERROR) {
					System.out.println((x.getSource() == null ? "" : x.getSource().getName() + ":" + x.getLineNumber() + ": ")
						+ x.getMessage(null));
				}
			}
			if (!ok) {
				System.out.println("Your scripts' sources did not compile: their scripts are as they last compiled.");
			}
			return ok;
		}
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
