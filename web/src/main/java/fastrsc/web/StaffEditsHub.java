package fastrsc.web;

import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.StaffEditBell;
import java.util.function.Consumer;

/**
 * The website's staff edits' doorbell ({@link StaffEditBell}), started once the deployment opens: it wakes an edit's
 * waiting request, picks open edits again, and posts each edit made to the staff channel ({@link StaffPosts}).
 */
final class StaffEditsHub implements AutoCloseable {

    private final StaffPosts posts;
    private final Consumer<String> log;
    private StaffEditBell bell;
    private boolean closed;

    StaffEditsHub(StaffPosts posts, Consumer<String> log) {
        this.posts = posts;
        this.log = log;
    }

    synchronized void opened(Operator op) {
        if (bell == null && !closed) {
            bell = new StaffEditBell(op.staffEdits(), op.staffAuctions(), p -> posts.changed(p.issuer(), p.group(), p.text()), log).start();
        }
    }

    /** The doorbell; {@link Backend.Unavailable} until the deployment opens. */
    synchronized StaffEditBell bell() {
        if (bell == null) {
            throw new Backend.Unavailable("the database has not answered since the website started", null);
        }
        return bell;
    }

    @Override
    public synchronized void close() {
        closed = true;
        if (bell != null) {
            bell.close();
        }
    }
}
