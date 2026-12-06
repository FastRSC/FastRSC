package openrsc.bot.render;

/**
 * What the client draws over a player or NPC: the line over its head ({@code message}, null for none), the item of its
 * action bubble ({@code bubbleItem}, -1 for none), its hits bar ({@code healthStep}, the bar's green steps of 30, -1
 * for none) and the damage of the hit splat on it ({@code damage}, -1 for none). The client shows a line and a bubble
 * for 150 frames from when it is sent, the bar for 200 from a hit and the splat for that hit's first 50: the caller
 * gives each only while the client would show it.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6762-L6823">mudclient.drawPlayer: what goes over a player</a>
 */
public record Overhead(String message, int bubbleItem, int healthStep, int damage) {

    public static final Overhead NONE = new Overhead(null, -1, -1, -1);
}
