package openrsc.maprender.bake;

import com.openrsc.client.model.Sprite;
import java.util.Arrays;

/**
 * A rectangle of a surface's pixels, {@code x0} to {@code x1} and {@code y0} to {@code y1}, ends exclusive, that holds
 * every pixel of the draws {@link #add} is given: the bakers that draw one sprite on a cleared surface, then read it
 * back, clear and read only this much of it.
 */
final class DrawnRect {

    final int surfaceWidth;
    final int surfaceHeight;
    int x0;
    int y0;
    int x1;
    int y1;

    DrawnRect(int surfaceWidth, int surfaceHeight) {
        this.surfaceWidth = surfaceWidth;
        this.surfaceHeight = surfaceHeight;
        x0 = surfaceWidth;
        y0 = surfaceHeight;
    }

    boolean isEmpty() {
        return x0 >= x1 || y0 >= y1;
    }

    /**
     * Takes in the pixels {@code GraphicsController.drawSpriteClipping(e, x, y, width, height, ..., mirrorX, 0, ...)}
     * writes: its own sums for a sprite drawn in part of its frame, a pixel more on each side, within the surface.
     */
    void add(Sprite e, int x, int y, int width, int height, boolean mirrorX) {
        if (width <= 0 || height <= 0) {
            return;
        }
        if (e.requiresShift()) {
            int frameW = e.getSomething1();
            int frameH = e.getSomething2();
            if (frameW == 0 || frameH == 0) {
                return;
            }
            int scaleX = (frameW << 16) / width;
            int scaleY = (frameH << 16) / height;
            if (scaleX == 0 || scaleY == 0) {
                // The draw's own division by a zero scale ends it before it writes a pixel.
                return;
            }
            int shiftX = e.getXShift();
            if (mirrorX) {
                shiftX = frameW - e.getWidth() - shiftX;
            }
            int shiftY = e.getYShift();
            int srcStartX = 0;
            int srcStartY = 0;
            x += (frameW + shiftX * width - 1) / frameW;
            if (shiftX * width % frameW != 0) {
                srcStartX = ((frameW - width * shiftX % frameW) << 16) / width;
            }
            y += (shiftY * height + frameH - 1) / frameH;
            if (shiftY * height % frameH != 0) {
                srcStartY = ((frameH - height * shiftY % frameH) << 16) / height;
            }
            width = (scaleX + ((e.getWidth() << 16) - (srcStartX + 1))) / scaleX;
            height = ((e.getHeight() << 16) - srcStartY - (1 - scaleY)) / scaleY;
        }
        x0 = Math.max(0, Math.min(x0, x - 1));
        y0 = Math.max(0, Math.min(y0, y - 1));
        x1 = Math.min(surfaceWidth, Math.max(x1, x + width + 1));
        y1 = Math.min(surfaceHeight, Math.max(y1, y + height + 1));
    }

    /** Sets the rectangle's pixels of {@code px}, a surface's, to {@code value}. */
    void fill(int[] px, int value) {
        for (int y = y0; y < y1; y++) {
            Arrays.fill(px, y * surfaceWidth + x0, y * surfaceWidth + x1, value);
        }
    }
}
