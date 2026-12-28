package android.os;

/** Numbers about the app for its developer. */
public final class Debug {
    /** How much memory an app needs. */
    public static class MemoryInfo {
        public int dalvikPss;
        public int nativePss;
        public int otherPss;

        public MemoryInfo() {
        }

        public int getTotalPss() {
            return dalvikPss + nativePss + otherPss;
        }

        public int getTotalPrivateDirty() {
            return getTotalPss();
        }
    }

    private Debug() {
    }

    private static long used() {
        return Runtime.getRuntime().totalMemory() - Runtime.getRuntime().freeMemory();
    }

    public static void getMemoryInfo(MemoryInfo result) {
        result.dalvikPss = (int) (used() / 1024);
    }

    public static long getPss() {
        return used() / 1024;
    }

    public static long getNativeHeapSize() {
        return 0;
    }

    public static long getNativeHeapAllocatedSize() {
        return 0;
    }

    public static long getNativeHeapFreeSize() {
        return 0;
    }

    public static boolean isDebuggerConnected() {
        return false;
    }

    public static boolean waitingForDebugger() {
        return false;
    }

    public static void waitForDebugger() {
    }

    public static long threadCpuTimeNanos() {
        return System.nanoTime();
    }

    public static void startMethodTracing(String name) {
    }

    public static void stopMethodTracing() {
    }
}
