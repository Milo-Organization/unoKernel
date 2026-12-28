package java.io;

public abstract class Writer implements Appendable, Closeable, Flushable {
    protected Object lock = this;

    public abstract void write(char[] units, int start, int count) throws IOException;

    public void write(int unit) throws IOException {
        write(new char[] {(char) unit}, 0, 1);
    }

    public void write(char[] units) throws IOException {
        write(units, 0, units.length);
    }

    public void write(String text) throws IOException {
        write(text.toCharArray(), 0, text.length());
    }

    public void write(String text, int start, int count) throws IOException {
        write(text.substring(start, start + count));
    }

    @Override
    public Writer append(CharSequence text) throws IOException {
        write(String.valueOf(text));
        return this;
    }

    @Override
    public Writer append(CharSequence text, int start, int end) throws IOException {
        write(text.subSequence(start, end).toString());
        return this;
    }

    @Override
    public Writer append(char unit) throws IOException {
        write(unit);
        return this;
    }
}
