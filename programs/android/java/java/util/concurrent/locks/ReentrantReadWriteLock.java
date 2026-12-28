package java.util.concurrent.locks;

/** Readers wait for each other too, which is slower but just as right. */
public class ReentrantReadWriteLock implements ReadWriteLock {
    public static class ReadLock extends ReentrantLock {
    }

    public static class WriteLock extends ReentrantLock {
    }

    private final Lock both = new ReentrantLock();

    public ReentrantReadWriteLock() {
    }

    public ReentrantReadWriteLock(boolean isFair) {
    }

    @Override
    public Lock readLock() {
        return both;
    }

    @Override
    public Lock writeLock() {
        return both;
    }
}
