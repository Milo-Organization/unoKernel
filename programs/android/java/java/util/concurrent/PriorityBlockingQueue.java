package java.util.concurrent;

import java.util.Comparator;
import java.util.PriorityQueue;

public class PriorityBlockingQueue<E> extends LinkedBlockingQueue<E> {
    public PriorityBlockingQueue() {
        super(new PriorityQueue<>(), Integer.MAX_VALUE);
    }

    public PriorityBlockingQueue(int room) {
        this();
    }

    public PriorityBlockingQueue(int room, Comparator<? super E> order) {
        super(new PriorityQueue<>(order), Integer.MAX_VALUE);
    }
}
