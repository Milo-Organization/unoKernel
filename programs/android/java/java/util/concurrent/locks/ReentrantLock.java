package java.util.concurrent.locks;

import java.util.concurrent.TimeUnit;

public class ReentrantLock implements Lock, java.io.Serializable {
    private Thread owner;
    private int count;

    public ReentrantLock() {
    }

    public ReentrantLock(boolean isFair) {
    }

    private void take(int times) throws InterruptedException {
        while (owner != null && owner != Thread.currentThread()) {
            wait();
        }
        owner = Thread.currentThread();
        count += times;
    }

    /** Takes the lock, however often someone interrupts it. */
    private synchronized void takeSurely(int times) {
        boolean wasInterrupted = false;
        while (true) {
            try {
                take(times);
                break;
            } catch (InterruptedException error) {
                wasInterrupted = true;
            }
        }
        if (wasInterrupted) {
            Thread.currentThread().interrupt();
        }
    }

    @Override
    public void lock() {
        takeSurely(1);
    }

    @Override
    public synchronized void lockInterruptibly() throws InterruptedException {
        take(1);
    }

    @Override
    public synchronized boolean tryLock() {
        if (owner != null && owner != Thread.currentThread()) {
            return false;
        }
        owner = Thread.currentThread();
        count++;
        return true;
    }

    @Override
    public synchronized boolean tryLock(long time, TimeUnit unit) throws InterruptedException {
        long end = System.nanoTime() + unit.toNanos(time);
        while (!tryLock()) {
            long rest = end - System.nanoTime();
            if (rest <= 0) {
                return false;
            }
            wait(rest / 1000000 + 1);
        }
        return true;
    }

    @Override
    public synchronized void unlock() {
        if (owner != Thread.currentThread()) {
            throw new IllegalMonitorStateException();
        }
        if (--count == 0) {
            owner = null;
            notifyAll();
        }
    }

    /** Lets go completely. Gives how often it was locked. */
    private synchronized int leave() {
        if (owner != Thread.currentThread()) {
            throw new IllegalMonitorStateException();
        }
        int times = count;
        count = 0;
        owner = null;
        notifyAll();
        return times;
    }

    public synchronized boolean isLocked() {
        return owner != null;
    }

    public synchronized boolean isHeldByCurrentThread() {
        return owner == Thread.currentThread();
    }

    public synchronized int getHoldCount() {
        return isHeldByCurrentThread() ? count : 0;
    }

    @Override
    public Condition newCondition() {
        return new Waiting();
    }

    private class Waiting implements Condition {
        private long signals;
        private long waiting;

        private boolean waitFor(long nanoseconds) throws InterruptedException {
            boolean isSignaled = true;
            int times;
            synchronized (this) {
                times = leave();
                waiting++;
                long end = System.nanoTime() + nanoseconds;
                try {
                    while (signals == 0) {
                        long rest = end - System.nanoTime();
                        if (nanoseconds != 0 && rest <= 0) {
                            isSignaled = false;
                            break;
                        }
                        wait(nanoseconds == 0 ? 0 : rest / 1000000 + 1);
                    }
                    signals -= isSignaled ? 1 : 0;
                } finally {
                    waiting--;
                    signals = Math.min(signals, waiting);
                }
            }
            takeSurely(times);
            return isSignaled;
        }

        @Override
        public void await() throws InterruptedException {
            waitFor(0);
        }

        @Override
        public boolean await(long time, TimeUnit unit) throws InterruptedException {
            return waitFor(Math.max(unit.toNanos(time), 1));
        }

        @Override
        public synchronized void signal() {
            signals = Math.min(signals + 1, waiting);
            notifyAll();
        }

        @Override
        public synchronized void signalAll() {
            signals = waiting;
            notifyAll();
        }
    }
}
