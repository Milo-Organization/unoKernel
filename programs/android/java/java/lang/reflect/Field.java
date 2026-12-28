package java.lang.reflect;

public final class Field extends AccessibleObject implements Member {
    private Class<?> kind;

    Field() {
    }

    public String getName() {
        return name;
    }

    public Class<?> getType() {
        return kind;
    }

    public Type getGenericType() {
        return kind;
    }

    /** Numbers get wrapped in objects. */
    public native Object get(Object from) throws IllegalAccessException;

    public native void set(Object to, Object value) throws IllegalAccessException;

    public int getInt(Object from) throws IllegalAccessException {
        return ((Number) get(from)).intValue();
    }

    public void setInt(Object to, int value) throws IllegalAccessException {
        set(to, value);
    }

    public long getLong(Object from) throws IllegalAccessException {
        return ((Number) get(from)).longValue();
    }

    public float getFloat(Object from) throws IllegalAccessException {
        return ((Number) get(from)).floatValue();
    }

    public void setFloat(Object to, float value) throws IllegalAccessException {
        set(to, value);
    }

    public boolean getBoolean(Object from) throws IllegalAccessException {
        return (Boolean) get(from);
    }

    public void setBoolean(Object to, boolean value) throws IllegalAccessException {
        set(to, value);
    }

    @Override
    public String toString() {
        return kind.getName() + " " + owner.getName() + "." + name;
    }
}
