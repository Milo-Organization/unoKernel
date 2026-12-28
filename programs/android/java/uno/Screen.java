package uno;

/** The window of the app. */
public final class Screen {
    public static final int WOKEN = 0;
    public static final int KEY = 1;
    public static final int MOUSE = 2;
    public static final int WHEEL = 3;
    public static final int RESIZE = 4;
    public static final int FOCUS = 5;
    public static final int CLOSE = 6;
    public static final int COPIED = 7;
    public static final int LOOK = 8;

    private Screen() {
    }

    public static native boolean open(String title, int width, int height);

    /** The base color of the desktop, whether it is dark, and the width and the height of the window. */
    public static native int[] look();

    /** The width and height that a window can have without covering the bars of the desktop. */
    public static native int[] room();

    public static native void title(String title);

    public static native void resize(int width, int height);

    public static native void show(int[] pixels, int width, int left, int top, int right, int bottom);

    /** Waits for something to happen. Nothing if the time is over before that. */
    public static native int[] next(long timeout);

    /** Lets the main thread go on. */
    public static native void wake();

    public static native void copy(String text);

    public static native void paste();

    public static native String copied();
}
