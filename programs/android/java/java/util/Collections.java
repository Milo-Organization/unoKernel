package java.util;

public class Collections {
    public static final List EMPTY_LIST = new Fixed<>(new ArrayList<>());
    public static final Set EMPTY_SET = new FixedSet<>(new HashSet<>());
    public static final Map EMPTY_MAP = new FixedMap<>(new HashMap<>());

    private Collections() {
    }

    /** Goes through items without a way to remove them. */
    private static <E> Iterator<E> look(Iterator<? extends E> all) {
        return new Iterator<E>() {
            @Override
            public boolean hasNext() {
                return all.hasNext();
            }

            @Override
            public E next() {
                return all.next();
            }
        };
    }

    private static class FixedCollection<E> extends AbstractCollection<E> {
        private final Collection<? extends E> items;

        FixedCollection(Collection<? extends E> items) {
            this.items = Objects.requireNonNull(items);
        }

        @Override
        public int size() {
            return items.size();
        }

        @Override
        public boolean contains(Object item) {
            return items.contains(item);
        }

        @Override
        public Iterator<E> iterator() {
            return look(items.iterator());
        }

        @Override
        public boolean remove(Object item) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void clear() {
            throw new UnsupportedOperationException();
        }
    }

    private static class Fixed<E> extends AbstractList<E> implements RandomAccess, java.io.Serializable {
        private final List<? extends E> items;

        Fixed(List<? extends E> items) {
            this.items = Objects.requireNonNull(items);
        }

        @Override
        public int size() {
            return items.size();
        }

        @Override
        public E get(int index) {
            return items.get(index);
        }

        @Override
        public Iterator<E> iterator() {
            return look(items.iterator());
        }

        @Override
        public boolean remove(Object item) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void clear() {
            throw new UnsupportedOperationException();
        }

        @Override
        public void sort(Comparator<? super E> order) {
            throw new UnsupportedOperationException();
        }
    }

    private static class FixedSet<E> extends AbstractSet<E> implements java.io.Serializable {
        private final Set<? extends E> items;

        FixedSet(Set<? extends E> items) {
            this.items = Objects.requireNonNull(items);
        }

        @Override
        public int size() {
            return items.size();
        }

        @Override
        public boolean contains(Object item) {
            return items.contains(item);
        }

        @Override
        public Iterator<E> iterator() {
            return look(items.iterator());
        }

        @Override
        public boolean remove(Object item) {
            throw new UnsupportedOperationException();
        }

        @Override
        public void clear() {
            throw new UnsupportedOperationException();
        }
    }

    private static class FixedMap<K, V> extends AbstractMap<K, V> implements java.io.Serializable {
        private final Map<? extends K, ? extends V> map;

        FixedMap(Map<? extends K, ? extends V> map) {
            this.map = Objects.requireNonNull(map);
        }

        @Override
        public int size() {
            return map.size();
        }

        @Override
        public boolean containsKey(Object key) {
            return map.containsKey(key);
        }

        @Override
        public V get(Object key) {
            return map.get(key);
        }

        @Override
        public V remove(Object key) {
            throw new UnsupportedOperationException();
        }

        @Override
        public Set<K> keySet() {
            return new FixedSet<>(map.keySet());
        }

        @Override
        public Collection<V> values() {
            return new FixedCollection<>(map.values());
        }

        @Override
        public Set<Entry<K, V>> entrySet() {
            return new FixedSet<>((Set<Entry<K, V>>) (Set<?>) map.entrySet());
        }
    }

    public static <E> List<E> emptyList() {
        return EMPTY_LIST;
    }

    public static <E> Set<E> emptySet() {
        return EMPTY_SET;
    }

    public static <K, V> Map<K, V> emptyMap() {
        return EMPTY_MAP;
    }

    public static <E> Iterator<E> emptyIterator() {
        return Collections.<E>emptyList().iterator();
    }

    public static <E> ListIterator<E> emptyListIterator() {
        return Collections.<E>emptyList().listIterator();
    }

    public static <E> List<E> singletonList(E item) {
        List<E> list = new ArrayList<>(1);
        list.add(item);
        return new Fixed<>(list);
    }

