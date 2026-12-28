package java.io;

public class BufferedInputStream extends FilterInputStream {
    private byte[] bytes;
    private int place;
    private int end;
    private int mark = -1;

    public BufferedInputStream(InputStream in) {
        this(in, 8192);
    }

    public BufferedInputStream(InputStream in, int room) {
        super(in);
        bytes = new byte[room];
    }

    /** Whether there is something to read. What comes after a mark stays. */
    private boolean fill() throws IOException {
        if (place < end) {
            return true;
        }
        if (mark < 0) {
            place = 0;
            end = 0;
        } else if (end == bytes.length) {
            bytes = java.util.Arrays.copyOf(bytes, bytes.length * 2);
        }
        int count = in.read(bytes, end, bytes.length - end);
        end += Math.max(count, 0);
        return count > 0;
    }

    @Override
    public synchronized int read() throws IOException {
        return fill() ? bytes[place++] & 0xff : -1;
    }

    @Override
    public synchronized int read(byte[] to, int start, int count) throws IOException {
        if (count == 0) {
            return 0;
        }
        if (!fill()) {
            return -1;
        }
        int real = Math.min(count, end - place);
        System.arraycopy(bytes, place, to, start, real);
        place += real;
        return real;
    }

    @Override
    public synchronized long skip(long count) throws IOException {
        long done = 0;
        while (done < count && fill()) {
            int real = (int) Math.min(count - done, end - place);
            place += real;
            done += real;
        }
        return done;
    }

    @Override
    public synchronized int available() throws IOException {
        return end - place + in.available();
    }

    @Override
    public boolean markSupported() {
        return true;
    }

    @Override
    public synchronized void mark(int limit) {
        mark = place;
    }

    @Override
    public synchronized void reset() throws IOException {
        if (mark < 0) {
            throw new IOException("Resetting to invalid mark");
        }
        place = mark;
    }
}
