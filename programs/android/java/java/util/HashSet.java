package java.util;

public class HashSet<E> extends AbstractSet<E> implements Cloneable, java.io.Serializable {
    private final HashMap<E, Object> map;

    HashSet(HashMap<E, Object> map) {
        this.map = map;
    }

    public HashSet() {
        this(new HashMap<>());
    }

    public HashSet(int room) {
        this(new HashMap<>(room));
    }

    public HashSet(int room, float load) {
        this(room);
    }

    public HashSet(Collection<? extends E> others) {
        this(others.size() * 2);
        addAll(others);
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
    public Object clone() {
        return new HashSet<>(this);
    }
}
