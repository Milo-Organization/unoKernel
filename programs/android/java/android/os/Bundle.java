package android.os;

import java.io.Serializable;
import java.util.ArrayList;

public final class Bundle extends BaseBundle implements Cloneable, Parcelable {
    public static final Bundle EMPTY = new Bundle();

    public Bundle() {
    }

    public Bundle(int room) {
    }

    public Bundle(ClassLoader loader) {
    }

    public Bundle(Bundle other) {
        putAll(other);
    }

    public Bundle deepCopy() {
        return new Bundle(this);
    }

    @Override
    public Object clone() {
        return new Bundle(this);
    }

    public void setClassLoader(ClassLoader loader) {
    }

    public ClassLoader getClassLoader() {
        return ClassLoader.getSystemClassLoader();
    }

    public void putAll(Bundle other) {
        all.putAll(other.all);
    }

    public byte getByte(String key) {
        return get(key, Byte.class, (byte) 0);
    }

    public void putByte(String key, byte value) {
        all.put(key, value);
    }

    public char getChar(String key) {
        return get(key, Character.class, (char) 0);
    }

    public void putChar(String key, char value) {
        all.put(key, value);
    }

    public short getShort(String key) {
        return get(key, Short.class, (short) 0);
    }

    public void putShort(String key, short value) {
        all.put(key, value);
    }

    public float getFloat(String key) {
        return getFloat(key, 0);
    }

    public float getFloat(String key, float fallback) {
        return get(key, Float.class, fallback);
    }

    public void putFloat(String key, float value) {
        all.put(key, value);
    }

    public CharSequence getCharSequence(String key) {
        return get(key, CharSequence.class, null);
    }

    public CharSequence getCharSequence(String key, CharSequence fallback) {
        return get(key, CharSequence.class, fallback);
    }

    public void putCharSequence(String key, CharSequence value) {
        all.put(key, value);
    }

    public Bundle getBundle(String key) {
        return get(key, Bundle.class, null);
    }

    public void putBundle(String key, Bundle value) {
        all.put(key, value);
    }

    public <T extends Parcelable> T getParcelable(String key) {
        return (T) get(key, Parcelable.class, null);
    }

    public <T> T getParcelable(String key, Class<T> kind) {
        return get(key, kind, null);
    }

    public void putParcelable(String key, Parcelable value) {
        all.put(key, value);
    }

    public Parcelable[] getParcelableArray(String key) {
        return get(key, Parcelable[].class, null);
    }

    public void putParcelableArray(String key, Parcelable[] value) {
        all.put(key, value);
    }

    public <T extends Parcelable> ArrayList<T> getParcelableArrayList(String key) {
        return get(key, ArrayList.class, null);
    }

    public <T> ArrayList<T> getParcelableArrayList(String key, Class<? extends T> kind) {
        return get(key, ArrayList.class, null);
    }

    public void putParcelableArrayList(String key, ArrayList<? extends Parcelable> value) {
        all.put(key, value);
    }

    public <T extends Parcelable> android.util.SparseArray<T> getSparseParcelableArray(String key) {
        return get(key, android.util.SparseArray.class, null);
    }

    public void putSparseParcelableArray(String key, android.util.SparseArray<? extends Parcelable> value) {
        all.put(key, value);
    }

    public Serializable getSerializable(String key) {
        return get(key, Serializable.class, null);
    }

    public <T extends Serializable> T getSerializable(String key, Class<T> kind) {
        return get(key, kind, null);
    }

    public void putSerializable(String key, Serializable value) {
        all.put(key, value);
    }

    public ArrayList<String> getStringArrayList(String key) {
        return get(key, ArrayList.class, null);
    }

    public void putStringArrayList(String key, ArrayList<String> value) {
        all.put(key, value);
    }

    public ArrayList<Integer> getIntegerArrayList(String key) {
        return get(key, ArrayList.class, null);
    }

    public void putIntegerArrayList(String key, ArrayList<Integer> value) {
        all.put(key, value);
    }

    public ArrayList<CharSequence> getCharSequenceArrayList(String key) {
        return get(key, ArrayList.class, null);
    }

    public void putCharSequenceArrayList(String key, ArrayList<CharSequence> value) {
        all.put(key, value);
    }

    public byte[] getByteArray(String key) {
        return get(key, byte[].class, null);
    }

    public void putByteArray(String key, byte[] value) {
        all.put(key, value);
    }

    public char[] getCharArray(String key) {
        return get(key, char[].class, null);
    }

    public void putCharArray(String key, char[] value) {
        all.put(key, value);
    }

    public float[] getFloatArray(String key) {
        return get(key, float[].class, null);
    }

    public void putFloatArray(String key, float[] value) {
        all.put(key, value);
    }

    public CharSequence[] getCharSequenceArray(String key) {
        return get(key, CharSequence[].class, null);
    }

    public void putCharSequenceArray(String key, CharSequence[] value) {
        all.put(key, value);
    }

    public IBinder getBinder(String key) {
        return get(key, IBinder.class, null);
    }

    public void putBinder(String key, IBinder value) {
        all.put(key, value);
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(Parcel parcel, int flags) {
        parcel.writeBundle(this);
    }

    @Override
    public String toString() {
        return "Bundle[" + all + "]";
    }
}
