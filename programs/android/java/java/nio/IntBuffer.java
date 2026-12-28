package java.nio;

/** Numbers of one kind that are in a buffer of bytes. */
public class IntBuffer extends Buffer {
    private final ByteBuffer data;

    IntBuffer(ByteBuffer data) {
        super(0, data.capacity / 4, data.capacity / 4);
        this.data = data;
    }

    private IntBuffer(ByteBuffer data, int position, int limit) {
        super(position, limit, data.capacity / 4);
        this.data = data;
    }

    public static IntBuffer allocate(int count) {
        return new IntBuffer(ByteBuffer.allocate(count * 4).order(ByteOrder.nativeOrder()));
    }

    public static IntBuffer wrap(int[] values) {
        IntBuffer buffer = allocate(values.length);
        buffer.put(values);
        buffer.position = 0;
        return buffer;
    }

    public IntBuffer duplicate() {
        return new IntBuffer(data, position, limit);
    }

    public IntBuffer asReadOnlyBuffer() {
        return new IntBuffer(data.asReadOnlyBuffer().order(data.order()), position, limit);
    }

    public int get() {
        return data.getInt(take(1) * 4);
    }

    public int get(int index) {
        return data.getInt(check(index, 1) * 4);
    }

    public IntBuffer get(int[] result) {
        return get(result, 0, result.length);
    }

    public IntBuffer get(int[] result, int at, int count) {
        int from = take(count);
        for (int i = 0; i < count; i++) {
            result[at + i] = data.getInt((from + i) * 4);
        }
        return this;
    }

    public IntBuffer put(int value) {
        data.putInt(fill(1) * 4, value);
        return this;
    }

    public IntBuffer put(int index, int value) {
        data.putInt(check(index, 1) * 4, value);
        return this;
    }

    public IntBuffer put(int[] values) {
        return put(values, 0, values.length);
    }

    public IntBuffer put(int[] values, int at, int count) {
        int to = fill(count);
        for (int i = 0; i < count; i++) {
            data.putInt((to + i) * 4, values[at + i]);
        }
        return this;
    }

    @Override
    public IntBuffer position(int position) {
        super.position(position);
        return this;
    }

    @Override
    public IntBuffer limit(int limit) {
        super.limit(limit);
        return this;
    }

    @Override
    public IntBuffer clear() {
        super.clear();
        return this;
    }

    @Override
    public IntBuffer flip() {
        super.flip();
        return this;
    }

    @Override
    public IntBuffer rewind() {
        super.rewind();
        return this;
    }

    public ByteOrder order() {
        return data.order();
    }
}
