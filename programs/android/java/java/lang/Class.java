package java.lang;

import java.io.InputStream;
import java.lang.annotation.Annotation;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;

public final class Class<T> implements java.io.Serializable, java.lang.reflect.Type {
    /** The runtime knows what this means. */
    private int number;

    private Class() {
    }

    static native Class<?> primitive(char letter);

    public native String getName();

    public native Class<? super T> getSuperclass();

    public native Class<?>[] getInterfaces();

    public native Class<?> getComponentType();

    public native int getModifiers();

    public native boolean isPrimitive();

    public native boolean isInstance(Object object);

    public native boolean isAssignableFrom(Class<?> other);

    private static native Class<?> find(String name, boolean starts);

    /** All members of the class itself: fields, methods, or constructors. */
    private native Field[] ownFields();

    private native Method[] ownMethods();

    private native Constructor<?>[] ownConstructors();

    public static Class<?> forName(String name) throws ClassNotFoundException {
        return forName(name, true, null);
    }

    public static Class<?> forName(String name, boolean starts, ClassLoader loader) throws ClassNotFoundException {
        Class<?> found = find(name, starts);
        if (found == null) {
            throw new ClassNotFoundException(name);
        }
        return found;
    }

    public String getSimpleName() {
        if (isArray()) {
            return getComponentType().getSimpleName() + "[]";
        }
        String name = getName();
        name = name.substring(name.lastIndexOf('.') + 1);
        int inner = name.lastIndexOf('$');
        while (inner + 1 < name.length() && Character.isDigit(name.charAt(inner + 1))) {
            inner++;
        }
        return name.substring(inner + 1);
    }

    public String getTypeName() {
        return isArray() ? getComponentType().getTypeName() + "[]" : getName();
    }

    public String getCanonicalName() {
        return getTypeName().replace('$', '.');
    }

    public Package getPackage() {
        return new Package(getPackageName());
    }

    public String getPackageName() {
        String name = getName();
        int end = name.lastIndexOf('.');
        return end < 0 ? "" : name.substring(0, end);
    }

    public boolean isArray() {
        return getComponentType() != null;
    }

    public boolean isInterface() {
        return (getModifiers() & 0x200) != 0;
    }

    public boolean isEnum() {
        return (getModifiers() & 0x4000) != 0 && getSuperclass() == Enum.class;
    }

    public boolean isAnnotation() {
        return (getModifiers() & 0x2000) != 0;
    }

    public boolean isAnonymousClass() {
        return getSimpleName().isEmpty();
    }

    public Class<?> getEnclosingClass() {
        return getDeclaringClass();
    }

    public Class<?> getDeclaringClass() {
        int end = getName().lastIndexOf('$');
        return end < 0 ? null : find(getName().substring(0, end), false);
    }

    public T cast(Object object) {
        if (object != null && !isInstance(object)) {
            throw new ClassCastException(object.getClass().getName() + " is no " + getName());
        }
        return (T) object;
    }

    public <U> Class<? extends U> asSubclass(Class<U> parent) {
        if (!parent.isAssignableFrom(this)) {
            throw new ClassCastException(getName() + " is no " + parent.getName());
        }
        return (Class<? extends U>) this;
    }

    public T[] getEnumConstants() {
        if (!isEnum()) {
            return null;
        }
        try {
            return (T[]) getDeclaredMethod("values").invoke(null);
        } catch (ReflectiveOperationException error) {
            throw new IllegalStateException(error);
        }
    }

    public ClassLoader getClassLoader() {
        return ClassLoader.getSystemClassLoader();
    }

    public T newInstance() throws InstantiationException, IllegalAccessException {
        try {
            return getDeclaredConstructor().newInstance();
        } catch (NoSuchMethodException error) {
            throw new InstantiationException(getName());
        } catch (java.lang.reflect.InvocationTargetException error) {
            throw new IllegalStateException(error.getCause());
        }
    }

    public Field[] getDeclaredFields() {
        return ownFields();
    }

    public Method[] getDeclaredMethods() {
        return ownMethods();
    }

    public Constructor<?>[] getDeclaredConstructors() {
        return ownConstructors();
    }

    public Constructor<?>[] getConstructors() {
        return ownConstructors();
    }

    public Field[] getFields() {
        List<Field> all = new ArrayList<>();
        for (Class<?> each = this; each != null; each = each.getSuperclass()) {
            for (Field field : each.ownFields()) {
                if ((field.getModifiers() & 1) != 0) {
                    all.add(field);
                }
            }
        }
        return all.toArray(new Field[0]);
    }

    public Method[] getMethods() {
        List<Method> all = new ArrayList<>();
        for (Class<?> each = this; each != null; each = each.getSuperclass()) {
            for (Method method : each.ownMethods()) {
                if ((method.getModifiers() & 1) != 0) {
                    all.add(method);
                }
            }
        }
        return all.toArray(new Method[0]);
    }

    public Field getDeclaredField(String name) throws NoSuchFieldException {
        for (Field field : ownFields()) {
            if (field.getName().equals(name)) {
                return field;
            }
        }
        throw new NoSuchFieldException(name);
    }

    public Field getField(String name) throws NoSuchFieldException {
        for (Field field : getFields()) {
            if (field.getName().equals(name)) {
                return field;
            }
        }
        throw new NoSuchFieldException(name);
    }

    /** Compilers write nothing instead of an empty list. */
    private static boolean fits(Class<?>[] own, Class<?>[] wanted) {
        return wanted == null ? own.length == 0 : java.util.Arrays.equals(own, wanted);
    }

    public Method getDeclaredMethod(String name, Class<?>... inputs) throws NoSuchMethodException {
        for (Method method : ownMethods()) {
            if (method.getName().equals(name) && fits(method.getParameterTypes(), inputs)) {
                return method;
            }
        }
        throw new NoSuchMethodException(getName() + "." + name);
    }

    public Method getMethod(String name, Class<?>... inputs) throws NoSuchMethodException {
        for (Class<?> each = this; each != null; each = each.getSuperclass()) {
            for (Method method : each.ownMethods()) {
                if (method.getName().equals(name) && (method.getModifiers() & 1) != 0
                        && fits(method.getParameterTypes(), inputs)) {
                    return method;
                }
            }
        }
        for (Class<?> each = this; each != null; each = each.getSuperclass()) {
            for (Class<?> parent : each.getInterfaces()) {
                try {
                    return parent.getMethod(name, inputs);
                } catch (NoSuchMethodException error) {
                    // Maybe another one has it.
                }
            }
        }
        throw new NoSuchMethodException(getName() + "." + name);
    }

    public Constructor<T> getDeclaredConstructor(Class<?>... inputs) throws NoSuchMethodException {
        for (Constructor<?> constructor : ownConstructors()) {
            if (fits(constructor.getParameterTypes(), inputs)) {
                return (Constructor<T>) constructor;
            }
        }
        throw new NoSuchMethodException(getName() + ".<init>");
    }

    public Constructor<T> getConstructor(Class<?>... inputs) throws NoSuchMethodException {
        return getDeclaredConstructor(inputs);
    }

    public boolean isAnnotationPresent(Class<? extends Annotation> kind) {
        return false;
    }

    public <A extends Annotation> A getAnnotation(Class<A> kind) {
        return null;
    }

    public Annotation[] getAnnotations() {
        return new Annotation[0];
    }

    public InputStream getResourceAsStream(String name) {
        return null;
    }

    public boolean desiredAssertionStatus() {
        return false;
    }

    @Override
    public String toString() {
        return (isInterface() ? "interface " : isPrimitive() ? "" : "class ") + getName();
    }
}
