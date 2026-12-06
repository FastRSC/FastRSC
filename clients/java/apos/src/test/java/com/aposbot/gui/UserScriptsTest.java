package com.aposbot.gui;

import com.aposbot.Constants;
import com.aposbot.utility.UserScripts;
import org.junit.jupiter.api.Test;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Comparator;
import java.util.Set;
import java.util.function.Supplier;
import java.util.stream.Stream;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

/**
 * The user's sources compiled, then listed as the script list lists them, against bot.jar and lib/ as {@code dist} lays
 * them out, the user's folder the test task's own.
 */
class UserScriptsTest {
	private static final String GOOD = "public final class Good extends Script {\n"
		+ "\tpublic Good(Extension ex) {\n\t\tsuper(ex);\n\t}\n\n"
		+ "\t@Override\n\tpublic void init(String params) {\n\t}\n\n"
		+ "\t@Override\n\tpublic int main() {\n\t\treturn 1000;\n\t}\n}\n";

	@Test
	void a_good_script_is_listed_and_a_bad_one_named_with_its_errors() throws IOException {
		assertNotNull(System.getProperty("fastrsc.folder"), "the test task's own user folder, which this deletes");
		final Path user = Constants.PATH_USER.toAbsolutePath();
		delete(user);
		final Path script = Files.createDirectories(Constants.PATH_SCRIPT_SOURCE);
		assertEquals(user.resolve("script"), script.toAbsolutePath(), "the sources are in script/ itself");

		Files.write(script.resolve("Good.java"), GOOD.getBytes(StandardCharsets.UTF_8));
		final Path bad = Files.createDirectories(script.resolve("mine")).resolve("Bad.java");
		Files.write(bad, GOOD.replace("Good", "Bad").replace("return 1000;", "return 1000").getBytes(StandardCharsets.UTF_8));
		Files.write(Files.createDirectories(script.resolve(".old")).resolve("Hidden.java"),
			GOOD.replace("Good", "Hidden").getBytes(StandardCharsets.UTF_8));

		final Path[] compiled = new Path[1];
		String out = console(() -> compiled[0] = UserScripts.compiled(true));
		final Set<String> names = ScriptFrame.names(compiled[0]);
		assertTrue(names.contains("Good.class"), names::toString);
		assertFalse(names.contains("Bad.class"), names::toString);
		assertFalse(names.contains("Hidden.class"), "a hidden folder's source is not compiled: " + names);
		assertTrue(out.contains(bad + ":12: "), out);
		assertTrue(out.contains(Path.of("mine", "Bad.java") + " did not compile.\n"), out);
		assertTrue(out.contains("Compiled 1 of your 2 script source(s).\n"), out);
		assertFalse(out.contains("as they last compiled"), out);
		assertFalse(Files.exists(user.resolve("script").resolve(".compiled")), "the compiled scripts are outside script/");
		assertTrue(compiled[0].startsWith(user.resolve(".compiled")), compiled[0]::toString);

		out = console(() -> compiled[0] = UserScripts.compiled(true));
		assertTrue(out.contains(Path.of("mine", "Bad.java") + " did not compile.\nYour scripts are compiled.\n"),
			"Compile Scripts again names the source left out: " + out);
		assertEquals("", console(() -> UserScripts.compiled(false)), "the list opened again: nothing new to say");

		Files.write(bad, GOOD.replace("Good", "Bad").getBytes(StandardCharsets.UTF_8));
		out = console(() -> compiled[0] = UserScripts.compiled(false));
		assertEquals("Compiled your 2 script source(s).\n", out);
		assertTrue(ScriptFrame.names(compiled[0]).containsAll(Set.of("Good.class", "Bad.class")));

		delete(script);
		Files.createDirectories(script);
		out = console(() -> compiled[0] = UserScripts.compiled(true));
		assertNull(compiled[0]);
		assertEquals("No script sources in " + script.toAbsolutePath() + ".\n", out);
	}

	private static String console(final Supplier<?> run) {
		final PrintStream was = System.out;
		final ByteArrayOutputStream b = new ByteArrayOutputStream();
		System.setOut(new PrintStream(b, true));
		try {
			run.get();
		} finally {
			System.setOut(was);
		}
		return new String(b.toByteArray(), StandardCharsets.UTF_8).replace(System.lineSeparator(), "\n");
	}

	private static void delete(final Path dir) throws IOException {
		if (!Files.exists(dir)) {
			return;
		}
		try (Stream<Path> s = Files.walk(dir)) {
			for (final Path p : (Iterable<Path>) s.sorted(Comparator.reverseOrder())::iterator) {
				Files.delete(p);
			}
		}
	}
}
