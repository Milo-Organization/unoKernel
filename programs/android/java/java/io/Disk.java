package java.io;

/** The files of the system. */
final class Disk {
    static final int KIND = 0;
    static final int SIZE = 1;
    static final int TIME = 2;

    private Disk() {
    }

    /** All bytes of a file, or null. */
    static native byte[] read(String path);

    static native boolean write(String path, byte[] bytes, int count);

    /** What is known about a file. The kind is 0 for nothing, 1 for a file and 2 for a folder. */
    static native long describe(String path, int what);

    static native String[] list(String path);

    static native boolean makeFolder(String path);

    static native boolean remove(String path);

    static native boolean move(String from, String to);
}
