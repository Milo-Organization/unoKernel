package java.io;

public abstract class InputStream implements Closeable {
    public abstract int read() throws IOException;

    public int read(byte[] to) throws IOException {
        return read(to, 0, to.length);
    }

    public int read(byte[] to, int start, int count) throws IOException {
        if (count == 0) {
            return 0;
        }
        int done = 0;
        for (; done < count; done++) {
            int value = read();
            if (value < 0) {
                return done == 0 ? -1 : done;
            }
            to[start + done] = (byte) value;
        }
        return done;
    }

    public byte[] readAllBytes() throws IOException {
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        transferTo(all);
        return all.toByteArray();
    }

    public long transferTo(OutputStream to) throws IOException {
        byte[] part = new byte[8192];
        long all = 0;
        for (int count = read(part); count >= 0; count = read(part)) {
            to.write(part, 0, count);
            all += count;
        }
        return all;
    }

    public long skip(long count) throws IOException {
        long done = 0;
        while (done < count && read() >= 0) {
            done++;
        }
        return done;
    }

    public int available() throws IOException {
        return 0;
    }

    public void mark(int limit) {
    }

    public void reset() throws IOException {
        throw new IOException("mark/reset not supported");
    }

    public boolean markSupported() {
        return false;
    }

    @Override
    public void close() throws IOException {
    }
}
