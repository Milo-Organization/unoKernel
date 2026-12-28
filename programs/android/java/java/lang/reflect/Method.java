package java.lang.reflect;

public final class Method extends Executable {
    private Class<?> output;

    Method() {
    }

    public Class<?> getReturnType() {
        return output;
    }

    public Type getGenericReturnType() {
        return output;
    }

    public Object invoke(Object on, Object... values) throws IllegalAccessException, InvocationTargetException {
        if (on == null && !Modifier.isStatic(flags)) {
            throw new NullPointerException(name + " of nothing");
        }
        if ((values == null ? 0 : values.length) != inputs.length) {
            throw new IllegalArgumentException("wrong number of arguments for " + name);
        }
        try {
            return run(on, values);
        } catch (Throwable error) {
            throw new InvocationTargetException(error);
        }
    }

    private native Object run(Object on, Object[] values) throws Throwable;

    @Override
    public String toString() {
        return start() + output.getTypeName() + " " + owner.getTypeName() + "." + name + end();
    }
}
