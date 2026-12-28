package java.net;

public class URLEncoder {
    private URLEncoder() {
    }

    public static String encode(String text, String charset) throws java.io.UnsupportedEncodingException {
        StringBuilder result = new StringBuilder();
        for (byte value : text.getBytes(charset)) {
            char letter = (char) (value & 0xff);
            if (letter < 128 && (Character.isLetterOrDigit(letter) || ".-*_".indexOf(letter) >= 0)) {
                result.append(letter);
            } else if (letter == ' ') {
                result.append('+');
            } else {
                result.append(String.format("%%%02X", (int) letter));
            }
        }
        return result.toString();
    }
}
