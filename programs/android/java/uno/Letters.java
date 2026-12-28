package uno;

/** Measures text. Fonts have numbers: 1 for bold, 2 for slanted, 4 for mono and 8 for medium. */
public final class Letters {
    private Letters() {
    }

    public static native float width(String text, int start, int end, int font, int size);

    public static native void advances(String text, int start, int end, int font, int size, float[] widths, int place);

    public static native int ascent(int font, int size);

    public static native int height(int font, int size);

    public static native boolean levels(String text, int start, int end, boolean isBack, byte[] levels, int place);
}
