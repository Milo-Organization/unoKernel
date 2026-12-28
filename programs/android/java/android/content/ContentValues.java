package android.content;

import java.util.HashMap;
import java.util.Map;
import java.util.Set;

public final class ContentValues implements android.os.Parcelable {
    private final Map<String, Object> all = new HashMap<>();

    public ContentValues() {
    }

    public ContentValues(int room) {
    }

    public ContentValues(ContentValues other) {
        putAll(other);
    }

    public void putAll(ContentValues other) {
        all.putAll(other.all);
    }

    public void put(String key, String value) {
        all.put(key, value);
    }

    public void put(String key, Byte value) {
        all.put(key, value);
    }

    public void put(String key, Short value) {
        all.put(key, value);
    }

    public void put(String key, Integer value) {
        all.put(key, value);
    }

    public void put(String key, Long value) {
        all.put(key, value);
    }

    public void put(String key, Float value) {
        all.put(key, value);
    }

    public void put(String key, Double value) {
        all.put(key, value);
    }

    public void put(String key, Boolean value) {
        all.put(key, value);
    }

    public void put(String key, byte[] value) {
        all.put(key, value);
    }

    public void putNull(String key) {
        all.put(key, null);
    }

    public int size() {
        return all.size();
    }

    public boolean isEmpty() {
        return all.isEmpty();
    }

    public void remove(String key) {
        all.remove(key);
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

    public String getAsString(String key) {
        Object value = all.get(key);
        return value == null ? null : value.toString();
    }

    private Number number(String key) {
        Object value = all.get(key);
        return value == null ? null : value instanceof Number ? (Number) value : Double.valueOf(value.toString());
    }

    public Long getAsLong(String key) {
        Number value = number(key);
        return value == null ? null : value.longValue();
    }

    public Integer getAsInteger(String key) {
        Number value = number(key);
        return value == null ? null : value.intValue();
    }

    public Float getAsFloat(String key) {
        Number value = number(key);
        return value == null ? null : value.floatValue();
    }

    public Double getAsDouble(String key) {
        Number value = number(key);
        return value == null ? null : value.doubleValue();
    }

    public Boolean getAsBoolean(String key) {
        Object value = all.get(key);
        return value == null ? null : value instanceof Boolean ? (Boolean) value : "true".equals(value.toString())
                || "1".equals(value.toString());
    }

    public byte[] getAsByteArray(String key) {
        return (byte[]) all.get(key);
    }

    public Set<Map.Entry<String, Object>> valueSet() {
        return all.entrySet();
    }

    public Set<String> keySet() {
        return all.keySet();
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof ContentValues && ((ContentValues) other).all.equals(all);
    }

    @Override
    public int hashCode() {
        return all.hashCode();
    }

    @Override
    public String toString() {
        return all.toString();
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(android.os.Parcel parcel, int flags) {
        parcel.writeValue(this);
    }
}
