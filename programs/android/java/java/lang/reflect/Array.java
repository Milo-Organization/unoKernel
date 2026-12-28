package java.lang.reflect;

public final class Array {
    private Array() {
    }

    public static native Object newInstance(Class<?> kind, int length);

    public static native int getLength(Object array);

    public static native Object get(Object array, int index);

    public static native void set(Object array, int index, Object value);

    public static Object newInstance(Class<?> kind, int... lengths) {
        if (lengths.length == 0) {
            throw new IllegalArgumentException("no lengths");
        }
        Class<?> items = kind;
        for (int i = 1; i < lengths.length; i++) {
            items = newInstance(items, 0).getClass();
        }
        Object array = newInstance(items, lengths[0]);
        if (lengths.length > 1) {
            int[] rest = java.util.Arrays.copyOfRange(lengths, 1, lengths.length);
            for (int i = 0; i < lengths[0]; i++) {
                set(array, i, newInstance(kind, rest));
            }
        }
        return array;
    }
}
