package android.text;

public class Selection {
    private static final class Start implements NoCopySpan {
    }

    private static final class End implements NoCopySpan {
    }

    public static final Object SELECTION_START = new Start();
    public static final Object SELECTION_END = new End();

    private Selection() {
    }

    public static int getSelectionStart(CharSequence text) {
        return text instanceof Spanned ? ((Spanned) text).getSpanStart(SELECTION_START) : -1;
    }

    public static int getSelectionEnd(CharSequence text) {
        return text instanceof Spanned ? ((Spanned) text).getSpanStart(SELECTION_END) : -1;
    }

    public static void setSelection(Spannable text, int start, int end) {
        if (getSelectionStart(text) != start || getSelectionEnd(text) != end) {
            text.setSpan(SELECTION_START, start, start, Spanned.SPAN_POINT_POINT | Spanned.SPAN_INTERMEDIATE);
            text.setSpan(SELECTION_END, end, end, Spanned.SPAN_POINT_POINT);
        }
    }

    public static final void setSelection(Spannable text, int place) {
        setSelection(text, place, place);
    }

    public static final void selectAll(Spannable text) {
        setSelection(text, 0, text.length());
    }

    public static final void extendSelection(Spannable text, int place) {
        setSelection(text, getSelectionStart(text), place);
    }

    public static final void removeSelection(Spannable text) {
        text.removeSpan(SELECTION_START);
        text.removeSpan(SELECTION_END);
    }
}
