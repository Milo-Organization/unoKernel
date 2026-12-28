package java.util;

public abstract class TimerTask implements Runnable {
    long time;
    long period;
    boolean isCanceled;

    protected TimerTask() {
    }

    public boolean cancel() {
        boolean wasActive = !isCanceled;
        isCanceled = true;
        return wasActive;
    }

    public long scheduledExecutionTime() {
        return time;
    }
}
