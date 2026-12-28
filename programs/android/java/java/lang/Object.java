package java.lang;

/** What every object can do. */
public class Object {
    public Object() {
    }

    public final native Class<?> getClass();

    public native int hashCode();

    public boolean equals(Object other) {
        return this == other;
    }

    protected native Object clone() throws CloneNotSupportedException;

    public String toString() {
        return getClass().getName() + "@" + Integer.toHexString(hashCode());
    }

    public final native void notify();

    public final native void notifyAll();

    public final void wait() throws InterruptedException {
        waitFor(Long.MAX_VALUE);
    }

    public final void wait(long milliseconds) throws InterruptedException {
        waitFor(milliseconds == 0 ? Long.MAX_VALUE : milliseconds);
    }

    public final void wait(long milliseconds, int nanoseconds) throws InterruptedException {
        wait(nanoseconds > 0 ? milliseconds + 1 : milliseconds);
    }

    private native void waitFor(long milliseconds) throws InterruptedException;

    protected void finalize() throws Throwable {
    }
}
