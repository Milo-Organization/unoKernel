package android.util;

import java.util.LinkedHashMap;
import java.util.Map;

public class LruCache<K, V> {
    private final LinkedHashMap<K, V> all = new LinkedHashMap<>();
    private int room;
    private int size;
    private int hits;
    private int misses;

    public LruCache(int room) {
        if (room <= 0) {
            throw new IllegalArgumentException("maxSize <= 0");
        }
        this.room = room;
    }

    public final synchronized V get(K key) {
        V value = all.remove(key);
        if (value != null) {
            // The one that was used last goes to the end.
            all.put(key, value);
            hits++;
            return value;
        }
        misses++;
        value = create(key);
        if (value != null) {
            put(key, value);
        }
        return value;
    }

    public final synchronized V put(K key, V value) {
        size += sizeOf(key, value);
        V old = all.remove(key);
        all.put(key, value);
        if (old != null) {
            size -= sizeOf(key, old);
            entryRemoved(false, key, old, value);
        }
        trimToSize(room);
        return old;
    }

    public synchronized void trimToSize(int room) {
        while (size > room && !all.isEmpty()) {
            Map.Entry<K, V> oldest = all.entrySet().iterator().next();
            K key = oldest.getKey();
            V value = oldest.getValue();
            all.remove(key);
            size -= sizeOf(key, value);
            entryRemoved(true, key, value, null);
        }
    }

    public final synchronized V remove(K key) {
        V old = all.remove(key);
        if (old != null) {
            size -= sizeOf(key, old);
            entryRemoved(false, key, old, null);
        }
        return old;
    }

    public void resize(int room) {
        this.room = room;
        trimToSize(room);
    }

    protected void entryRemoved(boolean isEvicted, K key, V old, V value) {
    }

    protected V create(K key) {
        return null;
    }

    protected int sizeOf(K key, V value) {
        return 1;
    }

    public final void evictAll() {
        trimToSize(-1);
    }

    public final int size() {
        return size;
    }

    public final int maxSize() {
        return room;
    }

    public final int hitCount() {
        return hits;
    }

    public final int missCount() {
        return misses;
    }

    public final synchronized Map<K, V> snapshot() {
        return new LinkedHashMap<>(all);
    }
}
