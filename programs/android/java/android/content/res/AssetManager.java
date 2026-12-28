package android.content.res;

import java.io.ByteArrayInputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.util.TreeSet;

public final class AssetManager implements AutoCloseable {
    public static final int ACCESS_UNKNOWN = 0;
    public static final int ACCESS_RANDOM = 1;
    public static final int ACCESS_STREAMING = 2;
    public static final int ACCESS_BUFFER = 3;

    private static byte[] read(String name) throws FileNotFoundException {
        byte[] data = uno.Packed.file(1, "assets/" + name);
        if (data == null) {
            throw new FileNotFoundException(name);
        }
        return data;
    }

    public InputStream open(String name) throws IOException {
        return new ByteArrayInputStream(read(name));
    }

    public InputStream open(String name, int mode) throws IOException {
        return open(name);
    }

    public AssetFileDescriptor openFd(String name) throws IOException {
        return new AssetFileDescriptor(read(name));
    }

    public XmlResourceParser openXmlResourceParser(String name) throws IOException {
        XmlResourceParser parser = uno.XmlFile.open(1, name);
        if (parser == null) {
            throw new FileNotFoundException(name);
        }
        return parser;
    }

    public String[] list(String folder) throws IOException {
        String start = folder.isEmpty() ? "assets/" : "assets/" + folder + "/";
        TreeSet<String> names = new TreeSet<>();
        for (String file : uno.Packed.files(1, start)) {
            String rest = file.substring(start.length());
            int end = rest.indexOf('/');
            names.add(end < 0 ? rest : rest.substring(0, end));
        }
        return names.toArray(new String[0]);
    }

    public String[] getLocales() {
        return new String[] {java.util.Locale.getDefault().toLanguageTag()};
    }

    @Override
    public void close() {
    }
}
