package android.util;

import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashSet;

public final class ArraySet<E> extends LinkedHashSet<E> {
    public ArraySet() {
    }

    public ArraySet(int room) {
    }

    public ArraySet(Collection<? extends E> other) {
        if (other != null) {
            addAll(other);
        }
    }

    public E valueAt(int place) {
        return new ArrayList<>(this).get(place);
    }

    public int indexOf(Object value) {
        return new ArrayList<Object>(this).indexOf(value);
    }

    public E removeAt(int place) {
        E value = valueAt(place);
        remove(value);
        return value;
    }
}
