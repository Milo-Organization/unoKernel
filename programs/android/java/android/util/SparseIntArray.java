package android.util;

import java.util.Arrays;

public class SparseIntArray implements Cloneable {
    private int[] keys;
    private int[] values;
    private int size;

    public SparseIntArray() {
        this(10);
    }

    public SparseIntArray(int room) {
        keys = new int[Math.max(1, room)];
        values = new int[keys.length];
    }

    public int get(int key) {
        return get(key, 0);
    }

    public int get(int key, int fallback) {
        int place = indexOfKey(key);
        return place < 0 ? fallback : values[place];
    }

    public void put(int key, int value) {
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

    public void append(int key, int value) {
        put(key, value);
    }

    public void delete(int key) {
        int place = indexOfKey(key);
        if (place >= 0) {
            removeAt(place);
        }
    }

    public void removeAt(int place) {
        size--;
        System.arraycopy(keys, place + 1, keys, place, size - place);
        System.arraycopy(values, place + 1, values, place, size - place);
    }

    public int size() {
        return size;
    }

    public int keyAt(int place) {
        return keys[place];
    }

    public int valueAt(int place) {
        return values[place];
    }

    public int indexOfKey(int key) {
        return Arrays.binarySearch(keys, 0, size, key);
    }

    public int indexOfValue(int value) {
        for (int i = 0; i < size; i++) {
            if (values[i] == value) {
                return i;
            }
        }
        return -1;
    }

    public void clear() {
        size = 0;
    }

    @Override
    public SparseIntArray clone() {
        SparseIntArray copy = new SparseIntArray();
        copy.keys = keys.clone();
        copy.values = values.clone();
        copy.size = size;
        return copy;
    }
}
