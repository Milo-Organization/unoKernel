package java.io;

public class ByteArrayInputStream extends InputStream {
    protected byte[] buf;
    protected int pos;
    protected int mark;
    protected int count;

    public ByteArrayInputStream(byte[] bytes) {
        this(bytes, 0, bytes.length);
    }

    public ByteArrayInputStream(byte[] bytes, int start, int length) {
        buf = bytes;
        pos = start;
        mark = start;
        count = Math.min(start + length, bytes.length);
    }

    @Override
    public synchronized int read() {
        return pos < count ? buf[pos++] & 0xff : -1;
    }

    @Override
    public synchronized int read(byte[] to, int start, int length) {
        if (length == 0) {
            return 0;
        }
        int real = Math.min(length, count - pos);
        if (real <= 0) {
            return -1;
        }
        System.arraycopy(buf, pos, to, start, real);
        pos += real;
        return real;
    }

    @Override
    public synchronized long skip(long length) {
        int real = (int) Math.max(0, Math.min(length, count - pos));
        pos += real;
        return real;
    }

    @Override
    public synchronized int available() {
        return count - pos;
    }

    @Override
    public boolean markSupported() {
        return true;
    }

    @Override
    public void mark(int limit) {
        mark = pos;
    }

    @Override
    public synchronized void reset() {
        pos = mark;
    }

    @Override
    public void close() {
    }
}
