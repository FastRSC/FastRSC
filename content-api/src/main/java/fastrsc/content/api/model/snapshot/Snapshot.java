package fastrsc.content.api.model.snapshot;

/** Upstream's {@code Snapshot} (com/openrsc/server/model/snapshot/Snapshot.java): what a player did, by its owner. */
public abstract class Snapshot {

    protected String owner;

    protected Snapshot(String owner) {
        this.owner = owner;
    }

    public String getOwner() {
        return owner;
    }
}
