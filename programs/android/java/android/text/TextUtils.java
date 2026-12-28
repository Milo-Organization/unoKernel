package android.text;

import java.util.Iterator;
import java.util.regex.Pattern;

public class TextUtils {
    public static final int CAP_MODE_CHARACTERS = 0x1000;
    public static final int CAP_MODE_WORDS = 0x2000;
    public static final int CAP_MODE_SENTENCES = 0x4000;

    public enum TruncateAt {
        START, MIDDLE, END, MARQUEE
    }

    public interface EllipsizeCallback {
        void ellipsized(int start, int end);
    }

    public interface StringSplitter extends Iterable<String> {
        void setString(String text);
    }

    public static class SimpleStringSplitter implements StringSplitter, Iterator<String> {
        private final char mark;
        private String text;
        private int place;

        public SimpleStringSplitter(char mark) {
            this.mark = mark;
        }

        @Override
        public void setString(String text) {
            this.text = text;
            place = 0;
        }

        @Override
        public Iterator<String> iterator() {
            return this;
        }

        @Override
        public boolean hasNext() {
            return place < text.length();
        }

        @Override
        public String next() {
            int end = text.indexOf(mark, place);
            end = end < 0 ? text.length() : end;
            String part = text.substring(place, end);
            place = end + 1;
            return part;
        }

        @Override
        public void remove() {
            throw new UnsupportedOperationException();
        }
    }

    private TextUtils() {
    }

    public static boolean isEmpty(CharSequence text) {
        return text == null || text.length() == 0;
    }

    public static boolean equals(CharSequence one, CharSequence two) {
        return one == two || one != null && two != null && one.toString().equals(two.toString());
    }

    public static String nullIfEmpty(String text) {
        return isEmpty(text) ? null : text;
    }

    public static String emptyIfNull(String text) {
        return text == null ? "" : text;
    }

    public static int getTrimmedLength(CharSequence text) {
        return text.toString().trim().length();
    }

    public static boolean isDigitsOnly(CharSequence text) {
        for (int i = 0; i < text.length(); i++) {
            if (!Character.isDigit(text.charAt(i))) {
                return false;
            }
        }
        return true;
    }

    public static boolean isGraphic(CharSequence text) {
        for (int i = 0; i < text.length(); i++) {
            if (!Character.isWhitespace(text.charAt(i)) && !Character.isISOControl(text.charAt(i))) {
                return true;
            }
        }
        return false;
    }

    public static String join(CharSequence between, Object[] parts) {
        return join(between, java.util.Arrays.asList(parts));
    }

    public static String join(CharSequence between, Iterable parts) {
        StringBuilder text = new StringBuilder();
        boolean isFirst = true;
        for (Object part : parts) {
            if (!isFirst) {
                text.append(between);
            }
            isFirst = false;
            text.append(part);
        }
        return text.toString();
    }

    public static String[] split(String text, String expression) {
        return text.isEmpty() ? new String[0] : text.split(expression, -1);
    }

    public static String[] split(String text, Pattern pattern) {
        return text.isEmpty() ? new String[0] : pattern.split(text, -1);
    }

    public static int indexOf(CharSequence text, char letter) {
        return text.toString().indexOf(letter);
    }

    public static int indexOf(CharSequence text, char letter, int start) {
        return text.toString().indexOf(letter, start);
    }

    public static int indexOf(CharSequence text, CharSequence part) {
        return text.toString().indexOf(part.toString());
    }

    public static int indexOf(CharSequence text, CharSequence part, int start) {
        return text.toString().indexOf(part.toString(), start);
    }

    public static int lastIndexOf(CharSequence text, char letter) {
        return text.toString().lastIndexOf(letter);
    }

    public static boolean regionMatches(CharSequence one, int start, CharSequence two, int from, int count) {
        return one.toString().regionMatches(start, two.toString(), from, count);
    }

    public static String substring(CharSequence text, int start, int end) {
        return text.toString().substring(start, end);
    }

    public static void getChars(CharSequence text, int start, int end, char[] result, int at) {
        text.toString().getChars(start, end, result, at);
    }

    public static CharSequence concat(CharSequence... parts) {
        SpannableStringBuilder text = new SpannableStringBuilder();
        boolean hasMarks = false;
        for (CharSequence part : parts) {
            if (part != null) {
                hasMarks |= part instanceof Spanned;
                text.append(part);
            }
        }
        return hasMarks ? new SpannedString(text) : text.toString();
    }

