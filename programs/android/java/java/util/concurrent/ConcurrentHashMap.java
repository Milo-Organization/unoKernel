package java.util.concurrent;

import java.util.AbstractMap;
import java.util.AbstractSet;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.function.BiFunction;
import java.util.function.Function;

public class ConcurrentHashMap<K, V> extends AbstractMap<K, V> implements ConcurrentMap<K, V>, java.io.Serializable {
    private final HashMap<K, V> map;

    public ConcurrentHashMap() {
        this(16);
    }

    public ConcurrentHashMap(int room) {
        map = new HashMap<>(room);
    }

    public ConcurrentHashMap(int room, float load) {
        this(room);
    }

    public ConcurrentHashMap(int room, float load, int threads) {
        this(room);
    }

    public ConcurrentHashMap(Map<? extends K, ? extends V> others) {
        this(others.size() * 2);
        putAll(others);
    }

    public static <T> Set<T> newKeySet() {
        return Collections.newSetFromMap(new ConcurrentHashMap<>());
    }

    @Override
    public synchronized int size() {
        return map.size();
    }

    public long mappingCount() {
        return size();
    }

    @Override
    public synchronized boolean containsKey(Object key) {
        return map.containsKey(Objects.requireNonNull(key));
    }

    @Override
    public synchronized V get(Object key) {
        return map.get(Objects.requireNonNull(key));
    }

    @Override
    public synchronized V put(K key, V value) {
        return map.put(Objects.requireNonNull(key), Objects.requireNonNull(value));
    }

    @Override
    public synchronized V remove(Object key) {
        return map.remove(Objects.requireNonNull(key));
    }

    @Override
    public synchronized boolean remove(Object key, Object value) {
        return map.remove(key, value);
    }

    @Override
    public synchronized V putIfAbsent(K key, V value) {
        return map.putIfAbsent(key, Objects.requireNonNull(value));
    }

    @Override
    public synchronized boolean replace(K key, V old, V value) {
        return map.replace(key, old, value);
    }

    @Override
    public synchronized V replace(K key, V value) {
        return map.replace(key, value);
    }

    @Override
    public synchronized V computeIfAbsent(K key, Function<? super K, ? extends V> make) {
        return map.computeIfAbsent(key, make);
    }

    @Override
    public synchronized V compute(K key, BiFunction<? super K, ? super V, ? extends V> change) {
        return map.compute(key, change);
    }

    @Override
    public synchronized V merge(K key, V value, BiFunction<? super V, ? super V, ? extends V> join) {
        return map.merge(key, value, join);
    }

    @Override
    public synchronized void clear() {
        map.clear();
    }

    public Enumeration<K> keys() {
        return Collections.enumeration(keySet());
    }

    public Enumeration<V> elements() {
        return Collections.enumeration(values());
    }

    @Override
    public Set<Entry<K, V>> entrySet() {
        return new AbstractSet<Entry<K, V>>() {
            @Override
            public int size() {
                return ConcurrentHashMap.this.size();
            }

            /** Goes through a copy, so that others can change the map meanwhile. */
            @Override
            public Iterator<Entry<K, V>> iterator() {
                List<Entry<K, V>> all;
                synchronized (ConcurrentHashMap.this) {
                    all = new ArrayList<>(map.entrySet());
                }
                Iterator<Entry<K, V>> items = all.iterator();
                return new Iterator<Entry<K, V>>() {
                    private K last;

                    @Override
                    public boolean hasNext() {
                        return items.hasNext();
                    }

                    @Override
                    public Entry<K, V> next() {
                        Entry<K, V> entry = items.next();
                        last = entry.getKey();
                        return entry;
                    }

                    @Override
                    public void remove() {
                        ConcurrentHashMap.this.remove(last);
                    }
                };
            }
        };
    }
}
