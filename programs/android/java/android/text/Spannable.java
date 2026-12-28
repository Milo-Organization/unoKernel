package android.text;

public interface Spannable extends Spanned {
    void setSpan(Object span, int start, int end, int flags);

    void removeSpan(Object span);

    class Factory {
        private static final Factory ONE = new Factory();

        public static Factory getInstance() {
            return ONE;
        }

        public Spannable newSpannable(CharSequence text) {
            return new SpannableString(text);
        }
    }
}
