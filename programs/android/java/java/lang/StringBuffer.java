package java.lang;

public final class StringBuffer extends AbstractStringBuilder
        implements Appendable, java.io.Serializable, Comparable<StringBuffer> {
    public StringBuffer() {
        super(16);
    }

    public StringBuffer(int room) {
        super(room);
    }

    public StringBuffer(String text) {
        super(text.length() + 16);
        add(text);
    }

    public StringBuffer(CharSequence text) {
        this(text.toString());
    }

    public StringBuffer append(boolean value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuffer append(int value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuffer append(long value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuffer append(float value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuffer append(double value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuffer append(Object value) {
        add(String.valueOf(value));
        return this;
    }

    public StringBuffer append(String text) {
        add(text);
        return this;
    }

    public StringBuffer append(StringBuffer text) {
        add(String.valueOf(text));
        return this;
    }

    @Override
    public StringBuffer append(CharSequence text) {
        add(String.valueOf(text));
        return this;
    }

    @Override
    public StringBuffer append(CharSequence text, int start, int end) {
        add(String.valueOf(text).substring(start, end));
        return this;
    }

    @Override
    public StringBuffer append(char letter) {
        add(letter);
        return this;
    }

    public StringBuffer append(char[] letters) {
        add(letters, 0, letters.length);
        return this;
    }

    public StringBuffer append(char[] letters, int start, int count) {
        add(letters, start, count);
        return this;
    }

    public StringBuffer appendCodePoint(int point) {
        return append(Character.toChars(point));
    }

    public StringBuffer delete(int start, int end) {
        cut(start, end);
        return this;
    }

    public StringBuffer deleteCharAt(int index) {
        charAt(index);
        cut(index, index + 1);
        return this;
    }

    public StringBuffer replace(int start, int end, String text) {
        cut(start, end);
        put(start, text);
        return this;
    }

    public StringBuffer reverse() {
        turn();
        return this;
    }

    public StringBuffer insert(int place, boolean value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuffer insert(int place, char value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuffer insert(int place, int value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuffer insert(int place, long value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuffer insert(int place, float value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuffer insert(int place, double value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuffer insert(int place, Object value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuffer insert(int place, String value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuffer insert(int place, CharSequence value) {
        put(place, String.valueOf(value));
        return this;
    }

    public StringBuffer insert(int place, char[] value) {
        put(place, String.valueOf(value));
        return this;
    }

    @Override
    public int compareTo(StringBuffer other) {
        return toString().compareTo(other.toString());
    }
}
