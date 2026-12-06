package fastrsc.backbone.admin;

/** A staff member as a website session makes one, for the tests outside this package. */
public final class TestActors {

    private TestActors() {}

    public static StaffActor of(long userId, String name, int group) {
        return new StaffActor(userId, name, group, "s-" + name, "10.0.0.1", "discord", System.currentTimeMillis());
    }
}
