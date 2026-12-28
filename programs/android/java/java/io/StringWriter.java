package java.io;

public class StringWriter extends Writer {
    private final StringBuffer text = new StringBuffer();

    public StringWriter() {
    }

    public StringWriter(int room) {
    }

    @Override
    public void write(char[] units, int start, int count) {
        text.append(units, start, count);
    }

    @Override
    public void write(String more) {
        text.append(more);
    }

    @Override
    public void write(int unit) {
        text.append((char) unit);
    }

    public StringBuffer getBuffer() {
        return text;
    }

    @Override
    public void flush() {
    }

    @Override
    public void close() {
    }

    @Override
    public String toString() {
        return text.toString();
    }
}
