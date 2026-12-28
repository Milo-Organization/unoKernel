package android.text;

import uno.Spans;

public class SpannableStringBuilder implements CharSequence, GetChars, Spannable, Editable, Appendable {
    private final StringBuilder text;
    private final Spans spans = new Spans();
    private InputFilter[] filters = new InputFilter[0];
    /** The same as a string, until something changes. */
    private String whole;

    public SpannableStringBuilder() {
        this("");
    }

    public SpannableStringBuilder(CharSequence text) {
        this(text, 0, text.length());
    }

    public SpannableStringBuilder(CharSequence text, int start, int end) {
        this.text = new StringBuilder().append(text, start, end);
        spans.take(text, start, end, 0);
    }

    public static SpannableStringBuilder valueOf(CharSequence text) {
        return text instanceof SpannableStringBuilder ? (SpannableStringBuilder) text : new SpannableStringBuilder(
                text);
    }

    @Override
    public int length() {
        return text.length();
    }

    @Override
    public char charAt(int index) {
        return text.charAt(index);
    }

    @Override
    public String toString() {
        if (whole == null) {
            whole = text.toString();
        }
        return whole;
    }

    @Override
    public CharSequence subSequence(int start, int end) {
        return new SpannableStringBuilder(this, start, end);
    }

    @Override
    public void getChars(int start, int end, char[] result, int at) {
        text.getChars(start, end, result, at);
    }

    @Override
    public SpannableStringBuilder replace(int start, int end, CharSequence other, int from, int to) {
        if (start < 0 || end < start || end > length()) {
            throw new IndexOutOfBoundsException("replace (" + start + " ... " + end + ") ends beyond length "
                    + length());
        }
        for (InputFilter filter : filters) {
            CharSequence result = filter.filter(other, from, to, this, start, end);
            if (result != null) {
                other = result;
                from = 0;
                to = result.length();
            }
        }
        int before = end - start;
        int after = to - from;
        if (before == 0 && after == 0) {
            return this;
        }
        TextWatcher[] watchers = spans.get(start, end, TextWatcher.class);
        for (TextWatcher watcher : watchers) {
            watcher.beforeTextChanged(this, start, before, after);
        }
        CharSequence added = other.subSequence(from, to);
        text.replace(start, end, added.toString());
        whole = null;
        moveSpans(start, end, after);
        spans.take(added, 0, after, start);
        for (TextWatcher watcher : watchers) {
            watcher.onTextChanged(this, start, before, after);
        }
        for (TextWatcher watcher : watchers) {
            watcher.afterTextChanged(this);
        }
        return this;
    }

    /** Moves the marks when a part of the text has another length now. */
    private void moveSpans(int start, int end, int after) {
        int change = after - (end - start);
        for (int i = spans.count() - 1; i >= 0; i--) {
            int from = spans.start(i);
            int to = spans.end(i);
            int flags = spans.flags(i);
            if (start < end && from >= start && to <= end && from < to && (flags & 0x33) == SPAN_EXCLUSIVE_EXCLUSIVE
                    && !(from == start && to == end && after > 0)) {
                Object mark = spans.mark(i);
                spans.removeAt(i);
                for (SpanWatcher watcher : spans.get(0, length(), SpanWatcher.class)) {
                    watcher.onSpanRemoved(this, mark, from, to);
                }
                continue;
            }
            // Text that comes in at an edge belongs to the mark or not.
            boolean startsAfter = (flags >> 4 & 3) != 1;
            boolean endsAfter = (flags & 3) != 1;
            spans.move(i, moved(from, start, end, after, change, startsAfter), moved(to, start, end, after, change,
                    endsAfter));
        }
    }

    private static int moved(int place, int start, int end, int after, int change, boolean goesBehind) {
        if (place < start || place == start && !(goesBehind && start == end)) {
            return place;
        }
        return place >= end ? place + change : goesBehind ? start + after : start;
    }

    @Override
    public SpannableStringBuilder replace(int start, int end, CharSequence text) {
        return replace(start, end, text, 0, text.length());
    }

    @Override
    public SpannableStringBuilder insert(int place, CharSequence text, int from, int to) {
        return replace(place, place, text, from, to);
    }

    @Override
    public SpannableStringBuilder insert(int place, CharSequence text) {
        return replace(place, place, text, 0, text.length());
    }

    @Override
    public SpannableStringBuilder delete(int start, int end) {
        return replace(start, end, "", 0, 0);
    }

    @Override
    public SpannableStringBuilder append(CharSequence text) {
        return replace(length(), length(), text, 0, text.length());
    }

    public SpannableStringBuilder append(CharSequence text, Object span, int flags) {
        int start = length();
        append(text);
        setSpan(span, start, length(), flags);
        return this;
    }

    @Override
    public SpannableStringBuilder append(CharSequence text, int start, int end) {
        return replace(length(), length(), text, start, end);
    }

    @Override
    public SpannableStringBuilder append(char letter) {
        return append(String.valueOf(letter));
    }

    @Override
    public void clear() {
        replace(0, length(), "", 0, 0);
    }

    @Override
    public void clearSpans() {
        spans.clear();
    }

    @Override
    public void setFilters(InputFilter[] filters) {
        this.filters = filters;
    }

    @Override
    public InputFilter[] getFilters() {
        return filters;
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
        return other instanceof Spanned && other.toString().equals(toString());
    }

    @Override
    public int hashCode() {
        return toString().hashCode();
    }
}
