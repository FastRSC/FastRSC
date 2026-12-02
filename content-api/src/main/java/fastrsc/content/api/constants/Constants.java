package fastrsc.content.api.constants;

/** Upstream's {@code Constants}, the members content reads. */
public final class Constants {

    /** Constants.java:89. */
    public static final int GLORY_TELEPORT_LIMIT = 30;

    private final Skills skills;

    public Constants(Skills skills) {
        this.skills = skills;
    }

    public Skills getSkills() {
        return skills;
    }
}
