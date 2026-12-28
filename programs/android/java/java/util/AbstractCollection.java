package java.util;

public abstract class AbstractCollection<E> implements Collection<E> {
    protected AbstractCollection() {
    }

    @Override
    public boolean isEmpty() {
        return size() == 0;
    }

    @Override
    public boolean contains(Object item) {
        for (E own : this) {
            if (Objects.equals(own, item)) {
                return true;
            }
        }
        return false;
    }

    @Override
    public Object[] toArray() {
        return toArray(new Object[size()]);
    }

    @Override
    public <T> T[] toArray(T[] array) {
        int size = size();
        T[] items = array.length >= size ? array
                : (T[]) java.lang.reflect.Array.newInstance(array.getClass().getComponentType(), size);
        int place = 0;
        for (E item : this) {
            items[place++] = (T) item;
        }
        if (items.length > size) {
            items[size] = null;
        }
        return items;
    }

    @Override
    public boolean add(E item) {
        throw new UnsupportedOperationException();
    }

    @Override
    public boolean remove(Object item) {
        for (Iterator<E> all = iterator(); all.hasNext();) {
            if (Objects.equals(all.next(), item)) {
                all.remove();
                return true;
            }
        }
        return false;
    }

    @Override
    public boolean containsAll(Collection<?> others) {
        for (Object other : others) {
            if (!contains(other)) {
                return false;
            }
        }
        return true;
    }

    @Override
    public boolean addAll(Collection<? extends E> others) {
        boolean isChanged = false;
        for (E other : others) {
            isChanged |= add(other);
        }
        return isChanged;
    }

    @Override
    public boolean removeAll(Collection<?> others) {
        return removeIf(others::contains);
    }

    @Override
    public boolean retainAll(Collection<?> others) {
        return removeIf(item -> !others.contains(item));
    }

    @Override
    public void clear() {
        for (Iterator<E> all = iterator(); all.hasNext();) {
            all.next();
            all.remove();
        }
    }

    @Override
    public String toString() {
        StringBuilder text = new StringBuilder("[");
        for (E item : this) {
            text.append(text.length() > 1 ? ", " : "").append(item == this ? "(this)" : String.valueOf(item));
        }
        return text.append(']').toString();
    }
}
