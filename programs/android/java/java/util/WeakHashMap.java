package java.util;

import java.lang.ref.WeakReference;

/** Forgets its keys once nothing else has them. */
public class WeakHashMap<K, V> extends AbstractMap<K, V> {
    private static class Key extends WeakReference<Object> {
        private final int hash;

        Key(Object object) {
            super(object);
            hash = object.hashCode();
        }

        @Override
        public int hashCode() {
            return hash;
        }

        @Override
        public boolean equals(Object other) {
            Object own = get();
            return this == other || (own != null && own.equals(((Key) other).get()));
        }
    }

    private static final Object NOTHING = new Object();

    private final HashMap<Key, V> map = new HashMap<>();
    private int nextLook = 32;

    public WeakHashMap() {
    }

    public WeakHashMap(int room) {
    }

    private static Key key(Object key) {
        return new Key(key == null ? NOTHING : key);
    }

    private void forget() {
        for (Iterator<Key> all = map.keySet().iterator(); all.hasNext();) {
            if (all.next().get() == null) {
                all.remove();
            }
        }
        nextLook = map.size() * 2 + 32;
    }

    @Override
    public int size() {
        forget();
        return map.size();
    }

    @Override
    public boolean containsKey(Object key) {
        return map.containsKey(key(key));
    }

    @Override
    public V get(Object key) {
        return map.get(key(key));
    }

    @Override
    public V put(K key, V value) {
        if (map.size() >= nextLook) {
            forget();
        }
        return map.put(key(key), value);
    }

    @Override
    public V remove(Object key) {
        return map.remove(key(key));
    }

    @Override
    public void clear() {
        map.clear();
    }

    @Override
    public Set<Entry<K, V>> entrySet() {
        Set<Entry<K, V>> entries = new LinkedHashSet<>();
        for (Entry<Key, V> entry : map.entrySet()) {
            Object key = entry.getKey().get();
            if (key != null) {
                entries.add(new SimpleEntry<>(key == NOTHING ? null : (K) key, entry.getValue()));
            }
        }
        return entries;
    }
}
