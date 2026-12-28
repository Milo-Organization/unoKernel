package uno;

/** Draws into arrays of pixels. The canvas is the only one that uses this. */
public final class Raster {
    private Raster() {
    }

    /** Places in the array that says where to draw. */
    public static final int WIDTH = 0;
    public static final int LEFT = 1;
    public static final int TOP = 2;
    public static final int RIGHT = 3;
    public static final int BOTTOM = 4;
    public static final int MODE = 5;
    public static final int SOFT = 6;
    public static final int LIMIT_LEFT = 7;
    public static final int LIMIT_TOP = 8;
    public static final int LIMIT_WIDTH = 9;
    public static final int FLAGS = 10;
    public static final int STATE_SIZE = 11;
    /** Flags. */
    public static final int HOLES = 1;
    public static final int SOLID = 2;

    public static native void fill(int[] pixels, int[] state, byte[] limit, byte[] kinds, int count, float[] points,
            float[] matrix, float[] lines, int[] source, int[] picture, int[] filter);

    public static native void box(int[] pixels, int[] state, byte[] limit, int left, int top, int right, int bottom,
            int[] source, int[] picture, int[] filter);

    public static native void text(int[] pixels, int[] state, byte[] limit, String text, int start, int end, float x,
            float y, int font, float size, float[] matrix, int[] source, int[] picture, int[] filter, boolean isBack);

    public static native byte[] cover(byte[] kinds, int count, float[] points, float[] matrix, boolean hasHoles,
            int left, int top, int right, int bottom, byte[] old);

    public static native void shadow(int[] pixels, int[] state, byte[] limit, int left, int top, int right, int bottom,
            int radius, int blur, int offset, int alpha);

    public static native void halve(int[] from, int width, int height, int[] to);
}
