package fastrsc.content.api.external;

/** Upstream's {@code ItemLoc} (com/openrsc/server/external/ItemLoc.java): a ground item spawn. */
public class ItemLoc {

    /** ItemLoc.java:5-27. */
    public int noted;
    public int amount;
    public int id;
    public int respawnTime;
    public int x;
    public int y;

    /** ItemLoc.java:31-33. */
    public ItemLoc(int id, int x, int y, int amount, int respawnTime) {
        this(id, x, y, amount, respawnTime, 0);
    }

    /** ItemLoc.java:35-42. */
    public ItemLoc(int id, int x, int y, int amount, int respawnTime, int noted) {
        this.id = id;
        this.x = x;
        this.y = y;
        this.amount = amount;
        this.respawnTime = respawnTime;
        this.noted = noted;
    }

    public int getNoted() {
        return noted;
    }

    public int getAmount() {
        return amount;
    }

    public int getId() {
        return id;
    }

    public int getRespawnTime() {
        return respawnTime;
    }

    public int getX() {
        return x;
    }

    public int getY() {
        return y;
    }
}
