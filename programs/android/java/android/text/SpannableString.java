package android.text;

public class SpannableString extends SpannableStringInternal implements Spannable {
    public SpannableString(CharSequence text) {
        super(text, 0, text.length());
    }

    private SpannableString(CharSequence text, int start, int end) {
        super(text, start, end);
    }

    public static SpannableString valueOf(CharSequence text) {
        return text instanceof SpannableString ? (SpannableString) text : new SpannableString(text);
    }

    @Override
    public void setSpan(Object span, int start, int end, int flags) {
        if (start < 0 || end < start || end > length()) {
            throw new IndexOutOfBoundsException("setSpan (" + start + " ... " + end + ") ends beyond length "
                    + length());
        }
        int at = spans.find(span);
        int oldStart = at < 0 ? -1 : spans.start(at);
        int oldEnd = at < 0 ? -1 : spans.end(at);
        spans.set(span, start, end, flags);
        for (SpanWatcher watcher : spans.get(0, length(), SpanWatcher.class)) {
            if (at < 0) {
                watcher.onSpanAdded(this, span, start, end);
            } else {
                watcher.onSpanChanged(this, span, oldStart, oldEnd, start, end);
            }
        }
    }

    @Override
    public void removeSpan(Object span) {
        int at = spans.find(span);
        if (at >= 0) {
            int start = spans.start(at);
            int end = spans.end(at);
            spans.removeAt(at);
            for (SpanWatcher watcher : spans.get(0, length(), SpanWatcher.class)) {
                watcher.onSpanRemoved(this, span, start, end);
            }
        }
    }

    @Override
    public final CharSequence subSequence(int start, int end) {
        return new SpannableString(this, start, end);
    }
}
