package android.animation;

public abstract class TypeConverter<T, V> {
    public TypeConverter(Class<T> from, Class<V> to) {
    }

    public abstract V convert(T value);
}
