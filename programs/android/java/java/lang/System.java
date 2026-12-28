package java.lang;

import java.io.InputStream;
import java.io.PrintStream;
import java.util.Collections;
import java.util.Map;
import java.util.Properties;

public final class System {
    public static PrintStream out = new PrintStream(new Console());
    public static PrintStream err = out;
    public static InputStream in = new java.io.ByteArrayInputStream(new byte[0]);
    private static Properties properties;

    private System() {
    }

    private static class Console extends java.io.OutputStream {
        @Override
        public void write(int value) {
            write(new byte[] {(byte) value}, 0, 1);
        }

        @Override
        public void write(byte[] bytes, int start, int count) {
            print(bytes, start, count);
        }
    }

    private static native void print(byte[] bytes, int start, int count);

    public static native void arraycopy(Object from, int start, Object to, int place, int count);

    public static native int identityHashCode(Object object);

    public static native long currentTimeMillis();

    public static native long nanoTime();

    public static native void gc();

    public static native void exit(int code);

    public static void setOut(PrintStream stream) {
        out = stream;
    }

    public static void setErr(PrintStream stream) {
        err = stream;
    }

    public static void runFinalization() {
    }

    public static void loadLibrary(String name) {
        throw new UnsatisfiedLinkError("machine code for Android (" + name + ") does not run here");
    }

    public static void load(String path) {
        loadLibrary(path);
    }

    public static String lineSeparator() {
        return "\n";
    }

    public static synchronized Properties getProperties() {
        if (properties == null) {
            properties = new Properties();
            properties.setProperty("line.separator", "\n");
            properties.setProperty("file.separator", "/");
            properties.setProperty("path.separator", ":");
            properties.setProperty("java.vm.name", "uno");
            properties.setProperty("java.version", "17");
            properties.setProperty("java.specification.version", "0.9");
            properties.setProperty("os.name", "unoKernel");
            properties.setProperty("os.arch", "x86_64");
            properties.setProperty("file.encoding", "UTF-8");
        }
        return properties;
    }

    public static String getProperty(String name) {
        return getProperties().getProperty(name);
    }

    public static String getProperty(String name, String other) {
        return getProperties().getProperty(name, other);
    }

    public static String setProperty(String name, String value) {
        return (String) getProperties().setProperty(name, value);
    }

    public static String getenv(String name) {
        return null;
    }

    public static Map<String, String> getenv() {
        return Collections.emptyMap();
    }

    public static SecurityManager getSecurityManager() {
        return null;
    }
}
