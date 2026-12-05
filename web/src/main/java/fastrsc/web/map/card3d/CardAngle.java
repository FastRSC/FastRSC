package fastrsc.web.map.card3d;

import java.util.List;

/**
 * A camera angle of the 3D map, orthographic: {@code yaw} and {@code pitch} in degrees as its URL names them, and the
 * image plane they give (World3DView, applyCamera and screenBasis). In three space, x mirrored ({@code x3 = botXTiles *
 * 128 - X}, {@code z3 = Z}, engine units, Y up), a point lies
 *
 * <pre>
 *   U = x3 cos(yaw) - z3 sin(yaw)                                       across the image, rightward
 *   V = -x3 sin(pitch) sin(yaw) + Y cos(pitch) - z3 sin(pitch) cos(yaw)   up the image
 *   D = x3 cos(pitch) sin(yaw) + Y sin(pitch) + z3 cos(pitch) cos(yaw)    toward the camera
 * </pre>
 */
public record CardAngle(String id, double yaw, double pitch) {

    /**
     * The angles the cards take in turn: yaws a quarter turn and an eighth apart, so the three a crowd is shown from
     * ({@code RealmCard3d.ANGLES_PER_CROWD}) differ by more than a mirror's.
     */
    public static final List<CardAngle> ALL = List.of(
            of(0, 45), of(135, 55), of(270, 45), of(45, 55), of(180, 45), of(315, 55), of(90, 45), of(225, 55));

    static CardAngle of(int yaw, int pitch) {
        return new CardAngle("y" + yaw + "p" + pitch, yaw, pitch);
    }

    /** The angle named {@code id}, as {@link #ALL} names it. */
    public static CardAngle named(String id) {
        return ALL.stream()
                .filter(a -> a.id().equals(id))
                .findFirst()
                .orElseThrow(() -> new IllegalArgumentException("no card angle " + id));
    }

    public double sinYaw() {
        return Math.sin(Math.toRadians(yaw));
    }

    public double cosYaw() {
        return Math.cos(Math.toRadians(yaw));
    }

    public double sinPitch() {
        return Math.sin(Math.toRadians(pitch));
    }

    public double cosPitch() {
        return Math.cos(Math.toRadians(pitch));
    }

    /** The client's camera yaw for this angle, in 1024ths of a turn: 512 looks as the 3D map's yaw 0 does. */
    public int yaw1024() {
        return Math.floorMod(512 - (int) Math.round(yaw * 1024 / 360), 1024);
    }

    /** The client's camera pitch for this angle, in 1024ths of a turn: 768 looks straight down. */
    public int pitch1024() {
        return (int) Math.round(1024 - pitch * 1024 / 360);
    }
}
