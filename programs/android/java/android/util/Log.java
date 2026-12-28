package android.util;

public final class Log {
    public static final int VERBOSE = 2;
    public static final int DEBUG = 3;
    public static final int INFO = 4;
    public static final int WARN = 5;
    public static final int ERROR = 6;
    public static final int ASSERT = 7;

    private Log() {
    }

    public static int println(int priority, String tag, String text) {
        System.err.println("VDIWEA".charAt(Math.max(0, Math.min(5, priority - 2))) + "/" + tag + ": " + text);
        return 0;
    }

    private static int print(int priority, String tag, String text, Throwable error) {
        return println(priority, tag, error == null ? text : (text == null ? "" : text + "\n")
                + getStackTraceString(error));
    }

    public static String getStackTraceString(Throwable error) {
        if (error == null) {
            return "";
        }
        java.io.StringWriter text = new java.io.StringWriter();
        error.printStackTrace(new java.io.PrintWriter(text, true));
        return text.toString();
    }

    public static boolean isLoggable(String tag, int priority) {
        return priority >= INFO;
    }

    public static int v(String tag, String text) {
        return 0;
    }

    public static int v(String tag, String text, Throwable error) {
        return 0;
    }

    public static int d(String tag, String text) {
        return println(DEBUG, tag, text);
    }

    public static int d(String tag, String text, Throwable error) {
        return print(DEBUG, tag, text, error);
    }

    public static int i(String tag, String text) {
        return println(INFO, tag, text);
    }

    public static int i(String tag, String text, Throwable error) {
        return print(INFO, tag, text, error);
    }

    public static int w(String tag, String text) {
        return println(WARN, tag, text);
    }

    public static int w(String tag, String text, Throwable error) {
        return print(WARN, tag, text, error);
    }

    public static int w(String tag, Throwable error) {
        return print(WARN, tag, null, error);
    }

    public static int e(String tag, String text) {
        return println(ERROR, tag, text);
    }

    public static int e(String tag, String text, Throwable error) {
        return print(ERROR, tag, text, error);
    }

    public static int wtf(String tag, String text) {
        return println(ASSERT, tag, text);
    }

    public static int wtf(String tag, String text, Throwable error) {
        return print(ASSERT, tag, text, error);
    }

    public static int wtf(String tag, Throwable error) {
        return print(ASSERT, tag, null, error);
    }
}
