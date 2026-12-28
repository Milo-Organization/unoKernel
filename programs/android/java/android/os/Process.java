package android.os;

public class Process {
    public static final int THREAD_PRIORITY_DEFAULT = 0;
    public static final int THREAD_PRIORITY_BACKGROUND = 10;
    public static final int THREAD_PRIORITY_FOREGROUND = -2;
    public static final int THREAD_PRIORITY_DISPLAY = -4;
    public static final int THREAD_PRIORITY_URGENT_DISPLAY = -8;
    public static final int THREAD_PRIORITY_AUDIO = -16;
    public static final int THREAD_PRIORITY_URGENT_AUDIO = -19;
    public static final int THREAD_PRIORITY_LOWEST = 19;
    public static final int SYSTEM_UID = 1000;
    public static final int FIRST_APPLICATION_UID = 10000;
    public static final int SIGNAL_KILL = 9;

    public static int myPid() {
        return 1;
    }

    public static int myUid() {
        return FIRST_APPLICATION_UID;
    }

    public static int myTid() {
        return (int) Thread.currentThread().getId();
    }

    public static UserHandle myUserHandle() {
        return new UserHandle();
    }

    public static boolean is64Bit() {
        return true;
    }

    public static void setThreadPriority(int priority) {
    }

    public static void setThreadPriority(int thread, int priority) {
    }

    public static int getThreadPriority(int thread) {
        return 0;
    }

    public static void killProcess(int process) {
        if (process == myPid()) {
            System.exit(0);
        }
    }

    public static long getStartElapsedRealtime() {
        return 0;
    }
}
