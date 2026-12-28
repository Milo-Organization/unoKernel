package java.util;

public class Stack<E> extends Vector<E> {
    public Stack() {
    }

    public E push(E item) {
        add(item);
        return item;
    }

    public synchronized E pop() {
        E item = peek();
        remove(size() - 1);
        return item;
    }

    public synchronized E peek() {
        if (isEmpty()) {
            throw new EmptyStackException();
        }
        return get(size() - 1);
    }

    public boolean empty() {
        return isEmpty();
    }

    public synchronized int search(Object item) {
        int place = lastIndexOf(item);
        return place < 0 ? -1 : size() - place;
    }
}
