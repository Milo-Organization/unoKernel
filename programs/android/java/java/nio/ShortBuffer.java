package java.nio;

/** Numbers of one kind that are in a buffer of bytes. */
public class ShortBuffer extends Buffer {
    private final ByteBuffer data;

    ShortBuffer(ByteBuffer data) {
        super(0, data.capacity / 2, data.capacity / 2);
        this.data = data;
    }

    private ShortBuffer(ByteBuffer data, int position, int limit) {
        super(position, limit, data.capacity / 2);
        this.data = data;
    }

    public static ShortBuffer allocate(int count) {
        return new ShortBuffer(ByteBuffer.allocate(count * 2).order(ByteOrder.nativeOrder()));
    }

    public static ShortBuffer wrap(short[] values) {
        ShortBuffer buffer = allocate(values.length);
        buffer.put(values);
        buffer.position = 0;
        return buffer;
    }

    public ShortBuffer duplicate() {
        return new ShortBuffer(data, position, limit);
    }

    public ShortBuffer asReadOnlyBuffer() {
        return new ShortBuffer(data.asReadOnlyBuffer().order(data.order()), position, limit);
    }

    public short get() {
        return data.getShort(take(1) * 2);
    }

    public short get(int index) {
        return data.getShort(check(index, 1) * 2);
    }

    public ShortBuffer get(short[] result) {
        return get(result, 0, result.length);
    }

    public ShortBuffer get(short[] result, int at, int count) {
        int from = take(count);
        for (int i = 0; i < count; i++) {
            result[at + i] = data.getShort((from + i) * 2);
        }
        return this;
    }

    public ShortBuffer put(short value) {
        data.putShort(fill(1) * 2, value);
        return this;
    }

    public ShortBuffer put(int index, short value) {
        data.putShort(check(index, 1) * 2, value);
        return this;
    }

    public ShortBuffer put(short[] values) {
        return put(values, 0, values.length);
    }

    public ShortBuffer put(short[] values, int at, int count) {
        int to = fill(count);
        for (int i = 0; i < count; i++) {
            data.putShort((to + i) * 2, values[at + i]);
        }
        return this;
    }

    @Override
    public ShortBuffer position(int position) {
        super.position(position);
        return this;
    }

    @Override
    public ShortBuffer limit(int limit) {
        super.limit(limit);
        return this;
    }

    @Override
    public ShortBuffer clear() {
        super.clear();
        return this;
    }

    @Override
    public ShortBuffer flip() {
        super.flip();
        return this;
    }

    @Override
    public ShortBuffer rewind() {
        super.rewind();
        return this;
    }

    public ByteOrder order() {
        return data.order();
    }
}
