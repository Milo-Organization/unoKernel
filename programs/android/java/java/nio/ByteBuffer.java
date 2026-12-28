package java.nio;

public class ByteBuffer extends Buffer implements Comparable<ByteBuffer> {
    private final byte[] data;
    private final int start;
    private final boolean isReadOnly;
    private boolean isLittle;

    private ByteBuffer(byte[] data, int start, int position, int limit, int capacity, boolean isReadOnly) {
        super(position, limit, capacity);
        this.data = data;
        this.start = start;
        this.isReadOnly = isReadOnly;
    }

    public static ByteBuffer allocate(int size) {
        return wrap(new byte[size]);
    }

    public static ByteBuffer allocateDirect(int size) {
        return allocate(size);
    }

    public static ByteBuffer wrap(byte[] data) {
        return new ByteBuffer(data, 0, 0, data.length, data.length, false);
    }

    public static ByteBuffer wrap(byte[] data, int start, int count) {
        return new ByteBuffer(data, 0, start, start + count, data.length, false);
    }

    public final ByteOrder order() {
        return isLittle ? ByteOrder.LITTLE_ENDIAN : ByteOrder.BIG_ENDIAN;
    }

    public final ByteBuffer order(ByteOrder order) {
        isLittle = order == ByteOrder.LITTLE_ENDIAN;
        return this;
    }

    public ByteBuffer slice() {
        return new ByteBuffer(data, start + position, 0, remaining(), remaining(), isReadOnly);
    }

    public ByteBuffer duplicate() {
        return new ByteBuffer(data, start, position, limit, capacity, isReadOnly);
    }

    public ByteBuffer asReadOnlyBuffer() {
        return new ByteBuffer(data, start, position, limit, capacity, true);
    }

    public boolean isReadOnly() {
        return isReadOnly;
    }

    public final boolean hasArray() {
        return !isReadOnly;
    }

    public final byte[] array() {
        return data;
    }

    public final int arrayOffset() {
        return start;
    }

    @Override
    public ByteBuffer position(int position) {
        super.position(position);
        return this;
    }

    @Override
    public ByteBuffer limit(int limit) {
        super.limit(limit);
        return this;
    }

    @Override
    public ByteBuffer mark() {
        super.mark();
        return this;
    }

    @Override
    public ByteBuffer reset() {
        super.reset();
        return this;
    }

    @Override
    public ByteBuffer clear() {
        super.clear();
        return this;
    }

    @Override
    public ByteBuffer flip() {
        super.flip();
        return this;
    }

    @Override
    public ByteBuffer rewind() {
        super.rewind();
        return this;
    }

    public ByteBuffer compact() {
        System.arraycopy(data, start + position, data, start, remaining());
        position = remaining();
        limit = capacity;
        return this;
    }

    private long read(int at, int size) {
        long value = 0;
        for (int i = 0; i < size; i++) {
            value = value << 8 | data[start + at + (isLittle ? size - 1 - i : i)] & 0xFF;
        }
        return value;
    }

    private void write(int at, int size, long value) {
        if (isReadOnly) {
            throw new ReadOnlyBufferException();
        }
        for (int i = 0; i < size; i++) {
            data[start + at + (isLittle ? i : size - 1 - i)] = (byte) value;
            value >>= 8;
        }
    }

    public byte get() {
        return data[start + take(1)];
    }

    public byte get(int index) {
        return data[start + check(index, 1)];
    }

    public ByteBuffer get(byte[] result) {
        return get(result, 0, result.length);
    }

    public ByteBuffer get(byte[] result, int at, int count) {
        System.arraycopy(data, start + take(count), result, at, count);
        return this;
    }

    public ByteBuffer put(byte value) {
        write(fill(1), 1, value);
        return this;
    }

    public ByteBuffer put(int index, byte value) {
        write(check(index, 1), 1, value);
        return this;
    }

    public ByteBuffer put(byte[] values) {
        return put(values, 0, values.length);
    }

    public ByteBuffer put(byte[] values, int at, int count) {
        if (isReadOnly) {
            throw new ReadOnlyBufferException();
        }
        System.arraycopy(values, at, data, start + fill(count), count);
        return this;
    }

    public ByteBuffer put(ByteBuffer other) {
        int count = other.remaining();
        return put(other.data, other.start + other.take(count), count);
    }

    public short getShort() {
        return (short) read(take(2), 2);
    }

    public short getShort(int index) {
        return (short) read(check(index, 2), 2);
    }

    public ByteBuffer putShort(short value) {
        write(fill(2), 2, value);
        return this;
    }

    public ByteBuffer putShort(int index, short value) {
        write(check(index, 2), 2, value);
        return this;
    }

    public char getChar() {
        return (char) read(take(2), 2);
    }

    public char getChar(int index) {
        return (char) read(check(index, 2), 2);
    }

    public ByteBuffer putChar(char value) {
        write(fill(2), 2, value);
        return this;
    }

    public ByteBuffer putChar(int index, char value) {
        write(check(index, 2), 2, value);
        return this;
    }

    public int getInt() {
        return (int) read(take(4), 4);
    }

    public int getInt(int index) {
        return (int) read(check(index, 4), 4);
    }

    public ByteBuffer putInt(int value) {
        write(fill(4), 4, value);
        return this;
    }

    public ByteBuffer putInt(int index, int value) {
        write(check(index, 4), 4, value);
        return this;
    }

    public long getLong() {
        return read(take(8), 8);
    }

    public long getLong(int index) {
        return read(check(index, 8), 8);
    }

    public ByteBuffer putLong(long value) {
        write(fill(8), 8, value);
        return this;
    }

    public ByteBuffer putLong(int index, long value) {
        write(check(index, 8), 8, value);
        return this;
    }

    public float getFloat() {
        return Float.intBitsToFloat(getInt());
    }

    public float getFloat(int index) {
        return Float.intBitsToFloat(getInt(index));
    }

    public ByteBuffer putFloat(float value) {
        return putInt(Float.floatToRawIntBits(value));
    }

    public ByteBuffer putFloat(int index, float value) {
        return putInt(index, Float.floatToRawIntBits(value));
    }

    public double getDouble() {
        return Double.longBitsToDouble(getLong());
    }

    public double getDouble(int index) {
        return Double.longBitsToDouble(getLong(index));
    }

    public ByteBuffer putDouble(double value) {
        return putLong(Double.doubleToRawLongBits(value));
    }

    public ByteBuffer putDouble(int index, double value) {
        return putLong(index, Double.doubleToRawLongBits(value));
    }

    public ShortBuffer asShortBuffer() {
        return new ShortBuffer(slice().order(order()));
    }

    public IntBuffer asIntBuffer() {
        return new IntBuffer(slice().order(order()));
    }

    public LongBuffer asLongBuffer() {
        return new LongBuffer(slice().order(order()));
    }

    public FloatBuffer asFloatBuffer() {
        return new FloatBuffer(slice().order(order()));
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof ByteBuffer && compareTo((ByteBuffer) other) == 0;
    }

    @Override
    public int hashCode() {
        int hash = 1;
        for (int i = limit - 1; i >= position; i--) {
            hash = 31 * hash + get(i);
        }
        return hash;
    }

    @Override
    public int compareTo(ByteBuffer other) {
        int count = Math.min(remaining(), other.remaining());
        for (int i = 0; i < count; i++) {
            int order = Byte.compare(get(position + i), other.get(other.position + i));
            if (order != 0) {
                return order;
            }
        }
        return remaining() - other.remaining();
    }
}
