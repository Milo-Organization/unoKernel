package android.text;

public interface Editable extends CharSequence, GetChars, Spannable, Appendable {
    Editable replace(int start, int end, CharSequence text, int from, int to);

    Editable replace(int start, int end, CharSequence text);

    Editable insert(int place, CharSequence text, int from, int to);

    Editable insert(int place, CharSequence text);

    Editable delete(int start, int end);

    @Override
    Editable append(CharSequence text);

    @Override
    Editable append(CharSequence text, int start, int end);

    @Override
    Editable append(char letter);

    void clear();

    void clearSpans();

    void setFilters(InputFilter[] filters);

    InputFilter[] getFilters();

    class Factory {
        private static final Factory ONE = new Factory();

        public static Factory getInstance() {
            return ONE;
        }

        public Editable newEditable(CharSequence text) {
            return new SpannableStringBuilder(text);
        }
    }
}
