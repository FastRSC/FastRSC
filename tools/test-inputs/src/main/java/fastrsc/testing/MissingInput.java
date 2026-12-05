package fastrsc.testing;

import org.opentest4j.TestAbortedException;

/** A test skipped in the public mode for want of {@link #input()}: {@link MissingInputsListener} writes it down. */
public final class MissingInput extends TestAbortedException {

    private static final long serialVersionUID = 1L;

    private final String input;

    MissingInput(String input, String message) {
        super(message);
        this.input = input;
    }

    public String input() {
        return input;
    }
}
