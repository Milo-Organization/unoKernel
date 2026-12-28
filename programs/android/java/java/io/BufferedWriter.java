package java.io;

public class BufferedWriter extends Writer {
    private final Writer out;

    public BufferedWriter(Writer out) {
        this.out = out;
    }

    public BufferedWriter(Writer out, int room) {
        this(out);
    }

    public void newLine() throws IOException {
        write("\n");
    }

    @Override
    public void write(char[] units, int start, int count) throws IOException {
        out.write(units, start, count);
    }

    @Override
    public void flush() throws IOException {
        out.flush();
    }

    @Override
    public void close() throws IOException {
        out.close();
    }
}
