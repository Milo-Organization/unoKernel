package java.util;

public class EnumSet<E extends Enum<E>> extends TreeSet<E> {
    private final Class<E> kind;

    private EnumSet(Class<E> kind) {
        this.kind = kind;
    }

    public static <E extends Enum<E>> EnumSet<E> noneOf(Class<E> kind) {
        return new EnumSet<>(kind);
    }

    public static <E extends Enum<E>> EnumSet<E> allOf(Class<E> kind) {
        EnumSet<E> set = new EnumSet<>(kind);
        Collections.addAll(set, kind.getEnumConstants());
        return set;
    }

    public static <E extends Enum<E>> EnumSet<E> of(E first, E... others) {
        EnumSet<E> set = of(first);
        Collections.addAll(set, others);
        return set;
    }

    public static <E extends Enum<E>> EnumSet<E> of(E one) {
        EnumSet<E> set = new EnumSet<>(one.getDeclaringClass());
        set.add(one);
        return set;
    }

    public static <E extends Enum<E>> EnumSet<E> of(E one, E two) {
        EnumSet<E> set = of(one);
        set.add(two);
        return set;
    }

    public static <E extends Enum<E>> EnumSet<E> of(E one, E two, E three) {
        EnumSet<E> set = of(one, two);
        set.add(three);
        return set;
    }

    public static <E extends Enum<E>> EnumSet<E> range(E first, E last) {
        EnumSet<E> set = allOf(first.getDeclaringClass());
        set.removeIf(item -> item.ordinal() < first.ordinal() || item.ordinal() > last.ordinal());
        return set;
    }

    public static <E extends Enum<E>> EnumSet<E> copyOf(EnumSet<E> other) {
        EnumSet<E> set = new EnumSet<>(other.kind);
        set.addAll(other);
        return set;
    }

    public static <E extends Enum<E>> EnumSet<E> copyOf(Collection<E> others) {
        EnumSet<E> set = of(others.iterator().next());
        set.addAll(others);
        return set;
    }

    public static <E extends Enum<E>> EnumSet<E> complementOf(EnumSet<E> other) {
        EnumSet<E> set = allOf(other.kind);
        set.removeAll(other);
        return set;
    }
}
