package java.util;

public class TreeSet<E> extends AbstractSet<E> implements NavigableSet<E>, Cloneable, java.io.Serializable {
    private final TreeMap<E, Object> map;

    public TreeSet() {
        map = new TreeMap<>();
    }

    public TreeSet(Comparator<? super E> order) {
        map = new TreeMap<>(order);
    }

    public TreeSet(Collection<? extends E> others) {
        this(others instanceof SortedSet ? ((SortedSet<E>) others).comparator() : null);
        addAll(others);
    }

    private TreeSet(SortedMap<E, Object> map) {
        this.map = (TreeMap<E, Object>) map;
    }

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

    @Override
    public Comparator<? super E> comparator() {
        return map.comparator();
    }

    @Override
    public E first() {
        return map.firstKey();
    }

    @Override
    public E last() {
        return map.lastKey();
    }

    @Override
    public E lower(E item) {
        return map.lowerKey(item);
    }

    @Override
    public E floor(E item) {
        return map.floorKey(item);
    }

    @Override
    public E ceiling(E item) {
        return map.ceilingKey(item);
    }

    @Override
    public E higher(E item) {
        return map.higherKey(item);
    }

    @Override
    public E pollFirst() {
        Map.Entry<E, Object> entry = map.pollFirstEntry();
        return entry == null ? null : entry.getKey();
    }

    @Override
    public E pollLast() {
        Map.Entry<E, Object> entry = map.pollLastEntry();
        return entry == null ? null : entry.getKey();
    }

    @Override
    public SortedSet<E> subSet(E start, E end) {
        return new TreeSet<>(map.subMap(start, end));
    }

    @Override
    public SortedSet<E> headSet(E end) {
        return new TreeSet<>(map.headMap(end));
    }

    @Override
    public SortedSet<E> tailSet(E start) {
        return new TreeSet<>(map.tailMap(start));
    }

    @Override
    public NavigableSet<E> descendingSet() {
        return new TreeSet<>(map.descendingMap());
    }

    @Override
    public Iterator<E> descendingIterator() {
        return descendingSet().iterator();
    }

    @Override
    public Object clone() {
        return new TreeSet<>((Collection<E>) this);
    }
}
