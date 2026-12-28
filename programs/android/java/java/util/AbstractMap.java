package java.util;

public abstract class AbstractMap<K, V> implements Map<K, V> {
    protected AbstractMap() {
    }

    public static class SimpleEntry<K, V> implements Entry<K, V>, java.io.Serializable {
        private final K key;
        private V value;

        public SimpleEntry(K key, V value) {
            this.key = key;
            this.value = value;
        }

        public SimpleEntry(Entry<? extends K, ? extends V> other) {
            this(other.getKey(), other.getValue());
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

    public static class SimpleImmutableEntry<K, V> extends SimpleEntry<K, V> {
        public SimpleImmutableEntry(K key, V value) {
            super(key, value);
        }

        @Override
        public V setValue(V value) {
            throw new UnsupportedOperationException();
        }
    }

    @Override
    public int size() {
        return entrySet().size();
    }

    @Override
    public boolean isEmpty() {
        return size() == 0;
    }

    private Entry<K, V> find(Object key) {
        for (Entry<K, V> entry : entrySet()) {
            if (Objects.equals(entry.getKey(), key)) {
                return entry;
            }
        }
        return null;
    }

    @Override
    public boolean containsKey(Object key) {
        return find(key) != null;
    }

    @Override
    public boolean containsValue(Object value) {
        return values().contains(value);
    }

    @Override
    public V get(Object key) {
        Entry<K, V> entry = find(key);
        return entry == null ? null : entry.getValue();
    }

    @Override
    public V put(K key, V value) {
        throw new UnsupportedOperationException();
    }

    @Override
    public V remove(Object key) {
        for (Iterator<Entry<K, V>> all = entrySet().iterator(); all.hasNext();) {
            Entry<K, V> entry = all.next();
            if (Objects.equals(entry.getKey(), key)) {
                V value = entry.getValue();
                all.remove();
                return value;
            }
        }
        return null;
    }

    @Override
    public void putAll(Map<? extends K, ? extends V> others) {
        for (Entry<? extends K, ? extends V> entry : others.entrySet()) {
            put(entry.getKey(), entry.getValue());
        }
    }

    @Override
    public void clear() {
        entrySet().clear();
    }

    @Override
    public Set<K> keySet() {
        return new AbstractSet<K>() {
            @Override
            public int size() {
                return AbstractMap.this.size();
            }

            @Override
            public boolean contains(Object key) {
                return containsKey(key);
            }

            @Override
            public boolean remove(Object key) {
                boolean isThere = containsKey(key);
                AbstractMap.this.remove(key);
                return isThere;
            }

            @Override
            public void clear() {
                AbstractMap.this.clear();
            }

            @Override
            public Iterator<K> iterator() {
                Iterator<Entry<K, V>> all = entrySet().iterator();
                return new Iterator<K>() {
                    @Override
                    public boolean hasNext() {
                        return all.hasNext();
                    }

                    @Override
                    public K next() {
                        return all.next().getKey();
                    }

                    @Override
                    public void remove() {
                        all.remove();
                    }
                };
            }
        };
    }

    @Override
    public Collection<V> values() {
        return new AbstractCollection<V>() {
            @Override
            public int size() {
                return AbstractMap.this.size();
            }

            @Override
            public void clear() {
                AbstractMap.this.clear();
            }

            @Override
            public Iterator<V> iterator() {
                Iterator<Entry<K, V>> all = entrySet().iterator();
                return new Iterator<V>() {
                    @Override
                    public boolean hasNext() {
                        return all.hasNext();
                    }

                    @Override
                    public V next() {
                        return all.next().getValue();
                    }

                    @Override
                    public void remove() {
                        all.remove();
                    }
                };
            }
        };
    }

    @Override
    public boolean equals(Object other) {
        return other == this || (other instanceof Map && entrySet().equals(((Map<?, ?>) other).entrySet()));
    }

    @Override
    public int hashCode() {
        return entrySet().hashCode();
    }

    @Override
    public String toString() {
        StringBuilder text = new StringBuilder("{");
        for (Entry<K, V> entry : entrySet()) {
            text.append(text.length() > 1 ? ", " : "").append(entry.getKey()).append('=').append(entry.getValue());
        }
        return text.append('}').toString();
    }
}
