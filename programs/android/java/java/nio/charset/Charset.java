package java.nio.charset;

import java.io.UnsupportedEncodingException;

/** How letters become bytes. */
public final class Charset implements Comparable<Charset> {
    static final Charset UTF_8 = new Charset("UTF-8", 0);
    static final Charset ISO_8859_1 = new Charset("ISO-8859-1", 1);
    static final Charset US_ASCII = new Charset("US-ASCII", 2);
    static final Charset UTF_16BE = new Charset("UTF-16BE", 3);
    static final Charset UTF_16LE = new Charset("UTF-16LE", 4);
    static final Charset UTF_16 = new Charset("UTF-16", 5);
    private static final Charset[] ALL = {UTF_8, ISO_8859_1, US_ASCII, UTF_16BE, UTF_16LE, UTF_16};

    private final String name;
    private final int kind;

    private Charset(String name, int kind) {
        this.name = name;
        this.kind = kind;
    }

    /** The number that the runtime knows it by. */
    public int kind() {
        return kind;
    }

    private static Charset find(String name) {
        for (Charset charset : ALL) {
            if (charset.name.equalsIgnoreCase(name) || charset.name.replace("-", "").equalsIgnoreCase(name)) {
                return charset;
            }
        }
        return "latin1".equalsIgnoreCase(name) ? ISO_8859_1 : "ascii".equalsIgnoreCase(name) ? US_ASCII : null;
    }

    public static Charset named(String name) throws UnsupportedEncodingException {
        Charset charset = find(name);
        if (charset == null) {
            throw new UnsupportedEncodingException(name);
        }
        return charset;
    }

    public static Charset forName(String name) {
        Charset charset = find(name);
        if (charset == null) {
            throw new IllegalArgumentException(name);
        }
        return charset;
    }

    public static boolean isSupported(String name) {
        return find(name) != null;
    }

    public static Charset defaultCharset() {
        return UTF_8;
    }

    /** How many of the bytes are complete letters. */
    public int whole(byte[] bytes, int count) {
        if (kind >= 3) {
            return count & ~1;
        }
        for (int back = 1; kind == 0 && back <= 3 && back <= count; back++) {
            int value = bytes[count - back] & 0xff;
            if (value >= 0xc0) {
                int needed = value >= 0xf0 ? 4 : value >= 0xe0 ? 3 : 2;
                return needed > back ? count - back : count;
            }
            if (value < 0x80) {
                break;
            }
        }
        return count;
    }

    public String name() {
        return name;
    }

    public String displayName() {
        return name;
    }

    @Override
    public int compareTo(Charset other) {
        return name.compareTo(other.name);
    }

    @Override
    public String toString() {
        return name;
    }
}
