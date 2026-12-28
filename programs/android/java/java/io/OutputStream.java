package java.io;

public abstract class OutputStream implements Closeable, Flushable {
    public abstract void write(int value) throws IOException;

    public void write(byte[] bytes) throws IOException {
        write(bytes, 0, bytes.length);
    }

    public void write(byte[] bytes, int start, int count) throws IOException {
        for (int i = 0; i < count; i++) {
            write(bytes[start + i]);
        }
    }

    @Override
    public void flush() throws IOException {
    }

    @Override
    public void close() throws IOException {
    }
}
