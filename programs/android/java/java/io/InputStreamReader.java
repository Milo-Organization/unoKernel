package java.io;

import java.nio.charset.Charset;

public class InputStreamReader extends Reader {
    private final InputStream in;
    private final Charset charset;
    private char[] units = new char[0];
    private int place;
    private byte[] bytes = new byte[8192];
    private int left;

    public InputStreamReader(InputStream in) {
        this(in, Charset.defaultCharset());
    }

    public InputStreamReader(InputStream in, Charset charset) {
        this.in = in;
        this.charset = charset;
    }

    public InputStreamReader(InputStream in, String charset) throws UnsupportedEncodingException {
        this(in, Charset.named(charset));
    }

    /** Reads more bytes. A letter that is not complete yet waits for the next ones. */
    private boolean fill() throws IOException {
        while (place >= units.length) {
            int count = in.read(bytes, left, bytes.length - left);
            if (count < 0 && left == 0) {
                return false;
            }
            int all = left + Math.max(count, 0);
            int whole = count < 0 ? all : charset.whole(bytes, all);
            units = new String(bytes, 0, whole, charset).toCharArray();
            place = 0;
            left = all - whole;
            System.arraycopy(bytes, whole, bytes, 0, left);
        }
        return true;
    }

    @Override
    public int read() throws IOException {
        return fill() ? units[place++] : -1;
    }

    @Override
    public int read(char[] to, int start, int count) throws IOException {
        if (count == 0) {
            return 0;
        }
        if (!fill()) {
            return -1;
        }
        int real = Math.min(count, units.length - place);
        System.arraycopy(units, place, to, start, real);
        place += real;
        return real;
    }

    @Override
    public boolean ready() throws IOException {
        return place < units.length || in.available() > 0;
    }

    public String getEncoding() {
        return charset.name();
    }

    @Override
    public void close() throws IOException {
        in.close();
    }
}
