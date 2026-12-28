package java.lang.reflect;

public final class Constructor<T> extends Executable {
    Constructor() {
    }

    @Override
    public String getName() {
        return owner.getName();
    }

    public T newInstance(Object... values) throws InstantiationException, IllegalAccessException,
            InvocationTargetException {
        if ((owner.getModifiers() & Modifier.ABSTRACT) != 0) {
            throw new InstantiationException(owner.getName());
        }
        if ((values == null ? 0 : values.length) != inputs.length) {
            throw new IllegalArgumentException("wrong number of arguments for " + owner.getName());
        }
        try {
            return (T) make(values);
        } catch (Throwable error) {
            throw new InvocationTargetException(error);
        }
    }

    @Override
    public String toString() {
        return start() + owner.getTypeName() + end();
    }

    private native Object make(Object[] values) throws Throwable;
}
