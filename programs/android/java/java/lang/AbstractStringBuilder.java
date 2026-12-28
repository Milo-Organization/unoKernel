package java.lang;

/** What both kinds of text builders have in common. */
abstract class AbstractStringBuilder implements CharSequence {
    char[] units;
    int count;

    AbstractStringBuilder(int room) {
        units = new char[Math.max(room, 16)];
    }

    void makeRoom(int more) {
        if (count + more > units.length) {
            char[] larger = new char[Math.max(count + more, units.length * 2 + 2)];
            System.arraycopy(units, 0, larger, 0, count);
            units = larger;
        }
    }

    void add(String text) {
        String real = text == null ? "null" : text;
        int length = real.length();
        makeRoom(length);
        real.getChars(0, length, units, count);
        count += length;
    }

    void add(char letter) {
        makeRoom(1);
        units[count++] = letter;
    }

    void add(char[] letters, int start, int length) {
        makeRoom(length);
        System.arraycopy(letters, start, units, count, length);
        count += length;
    }

    void put(int place, String text) {
        if (place < 0 || place > count) {
            throw new StringIndexOutOfBoundsException(place);
        }
        String real = text == null ? "null" : text;
        int length = real.length();
        makeRoom(length);
        System.arraycopy(units, place, units, place + length, count - place);
        real.getChars(0, length, units, place);
        count += length;
    }

    void cut(int start, int end) {
        int last = Math.min(end, count);
        if (start < 0 || start > last) {
            throw new StringIndexOutOfBoundsException(start);
        }
        System.arraycopy(units, last, units, start, count - last);
        count -= last - start;
    }

    void turn() {
        for (int i = 0; i < count / 2; i++) {
            char letter = units[i];
            units[i] = units[count - 1 - i];
            units[count - 1 - i] = letter;
        }
        // Letters of two units are in the wrong order now.
        for (int i = 0; i + 1 < count; i++) {
            if (Character.isLowSurrogate(units[i]) && Character.isHighSurrogate(units[i + 1])) {
                char letter = units[i];
                units[i] = units[i + 1];
                units[++i] = letter;
            }
        }
    }

    private void check(int index) {
        if (index < 0 || index >= count) {
            throw new StringIndexOutOfBoundsException("length=" + count + "; index=" + index);
        }
    }

    @Override
    public int length() {
        return count;
    }

    public int capacity() {
        return units.length;
    }

    public void ensureCapacity(int room) {
        makeRoom(room - count);
    }

    public void trimToSize() {
    }

    @Override
    public char charAt(int index) {
        check(index);
        return units[index];
    }

    public void setCharAt(int index, char letter) {
        check(index);
        units[index] = letter;
    }

    public void setLength(int length) {
        makeRoom(length - count);
        for (int i = count; i < length; i++) {
            units[i] = 0;
        }
        count = length;
    }

    public void getChars(int start, int end, char[] to, int place) {
        System.arraycopy(units, start, to, place, end - start);
    }

    public int codePointAt(int index) {
        return Character.codePointAt(this, index);
    }

    public int codePointBefore(int index) {
        return Character.codePointBefore(this, index);
    }

    public int codePointCount(int start, int end) {
        return Character.codePointCount(this, start, end);
    }

    public int indexOf(String text) {
        return toString().indexOf(text);
    }

    public int indexOf(String text, int start) {
        return toString().indexOf(text, start);
    }

    public int lastIndexOf(String text) {
        return toString().lastIndexOf(text);
    }

    public int lastIndexOf(String text, int start) {
        return toString().lastIndexOf(text, start);
    }

    public String substring(int start) {
        return substring(start, count);
    }

    public String substring(int start, int end) {
        if (start < 0 || end > count || start > end) {
            throw new StringIndexOutOfBoundsException("length=" + count + "; start=" + start + "; end=" + end);
        }
        return new String(units, start, end - start);
    }

    @Override
    public CharSequence subSequence(int start, int end) {
        return substring(start, end);
    }

    @Override
    public String toString() {
        return new String(units, 0, count);
    }
}
