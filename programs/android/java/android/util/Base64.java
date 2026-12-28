package android.util;

import java.io.ByteArrayOutputStream;

public class Base64 {
    public static final int DEFAULT = 0;
    public static final int NO_PADDING = 1;
    public static final int NO_WRAP = 2;
    public static final int CRLF = 4;
    public static final int URL_SAFE = 8;
    public static final int NO_CLOSE = 16;
    private static final String LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    public static String encodeToString(byte[] data, int flags) {
        return encodeToString(data, 0, data.length, flags);
    }

    public static String encodeToString(byte[] data, int start, int count, int flags) {
        String letters = (flags & URL_SAFE) != 0 ? LETTERS.replace('+', '-').replace('/', '_') : LETTERS;
        StringBuilder text = new StringBuilder(count * 4 / 3 + 8);
        int line = 0;
        for (int i = 0; i < count; i += 3) {
            int left = Math.min(3, count - i);
            int bits = 0;
            for (int k = 0; k < 3; k++) {
                bits = bits << 8 | (k < left ? data[start + i + k] & 0xFF : 0);
            }
            for (int k = 0; k < 4; k++) {
                if (k <= left) {
                    text.append(letters.charAt(bits >> 18 - 6 * k & 63));
                } else if ((flags & NO_PADDING) == 0) {
                    text.append('=');
                }
            }
            line += 4;
            if ((flags & NO_WRAP) == 0 && (line == 76 || i + 3 >= count)) {
                text.append((flags & CRLF) != 0 ? "\r\n" : "\n");
                line = 0;
            }
        }
        return text.toString();
    }

    public static byte[] encode(byte[] data, int flags) {
        return encodeToString(data, flags).getBytes();
    }

    public static byte[] encode(byte[] data, int start, int count, int flags) {
        return encodeToString(data, start, count, flags).getBytes();
    }

    public static byte[] decode(byte[] data, int flags) {
        return decode(new String(data), flags);
    }

    public static byte[] decode(String text, int flags) {
        ByteArrayOutputStream result = new ByteArrayOutputStream();
        int bits = 0;
        int count = 0;
        for (int i = 0; i < text.length(); i++) {
            char letter = text.charAt(i);
            if (letter == '=' || letter <= ' ') {
                continue;
            }
            int value = LETTERS.indexOf(letter == '-' ? '+' : letter == '_' ? '/' : letter);
            if (value < 0) {
                throw new IllegalArgumentException("bad base-64");
            }
            bits = bits << 6 | value;
            count += 6;
            if (count >= 8) {
                count -= 8;
                result.write(bits >> count);
            }
        }
        return result.toByteArray();
    }
}
