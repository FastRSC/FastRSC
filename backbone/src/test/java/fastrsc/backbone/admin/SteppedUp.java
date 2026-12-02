package fastrsc.backbone.admin;

/** A staff member's session as though a provider's sign-in had started it when it began ({@link Users#STEP_UP_MS}). */
final class SteppedUp {

    private SteppedUp() {}

    static StaffActor of(StaffActor a) {
        return new StaffActor(a.accountId(), a.userId(), a.name(), a.group(), a.session(), a.peer(), "discord", a.signedInMs());
    }
}