    public static <E> Set<E> singleton(E item) {
        Set<E> set = new HashSet<>();
        set.add(item);
        return new FixedSet<>(set);
    }

    public static <K, V> Map<K, V> singletonMap(K key, V value) {
        Map<K, V> map = new HashMap<>();
        map.put(key, value);
        return new FixedMap<>(map);
    }

    public static <E> Collection<E> unmodifiableCollection(Collection<? extends E> items) {
        return new FixedCollection<>(items);
    }

    public static <E> List<E> unmodifiableList(List<? extends E> items) {
        return new Fixed<>(items);
    }

    public static <E> Set<E> unmodifiableSet(Set<? extends E> items) {
        return new FixedSet<>(items);
    }

    public static <K, V> Map<K, V> unmodifiableMap(Map<? extends K, ? extends V> map) {
        return new FixedMap<>(map);
    }

    public static <E> SortedSet<E> unmodifiableSortedSet(SortedSet<E> items) {
        return items;
    }

    public static <K, V> SortedMap<K, V> unmodifiableSortedMap(SortedMap<K, ? extends V> map) {
        return (SortedMap<K, V>) map;
    }

    /** Every method locks the list. */
    private static class SharedList<E> extends AbstractList<E> implements RandomAccess {
        private final List<E> items;

        SharedList(List<E> items) {
            this.items = items;
        }

        @Override
        public synchronized int size() {
            return items.size();
        }

        @Override
        public synchronized E get(int index) {
            return items.get(index);
        }

        @Override
        public synchronized E set(int index, E item) {
            return items.set(index, item);
        }

        @Override
        public synchronized void add(int index, E item) {
            items.add(index, item);
        }

        @Override
        public synchronized E remove(int index) {
            return items.remove(index);
        }

        @Override
        public synchronized boolean remove(Object item) {
            return items.remove(item);
        }

        @Override
        public synchronized Object[] toArray() {
            return items.toArray();
        }

        @Override
        public synchronized void clear() {
            items.clear();
        }
    }

    public static <E> List<E> synchronizedList(List<E> items) {
        return new SharedList<>(items);
    }

    public static <E> Collection<E> synchronizedCollection(Collection<E> items) {
        return items instanceof List ? synchronizedList((List<E>) items) : items;
    }

    public static <E> Set<E> synchronizedSet(Set<E> items) {
        Set<E> set = newSetFromMap(new java.util.concurrent.ConcurrentHashMap<>());
        set.addAll(items);
        return set;
    }

    public static <K, V> Map<K, V> synchronizedMap(Map<K, V> map) {
        return new SharedMap<>(map);
    }

    private static class SharedMap<K, V> extends AbstractMap<K, V> {
        private final Map<K, V> map;

        SharedMap(Map<K, V> map) {
            this.map = map;
        }

        @Override
        public synchronized int size() {
            return map.size();
        }

        @Override
        public synchronized boolean containsKey(Object key) {
            return map.containsKey(key);
        }

        @Override
        public synchronized V get(Object key) {
            return map.get(key);
        }

        @Override
        public synchronized V put(K key, V value) {
            return map.put(key, value);
        }

        @Override
        public synchronized V remove(Object key) {
            return map.remove(key);
        }

        @Override
        public synchronized void clear() {
            map.clear();
        }

        @Override
        public Set<Entry<K, V>> entrySet() {
            return map.entrySet();
        }
    }

    public static <E> Set<E> newSetFromMap(Map<E, Boolean> map) {
        return new AbstractSet<E>() {
            @Override
            public int size() {
                return map.size();
            }

            @Override
            public boolean contains(Object item) {
                return map.containsKey(item);
            }

            @Override
            public boolean add(E item) {
                return map.put(item, Boolean.TRUE) == null;
            }

            @Override
            public boolean remove(Object item) {
                return map.remove(item) != null;
            }

            @Override
            public void clear() {
                map.clear();
            }

            @Override
            public Iterator<E> iterator() {
                return map.keySet().iterator();
            }
        };
    }

    public static <E extends Comparable<? super E>> void sort(List<E> items) {
        items.sort(null);
    }

