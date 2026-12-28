package android.os;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Keeps the values as they are, because nothing here goes to another program. */
public final class Parcel {
    private final List<Object> values = new ArrayList<>();
    private int place;

    private Parcel() {
    }

    public static Parcel obtain() {
        return new Parcel();
    }

    public void recycle() {
        values.clear();
        place = 0;
    }

    private void write(Object value) {
        if (place < values.size()) {
            values.set(place, value);
        } else {
            values.add(value);
        }
        place++;
    }

    private Object read() {
        return place < values.size() ? values.get(place++) : null;
    }

    private long number() {
        Object value = read();
        return value instanceof Number ? ((Number) value).longValue() : 0;
    }

    public int dataPosition() {
        return place;
    }

    public void setDataPosition(int place) {
        this.place = place;
    }

    public int dataSize() {
        return values.size();
    }

    public int dataAvail() {
        return values.size() - place;
    }

    public void writeInt(int value) {
        write(value);
    }

    public int readInt() {
        return (int) number();
    }

    public void writeLong(long value) {
        write(value);
    }

    public long readLong() {
        return number();
    }

    public void writeFloat(float value) {
        write(value);
    }

    public float readFloat() {
        Object value = read();
        return value instanceof Number ? ((Number) value).floatValue() : 0;
    }

    public void writeDouble(double value) {
        write(value);
    }

    public double readDouble() {
        Object value = read();
        return value instanceof Number ? ((Number) value).doubleValue() : 0;
    }

    public void writeByte(byte value) {
        write(value);
    }

    public byte readByte() {
        return (byte) number();
    }

    public void writeBoolean(boolean value) {
        write(value ? 1 : 0);
    }

    public boolean readBoolean() {
        return number() != 0;
    }

    public void writeString(String value) {
        write(value);
    }

    public String readString() {
        return (String) read();
    }

    public void writeValue(Object value) {
        write(value);
    }

    public Object readValue(ClassLoader loader) {
        return read();
    }

    public void writeSerializable(java.io.Serializable value) {
        write(value);
    }

    public java.io.Serializable readSerializable() {
        return (java.io.Serializable) read();
    }

    public void writeParcelable(Parcelable value, int flags) {
        write(value);
    }

    public <T extends Parcelable> T readParcelable(ClassLoader loader) {
        return (T) read();
    }

    public <T> T readParcelable(ClassLoader loader, Class<T> kind) {
        return (T) read();
    }

    public <T extends Parcelable> void writeTypedObject(T value, int flags) {
        write(value);
    }

    public <T> T readTypedObject(Parcelable.Creator<T> creator) {
        return (T) read();
    }

    public void writeBundle(Bundle value) {
        write(value);
    }

    public Bundle readBundle() {
        return (Bundle) read();
    }

    public Bundle readBundle(ClassLoader loader) {
        return (Bundle) read();
    }

    public void writeList(List<?> value) {
        write(value == null ? null : new ArrayList<>(value));
    }

    public void readList(List<Object> result, ClassLoader loader) {
        List<?> list = (List<?>) read();
        if (list != null) {
            result.addAll(list);
        }
    }

    public ArrayList<?> readArrayList(ClassLoader loader) {
        return (ArrayList<?>) read();
    }

    public void writeStringList(List<String> value) {
        writeList(value);
    }

    public ArrayList<String> createStringArrayList() {
        return (ArrayList<String>) read();
    }

    public void readStringList(List<String> result) {
        readList((List<Object>) (List<?>) result, null);
    }

    public <T extends Parcelable> void writeTypedList(List<T> value) {
        writeList(value);
    }

    public <T> ArrayList<T> createTypedArrayList(Parcelable.Creator<T> creator) {
        return (ArrayList<T>) read();
    }

    public <T> void readTypedList(List<T> result, Parcelable.Creator<T> creator) {
        readList((List<Object>) result, null);
    }

    public <T extends Parcelable> void writeTypedArray(T[] value, int flags) {
        write(value);
    }

    public <T> T[] createTypedArray(Parcelable.Creator<T> creator) {
        return (T[]) read();
    }

    public void writeMap(Map<?, ?> value) {
        write(value);
    }

    public void writeByteArray(byte[] value) {
        write(value == null ? null : value.clone());
    }

    public byte[] createByteArray() {
        return (byte[]) read();
    }

    public void writeIntArray(int[] value) {
        write(value == null ? null : value.clone());
    }

    public int[] createIntArray() {
        return (int[]) read();
    }

    public void writeStringArray(String[] value) {
        write(value == null ? null : value.clone());
    }

    public String[] createStringArray() {
        return (String[]) read();
    }
}
