package java.lang.ref;

public class PhantomReference<T> extends Reference<T> {
    public PhantomReference(T object, ReferenceQueue<? super T> queue) {
    }

    @Override
    public T get() {
        return null;
    }

    @Override
    public void clear() {
    }
}
