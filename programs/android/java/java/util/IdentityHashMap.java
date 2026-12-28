package java.util;

public class IdentityHashMap<K, V> extends HashMap<K, V> {
    public IdentityHashMap() {
    }

    public IdentityHashMap(int room) {
        super(room);
    }

    @Override
    int hash(Object key) {
        return System.identityHashCode(key);
    }

    @Override
    boolean isSame(Object one, Object two) {
        return one == two;
    }
}
