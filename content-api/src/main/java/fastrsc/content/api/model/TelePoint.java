package fastrsc.content.api.model;

/** Upstream's {@code TelePoint} (model/TelePoint.java): where an object's command takes a player. */
public final class TelePoint extends Point {

    public String command;

    public TelePoint(int x, int y, String command) {
        super(x, y);
        this.command = command;
    }

    public String getCommand() {
        return command;
    }
}
