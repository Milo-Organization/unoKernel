package java.io;

public class PrintWriter extends Writer {
    protected Writer out;
    private boolean hasError;

    public PrintWriter(Writer out) {
        this.out = out;
    }

    public PrintWriter(Writer out, boolean flushes) {
        this(out);
    }

    public PrintWriter(OutputStream out) {
        this(new OutputStreamWriter(out));
    }

    public PrintWriter(OutputStream out, boolean flushes) {
        this(out);
    }

    public PrintWriter(File file) throws FileNotFoundException {
        this(new FileOutputStream(file));
    }

    public PrintWriter(String path) throws FileNotFoundException {
        this(new FileOutputStream(path));
    }

    @Override
    public void write(char[] units, int start, int count) {
        try {
            out.write(units, start, count);
        } catch (IOException error) {
            hasError = true;
        }
    }

    @Override
    public void write(String text) {
        write(text.toCharArray(), 0, text.length());
    }

    @Override
    public void flush() {
        try {
            out.flush();
        } catch (IOException error) {
            hasError = true;
        }
    }

    @Override
    public void close() {
        try {
            out.close();
        } catch (IOException error) {
            hasError = true;
        }
    }

    public boolean checkError() {
        flush();
        return hasError;
    }

    public void print(String value) {
        write(String.valueOf(value));
    }

    public void println(String value) {
        write(value + "\n");
    }

    public void print(Object value) {
        write(String.valueOf(value));
    }

    public void println(Object value) {
        write(value + "\n");
    }

    public void print(char[] value) {
        write(String.valueOf(value));
    }

    public void println(char[] value) {
        write(String.valueOf(value) + "\n");
    }

    public void print(char value) {
        write(String.valueOf(value));
    }

    public void println(char value) {
        write(value + "\n");
    }

    public void print(boolean value) {
        write(String.valueOf(value));
    }

    public void println(boolean value) {
        write(value + "\n");
    }

    public void print(int value) {
        write(String.valueOf(value));
    }

    public void println(int value) {
        write(value + "\n");
    }

    public void print(long value) {
        write(String.valueOf(value));
    }

    public void println(long value) {
        write(value + "\n");
    }

    public void print(float value) {
        write(String.valueOf(value));
    }

    public void println(float value) {
        write(value + "\n");
    }

    public void print(double value) {
        write(String.valueOf(value));
    }

    public void println(double value) {
        write(value + "\n");
    }

    public void println() {
        write("\n");
    }

    public PrintWriter printf(String pattern, Object... values) {
        return format(pattern, values);
    }

    public PrintWriter printf(java.util.Locale locale, String pattern, Object... values) {
        return format(pattern, values);
    }

    public PrintWriter format(String pattern, Object... values) {
        print(String.format(pattern, values));
        return this;
    }
}
