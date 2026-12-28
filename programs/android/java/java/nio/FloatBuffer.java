package java.nio;

/** Numbers of one kind that are in a buffer of bytes. */
public class FloatBuffer extends Buffer {
    private final ByteBuffer data;

    FloatBuffer(ByteBuffer data) {
        super(0, data.capacity / 4, data.capacity / 4);
        this.data = data;
    }

    private FloatBuffer(ByteBuffer data, int position, int limit) {
        super(position, limit, data.capacity / 4);
        this.data = data;
    }

    public static FloatBuffer allocate(int count) {
        return new FloatBuffer(ByteBuffer.allocate(count * 4).order(ByteOrder.nativeOrder()));
    }

    public static FloatBuffer wrap(float[] values) {
        FloatBuffer buffer = allocate(values.length);
        buffer.put(values);
        buffer.position = 0;
        return buffer;
    }

    public FloatBuffer duplicate() {
        return new FloatBuffer(data, position, limit);
    }

    public FloatBuffer asReadOnlyBuffer() {
        return new FloatBuffer(data.asReadOnlyBuffer().order(data.order()), position, limit);
    }

    public float get() {
        return data.getFloat(take(1) * 4);
    }

    public float get(int index) {
        return data.getFloat(check(index, 1) * 4);
    }

    public FloatBuffer get(float[] result) {
        return get(result, 0, result.length);
    }

    public FloatBuffer get(float[] result, int at, int count) {
        int from = take(count);
        for (int i = 0; i < count; i++) {
            result[at + i] = data.getFloat((from + i) * 4);
        }
        return this;
    }

    public FloatBuffer put(float value) {
        data.putFloat(fill(1) * 4, value);
        return this;
    }

    public FloatBuffer put(int index, float value) {
        data.putFloat(check(index, 1) * 4, value);
        return this;
    }

    public FloatBuffer put(float[] values) {
        return put(values, 0, values.length);
    }

    public FloatBuffer put(float[] values, int at, int count) {
        int to = fill(count);
        for (int i = 0; i < count; i++) {
            data.putFloat((to + i) * 4, values[at + i]);
        }
        return this;
    }

    @Override
    public FloatBuffer position(int position) {
        super.position(position);
        return this;
    }

    @Override
    public FloatBuffer limit(int limit) {
        super.limit(limit);
        return this;
    }

    @Override
    public FloatBuffer clear() {
        super.clear();
        return this;
    }

    @Override
    public FloatBuffer flip() {
        super.flip();
        return this;
    }

    @Override
    public FloatBuffer rewind() {
        super.rewind();
        return this;
    }

    public ByteOrder order() {
        return data.order();
    }
}
