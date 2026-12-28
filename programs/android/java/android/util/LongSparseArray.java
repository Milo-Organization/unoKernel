package android.util;

import java.util.Arrays;

public class LongSparseArray<E> implements Cloneable {
    private long[] keys = new long[10];
    private Object[] values = new Object[10];
    private int size;

    public LongSparseArray() {
    }

    public LongSparseArray(int room) {
    }

    public E get(long key) {
        return get(key, null);
    }

    public E get(long key, E fallback) {
        int place = indexOfKey(key);
        return place < 0 ? fallback : (E) values[place];
    }

    public void put(long key, E value) {
        int place = indexOfKey(key);
        if (place >= 0) {
            values[place] = value;
            return;
        }
        place = ~place;
        if (size == keys.length) {
            keys = Arrays.copyOf(keys, size * 2);
            values = Arrays.copyOf(values, size * 2);
        }
        System.arraycopy(keys, place, keys, place + 1, size - place);
        System.arraycopy(values, place, values, place + 1, size - place);
        keys[place] = key;
        values[place] = value;
        size++;
    }

    public void append(long key, E value) {
        put(key, value);
    }

    public void delete(long key) {
        int place = indexOfKey(key);
        if (place >= 0) {
            removeAt(place);
        }
    }

    public void remove(long key) {
        delete(key);
    }

    public void removeAt(int place) {
        size--;
        System.arraycopy(keys, place + 1, keys, place, size - place);
        System.arraycopy(values, place + 1, values, place, size - place);
        values[size] = null;
    }

    public int size() {
        return size;
    }

    public long keyAt(int place) {
        return keys[place];
    }

    public E valueAt(int place) {
        return (E) values[place];
    }

    public void setValueAt(int place, E value) {
        values[place] = value;
    }

    public int indexOfKey(long key) {
        return Arrays.binarySearch(keys, 0, size, key);
    }

    public int indexOfValue(E value) {
        for (int i = 0; i < size; i++) {
            if (values[i] == value) {
                return i;
            }
        }
        return -1;
    }

    public void clear() {
        Arrays.fill(values, null);
        size = 0;
    }

    @Override
    public LongSparseArray<E> clone() {
        LongSparseArray<E> copy = new LongSparseArray<>();
        copy.keys = keys.clone();
        copy.values = values.clone();
        copy.size = size;
        return copy;
    }
}
