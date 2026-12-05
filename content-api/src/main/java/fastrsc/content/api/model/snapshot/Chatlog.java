package fastrsc.content.api.model.snapshot;

/** Upstream's {@code Chatlog} (com/openrsc/server/model/snapshot/Chatlog.java): a line a player sent. */
public class Chatlog extends Snapshot {

    private final String message;

    public Chatlog(String sender, String chatstring) {
        super(sender);
        this.message = chatstring;
    }

    public String getMessage() {
        return message;
    }
}
