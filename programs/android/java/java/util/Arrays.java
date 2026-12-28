package java.util;

import java.util.function.IntFunction;
import java.util.stream.IntStream;
import java.util.stream.Stream;

public class Arrays {
    private Arrays() {
    }

    private static void check(int length, int start, int end) {
        if (start > end) {
            throw new IllegalArgumentException(start + " > " + end);
        }
        if (start < 0 || end > length) {
            throw new ArrayIndexOutOfBoundsException(start < 0 ? start : end);
        }
    }

    public static <T> List<T> asList(T... items) {
        return new Wrapped<>(items);
    }

    /** A list that writes to the array. */
    private static class Wrapped<E> extends AbstractList<E> implements RandomAccess, java.io.Serializable {
        private final E[] items;

        Wrapped(E[] items) {
            this.items = Objects.requireNonNull(items);
        }

        @Override
        public int size() {
            return items.length;
        }

        @Override
        public E get(int index) {
            return items[index];
        }

        @Override
        public E set(int index, E item) {
            E old = items[index];
            items[index] = item;
            return old;
        }

        @Override
        public Iterator<E> iterator() {
            return new Iterators<>(items);
        }

        @Override
        public Object[] toArray() {
            return copyOf(items, items.length, Object[].class);
        }
    }

    public static <T> Stream<T> stream(T[] items) {
        return Stream.from(new ArrayList<>(asList(items)));
    }

    public static IntStream stream(int[] items) {
        return IntStream.of(items);
    }

    public static <T> void setAll(T[] items, IntFunction<? extends T> make) {
        for (int i = 0; i < items.length; i++) {
            items[i] = make.apply(i);
        }
    }

    public static <T> T[] copyOf(T[] items, int length) {
        return (T[]) copyOf(items, length, items.getClass());
    }

    public static <T, U> T[] copyOf(U[] items, int length, Class<? extends T[]> kind) {
        T[] copy = (T[]) java.lang.reflect.Array.newInstance(kind.getComponentType(), length);
        System.arraycopy(items, 0, copy, 0, Math.min(items.length, length));
        return copy;
    }

    public static <T> T[] copyOfRange(T[] items, int start, int end) {
        check(items.length, start, Math.max(start, Math.min(end, items.length)));
        T[] copy = (T[]) java.lang.reflect.Array.newInstance(items.getClass().getComponentType(), end - start);
        System.arraycopy(items, start, copy, 0, Math.min(items.length, end) - start);
        return copy;
    }

    public static void sort(Object[] items) {
        sort(items, 0, items.length, null);
    }

    public static void sort(Object[] items, int start, int end) {
        sort(items, start, end, null);
    }

    public static <T> void sort(T[] items, Comparator<? super T> order) {
        sort(items, 0, items.length, order);
    }

    /** Sorts so that equal items stay in their order. */
    public static <T> void sort(T[] items, int start, int end, Comparator<? super T> order) {
        check(items.length, start, end);
        Comparator<Object> real = order != null ? (Comparator<Object>) order
                : (one, two) -> ((Comparable<Object>) one).compareTo(two);
        Object[] from = copyOfRange(items, start, end);
        merge(from, items, start, 0, end - start, real);
    }

    /** Puts a part of `from` in order in `to`, which has the same items there. */
    private static void merge(Object[] from, Object[] to, int shift, int start, int end, Comparator<Object> order) {
        if (end - start < 7) {
            for (int i = start + 1; i < end; i++) {
                Object item = to[shift + i];
                int place = i;
                for (; place > start && order.compare(to[shift + place - 1], item) > 0; place--) {
                    to[shift + place] = to[shift + place - 1];
                }
                to[shift + place] = item;
            }
            return;
        }
        int middle = start + end >>> 1;
        merge(from, to, shift, start, middle, order);
        merge(from, to, shift, middle, end, order);
        System.arraycopy(to, shift + start, from, start, end - start);
        int one = start;
        int two = middle;
        for (int i = start; i < end; i++) {
            boolean isFirst = two >= end || (one < middle && order.compare(from[one], from[two]) <= 0);
            to[shift + i] = isFirst ? from[one++] : from[two++];
        }
    }

