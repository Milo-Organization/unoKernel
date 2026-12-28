package java.util;

public class LinkedHashSet<E> extends HashSet<E> {
    public LinkedHashSet() {
        super(new LinkedHashMap<>());
    }

    public LinkedHashSet(int room) {
        super(new LinkedHashMap<>(room));
    }

    public LinkedHashSet(int room, float load) {
        this(room);
    }

    public LinkedHashSet(Collection<? extends E> others) {
        this(others.size() * 2);
        addAll(others);
    }
}
