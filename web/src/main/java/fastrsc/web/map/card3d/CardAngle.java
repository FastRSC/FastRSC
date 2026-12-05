package fastrsc.web.map.card3d;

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
 *
 * and a surface seen at row V with height Y lies {@code D = (Y - V cos(pitch)) / sin(pitch)}.
 */
public record CardAngle(String id, double yaw, double pitch) {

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

    /**
     * The client's facing order of a mob facing {@code dir} (0-7) seen from this yaw (World3DPlayerSprites and
     * World3DNpcSprites, frame: the client's cameraRotation, 128 looking north).
     */
    public int order(int dir) {
        int camRot = (int) ((128 - Math.round(yaw / 360 * 256)) & 255);
        return (dir + ((camRot + 16) >> 5)) & 7;
    }
}
