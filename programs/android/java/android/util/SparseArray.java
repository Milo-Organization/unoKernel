package android.util;

import java.util.Arrays;

public class SparseArray<E> implements Cloneable {
    private int[] keys;
    private Object[] values;
    private int size;

    public SparseArray() {
        this(10);
    }

    public SparseArray(int room) {
        keys = new int[Math.max(1, room)];
        values = new Object[keys.length];
    }

    @Override
    public SparseArray<E> clone() {
        SparseArray<E> copy = new SparseArray<>(keys.length);
        System.arraycopy(keys, 0, copy.keys, 0, size);
        System.arraycopy(values, 0, copy.values, 0, size);
        copy.size = size;
        return copy;
    }

    public boolean contains(int key) {
        return indexOfKey(key) >= 0;
    }

    public E get(int key) {
        return get(key, null);
    }

    public E get(int key, E fallback) {
        int place = indexOfKey(key);
        return place < 0 ? fallback : (E) values[place];
    }

    public void put(int key, E value) {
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

    public void set(int key, E value) {
        put(key, value);
    }

    public void append(int key, E value) {
        put(key, value);
    }

    public void delete(int key) {
        int place = indexOfKey(key);
        if (place >= 0) {
            removeAt(place);
        }
    }

    public void remove(int key) {
        delete(key);
    }

    public void removeAt(int place) {
        size--;
        System.arraycopy(keys, place + 1, keys, place, size - place);
        System.arraycopy(values, place + 1, values, place, size - place);
        values[size] = null;
    }

    public void removeAtRange(int place, int count) {
        for (int i = Math.min(size, place + count) - 1; i >= place; i--) {
            removeAt(i);
        }
    }

    public int size() {
        return size;
    }

    public int keyAt(int place) {
        return keys[place];
    }

    public E valueAt(int place) {
        return (E) values[place];
    }

    public void setValueAt(int place, E value) {
        values[place] = value;
    }

    public int indexOfKey(int key) {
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
    public String toString() {
        StringBuilder text = new StringBuilder("{");
        for (int i = 0; i < size; i++) {
            text.append(i == 0 ? "" : ", ").append(keys[i]).append('=').append(values[i]);
        }
        return text.append('}').toString();
    }
}
