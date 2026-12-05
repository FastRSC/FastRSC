package orsc.graphics.three;

/**
 * A scene's view volume as world-space bounds, kept by the client in statics ({@code MiscFunctions.frustum*}). The
 * names are the client's: {@code minX} and {@code maxX} bound world Z, {@code minY} and {@code maxY} world X, and
 * {@code nearZ} and {@code farZ} world Y, each "min" holding the largest corner and "max" the smallest.
 */
final class Frustum {
    int minX;
    int maxX;
    int minY;
    int maxY;
    int nearZ;
    int farZ;
}
