package java.util.concurrent;

import java.util.PriorityQueue;

public class DelayQueue<E extends Delayed> extends LinkedBlockingQueue<E> {
    public DelayQueue() {
        super(new PriorityQueue<>(), Integer.MAX_VALUE);
    }

    @Override
    long rest() {
        E first = items.peek();
        return first == null ? 0 : first.getDelay(TimeUnit.NANOSECONDS);
    }
}
