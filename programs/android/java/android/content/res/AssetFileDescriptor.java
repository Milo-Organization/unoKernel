package android.content.res;

import java.io.ByteArrayInputStream;
import java.io.Closeable;
import java.io.FileInputStream;
import java.io.IOException;

/** A file that is packed with the app. */
public class AssetFileDescriptor implements Closeable {
    public static final long UNKNOWN_LENGTH = -1;
    private final byte[] data;

    AssetFileDescriptor(byte[] data) {
        this.data = data;
    }

    public long getStartOffset() {
        return 0;
    }

    public long getLength() {
        return data.length;
    }

    public long getDeclaredLength() {
        return data.length;
    }

    /** All that is in it. */
    public byte[] bytes() {
        return data;
    }

    public ByteArrayInputStream open() {
        return new ByteArrayInputStream(data);
    }

    @Override
    public void close() throws IOException {
    }
}
