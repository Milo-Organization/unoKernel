package java.util.concurrent;

import java.util.Collection;
import java.util.Queue;

public interface BlockingQueue<E> extends Queue<E> {
    void put(E item) throws InterruptedException;

    boolean offer(E item, long time, TimeUnit unit) throws InterruptedException;

    E take() throws InterruptedException;

    E poll(long time, TimeUnit unit) throws InterruptedException;

    int remainingCapacity();

    int drainTo(Collection<? super E> to);

    int drainTo(Collection<? super E> to, int most);
}
