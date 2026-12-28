package java.io;

public class DataInputStream extends FilterInputStream {
    public DataInputStream(InputStream in) {
        super(in);
    }

    public final void readFully(byte[] to) throws IOException {
        readFully(to, 0, to.length);
    }

    public final void readFully(byte[] to, int start, int count) throws IOException {
        for (int done = 0; done < count;) {
            int part = in.read(to, start + done, count - done);
            if (part < 0) {
                throw new EOFException();
            }
            done += part;
        }
    }

    private long number(int bytes) throws IOException {
        long value = 0;
        for (int i = 0; i < bytes; i++) {
            value = value << 8 | readUnsignedByte();
        }
        return value;
    }

    public final int skipBytes(int count) throws IOException {
        return (int) skip(count);
    }

    public final boolean readBoolean() throws IOException {
        return readUnsignedByte() != 0;
    }

    public final byte readByte() throws IOException {
        return (byte) readUnsignedByte();
    }

    public final int readUnsignedByte() throws IOException {
        int value = in.read();
        if (value < 0) {
            throw new EOFException();
        }
        return value;
    }

    public final short readShort() throws IOException {
        return (short) number(2);
    }

    public final int readUnsignedShort() throws IOException {
        return (int) number(2);
    }

    public final char readChar() throws IOException {
        return (char) number(2);
    }

    public final int readInt() throws IOException {
        return (int) number(4);
    }

    public final long readLong() throws IOException {
        return number(8);
    }

    public final float readFloat() throws IOException {
        return Float.intBitsToFloat(readInt());
    }

    public final double readDouble() throws IOException {
        return Double.longBitsToDouble(readLong());
    }

    public final String readUTF() throws IOException {
        byte[] bytes = new byte[readUnsignedShort()];
        readFully(bytes);
        return new String(bytes);
    }
}
