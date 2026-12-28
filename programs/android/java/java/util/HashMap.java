package java.util;

public class HashMap<K, V> extends AbstractMap<K, V> implements Cloneable, java.io.Serializable {
    static class Node<K, V> implements Entry<K, V> {
        final int hash;
        final K key;
        V value;
        Node<K, V> next;
        /** The neighbors in the order in which they came, for maps that keep that. */
        Node<K, V> before;
        Node<K, V> after;

        Node(int hash, K key, V value) {
            this.hash = hash;
            this.key = key;
            this.value = value;
        }

        @Override
        public K getKey() {
            return key;
        }

        @Override
        public V getValue() {
            return value;
        }

        @Override
        public V setValue(V value) {
            V old = this.value;
            this.value = value;
            return old;
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof Entry && Objects.equals(key, ((Entry<?, ?>) other).getKey())
                    && Objects.equals(value, ((Entry<?, ?>) other).getValue());
        }

        @Override
        public int hashCode() {
            return Objects.hashCode(key) ^ Objects.hashCode(value);
        }

        @Override
        public String toString() {
            return key + "=" + value;
        }
    }

    private Node<K, V>[] table;
    private int size;
    int changes;

    public HashMap() {
        table = new Node[16];
    }

    public HashMap(int room) {
        if (room < 0) {
            throw new IllegalArgumentException("Illegal initial capacity: " + room);
        }
        int length = 16;
        while (length < room && length < 1 << 30) {
            length *= 2;
        }
        table = new Node[length];
    }

    public HashMap(int room, float load) {
        this(room);
    }

    public HashMap(Map<? extends K, ? extends V> others) {
        this(others.size() * 2);
        putAll(others);
    }

    int hash(Object key) {
        int hash = key == null ? 0 : key.hashCode();
        return hash ^ hash >>> 16;
    }

    boolean isSame(Object one, Object two) {
        return one == two || (one != null && one.equals(two));
    }

    Node<K, V> find(Object key) {
        int hash = hash(key);
        for (Node<K, V> node = table[hash & table.length - 1]; node != null; node = node.next) {
            if (node.hash == hash && isSame(node.key, key)) {
                return node;
            }
        }
        return null;
    }

    /** For maps that keep an order. */
    void wasAdded(Node<K, V> node) {
    }

    void wasRemoved(Node<K, V> node) {
    }

    void wasUsed(Node<K, V> node) {
    }

    private void grow() {
        Node<K, V>[] old = table;
        table = new Node[old.length * 2];
        for (Node<K, V> first : old) {
            for (Node<K, V> node = first; node != null;) {
                Node<K, V> next = node.next;
                int place = node.hash & table.length - 1;
                node.next = table[place];
                table[place] = node;
                node = next;
            }
        }
    }

    @Override
    public int size() {
        return size;
    }

    @Override
    public boolean containsKey(Object key) {
        return find(key) != null;
    }

    @Override
    public V get(Object key) {
        Node<K, V> node = find(key);
        if (node == null) {
            return null;
        }
        wasUsed(node);
        return node.value;
    }

    @Override
    public V put(K key, V value) {
        Node<K, V> node = find(key);
        if (node != null) {
            wasUsed(node);
            return node.setValue(value);
        }
        if (size >= table.length / 4 * 3) {
            grow();
        }
        node = new Node<>(hash(key), key, value);
        int place = node.hash & table.length - 1;
        node.next = table[place];
        table[place] = node;
        size++;
        changes++;
        wasAdded(node);
        return null;
    }

    Node<K, V> take(Object key) {
        int hash = hash(key);
        int place = hash & table.length - 1;
        Node<K, V> last = null;
        for (Node<K, V> node = table[place]; node != null; node = node.next) {
            if (node.hash == hash && isSame(node.key, key)) {
                if (last == null) {
                    table[place] = node.next;
                } else {
                    last.next = node.next;
                }
                size--;
                changes++;
                wasRemoved(node);
                return node;
            }
            last = node;
        }
        return null;
    }

    @Override
    public V remove(Object key) {
        Node<K, V> node = take(key);
        return node == null ? null : node.value;
    }

    @Override
    public void clear() {
        table = new Node[16];
        size = 0;
        changes++;
    }

    /** The one after another, or the first one. */
    Node<K, V> after(Node<K, V> last) {
        if (last != null && last.next != null) {
            return last.next;
        }
        for (int i = last == null ? 0 : (last.hash & table.length - 1) + 1; i < table.length; i++) {
            if (table[i] != null) {
                return table[i];
            }
        }
        return null;
    }

    private class Entries implements Iterator<Entry<K, V>> {
        private Node<K, V> next = after(null);
        private Node<K, V> last;
        private int known = changes;

        @Override
        public boolean hasNext() {
            return next != null;
        }

        @Override
        public Entry<K, V> next() {
            if (known != changes) {
                throw new ConcurrentModificationException();
            }
            if (next == null) {
                throw new NoSuchElementException();
            }
            last = next;
            next = after(last);
            return last;
        }

        @Override
        public void remove() {
            if (last == null) {
                throw new IllegalStateException();
            }
            take(last.key);
            last = null;
            known = changes;
        }
    }

    @Override
    public Set<Entry<K, V>> entrySet() {
        return new AbstractSet<Entry<K, V>>() {
            @Override
            public int size() {
                return size;
            }

            @Override
            public boolean contains(Object item) {
                Node<K, V> node = item instanceof Entry ? find(((Entry<?, ?>) item).getKey()) : null;
                return node != null && node.equals(item);
            }

            @Override
            public void clear() {
                HashMap.this.clear();
            }

            @Override
            public Iterator<Entry<K, V>> iterator() {
                return new Entries();
            }
        };
    }

    @Override
    public Object clone() {
        return new HashMap<>(this);
    }
}
