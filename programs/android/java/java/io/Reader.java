package java.io;

public abstract class Reader implements Closeable {
    protected Object lock = this;

    public abstract int read(char[] to, int start, int count) throws IOException;

    public int read() throws IOException {
        char[] unit = new char[1];
        return read(unit, 0, 1) < 0 ? -1 : unit[0];
    }

    public int read(char[] to) throws IOException {
        return read(to, 0, to.length);
    }

    public long skip(long count) throws IOException {
        long done = 0;
        while (done < count && read() >= 0) {
            done++;
        }
        return done;
    }

    public boolean ready() throws IOException {
        return false;
    }

    public boolean markSupported() {
        return false;
    }

    public void mark(int limit) throws IOException {
        throw new IOException("mark() not supported");
    }

    public void reset() throws IOException {
        throw new IOException("reset() not supported");
    }

    @Override
    public abstract void close() throws IOException;
}
