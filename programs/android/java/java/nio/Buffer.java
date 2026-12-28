package java.nio;

public abstract class Buffer {
    int position;
    int limit;
    final int capacity;
    int mark = -1;

    Buffer(int position, int limit, int capacity) {
        this.position = position;
        this.limit = limit;
        this.capacity = capacity;
    }

    public final int capacity() {
        return capacity;
    }

    public final int position() {
        return position;
    }

    public Buffer position(int position) {
        if (position < 0 || position > limit) {
            throw new IllegalArgumentException("newPosition > limit: (" + position + " > " + limit + ")");
        }
        this.position = position;
        return this;
    }

    public final int limit() {
        return limit;
    }

    public Buffer limit(int limit) {
        if (limit < 0 || limit > capacity) {
            throw new IllegalArgumentException("newLimit > capacity: (" + limit + " > " + capacity + ")");
        }
        this.limit = limit;
        position = Math.min(position, limit);
        return this;
    }

    public Buffer mark() {
        mark = position;
        return this;
    }

    public Buffer reset() {
        if (mark < 0) {
            throw new InvalidMarkException();
        }
        position = mark;
        return this;
    }

    public Buffer clear() {
        position = 0;
        limit = capacity;
        mark = -1;
        return this;
    }

    public Buffer flip() {
        limit = position;
        position = 0;
        mark = -1;
        return this;
    }

    public Buffer rewind() {
        position = 0;
        mark = -1;
        return this;
    }

    public final int remaining() {
        return limit - position;
    }

    public final boolean hasRemaining() {
        return position < limit;
    }

    public boolean isDirect() {
        return false;
    }

    /** Takes places for reading. */
    final int take(int count) {
        if (limit - position < count) {
            throw new BufferUnderflowException();
        }
        position += count;
        return position - count;
    }

    /** Takes places for writing. */
    final int fill(int count) {
        if (limit - position < count) {
            throw new BufferOverflowException();
        }
        position += count;
        return position - count;
    }

    final int check(int index, int count) {
        if (index < 0 || index + count > limit) {
            throw new IndexOutOfBoundsException(String.valueOf(index));
        }
        return index;
    }

    @Override
    public String toString() {
        return getClass().getName() + "[pos=" + position + " lim=" + limit + " cap=" + capacity + "]";
    }
}
