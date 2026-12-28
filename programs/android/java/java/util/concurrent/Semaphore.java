package java.util.concurrent;

public class Semaphore {
    private int permits;

    public Semaphore(int permits) {
        this.permits = permits;
    }

    public Semaphore(int permits, boolean isFair) {
        this(permits);
    }

    public void acquire() throws InterruptedException {
        acquire(1);
    }

    public synchronized void acquire(int count) throws InterruptedException {
        while (permits < count) {
            wait();
        }
        permits -= count;
    }

    public synchronized boolean tryAcquire() {
        if (permits < 1) {
            return false;
        }
        permits--;
        return true;
    }

    public synchronized boolean tryAcquire(long time, TimeUnit unit) throws InterruptedException {
        long end = System.nanoTime() + unit.toNanos(time);
        while (!tryAcquire()) {
            long rest = end - System.nanoTime();
            if (rest <= 0) {
                return false;
            }
            wait(rest / 1000000 + 1);
        }
        return true;
    }

    public void release() {
        release(1);
    }

    public synchronized void release(int count) {
        permits += count;
        notifyAll();
    }

    public synchronized int availablePermits() {
        return permits;
    }
}
