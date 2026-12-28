package uno;

/** Reads pictures from files. */
public final class Picture {
    private Picture() {
    }

    /** The width and the height, then the pixels. Nothing if it is no picture. */
    public static native int[] read(byte[] file, boolean onlySize);
}
