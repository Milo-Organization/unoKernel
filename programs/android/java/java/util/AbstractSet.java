package java.util;

public abstract class AbstractSet<E> extends AbstractCollection<E> implements Set<E> {
    protected AbstractSet() {
    }

    @Override
    public boolean equals(Object other) {
        return other == this || (other instanceof Set && ((Set<?>) other).size() == size()
                && containsAll((Set<?>) other));
    }

    @Override
    public int hashCode() {
        int hash = 0;
        for (E item : this) {
            hash += Objects.hashCode(item);
        }
        return hash;
    }
}
