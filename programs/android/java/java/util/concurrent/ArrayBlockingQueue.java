package java.util.concurrent;

public class ArrayBlockingQueue<E> extends LinkedBlockingQueue<E> {
    public ArrayBlockingQueue(int most) {
        super(most);
    }

    public ArrayBlockingQueue(int most, boolean isFair) {
        super(most);
    }
}
