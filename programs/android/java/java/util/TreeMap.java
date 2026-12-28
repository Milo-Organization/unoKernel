package java.util;

/** Keeps its keys in order. They are in a sorted array, where a search takes few steps. */
public class TreeMap<K, V> extends AbstractMap<K, V> implements NavigableMap<K, V>, Cloneable, java.io.Serializable {
    private final Comparator<? super K> order;
    private final ArrayList<Entry<K, V>> entries = new ArrayList<>();

    public TreeMap() {
        this((Comparator<? super K>) null);
    }

    public TreeMap(Comparator<? super K> order) {
        this.order = order;
    }

    public TreeMap(Map<? extends K, ? extends V> others) {
        this(others instanceof SortedMap ? ((SortedMap<K, V>) others).comparator() : null);
        putAll(others);
    }

    private int compare(Object one, Object two) {
        return order != null ? order.compare((K) one, (K) two) : ((Comparable<Object>) one).compareTo(two);
    }

    /** The place of a key, or minus one minus the place where it would be. */
    private int place(Object key) {
        if (entries.isEmpty()) {
            // Finds out whether the key can be compared at all.
            compare(key, key);
        }
        int low = 0;
        int high = entries.size() - 1;
        while (low <= high) {
            int middle = low + high >>> 1;
            int result = compare(entries.get(middle).getKey(), key);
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

    private Entry<K, V> at(int place) {
        return place < 0 || place >= entries.size() ? null : entries.get(place);
    }

    private static <K> K keyOf(Entry<K, ?> entry) {
        return entry == null ? null : entry.getKey();
    }

    @Override
    public int size() {
        return entries.size();
    }

    @Override
    public Comparator<? super K> comparator() {
        return order;
    }

    @Override
    public boolean containsKey(Object key) {
        return place(key) >= 0;
    }

    @Override
    public V get(Object key) {
        int place = place(key);
        return place < 0 ? null : entries.get(place).getValue();
    }

    @Override
    public V put(K key, V value) {
        int place = place(key);
        if (place >= 0) {
            return entries.get(place).setValue(value);
        }
        entries.add(-1 - place, new SimpleEntry<>(key, value));
        return null;
    }

    @Override
    public V remove(Object key) {
        int place = place(key);
        return place < 0 ? null : entries.remove(place).getValue();
    }

    @Override
    public void clear() {
        entries.clear();
    }

    @Override
    public Set<Entry<K, V>> entrySet() {
        return new AbstractSet<Entry<K, V>>() {
            @Override
            public int size() {
                return entries.size();
            }

            @Override
            public Iterator<Entry<K, V>> iterator() {
                return entries.iterator();
            }
        };
    }

    @Override
    public Entry<K, V> firstEntry() {
        return at(0);
    }

    @Override
    public Entry<K, V> lastEntry() {
        return at(entries.size() - 1);
    }

    @Override
    public Entry<K, V> pollFirstEntry() {
        return entries.isEmpty() ? null : entries.remove(0);
    }

    @Override
    public Entry<K, V> pollLastEntry() {
        return entries.isEmpty() ? null : entries.remove(entries.size() - 1);
    }

    private K existing(Entry<K, V> entry) {
        if (entry == null) {
            throw new NoSuchElementException();
        }
        return entry.getKey();
    }

    @Override
    public K firstKey() {
        return existing(firstEntry());
    }

    @Override
    public K lastKey() {
        return existing(lastEntry());
    }

    @Override
    public Entry<K, V> lowerEntry(K key) {
        int place = place(key);
        return at((place < 0 ? -1 - place : place) - 1);
    }

    @Override
    public Entry<K, V> floorEntry(K key) {
        int place = place(key);
        return at(place < 0 ? -2 - place : place);
    }

    @Override
    public Entry<K, V> ceilingEntry(K key) {
        int place = place(key);
        return at(place < 0 ? -1 - place : place);
    }

    @Override
    public Entry<K, V> higherEntry(K key) {
        int place = place(key);
        return at(place < 0 ? -1 - place : place + 1);
    }

    @Override
    public K lowerKey(K key) {
        return keyOf(lowerEntry(key));
    }

    @Override
    public K floorKey(K key) {
        return keyOf(floorEntry(key));
    }

    @Override
    public K ceilingKey(K key) {
        return keyOf(ceilingEntry(key));
    }

    @Override
    public K higherKey(K key) {
        return keyOf(higherEntry(key));
    }

    /** A copy of a part. */
    private TreeMap<K, V> part(int start, int end) {
        TreeMap<K, V> part = new TreeMap<>(order);
        part.entries.addAll(entries.subList(start, Math.max(start, end)));
        return part;
    }

    private int from(K key) {
        int place = place(key);
        return place < 0 ? -1 - place : place;
    }

    @Override
    public SortedMap<K, V> subMap(K start, K end) {
        return part(from(start), from(end));
    }

    @Override
    public SortedMap<K, V> headMap(K end) {
        return part(0, from(end));
    }

    @Override
    public SortedMap<K, V> tailMap(K start) {
        return part(from(start), entries.size());
    }

    public NavigableMap<K, V> headMap(K end, boolean includes) {
        return part(0, from(end) + (includes && containsKey(end) ? 1 : 0));
    }

    public NavigableMap<K, V> tailMap(K start, boolean includes) {
        return part(from(start) + (!includes && containsKey(start) ? 1 : 0), entries.size());
    }

    public NavigableMap<K, V> descendingMap() {
        TreeMap<K, V> other = new TreeMap<>((one, two) -> compare(two, one));
        for (int i = entries.size() - 1; i >= 0; i--) {
            other.entries.add(entries.get(i));
        }
        return other;
    }

    public Set<K> descendingKeySet() {
        return descendingMap().keySet();
    }

    @Override
    public Object clone() {
        return new TreeMap<>(this);
    }
}
