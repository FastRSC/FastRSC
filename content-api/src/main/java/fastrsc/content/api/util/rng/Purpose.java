package fastrsc.content.api.util.rng;

/** The reference's {@code Purpose} (util/rng/Purpose.java): a stream's name, which content only passes to {@link Rng#scope}. */
public final class Purpose {

    private final String name;

    Purpose(String name) {
        this.name = name;
    }

    public String name() {
        return name;
    }
}
