package java.util;

import java.util.function.Predicate;

public class ArrayList<E> extends AbstractList<E> implements RandomAccess, Cloneable, java.io.Serializable {
    private Object[] items;
    private int size;

    public ArrayList() {
        items = new Object[10];
    }

    public ArrayList(int room) {
        if (room < 0) {
            throw new IllegalArgumentException("Illegal Capacity: " + room);
        }
        items = new Object[room];
    }

    public ArrayList(Collection<? extends E> others) {
        Object[] all = others.toArray();
        items = all.getClass() == Object[].class ? all : Arrays.copyOf(all, all.length, Object[].class);
        size = all.length;
    }

    public void ensureCapacity(int room) {
        if (room > items.length) {
            items = Arrays.copyOf(items, Math.max(room, items.length + items.length / 2 + 4));
        }
    }

    public void trimToSize() {
        items = Arrays.copyOf(items, size);
    }

    private void check(int index) {
        if (index < 0 || index >= size) {
            throw new IndexOutOfBoundsException("Index: " + index + ", Size: " + size);
        }
    }

    @Override
    public int size() {
        return size;
    }

    @Override
    public E get(int index) {
        if (index >= size) {
            check(index);
        }
        return (E) items[index];
    }

    @Override
    public E set(int index, E item) {
        check(index);
        E old = (E) items[index];
        items[index] = item;
        return old;
    }

    @Override
    public boolean add(E item) {
        modCount++;
        if (size == items.length) {
            ensureCapacity(size + 1);
        }
        items[size++] = item;
        return true;
    }

    @Override
    public void add(int index, E item) {
        if (index < 0 || index > size) {
            throw new IndexOutOfBoundsException("Index: " + index + ", Size: " + size);
        }
        modCount++;
        ensureCapacity(size + 1);
        System.arraycopy(items, index, items, index + 1, size - index);
        items[index] = item;
        size++;
    }

    @Override
    public E remove(int index) {
        check(index);
        E item = (E) items[index];
        removeRange(index, index + 1);
        return item;
    }

    @Override
    public boolean remove(Object item) {
        int place = indexOf(item);
        if (place >= 0) {
            removeRange(place, place + 1);
        }
        return place >= 0;
    }

    @Override
    protected void removeRange(int start, int end) {
        modCount++;
        System.arraycopy(items, end, items, start, size - end);
        int left = size - (end - start);
        Arrays.fill(items, left, size, null);
        size = left;
    }

    @Override
    public boolean addAll(Collection<? extends E> others) {
        return addAll(size, others);
    }

    @Override
    public boolean addAll(int index, Collection<? extends E> others) {
        if (index < 0 || index > size) {
            throw new IndexOutOfBoundsException("Index: " + index + ", Size: " + size);
        }
        Object[] all = others.toArray();
        modCount++;
        ensureCapacity(size + all.length);
        System.arraycopy(items, index, items, index + all.length, size - index);
        System.arraycopy(all, 0, items, index, all.length);
        size += all.length;
        return all.length > 0;
    }

    @Override
    public boolean removeIf(Predicate<? super E> test) {
        int left = 0;
        int before = size;
        for (int i = 0; i < size; i++) {
            Object item = items[i];
            if (!test.test((E) item)) {
                items[left++] = item;
            }
        }
        Arrays.fill(items, left, size, null);
        size = left;
        modCount += before == left ? 0 : 1;
        return before != left;
    }

    @Override
    public boolean contains(Object item) {
        return indexOf(item) >= 0;
    }

    @Override
    public int indexOf(Object item) {
        for (int i = 0; i < size; i++) {
            if (item == null ? items[i] == null : item.equals(items[i])) {
                return i;
            }
        }
        return -1;
    }

    @Override
    public Object[] toArray() {
        return Arrays.copyOf(items, size, Object[].class);
    }

    @Override
    public <T> T[] toArray(T[] array) {
        if (array.length < size) {
            return (T[]) Arrays.copyOf(items, size, array.getClass());
        }
        System.arraycopy(items, 0, array, 0, size);
        if (array.length > size) {
            array[size] = null;
        }
        return array;
    }

    @Override
    public void sort(Comparator<? super E> order) {
        Arrays.sort((E[]) items, 0, size, order);
        modCount++;
    }

    @Override
    public Object clone() {
        return new ArrayList<>(this);
    }
}
