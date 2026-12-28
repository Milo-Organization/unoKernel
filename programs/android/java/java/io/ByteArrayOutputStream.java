package java.io;

public class ByteArrayOutputStream extends OutputStream {
    protected byte[] buf;
    protected int count;

    public ByteArrayOutputStream() {
        this(64);
    }

    public ByteArrayOutputStream(int room) {
        buf = new byte[Math.max(room, 16)];
    }

    private void makeRoom(int more) {
        if (count + more > buf.length) {
            buf = java.util.Arrays.copyOf(buf, Math.max(buf.length * 2, count + more));
        }
    }

    @Override
    public synchronized void write(int value) {
        makeRoom(1);
        buf[count++] = (byte) value;
    }

    @Override
    public synchronized void write(byte[] bytes, int start, int length) {
        makeRoom(length);
        System.arraycopy(bytes, start, buf, count, length);
        count += length;
    }

    public synchronized void writeTo(OutputStream to) throws IOException {
        to.write(buf, 0, count);
    }

    public synchronized byte[] toByteArray() {
        return java.util.Arrays.copyOf(buf, count);
    }

    public int size() {
        return count;
    }

    public void reset() {
        count = 0;
    }

    @Override
    public String toString() {
        return new String(buf, 0, count);
    }

    public String toString(String charset) throws UnsupportedEncodingException {
        return new String(buf, 0, count, charset);
    }

    @Override
    public void close() {
    }
}
