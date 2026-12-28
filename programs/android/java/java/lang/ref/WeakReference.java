package java.lang.ref;

public class WeakReference<T> extends Reference<T> {
    /** The runtime knows this field, and that it does not keep the object. */
    private T object;

    public WeakReference(T object) {
        this.object = object;
    }

    public WeakReference(T object, ReferenceQueue<? super T> queue) {
        this.object = object;
    }

    @Override
    public T get() {
        return object;
    }

    @Override
    public void clear() {
        object = null;
    }
}
