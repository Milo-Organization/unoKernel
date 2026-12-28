package uno;

import android.text.Spanned;
import java.lang.reflect.Array;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** The marks on parts of a text, such as colors. */
public final class Spans {
    private Object[] marks = new Object[4];
    /** The start, the end and the flags of each. */
    private int[] places = new int[12];
    private int count;

    public Spans copy() {
        Spans copy = new Spans();
        copy.marks = marks.clone();
        copy.places = places.clone();
        copy.count = count;
        return copy;
    }

    public int count() {
        return count;
    }

    public Object mark(int at) {
        return marks[at];
    }

    public int start(int at) {
        return places[3 * at];
    }

    public int end(int at) {
        return places[3 * at + 1];
    }

    public int flags(int at) {
        return places[3 * at + 2];
    }

    public void move(int at, int start, int end) {
        places[3 * at] = start;
        places[3 * at + 1] = end;
    }

    public int find(Object mark) {
        for (int i = 0; i < count; i++) {
            if (marks[i] == mark) {
                return i;
            }
        }
        return -1;
    }

    public void set(Object mark, int start, int end, int flags) {
        int at = find(mark);
        if (at < 0) {
            if (count == marks.length) {
                marks = Arrays.copyOf(marks, count * 2);
                places = Arrays.copyOf(places, count * 6);
            }
            at = count++;
            marks[at] = mark;
        }
        move(at, start, end);
        places[3 * at + 2] = flags;
    }

    public void removeAt(int at) {
        count--;
        System.arraycopy(marks, at + 1, marks, at, count - at);
        System.arraycopy(places, 3 * at + 3, places, 3 * at, 3 * (count - at));
        marks[count] = null;
    }

    public void clear() {
        Arrays.fill(marks, null);
        count = 0;
    }

    /** The marks of one kind that touch a part. */
    public <T> T[] get(int start, int end, Class<T> kind) {
        List<Integer> found = new ArrayList<>();
        for (int i = 0; i < count; i++) {
            int from = start(i);
            int to = end(i);
            if (from > end || to < start || kind != null && !kind.isInstance(marks[i])) {
                continue;
            }
            if (from != to && start != end && (from == end || to == start)) {
                continue;
            }
            int priority = flags(i) & Spanned.SPAN_PRIORITY;
            int place = found.size();
            while (place > 0 && (flags(found.get(place - 1)) & Spanned.SPAN_PRIORITY) < priority) {
                place--;
            }
            found.add(place, i);
        }
        T[] result = (T[]) Array.newInstance(kind == null ? Object.class : kind, found.size());
        for (int i = 0; i < result.length; i++) {
            result[i] = (T) marks[found.get(i)];
        }
        return result;
    }

    /** The next place where a mark of a kind starts or ends. */
    public int next(int start, int limit, Class<?> kind) {
        for (int i = 0; i < count; i++) {
            if (kind != null && !kind.isInstance(marks[i])) {
                continue;
            }
            int from = start(i);
            int to = end(i);
            if (from > start && from < limit) {
                limit = from;
            }
            if (to > start && to < limit) {
                limit = to;
            }
        }
        return limit;
    }

    /** Takes over the marks of a part of another text. */
    public void take(CharSequence text, int from, int to, int at) {
        if (!(text instanceof Spanned)) {
            return;
        }
        Spanned other = (Spanned) text;
        for (Object mark : other.getSpans(from, to, Object.class)) {
            if (mark instanceof android.text.NoCopySpan || mark == android.text.Selection.SELECTION_START
                    || mark == android.text.Selection.SELECTION_END || find(mark) >= 0) {
                continue;
            }
            int start = Math.max(from, other.getSpanStart(mark));
            int end = Math.min(to, other.getSpanEnd(mark));
            set(mark, start - from + at, end - from + at, other.getSpanFlags(mark));
        }
    }
}
