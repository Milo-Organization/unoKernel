package java.io;

public class StringReader extends Reader {
    private final String text;
    private int place;
    private int mark;

    public StringReader(String text) {
        this.text = text;
    }

    @Override
    public int read() {
        return place < text.length() ? text.charAt(place++) : -1;
    }

    @Override
    public int read(char[] to, int start, int count) {
        if (count == 0) {
            return 0;
        }
        int real = Math.min(count, text.length() - place);
        if (real <= 0) {
            return -1;
        }
        text.getChars(place, place + real, to, start);
        place += real;
        return real;
    }

    @Override
    public boolean ready() {
        return true;
    }

    @Override
    public boolean markSupported() {
        return true;
    }

    @Override
    public void mark(int limit) {
        mark = place;
    }

    @Override
    public void reset() {
        place = mark;
    }

    @Override
    public void close() {
    }
}
