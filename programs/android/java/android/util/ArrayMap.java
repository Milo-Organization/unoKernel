package android.util;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.Map;

public final class ArrayMap<K, V> extends LinkedHashMap<K, V> {
    public ArrayMap() {
    }

    public ArrayMap(int room) {
    }

    public ArrayMap(ArrayMap<K, V> other) {
        if (other != null) {
            putAll(other);
        }
    }

    public K keyAt(int place) {
        return new ArrayList<>(keySet()).get(place);
    }

    public V valueAt(int place) {
        return new ArrayList<>(values()).get(place);
    }

    public V setValueAt(int place, V value) {
        return put(keyAt(place), value);
    }

    public V removeAt(int place) {
        return remove(keyAt(place));
    }

    public int indexOfKey(Object key) {
        return new ArrayList<Object>(keySet()).indexOf(key);
    }

    public int indexOfValue(Object value) {
        return new ArrayList<Object>(values()).indexOf(value);
    }

    public void putAll(ArrayMap<? extends K, ? extends V> other) {
        putAll((Map<? extends K, ? extends V>) other);
    }
}
