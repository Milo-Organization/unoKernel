package java.lang.invoke;

public final class LambdaMetafactory {
    public static CallSite metafactory(MethodHandles.Lookup caller, String name, MethodType type,
            MethodType shape, MethodHandle code, MethodType real) {
        throw new UnsupportedOperationException();
    }

    public static CallSite altMetafactory(MethodHandles.Lookup caller, String name, MethodType type,
            Object... rest) {
        throw new UnsupportedOperationException();
    }
}
