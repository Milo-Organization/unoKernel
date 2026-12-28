package android.text;

public interface SpanWatcher extends NoCopySpan {
    void onSpanAdded(Spannable text, Object span, int start, int end);

    void onSpanRemoved(Spannable text, Object span, int start, int end);

    void onSpanChanged(Spannable text, Object span, int oldStart, int oldEnd, int start, int end);
}
