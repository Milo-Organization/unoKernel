package java.lang.ref;

/** Nothing ever gets in here, which apps have to expect anyway. */
public class ReferenceQueue<T> {
    public Reference<? extends T> poll() {
        return null;
    }

    public Reference<? extends T> remove() throws InterruptedException {
        return remove(0);
    }

    public Reference<? extends T> remove(long milliseconds) throws InterruptedException {
        synchronized (this) {
            wait(milliseconds);
        }
        return null;
    }
}
