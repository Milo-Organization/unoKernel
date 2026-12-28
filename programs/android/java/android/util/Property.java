package android.util;

public abstract class Property<T, V> {
    private final Class<V> type;
    private final String name;

    public Property(Class<V> type, String name) {
        this.type = type;
        this.name = name;
    }

    public static <T, V> Property<T, V> of(Class<T> owner, Class<V> type, String name) {
        return new Property<T, V>(type, name) {
            private final android.animation.PropertyValuesHolder holder = new android.animation.PropertyValuesHolder(
                    name);

            @Override
            public V get(T object) {
                return (V) holder.read(object);
            }

            @Override
            public void set(T object, V value) {
                holder.write(object, value);
            }
        };
    }

    public boolean isReadOnly() {
        return false;
    }

    public void set(T object, V value) {
        throw new UnsupportedOperationException("Property " + name + " is read-only");
    }

    public abstract V get(T object);

    public String getName() {
        return name;
    }

    public Class<V> getType() {
        return type;
    }
}
