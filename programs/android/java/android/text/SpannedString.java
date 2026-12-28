package android.text;

public final class SpannedString extends SpannableStringInternal {
    public SpannedString(CharSequence text) {
        super(text, 0, text.length());
    }

    private SpannedString(CharSequence text, int start, int end) {
        super(text, start, end);
    }

    public static SpannedString valueOf(CharSequence text) {
        return text instanceof SpannedString ? (SpannedString) text : new SpannedString(text);
    }

    @Override
    public CharSequence subSequence(int start, int end) {
        return new SpannedString(this, start, end);
    }
}
