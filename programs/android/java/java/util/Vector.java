package java.util;

public class Vector<E> extends ArrayList<E> {
    public Vector() {
    }

    public Vector(int room) {
        super(room);
    }

    public Vector(Collection<? extends E> others) {
        super(others);
    }

    public synchronized void addElement(E item) {
        add(item);
    }

    public synchronized E elementAt(int index) {
        return get(index);
    }

    public synchronized E firstElement() {
        return getFirst();
    }

    public synchronized E lastElement() {
        return getLast();
    }

    public synchronized boolean removeElement(Object item) {
        return remove(item);
    }

    public synchronized void removeElementAt(int index) {
        remove(index);
    }

    public synchronized void insertElementAt(E item, int index) {
        add(index, item);
    }

    public synchronized void removeAllElements() {
        clear();
    }

    public Enumeration<E> elements() {
        return Collections.enumeration(this);
    }
}
