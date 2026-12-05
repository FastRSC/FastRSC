package fastrsc.backbone.importer;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.PrintStream;
import java.io.UncheckedIOException;

/**
 * Who names an imported character (design §9): the person importing it, by default under its old name. The hosting UI
 * will ask; until it exists, {@link #prompt} asks on a console.
 */
@FunctionalInterface
public interface NameChooser {

    /**
     * The name to import {@code c} under, or null to give the account up.
     *
     * @param refused why the name chosen last was refused (taken, or against the name rules); null on the first ask
     */
    String choose(ImportPolicy.Candidate c, String refused);

    /** The old name, and nothing else: a refused old name gives the account up. */
    NameChooser OLD_NAME = (c, refused) -> refused == null ? c.username() : null;

    /**
     * Asks on {@code out} and reads a line from {@code in}: an empty line takes the old name, the end of input gives the
     * account up.
     */
    static NameChooser prompt(BufferedReader in, PrintStream out) {
        return (c, refused) -> {
            if (refused != null) {
                out.println("  " + refused + ". Choose another.");
            }
            out.print(c.sourceServer() + " #" + c.sourceAccount() + " " + c.username() + ", name [" + c.username() + "]: ");
            out.flush();
            String line;
            try {
                line = in.readLine();
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
            if (line == null) {
                out.println();
                return null;
            }
            return line.isBlank() ? c.username() : line.strip();
        };
    }
}
