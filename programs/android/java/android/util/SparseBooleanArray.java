package android.util;

public class SparseBooleanArray implements Cloneable {
    private SparseIntArray all = new SparseIntArray();

    public SparseBooleanArray() {
    }

    public SparseBooleanArray(int room) {
    }

    public boolean get(int key) {
        return get(key, false);
    }

    public boolean get(int key, boolean fallback) {
        return all.get(key, fallback ? 1 : 0) != 0;
    }

    public void put(int key, boolean value) {
        all.put(key, value ? 1 : 0);
    }

    public void append(int key, boolean value) {
        put(key, value);
    }

    public void delete(int key) {
        all.delete(key);
    }

    public int size() {
        return all.size();
    }

    public int keyAt(int place) {
        return all.keyAt(place);
    }

    public boolean valueAt(int place) {
        return all.valueAt(place) != 0;
    }

    public int indexOfKey(int key) {
        return all.indexOfKey(key);
    }

    public void clear() {
        all.clear();
    }

    @Override
    public SparseBooleanArray clone() {
        SparseBooleanArray copy = new SparseBooleanArray();
        copy.all = all.clone();
        return copy;
    }
}