    public static <T> int binarySearch(T[] items, T item, Comparator<? super T> order) {
        return Collections.binarySearch(asList(items), item, order);
    }

    public static int binarySearch(Object[] items, Object item) {
        return Collections.binarySearch(asList(items), item, null);
    }

    public static boolean deepEquals(Object[] one, Object[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            Object own = one[i];
            Object other = two[i];
            boolean isSame = own instanceof Object[] && other instanceof Object[]
                    ? deepEquals((Object[]) own, (Object[]) other)
                    : Objects.equals(own, other) || (own != null && other != null && own.getClass().isArray()
                            && own.getClass() == other.getClass() && describe(own).equals(describe(other)));
            if (!isSame) {
                return false;
            }
        }
        return true;
    }

    /** An array of any kind as a text. */
    private static String describe(Object array) {
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < java.lang.reflect.Array.getLength(array); i++) {
            Object item = java.lang.reflect.Array.get(array, i);
            text.append(i > 0 ? ", " : "");
            text.append(item != null && item.getClass().isArray() ? describe(item) : String.valueOf(item));
        }
        return text.append(']').toString();
    }

    public static String deepToString(Object[] items) {
        return items == null ? "null" : describe(items);
    }

    public static int deepHashCode(Object[] items) {
        int hash = 1;
        for (Object item : items) {
            hash = hash * 31 + (item instanceof Object[] ? deepHashCode((Object[]) item) : Objects.hashCode(item));
        }
        return hash;
    }

    public static String toString(int[] items) {
        if (items == null) {
            return "null";
        }
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            text.append(i > 0 ? ", " : "").append(items[i]);
        }
        return text.append(']').toString();
    }

    public static void fill(int[] items, int value) {
        fill(items, 0, items.length, value);
    }

    public static void fill(int[] items, int start, int end, int value) {
        check(items.length, start, end);
        for (int i = start; i < end; i++) {
            items[i] = value;
        }
    }

    public static boolean equals(int[] one, int[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            if (!(one[i] == two[i])) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(int[] items) {
        if (items == null) {
            return 0;
        }
        int hash = 1;
        for (int item : items) {
            hash = hash * 31 + item;
        }
        return hash;
    }

    public static int[] copyOf(int[] items, int length) {
        int[] copy = new int[length];
        System.arraycopy(items, 0, copy, 0, Math.min(items.length, length));
        return copy;
    }

    public static int[] copyOfRange(int[] items, int start, int end) {
        int[] copy = new int[end - start];
        System.arraycopy(items, start, copy, 0, Math.min(items.length, end) - start);
        return copy;
    }

    public static void sort(int[] items) {
        sortNumbers(items, 0, items.length);
    }

    public static void sort(int[] items, int start, int end) {
        check(items.length, start, end);
        sortNumbers(items, start, end);
    }

    public static int binarySearch(int[] items, int item) {
        return binarySearch(items, 0, items.length, item);
    }

    public static int binarySearch(int[] items, int start, int end, int item) {
        int low = start;
        int high = end - 1;
        while (low <= high) {
            int middle = low + high >>> 1;
            if (items[middle] < item) {
                low = middle + 1;
            } else if (items[middle] > item) {
                high = middle - 1;
            } else {
                return middle;
            }
        }
        return -1 - low;
    }

    public static String toString(long[] items) {
        if (items == null) {
            return "null";
        }
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            text.append(i > 0 ? ", " : "").append(items[i]);
        }
        return text.append(']').toString();
    }

    public static void fill(long[] items, long value) {
        fill(items, 0, items.length, value);
    }

    public static void fill(long[] items, int start, int end, long value) {
        check(items.length, start, end);
        for (int i = start; i < end; i++) {
            items[i] = value;
        }
    }

    public static boolean equals(long[] one, long[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            if (!(one[i] == two[i])) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(long[] items) {
        if (items == null) {
            return 0;
        }
        int hash = 1;
        for (long item : items) {
            hash = hash * 31 + Long.hashCode(item);
        }
        return hash;
    }

    public static long[] copyOf(long[] items, int length) {
        long[] copy = new long[length];
        System.arraycopy(items, 0, copy, 0, Math.min(items.length, length));
        return copy;
    }

    public static long[] copyOfRange(long[] items, int start, int end) {
        long[] copy = new long[end - start];
        System.arraycopy(items, start, copy, 0, Math.min(items.length, end) - start);
        return copy;
    }

    public static void sort(long[] items) {
        sortNumbers(items, 0, items.length);
    }

    public static void sort(long[] items, int start, int end) {
        check(items.length, start, end);
        sortNumbers(items, start, end);
    }

    public static int binarySearch(long[] items, long item) {
        return binarySearch(items, 0, items.length, item);
    }

    public static int binarySearch(long[] items, int start, int end, long item) {
        int low = start;
        int high = end - 1;
        while (low <= high) {
            int middle = low + high >>> 1;
            if (items[middle] < item) {
                low = middle + 1;
            } else if (items[middle] > item) {
                high = middle - 1;
            } else {
                return middle;
            }
        }
        return -1 - low;
    }

    public static String toString(short[] items) {
        if (items == null) {
            return "null";
        }
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            text.append(i > 0 ? ", " : "").append(items[i]);
        }
        return text.append(']').toString();
    }

    public static void fill(short[] items, short value) {
        fill(items, 0, items.length, value);
    }

    public static void fill(short[] items, int start, int end, short value) {
        check(items.length, start, end);
        for (int i = start; i < end; i++) {
            items[i] = value;
        }
    }

    public static boolean equals(short[] one, short[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            if (!(one[i] == two[i])) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(short[] items) {
        if (items == null) {
            return 0;
        }
        int hash = 1;
        for (short item : items) {
            hash = hash * 31 + item;
        }
        return hash;
    }

    public static short[] copyOf(short[] items, int length) {
        short[] copy = new short[length];
        System.arraycopy(items, 0, copy, 0, Math.min(items.length, length));
        return copy;
    }

    public static short[] copyOfRange(short[] items, int start, int end) {
        short[] copy = new short[end - start];
        System.arraycopy(items, start, copy, 0, Math.min(items.length, end) - start);
        return copy;
    }

    public static void sort(short[] items) {
        sortNumbers(items, 0, items.length);
    }

    public static void sort(short[] items, int start, int end) {
        check(items.length, start, end);
        sortNumbers(items, start, end);
    }

    public static int binarySearch(short[] items, short item) {
        return binarySearch(items, 0, items.length, item);
    }

    public static int binarySearch(short[] items, int start, int end, short item) {
        int low = start;
        int high = end - 1;
        while (low <= high) {
            int middle = low + high >>> 1;
            if (items[middle] < item) {
                low = middle + 1;
            } else if (items[middle] > item) {
                high = middle - 1;
            } else {
                return middle;
            }
        }
        return -1 - low;
    }

    public static String toString(char[] items) {
        if (items == null) {
            return "null";
        }
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            text.append(i > 0 ? ", " : "").append(items[i]);
        }
        return text.append(']').toString();
    }

    public static void fill(char[] items, char value) {
        fill(items, 0, items.length, value);
    }

    public static void fill(char[] items, int start, int end, char value) {
        check(items.length, start, end);
        for (int i = start; i < end; i++) {
            items[i] = value;
        }
    }

    public static boolean equals(char[] one, char[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            if (!(one[i] == two[i])) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(char[] items) {
        if (items == null) {
            return 0;
        }
        int hash = 1;
        for (char item : items) {
            hash = hash * 31 + item;
        }
        return hash;
    }

    public static char[] copyOf(char[] items, int length) {
        char[] copy = new char[length];
        System.arraycopy(items, 0, copy, 0, Math.min(items.length, length));
        return copy;
    }

    public static char[] copyOfRange(char[] items, int start, int end) {
        char[] copy = new char[end - start];
        System.arraycopy(items, start, copy, 0, Math.min(items.length, end) - start);
        return copy;
    }

    public static void sort(char[] items) {
        sortNumbers(items, 0, items.length);
    }

    public static void sort(char[] items, int start, int end) {
        check(items.length, start, end);
        sortNumbers(items, start, end);
    }

    public static int binarySearch(char[] items, char item) {
        return binarySearch(items, 0, items.length, item);
    }

    public static int binarySearch(char[] items, int start, int end, char item) {
        int low = start;
        int high = end - 1;
        while (low <= high) {
            int middle = low + high >>> 1;
            if (items[middle] < item) {
                low = middle + 1;
            } else if (items[middle] > item) {
                high = middle - 1;
            } else {
                return middle;
            }
        }
        return -1 - low;
    }

    public static String toString(byte[] items) {
        if (items == null) {
            return "null";
        }
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            text.append(i > 0 ? ", " : "").append(items[i]);
        }
        return text.append(']').toString();
    }

    public static void fill(byte[] items, byte value) {
        fill(items, 0, items.length, value);
    }

    public static void fill(byte[] items, int start, int end, byte value) {
        check(items.length, start, end);
        for (int i = start; i < end; i++) {
            items[i] = value;
        }
    }

    public static boolean equals(byte[] one, byte[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            if (!(one[i] == two[i])) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(byte[] items) {
        if (items == null) {
            return 0;
        }
        int hash = 1;
        for (byte item : items) {
            hash = hash * 31 + item;
        }
        return hash;
    }

    public static byte[] copyOf(byte[] items, int length) {
        byte[] copy = new byte[length];
        System.arraycopy(items, 0, copy, 0, Math.min(items.length, length));
        return copy;
    }

    public static byte[] copyOfRange(byte[] items, int start, int end) {
        byte[] copy = new byte[end - start];
        System.arraycopy(items, start, copy, 0, Math.min(items.length, end) - start);
        return copy;
    }

    public static void sort(byte[] items) {
        sortNumbers(items, 0, items.length);
    }

    public static void sort(byte[] items, int start, int end) {
        check(items.length, start, end);
        sortNumbers(items, start, end);
    }

    public static int binarySearch(byte[] items, byte item) {
        return binarySearch(items, 0, items.length, item);
    }

    public static int binarySearch(byte[] items, int start, int end, byte item) {
        int low = start;
        int high = end - 1;
        while (low <= high) {
            int middle = low + high >>> 1;
            if (items[middle] < item) {
                low = middle + 1;
            } else if (items[middle] > item) {
                high = middle - 1;
            } else {
                return middle;
            }
        }
        return -1 - low;
    }

    public static String toString(boolean[] items) {
        if (items == null) {
            return "null";
        }
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            text.append(i > 0 ? ", " : "").append(items[i]);
        }
        return text.append(']').toString();
    }

    public static void fill(boolean[] items, boolean value) {
        fill(items, 0, items.length, value);
    }

    public static void fill(boolean[] items, int start, int end, boolean value) {
        check(items.length, start, end);
        for (int i = start; i < end; i++) {
            items[i] = value;
        }
    }

    public static boolean equals(boolean[] one, boolean[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            if (!(one[i] == two[i])) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(boolean[] items) {
        if (items == null) {
            return 0;
        }
        int hash = 1;
        for (boolean item : items) {
            hash = hash * 31 + Boolean.hashCode(item);
        }
        return hash;
    }

    public static boolean[] copyOf(boolean[] items, int length) {
        boolean[] copy = new boolean[length];
        System.arraycopy(items, 0, copy, 0, Math.min(items.length, length));
        return copy;
    }

    public static boolean[] copyOfRange(boolean[] items, int start, int end) {
        boolean[] copy = new boolean[end - start];
        System.arraycopy(items, start, copy, 0, Math.min(items.length, end) - start);
        return copy;
    }

    public static String toString(float[] items) {
        if (items == null) {
            return "null";
        }
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            text.append(i > 0 ? ", " : "").append(items[i]);
        }
        return text.append(']').toString();
    }

    public static void fill(float[] items, float value) {
        fill(items, 0, items.length, value);
    }

    public static void fill(float[] items, int start, int end, float value) {
        check(items.length, start, end);
        for (int i = start; i < end; i++) {
            items[i] = value;
        }
    }

    public static boolean equals(float[] one, float[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            if (!(Float.compare(one[i], two[i]) == 0)) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(float[] items) {
        if (items == null) {
            return 0;
        }
        int hash = 1;
        for (float item : items) {
            hash = hash * 31 + Float.hashCode(item);
        }
        return hash;
    }

    public static float[] copyOf(float[] items, int length) {
        float[] copy = new float[length];
        System.arraycopy(items, 0, copy, 0, Math.min(items.length, length));
        return copy;
    }

    public static float[] copyOfRange(float[] items, int start, int end) {
        float[] copy = new float[end - start];
        System.arraycopy(items, start, copy, 0, Math.min(items.length, end) - start);
        return copy;
    }

    public static void sort(float[] items) {
        sortNumbers(items, 0, items.length);
    }

    public static void sort(float[] items, int start, int end) {
        check(items.length, start, end);
        sortNumbers(items, start, end);
    }

    public static int binarySearch(float[] items, float item) {
        return binarySearch(items, 0, items.length, item);
    }

    public static int binarySearch(float[] items, int start, int end, float item) {
        int low = start;
        int high = end - 1;
        while (low <= high) {
            int middle = low + high >>> 1;
            if (items[middle] < item) {
                low = middle + 1;
            } else if (items[middle] > item) {
                high = middle - 1;
            } else {
                return middle;
            }
        }
        return -1 - low;
    }

    public static String toString(double[] items) {
        if (items == null) {
            return "null";
        }
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            text.append(i > 0 ? ", " : "").append(items[i]);
        }
        return text.append(']').toString();
    }

    public static void fill(double[] items, double value) {
        fill(items, 0, items.length, value);
    }

    public static void fill(double[] items, int start, int end, double value) {
        check(items.length, start, end);
        for (int i = start; i < end; i++) {
            items[i] = value;
        }
    }

    public static boolean equals(double[] one, double[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            if (!(Double.compare(one[i], two[i]) == 0)) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(double[] items) {
        if (items == null) {
            return 0;
        }
        int hash = 1;
        for (double item : items) {
            hash = hash * 31 + Double.hashCode(item);
        }
        return hash;
    }

    public static double[] copyOf(double[] items, int length) {
        double[] copy = new double[length];
        System.arraycopy(items, 0, copy, 0, Math.min(items.length, length));
        return copy;
    }

    public static double[] copyOfRange(double[] items, int start, int end) {
        double[] copy = new double[end - start];
        System.arraycopy(items, start, copy, 0, Math.min(items.length, end) - start);
        return copy;
    }

    public static void sort(double[] items) {
        sortNumbers(items, 0, items.length);
    }

    public static void sort(double[] items, int start, int end) {
        check(items.length, start, end);
        sortNumbers(items, start, end);
    }

    public static int binarySearch(double[] items, double item) {
        return binarySearch(items, 0, items.length, item);
    }

    public static int binarySearch(double[] items, int start, int end, double item) {
        int low = start;
        int high = end - 1;
        while (low <= high) {
            int middle = low + high >>> 1;
            if (items[middle] < item) {
                low = middle + 1;
            } else if (items[middle] > item) {
                high = middle - 1;
            } else {
                return middle;
            }
        }
        return -1 - low;
    }

    public static String toString(Object[] items) {
        if (items == null) {
            return "null";
        }
        StringBuilder text = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            text.append(i > 0 ? ", " : "").append(items[i]);
        }
        return text.append(']').toString();
    }

    public static void fill(Object[] items, Object value) {
        fill(items, 0, items.length, value);
    }

    public static void fill(Object[] items, int start, int end, Object value) {
        check(items.length, start, end);
        for (int i = start; i < end; i++) {
            items[i] = value;
        }
    }

    public static boolean equals(Object[] one, Object[] two) {
        if (one == null || two == null || one.length != two.length) {
            return one == two;
        }
        for (int i = 0; i < one.length; i++) {
            if (!(Objects.equals(one[i], two[i]))) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(Object[] items) {
        if (items == null) {
            return 0;
        }
        int hash = 1;
        for (Object item : items) {
            hash = hash * 31 + Objects.hashCode(item);
        }
        return hash;
    }

    /** Sorts an array of any kind of number. */
    private static native void sortNumbers(Object items, int start, int end);
}
