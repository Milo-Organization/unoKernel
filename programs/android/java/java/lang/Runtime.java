package java.lang;

public class Runtime {
    private static final Runtime ONLY = new Runtime();

    private Runtime() {
    }

    public static Runtime getRuntime() {
        return ONLY;
    }

    public native int availableProcessors();

    public native long freeMemory();

    public native long totalMemory();

    public native long maxMemory();

    public void gc() {
        System.gc();
    }

    public void exit(int code) {
        System.exit(code);
    }

    public void addShutdownHook(Thread thread) {
    }
}
