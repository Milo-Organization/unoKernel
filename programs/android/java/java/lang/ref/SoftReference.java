package java.lang.ref;

public class SoftReference<T> extends Reference<T> {
    private T object;

    public SoftReference(T object) {
        this.object = object;
    }

    public SoftReference(T object, ReferenceQueue<? super T> queue) {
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