    public static CharSequence replace(CharSequence text, String[] from, CharSequence[] to) {
        SpannableStringBuilder result = new SpannableStringBuilder(text);
        for (int i = 0; i < from.length; i++) {
            int place = result.toString().indexOf(from[i]);
            if (place >= 0) {
                result.replace(place, place + from[i].length(), to[i]);
            }
        }
        return result;
    }

    public static CharSequence expandTemplate(CharSequence template, CharSequence... values) {
        SpannableStringBuilder result = new SpannableStringBuilder(template);
        for (int i = 0; i + 1 < result.length(); i++) {
            if (result.charAt(i) == '^' && Character.isDigit(result.charAt(i + 1))) {
                CharSequence value = values[result.charAt(i + 1) - '1'];
                result.replace(i, i + 2, value);
                i += value.length() - 1;
            }
        }
        return result;
    }

    public static CharSequence stringOrSpannedString(CharSequence text) {
        return text == null || text instanceof String || text instanceof SpannedString ? text
                : text instanceof Spanned ? new SpannedString(text) : text.toString();
    }

    public static void copySpansFrom(Spanned from, int start, int end, Class kind, Spannable to, int at) {
        for (Object mark : from.getSpans(start, end, (Class<Object>) (kind == null ? Object.class : kind))) {
            int first = Math.max(start, from.getSpanStart(mark));
            int last = Math.min(end, from.getSpanEnd(mark));
            to.setSpan(mark, first - start + at, last - start + at, from.getSpanFlags(mark));
        }
    }

    public static CharSequence ellipsize(CharSequence text, TextPaint paint, float room, TruncateAt where) {
        return ellipsize(text, paint, room, where, false, null);
    }

    public static CharSequence ellipsize(CharSequence text, TextPaint paint, float room, TruncateAt where,
            boolean keepsLength, EllipsizeCallback callback) {
        int length = text.length();
        if (paint.measureText(text, 0, length) <= room) {
            if (callback != null) {
                callback.ellipsized(0, 0);
            }
            return text;
        }
        float[] widths = new float[length];
        paint.getTextWidths(text, 0, length, widths);
        room -= paint.measureText("\u2026");
        int from = 0;
        int to = length;
        float used = 0;
        if (where != TruncateAt.START) {
            float limit = where == TruncateAt.MIDDLE ? room / 2 : room;
            while (from < length && used + widths[from] <= limit) {
                used += widths[from++];
            }
        }
        if (where == TruncateAt.START || where == TruncateAt.MIDDLE) {
            while (to > from && used + widths[to - 1] <= room) {
                used += widths[--to];
            }
        }
        if (callback != null) {
            callback.ellipsized(from, to);
        }
        return concat(text.subSequence(0, from), "\u2026", text.subSequence(to, length));
    }

    public static String htmlEncode(String text) {
        return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("'", "&#39;").replace(
                "\"", "&quot;");
    }

    public static CharSequence listEllipsize(android.content.Context context, java.util.List<CharSequence> parts,
            String between, TextPaint paint, float room, int more) {
        return ellipsize(join(between, parts), paint, room, TruncateAt.END);
    }

    public static int getCapsMode(CharSequence text, int place, int wanted) {
        int result = wanted & CAP_MODE_CHARACTERS;
        int before = place;
        while (before > 0 && " \t\"'(".indexOf(text.charAt(before - 1)) >= 0) {
            before--;
        }
        if (before == 0 || text.charAt(before - 1) == '\n') {
            return result | wanted & (CAP_MODE_WORDS | CAP_MODE_SENTENCES);
        }
        if (before < place) {
            result |= wanted & CAP_MODE_WORDS;
            if (".?!".indexOf(text.charAt(before - 1)) >= 0) {
                result |= wanted & CAP_MODE_SENTENCES;
            }
        }
        return result;
    }

    public static int getLayoutDirectionFromLocale(java.util.Locale locale) {
        String language = locale == null ? "" : locale.getLanguage();
        return language.equals("ar") || language.equals("he") || language.equals("iw") || language.equals("fa")
                || language.equals("ur") ? 1 : 0;
    }

    public static void writeToParcel(CharSequence text, android.os.Parcel parcel, int flags) {
        parcel.writeValue(text);
    }
}
