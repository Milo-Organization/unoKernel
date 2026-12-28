package java.lang.reflect;

/** A field or a method that code can use by its name. The runtime fills in all of this. */
public class AccessibleObject implements AnnotatedElement {
    int number;
    Class<?> owner;
    String name;
    int flags;

    public void setAccessible(boolean isAccessible) {
    }

    public boolean isAccessible() {
        return true;
    }

    public Class<?> getDeclaringClass() {
        return owner;
    }

    public int getModifiers() {
        return flags & 0xffff;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof AccessibleObject && ((AccessibleObject) other).number == number;
    }

    @Override
    public int hashCode() {
        return number;
    }
}
