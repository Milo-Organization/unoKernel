package uno;

/** Reads what is in the files of the app and of the system. */
public final class Packed {
    /** How many numbers there are for a value, and what they are. */
    public static final int VALUE_SIZE = 5;
    public static final int KIND = 0;
    public static final int DATA = 1;
    public static final int SOURCE = 2;
    public static final int RESOURCE = 3;
    public static final int DENSITY = 4;

    private Packed() {
    }

    public static native void device(int width, int height, int density, boolean isDark, int seed, String language,
            String country, int version);

    public static native int[] value(int id, int[] theme);

    public static native int[] attribute(int[] theme, int attribute);

    public static native int[] group(int id);

    public static native String text(int source, int number);

    public static native String name(int id);

    public static native int find(String owner, String kind, String name);

    public static native byte[] file(int source, String name);

    public static native String[] files(int source, String start);

    public static native Object[] xml(int source, String name);

    public static native int[] addStyle(int[] theme, int style, boolean isStrong);

    public static native int[] styled(int[] theme, int[] events, int place, int style, int[] attributes,
            int fromTheme, int fallback);
}
