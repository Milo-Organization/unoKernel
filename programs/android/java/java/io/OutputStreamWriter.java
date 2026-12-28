package java.io;

import java.nio.charset.Charset;

public class OutputStreamWriter extends Writer {
    private final OutputStream out;
    private final Charset charset;
    private final StringBuilder waiting = new StringBuilder();

    public OutputStreamWriter(OutputStream out) {
        this(out, Charset.defaultCharset());
    }

    public OutputStreamWriter(OutputStream out, Charset charset) {
        this.out = out;
        this.charset = charset;
    }

    public OutputStreamWriter(OutputStream out, String charset) throws UnsupportedEncodingException {
        this(out, Charset.named(charset));
    }

    private void send() throws IOException {
        out.write(waiting.toString().getBytes(charset));
        waiting.setLength(0);
    }

    @Override
    public synchronized void write(char[] units, int start, int count) throws IOException {
        waiting.append(units, start, count);
        if (waiting.length() > 4096 && !Character.isHighSurrogate(waiting.charAt(waiting.length() - 1))) {
            send();
        }
    }

    @Override
    public synchronized void flush() throws IOException {
        send();
        out.flush();
    }

    @Override
    public synchronized void close() throws IOException {
        flush();
        out.close();
    }
}
