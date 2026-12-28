package android.text;

public class AndroidCharacter {
    public static final int EAST_ASIAN_WIDTH_NEUTRAL = 0;

    public static char getMirror(char letter) {
        int at = "()[]{}<>".indexOf(letter);
        return at < 0 ? letter : "()[]{}<>".charAt(at ^ 1);
    }
}
