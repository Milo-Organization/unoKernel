package java.util;

public class Hashtable<K, V> extends HashMap<K, V> {
    public Hashtable() {
    }

    public Hashtable(int room) {
        super(room);
    }

    public synchronized Enumeration<K> keys() {
        return Collections.enumeration(keySet());
    }

    public synchronized Enumeration<V> elements() {
        return Collections.enumeration(values());
    }
}
