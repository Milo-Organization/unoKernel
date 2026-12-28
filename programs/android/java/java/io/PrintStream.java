package java.io;

public class PrintStream extends FilterOutputStream {
    private boolean hasError;

    public PrintStream(OutputStream out) {
        super(out);
    }

    public PrintStream(OutputStream out, boolean flushes) {
        super(out);
    }

    public PrintStream(OutputStream out, boolean flushes, String charset) {
        super(out);
    }

    public PrintStream(File file) throws FileNotFoundException {
        super(new FileOutputStream(file));
    }

    @Override
    public void write(int value) {
        try {
            out.write(value);
        } catch (IOException error) {
            hasError = true;
        }
    }

    @Override
    public void write(byte[] bytes, int start, int count) {
        try {
            out.write(bytes, start, count);
        } catch (IOException error) {
            hasError = true;
        }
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

    private void send(String text) {
        byte[] bytes = text.getBytes();
        write(bytes, 0, bytes.length);
    }

    public void print(String value) {
        send(String.valueOf(value));
    }

    public void println(String value) {
        send(value + "\n");
    }

    public void print(Object value) {
        send(String.valueOf(value));
    }

    public void println(Object value) {
        send(value + "\n");
    }

    public void print(char[] value) {
        send(String.valueOf(value));
    }

    public void println(char[] value) {
        send(String.valueOf(value) + "\n");
    }

    public void print(char value) {
        send(String.valueOf(value));
    }

    public void println(char value) {
        send(value + "\n");
    }

    public void print(boolean value) {
        send(String.valueOf(value));
    }

    public void println(boolean value) {
        send(value + "\n");
    }

    public void print(int value) {
        send(String.valueOf(value));
    }

    public void println(int value) {
        send(value + "\n");
    }

    public void print(long value) {
        send(String.valueOf(value));
    }

    public void println(long value) {
        send(value + "\n");
    }

    public void print(float value) {
        send(String.valueOf(value));
    }

    public void println(float value) {
        send(value + "\n");
    }

    public void print(double value) {
        send(String.valueOf(value));
    }

    public void println(double value) {
        send(value + "\n");
    }

    public void println() {
        send("\n");
    }

    public PrintStream printf(String pattern, Object... values) {
        return format(pattern, values);
    }

    public PrintStream printf(java.util.Locale locale, String pattern, Object... values) {
        return format(pattern, values);
    }

    public PrintStream format(String pattern, Object... values) {
        print(String.format(pattern, values));
        return this;
    }
}
