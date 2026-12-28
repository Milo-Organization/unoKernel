package android.text;

import uno.Spans;

abstract class SpannableStringInternal implements GetChars, Spanned {
    final String text;
    final Spans spans = new Spans();

    SpannableStringInternal(CharSequence text, int start, int end) {
        this.text = start == 0 && end == text.length() ? text.toString() : text.toString().substring(start, end);
        spans.take(text, start, end, 0);
    }

    @Override
    public final int length() {
        return text.length();
    }

    @Override
    public final char charAt(int index) {
        return text.charAt(index);
    }

    @Override
    public final String toString() {
        return text;
    }

    @Override
    public final void getChars(int start, int end, char[] result, int at) {
        text.getChars(start, end, result, at);
    }

    @Override
    public <T> T[] getSpans(int start, int end, Class<T> kind) {
        return spans.get(start, end, kind);
    }

    @Override
    public int getSpanStart(Object span) {
        int at = spans.find(span);
        return at < 0 ? -1 : spans.start(at);
    }

    @Override
    public int getSpanEnd(Object span) {
        int at = spans.find(span);
        return at < 0 ? -1 : spans.end(at);
    }

    @Override
    public int getSpanFlags(Object span) {
        int at = spans.find(span);
        return at < 0 ? 0 : spans.flags(at);
    }

    @Override
    public int nextSpanTransition(int start, int limit, Class kind) {
        return spans.next(start, limit, kind);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Spanned && other.toString().equals(text);
    }

    @Override
    public int hashCode() {
        return text.hashCode();
    }
}
