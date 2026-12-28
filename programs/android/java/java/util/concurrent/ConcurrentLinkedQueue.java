package java.util.concurrent;

import java.util.Collection;

public class ConcurrentLinkedQueue<E> extends LinkedBlockingQueue<E> {
    public ConcurrentLinkedQueue() {
    }

    public ConcurrentLinkedQueue(Collection<? extends E> others) {
        super(others);
    }
}
