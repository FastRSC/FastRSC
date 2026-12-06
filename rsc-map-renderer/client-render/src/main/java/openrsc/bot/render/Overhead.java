package openrsc.bot.render;

/**
 * What the client draws over a player or NPC: the line over its head ({@code message}, null for none), the item of its
 * action bubble ({@code bubbleItem}, -1 for none), its hits bar ({@code healthStep}, the bar's green steps of 30, -1
 * for none), the damage of the hit splat on it ({@code damage}, -1 for none) and a player's skull ({@code skull}, 0 for
 * none, 1 the skull, 2 the skull in red). The client shows a line and a bubble for 150 frames from when it is sent, the
 * bar for 200 from a hit and the splat for that hit's first 50: the caller gives each only while the client would show
 * it. The skull shows while no action bubble does.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6762-L6853">mudclient.drawPlayer: what goes over a player</a>
 */
public record Overhead(String message, int bubbleItem, int healthStep, int damage, int skull) {

    public static final Overhead NONE = new Overhead(null, -1, -1, -1, 0);

    /** Without a skull. */
    public Overhead(String message, int bubbleItem, int healthStep, int damage) {
        this(message, bubbleItem, healthStep, damage, 0);
    }
}
