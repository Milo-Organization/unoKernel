package java.util.regex;

public class PatternSyntaxException extends IllegalArgumentException {
    public PatternSyntaxException(String message, String pattern, int place) {
        super(message + " near index " + place + "\n" + pattern);
    }
}
