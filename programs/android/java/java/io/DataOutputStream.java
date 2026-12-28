package java.io;

public class DataOutputStream extends FilterOutputStream {
    protected int written;

    public DataOutputStream(OutputStream out) {
        super(out);
    }

    private void number(long value, int bytes) throws IOException {
        for (int i = bytes - 1; i >= 0; i--) {
            write((int) (value >> i * 8));
        }
    }

    @Override
    public synchronized void write(int value) throws IOException {
        out.write(value);
        written++;
    }

    @Override
    public synchronized void write(byte[] bytes, int start, int count) throws IOException {
        out.write(bytes, start, count);
        written += count;
    }

    public final int size() {
        return written;
    }

    public final void writeBoolean(boolean value) throws IOException {
        write(value ? 1 : 0);
    }

    public final void writeByte(int value) throws IOException {
        write(value);
    }

    public final void writeShort(int value) throws IOException {
        number(value, 2);
    }

    public final void writeChar(int value) throws IOException {
        number(value, 2);
    }

    public final void writeInt(int value) throws IOException {
        number(value, 4);
    }

    public final void writeLong(long value) throws IOException {
        number(value, 8);
    }

    public final void writeFloat(float value) throws IOException {
        writeInt(Float.floatToIntBits(value));
    }

    public final void writeDouble(double value) throws IOException {
        writeLong(Double.doubleToLongBits(value));
    }

    public final void writeBytes(String text) throws IOException {
        for (int i = 0; i < text.length(); i++) {
            write(text.charAt(i));
        }
    }

    public final void writeUTF(String text) throws IOException {
        byte[] bytes = text.getBytes();
        if (bytes.length > 65535) {
            throw new IOException("encoded string too long: " + bytes.length + " bytes");
        }
        writeShort(bytes.length);
        write(bytes, 0, bytes.length);
    }
}
