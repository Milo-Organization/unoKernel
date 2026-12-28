package java.util;

public class LinkedHashMap<K, V> extends HashMap<K, V> {
    private Node<K, V> first;
    private Node<K, V> last;
    private boolean movesUsed;

    public LinkedHashMap() {
    }

    public LinkedHashMap(int room) {
        super(room);
    }

    public LinkedHashMap(int room, float load) {
        super(room);
    }

    public LinkedHashMap(int room, float load, boolean movesUsed) {
        super(room);
        this.movesUsed = movesUsed;
    }

    public LinkedHashMap(Map<? extends K, ? extends V> others) {
        super(others.size() * 2);
        putAll(others);
    }

    protected boolean removeEldestEntry(Entry<K, V> oldest) {
        return false;
    }

    private void append(Node<K, V> node) {
        node.before = last;
        node.after = null;
        if (last == null) {
            first = node;
        } else {
            last.after = node;
        }
        last = node;
    }

    @Override
    void wasAdded(Node<K, V> node) {
        append(node);
        if (removeEldestEntry(first)) {
            take(first.key);
        }
    }

    @Override
    void wasRemoved(Node<K, V> node) {
        if (node.before == null) {
            first = node.after;
        } else {
            node.before.after = node.after;
        }
        if (node.after == null) {
            last = node.before;
        } else {
            node.after.before = node.before;
        }
    }

    @Override
    void wasUsed(Node<K, V> node) {
        if (movesUsed && node != last) {
            wasRemoved(node);
            append(node);
            changes++;
        }
    }

    @Override
    Node<K, V> after(Node<K, V> node) {
        return node == null ? first : node.after;
    }

    @Override
    public void clear() {
        super.clear();
        first = null;
        last = null;
    }

    @Override
    public Object clone() {
        return new LinkedHashMap<>(this);
    }
}
