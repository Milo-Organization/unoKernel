package java.net;

public class URLDecoder {
    private URLDecoder() {
    }

    public static String decode(String text, String charset) throws java.io.UnsupportedEncodingException {
        java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
        for (int i = 0; i < text.length(); i++) {
            char letter = text.charAt(i);
            if (letter == '%') {
                bytes.write(Integer.parseInt(text.substring(i + 1, i + 3), 16));
                i += 2;
            } else {
                byte[] plain = String.valueOf(letter == '+' ? ' ' : letter).getBytes(charset);
                bytes.write(plain, 0, plain.length);
            }
        }
        return bytes.toString(charset);
    }
}

