package java.io;

public class BufferedOutputStream extends FilterOutputStream {
    private final byte[] bytes;
    private int count;

    public BufferedOutputStream(OutputStream out) {
        this(out, 8192);
    }

    public BufferedOutputStream(OutputStream out, int room) {
        super(out);
        bytes = new byte[room];
    }

    private void send() throws IOException {
        out.write(bytes, 0, count);
        count = 0;
    }

    @Override
    public synchronized void write(int value) throws IOException {
        if (count == bytes.length) {
            send();
        }
        bytes[count++] = (byte) value;
    }

    @Override
    public synchronized void write(byte[] from, int start, int length) throws IOException {
        if (count + length > bytes.length) {
            send();
        }
        if (length > bytes.length) {
            out.write(from, start, length);
            return;
        }
        System.arraycopy(from, start, bytes, count, length);
        count += length;
    }

    @Override
    public synchronized void flush() throws IOException {
        send();
        out.flush();
    }
}
