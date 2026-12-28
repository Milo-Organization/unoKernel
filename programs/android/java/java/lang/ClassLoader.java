package java.lang;

import java.io.InputStream;

public class ClassLoader {
    private static final ClassLoader ONLY = new ClassLoader();

    protected ClassLoader() {
    }

    protected ClassLoader(ClassLoader parent) {
    }

    public static ClassLoader getSystemClassLoader() {
        return ONLY;
    }

    public final ClassLoader getParent() {
        return null;
    }

    public Class<?> loadClass(String name) throws ClassNotFoundException {
        return Class.forName(name, false, this);
    }

    public InputStream getResourceAsStream(String name) {
        return null;
    }
}
