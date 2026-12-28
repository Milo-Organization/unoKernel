package java.lang;

public final class StringBuilder extends AbstractStringBuilder
        implements Appendable, java.io.Serializable, Comparable<StringBuilder> {
    public StringBuilder() {
        super(16);
    }

    public StringBuilder(int room) {
        super(room);
    }

    public StringBuilder(String text) {
        super(text.length() + 16);
        add(text);
    }

    public StringBuilder(CharSequence text) {
        this(text.toString());
    }

    public StringBuilder append(boolean value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuilder append(int value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuilder append(long value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuilder append(float value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuilder append(double value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuilder append(Object value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuilder append(String text) {
        add(text);
        return this;
    }

    public StringBuilder append(StringBuffer text) {
        add(String.valueOf(text));
        return this;
    }

    @Override
    public StringBuilder append(CharSequence text) {
        add(String.valueOf(text));
        return this;
    }

    @Override
    public StringBuilder append(CharSequence text, int start, int end) {
        add(String.valueOf(text).substring(start, end));
        return this;
    }

    @Override
    public StringBuilder append(char letter) {
        add(letter);
        return this;
    }

    public StringBuilder append(char[] letters) {
        add(letters, 0, letters.length);
        return this;
    }

    public StringBuilder append(char[] letters, int start, int count) {
        add(letters, start, count);
        return this;
    }

    public StringBuilder appendCodePoint(int point) {
        return append(Character.toChars(point));
    }

    public StringBuilder delete(int start, int end) {
        cut(start, end);
        return this;
    }

    public StringBuilder deleteCharAt(int index) {
        charAt(index);
        cut(index, index + 1);
        return this;
    }

    public StringBuilder replace(int start, int end, String text) {
        cut(start, end);
        put(start, text);
        return this;
    }

    public StringBuilder reverse() {
        turn();
        return this;
    }

    public StringBuilder insert(int place, boolean value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuilder insert(int place, char value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuilder insert(int place, int value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuilder insert(int place, long value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuilder insert(int place, float value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuilder insert(int place, double value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuilder insert(int place, Object value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuilder insert(int place, String value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuilder insert(int place, CharSequence value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuilder insert(int place, char[] value) {
        put(place, String.valueOf(value));
        return this;
    }

    @Override
    public int compareTo(StringBuilder other) {
        return toString().compareTo(other.toString());
    }
}
