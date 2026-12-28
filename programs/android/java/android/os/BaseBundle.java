package android.os;

import java.util.HashMap;
import java.util.Map;
import java.util.Set;

public class BaseBundle {
    final Map<String, Object> all = new HashMap<>();

    BaseBundle() {
    }

    public int size() {
        return all.size();
    }

    public boolean isEmpty() {
        return all.isEmpty();
    }

    public void clear() {
        all.clear();
    }

    public boolean containsKey(String key) {
        return all.containsKey(key);
    }

    public Object get(String key) {
        return all.get(key);
    }

    public void remove(String key) {
        all.remove(key);
    }

    public Set<String> keySet() {
        return all.keySet();
    }

    /** A value, if it has the right class. */
    final <T> T get(String key, Class<T> kind, T fallback) {
        Object value = all.get(key);
        return kind.isInstance(value) ? (T) value : fallback;
    }

    public boolean getBoolean(String key) {
        return getBoolean(key, false);
    }

    public boolean getBoolean(String key, boolean fallback) {
        return get(key, Boolean.class, fallback);
    }

    public void putBoolean(String key, boolean value) {
        all.put(key, value);
    }

    public int getInt(String key) {
        return getInt(key, 0);
    }

    public int getInt(String key, int fallback) {
        return get(key, Integer.class, fallback);
    }

    public void putInt(String key, int value) {
        all.put(key, value);
    }

    public long getLong(String key) {
        return getLong(key, 0);
    }

    public long getLong(String key, long fallback) {
        return get(key, Long.class, fallback);
    }

    public void putLong(String key, long value) {
        all.put(key, value);
    }

    public double getDouble(String key) {
        return getDouble(key, 0);
    }

    public double getDouble(String key, double fallback) {
        return get(key, Double.class, fallback);
    }

    public void putDouble(String key, double value) {
        all.put(key, value);
    }

    public String getString(String key) {
        return getString(key, null);
    }

    public String getString(String key, String fallback) {
        return get(key, String.class, fallback);
    }

    public void putString(String key, String value) {
        all.put(key, value);
    }

    public int[] getIntArray(String key) {
        return get(key, int[].class, null);
    }

    public void putIntArray(String key, int[] value) {
        all.put(key, value);
    }

    public long[] getLongArray(String key) {
        return get(key, long[].class, null);
    }

    public void putLongArray(String key, long[] value) {
        all.put(key, value);
    }

    public double[] getDoubleArray(String key) {
        return get(key, double[].class, null);
    }

    public void putDoubleArray(String key, double[] value) {
        all.put(key, value);
    }

    public boolean[] getBooleanArray(String key) {
        return get(key, boolean[].class, null);
    }

    public void putBooleanArray(String key, boolean[] value) {
        all.put(key, value);
    }

    public String[] getStringArray(String key) {
        return get(key, String[].class, null);
    }

    public void putStringArray(String key, String[] value) {
        all.put(key, value);
    }
}
