package java.nio;

/** Numbers of one kind that are in a buffer of bytes. */
public class LongBuffer extends Buffer {
    private final ByteBuffer data;

    LongBuffer(ByteBuffer data) {
        super(0, data.capacity / 8, data.capacity / 8);
        this.data = data;
    }

    private LongBuffer(ByteBuffer data, int position, int limit) {
        super(position, limit, data.capacity / 8);
        this.data = data;
    }

    public static LongBuffer allocate(int count) {
        return new LongBuffer(ByteBuffer.allocate(count * 8).order(ByteOrder.nativeOrder()));
    }

    public static LongBuffer wrap(long[] values) {
        LongBuffer buffer = allocate(values.length);
        buffer.put(values);
        buffer.position = 0;
        return buffer;
    }

    public LongBuffer duplicate() {
        return new LongBuffer(data, position, limit);
    }

    public LongBuffer asReadOnlyBuffer() {
        return new LongBuffer(data.asReadOnlyBuffer().order(data.order()), position, limit);
    }

    public long get() {
        return data.getLong(take(1) * 8);
    }

    public long get(int index) {
        return data.getLong(check(index, 1) * 8);
    }

    public LongBuffer get(long[] result) {
        return get(result, 0, result.length);
    }

    public LongBuffer get(long[] result, int at, int count) {
        int from = take(count);
        for (int i = 0; i < count; i++) {
            result[at + i] = data.getLong((from + i) * 8);
        }
        return this;
    }

    public LongBuffer put(long value) {
        data.putLong(fill(1) * 8, value);
        return this;
    }

    public LongBuffer put(int index, long value) {
        data.putLong(check(index, 1) * 8, value);
        return this;
    }

    public LongBuffer put(long[] values) {
        return put(values, 0, values.length);
    }

    public LongBuffer put(long[] values, int at, int count) {
        int to = fill(count);
        for (int i = 0; i < count; i++) {
            data.putLong((to + i) * 8, values[at + i]);
        }
        return this;
    }

    @Override
    public LongBuffer position(int position) {
        super.position(position);
        return this;
    }

    @Override
    public LongBuffer limit(int limit) {
        super.limit(limit);
        return this;
    }

    @Override
    public LongBuffer clear() {
        super.clear();
        return this;
    }

    @Override
    public LongBuffer flip() {
        super.flip();
        return this;
    }

    @Override
    public LongBuffer rewind() {
        super.rewind();
        return this;
    }

    public ByteOrder order() {
        return data.order();
    }
}
