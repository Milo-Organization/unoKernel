package java.lang;

public class Thread implements Runnable {
    public static final int MIN_PRIORITY = 1;
    public static final int NORM_PRIORITY = 5;
    public static final int MAX_PRIORITY = 10;

    public enum State {
        NEW, RUNNABLE, BLOCKED, WAITING, TIMED_WAITING, TERMINATED
    }

    public interface UncaughtExceptionHandler {
        void uncaughtException(Thread thread, Throwable error);
    }

    private static int count;
    private static UncaughtExceptionHandler defaultHandler;

    private final Runnable action;
    private final long id;
    private String name;
    private boolean isDaemon;
    private int priority = NORM_PRIORITY;
    private State state = State.NEW;
    private UncaughtExceptionHandler handler;
    ThreadLocal.Values values;

    public Thread() {
        this(null, null, null);
    }

    public Thread(Runnable action) {
        this(null, action, null);
    }

    public Thread(String name) {
        this(null, null, name);
    }

    public Thread(Runnable action, String name) {
        this(null, action, name);
    }

    public Thread(ThreadGroup group, Runnable action) {
        this(group, action, null);
    }

    public Thread(ThreadGroup group, String name) {
        this(group, null, name);
    }

    public Thread(ThreadGroup group, Runnable action, String name, long stackSize) {
        this(group, action, name);
    }

    public Thread(ThreadGroup group, Runnable action, String name) {
        this.action = action;
        this.id = nextNumber();
        this.name = name == null ? "Thread-" + id : name;
    }

    /** The runtime makes the first thread without a constructor. */
    private void prepareMain() {
        name = "main";
        state = State.RUNNABLE;
        priority = NORM_PRIORITY;
    }

    private static synchronized int nextNumber() {
        return ++count;
    }

    public static native Thread currentThread();

    public static native void sleep(long milliseconds) throws InterruptedException;

    public static void sleep(long milliseconds, int nanoseconds) throws InterruptedException {
        sleep(milliseconds);
    }

    public static native void yield();

    private static native void start(Thread thread);

    private static native void interrupt(Thread thread);

    private static native boolean isInterrupted(Thread thread, boolean clears);

    public static native boolean holdsLock(Object object);

    public synchronized void start() {
        if (state != State.NEW) {
            throw new IllegalThreadStateException("the thread has started before");
        }
        state = State.RUNNABLE;
        start(this);
    }

    @Override
    public void run() {
        if (action != null) {
            action.run();
        }
    }

    /** The runtime calls this in the new thread. */
    private void runAll() {
        try {
            run();
        } catch (Throwable error) {
            UncaughtExceptionHandler own = getUncaughtExceptionHandler();
            if (own != null) {
                own.uncaughtException(this, error);
            } else {
                error.printStackTrace();
            }
        }
        synchronized (this) {
            state = State.TERMINATED;
            notifyAll();
        }
    }

    public final void join() throws InterruptedException {
        join(0);
    }

    public final synchronized void join(long milliseconds) throws InterruptedException {
        long end = System.currentTimeMillis() + milliseconds;
        while (isAlive()) {
            long rest = end - System.currentTimeMillis();
            if (milliseconds != 0 && rest <= 0) {
                return;
            }
            wait(milliseconds == 0 ? 0 : rest);
        }
    }

    public final boolean isAlive() {
        return state != State.NEW && state != State.TERMINATED;
    }

    public State getState() {
        return state;
    }

    public void interrupt() {
        interrupt(this);
    }

    public boolean isInterrupted() {
        return isInterrupted(this, false);
    }

    public static boolean interrupted() {
        return isInterrupted(currentThread(), true);
    }

    public final String getName() {
        return name;
    }

    public final void setName(String name) {
        this.name = name;
    }

    public long getId() {
        return id;
    }

    public final int getPriority() {
        return priority;
    }

    public final void setPriority(int priority) {
        this.priority = priority;
    }

    public final boolean isDaemon() {
        return isDaemon;
    }

    public final void setDaemon(boolean isDaemon) {
        this.isDaemon = isDaemon;
    }

    public ClassLoader getContextClassLoader() {
        return ClassLoader.getSystemClassLoader();
    }

    public void setContextClassLoader(ClassLoader loader) {
    }

    public final ThreadGroup getThreadGroup() {
        return ThreadGroup.MAIN;
    }

    public StackTraceElement[] getStackTrace() {
        return this == currentThread() ? new Throwable().getStackTrace() : new StackTraceElement[0];
    }

    public UncaughtExceptionHandler getUncaughtExceptionHandler() {
        return handler != null ? handler : defaultHandler;
    }

    public void setUncaughtExceptionHandler(UncaughtExceptionHandler handler) {
        this.handler = handler;
    }

    public static UncaughtExceptionHandler getDefaultUncaughtExceptionHandler() {
        return defaultHandler;
    }

    public static void setDefaultUncaughtExceptionHandler(UncaughtExceptionHandler handler) {
        defaultHandler = handler;
    }

    @Override
    public String toString() {
        return "Thread[" + name + "," + priority + ",main]";
    }
}