    public static <E> void sort(List<E> items, Comparator<? super E> order) {
        items.sort(order);
    }

    public static <E> int binarySearch(List<? extends Comparable<? super E>> items, E item) {
        return binarySearch((List<E>) items, item, null);
    }

    public static <E> int binarySearch(List<? extends E> items, E item, Comparator<? super E> order) {
        int low = 0;
        int high = items.size() - 1;
        while (low <= high) {
            int middle = low + high >>> 1;
            E own = items.get(middle);
            int result = order != null ? order.compare(own, item) : ((Comparable<E>) own).compareTo(item);
            if (result == 0) {
                return middle;
            }
            if (result < 0) {
                low = middle + 1;
            } else {
                high = middle - 1;
            }
        }
        return -1 - low;
    }

    public static void reverse(List<?> items) {
        for (int i = 0; i < items.size() / 2; i++) {
            swap(items, i, items.size() - 1 - i);
        }
    }

    public static void shuffle(List<?> items) {
        shuffle(items, new Random());
    }

    public static void shuffle(List<?> items, Random random) {
        for (int i = items.size(); i > 1; i--) {
            swap(items, i - 1, random.nextInt(i));
        }
    }

    public static void swap(List<?> items, int one, int two) {
        List<Object> all = (List<Object>) items;
        all.set(one, all.set(two, all.get(one)));
    }

    public static void rotate(List<?> items, int distance) {
        List<Object> all = (List<Object>) items;
        Object[] old = all.toArray();
        for (int i = 0; i < old.length; i++) {
            all.set(Math.floorMod(i + distance, old.length), old[i]);
        }
    }

    public static <E> void fill(List<? super E> items, E value) {
        for (int i = 0; i < items.size(); i++) {
            items.set(i, value);
        }
    }

    public static <E> List<E> nCopies(int count, E item) {
        List<E> list = new ArrayList<>(count);
        for (int i = 0; i < count; i++) {
            list.add(item);
        }
        return new Fixed<>(list);
    }

    public static <E> boolean addAll(Collection<? super E> to, E... items) {
        boolean isChanged = false;
        for (E item : items) {
            isChanged |= to.add(item);
        }
        return isChanged;
    }

    public static <E extends Object & Comparable<? super E>> E max(Collection<? extends E> items) {
        return max(items, null);
    }

    public static <E> E max(Collection<? extends E> items, Comparator<? super E> order) {
        return min(items, order == null ? reverseOrder() : order.reversed());
    }

    public static <E extends Object & Comparable<? super E>> E min(Collection<? extends E> items) {
        return min(items, null);
    }

    public static <E> E min(Collection<? extends E> items, Comparator<? super E> order) {
        Iterator<? extends E> all = items.iterator();
        E best = all.next();
        while (all.hasNext()) {
            E item = all.next();
            if ((order != null ? order.compare(item, best) : ((Comparable<E>) item).compareTo(best)) < 0) {
                best = item;
            }
        }
        return best;
    }

    public static <E> Comparator<E> reverseOrder() {
        return (one, two) -> ((Comparable<E>) two).compareTo(one);
    }

    public static <E> Comparator<E> reverseOrder(Comparator<E> order) {
        return order == null ? reverseOrder() : order.reversed();
    }

    public static int frequency(Collection<?> items, Object item) {
        int count = 0;
        for (Object own : items) {
            count += Objects.equals(own, item) ? 1 : 0;
        }
        return count;
    }

    public static boolean disjoint(Collection<?> one, Collection<?> two) {
        for (Object item : one) {
            if (two.contains(item)) {
                return false;
            }
        }
        return true;
    }

    public static <E> Enumeration<E> enumeration(Collection<E> items) {
        Iterator<E> all = items.iterator();
        return new Enumeration<E>() {
            @Override
            public boolean hasMoreElements() {
                return all.hasNext();
            }

            @Override
            public E nextElement() {
                return all.next();
            }
        };
    }

    public static <E> ArrayList<E> list(Enumeration<E> items) {
        ArrayList<E> list = new ArrayList<>();
        while (items.hasMoreElements()) {
            list.add(items.nextElement());
        }
        return list;
    }
}
