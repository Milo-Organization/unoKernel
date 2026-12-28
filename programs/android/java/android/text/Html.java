package android.text;

import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.text.style.BulletSpan;
import android.text.style.ForegroundColorSpan;
import android.text.style.QuoteSpan;
import android.text.style.RelativeSizeSpan;
import android.text.style.StrikethroughSpan;
import android.text.style.StyleSpan;
import android.text.style.SubscriptSpan;
import android.text.style.SuperscriptSpan;
import android.text.style.TypefaceSpan;
import android.text.style.URLSpan;
import android.text.style.UnderlineSpan;
import java.util.ArrayDeque;
import java.util.Deque;

/** Makes marked text of simple HTML. */
public class Html {
    public static final int FROM_HTML_MODE_LEGACY = 0;
    public static final int FROM_HTML_MODE_COMPACT = 63;
    public static final int TO_HTML_PARAGRAPH_LINES_CONSECUTIVE = 0;
    public static final int TO_HTML_PARAGRAPH_LINES_INDIVIDUAL = 1;

    public interface ImageGetter {
        Drawable getDrawable(String source);
    }

    public interface TagHandler {
        void handleTag(boolean isStart, String tag, Editable result, org.xml.sax.XMLReader reader);
    }

    private static final class Open {
        final String tag;
        final String attributes;
        final int start;

        Open(String tag, String attributes, int start) {
            this.tag = tag;
            this.attributes = attributes;
            this.start = start;
        }
    }

    private Html() {
    }

    public static Spanned fromHtml(String source) {
        return fromHtml(source, 0, null, null);
    }

    public static Spanned fromHtml(String source, int flags) {
        return fromHtml(source, flags, null, null);
    }

    public static Spanned fromHtml(String source, ImageGetter pictures, TagHandler handler) {
        return fromHtml(source, 0, pictures, handler);
    }

    public static Spanned fromHtml(String source, int flags, ImageGetter pictures, TagHandler handler) {
        SpannableStringBuilder result = new SpannableStringBuilder();
        Deque<Open> open = new ArrayDeque<>();
        String gap = flags == FROM_HTML_MODE_COMPACT ? "\n" : "\n\n";
        int place = 0;
        while (place < source.length()) {
            int next = source.indexOf('<', place);
            addText(result, source.substring(place, next < 0 ? source.length() : next));
            if (next < 0) {
                break;
            }
            int end = source.startsWith("<!--", next) ? source.indexOf("-->", next) + 2 : source.indexOf('>', next);
            if (end < next) {
                break;
            }
            String inside = source.substring(next + 1, end).trim();
            place = end + 1;
            boolean isEnd = inside.startsWith("/");
            String name = isEnd ? inside.substring(1).trim() : inside;
            int space = 0;
            while (space < name.length() && Character.isLetterOrDigit(name.charAt(space))) {
                space++;
            }
            String attributes = name.substring(space);
            name = name.substring(0, space).toLowerCase();
            if (name.equals("br")) {
                result.append('\n');
            } else if (name.equals("img")) {
                Drawable picture = pictures == null ? null : pictures.getDrawable(value(attributes, "src"));
                if (picture != null) {
                    result.append("\uFFFC", new android.text.style.ImageSpan(picture), 33);
                }
            } else if (isEnd) {
                close(result, open, name, gap);
            } else if (!name.isEmpty()) {
                if (isBlock(name)) {
                    startBlock(result, name.equals("li") || name.equals("div") ? "\n" : gap);
                }
                open.push(new Open(name, attributes, result.length()));
            }
            if (handler != null && !isKnown(name)) {
                handler.handleTag(!isEnd, name, result, null);
            }
        }
        while (!open.isEmpty()) {
            close(result, open, open.peek().tag, gap);
        }
        return result;
    }

    private static boolean isBlock(String tag) {
        return tag.equals("p") || tag.equals("div") || tag.equals("li") || tag.equals("ul") || tag.equals("ol")
                || tag.equals("blockquote") || tag.length() == 2 && tag.charAt(0) == 'h' && Character.isDigit(
                tag.charAt(1));
    }

    private static boolean isKnown(String tag) {
        return isBlock(tag) || " b strong i em cite dfn u s strike del a font big small sub sup tt br img span html body "
                .contains(" " + tag + " ");
    }

    private static void startBlock(SpannableStringBuilder text, String gap) {
        int length = text.length();
        int lines = 0;
        while (lines < length && text.charAt(length - 1 - lines) == '\n') {
            lines++;
        }
        for (int i = lines; length > 0 && i < gap.length(); i++) {
            text.append('\n');
        }
    }

    private static void close(SpannableStringBuilder text, Deque<Open> open, String tag, String gap) {
        Open found = null;
        for (Open each : open) {
            if (each.tag.equals(tag)) {
                found = each;
                break;
            }
        }
        if (found == null) {
            return;
        }
        open.remove(found);
        int start = found.start;
        int end = text.length();
        if (start < end) {
            for (Object mark : marks(found)) {
                text.setSpan(mark, start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
        }
        if (isBlock(tag)) {
            startBlock(text, tag.equals("li") || tag.equals("div") ? "\n" : gap);
        }
    }

    private static Object[] marks(Open open) {
        switch (open.tag) {
            case "b":
            case "strong":
                return new Object[] {new StyleSpan(Typeface.BOLD)};
            case "i":
            case "em":
            case "cite":
            case "dfn":
                return new Object[] {new StyleSpan(Typeface.ITALIC)};
            case "u":
                return new Object[] {new UnderlineSpan()};
            case "s":
            case "strike":
            case "del":
                return new Object[] {new StrikethroughSpan()};
            case "a":
                String link = value(open.attributes, "href");
                return link == null ? new Object[0] : new Object[] {new URLSpan(link)};
            case "big":
                return new Object[] {new RelativeSizeSpan(1.25f)};
            case "small":
                return new Object[] {new RelativeSizeSpan(0.8f)};
            case "sub":
                return new Object[] {new SubscriptSpan()};
            case "sup":
                return new Object[] {new SuperscriptSpan()};
            case "tt":
                return new Object[] {new TypefaceSpan("monospace")};
            case "li":
                return new Object[] {new BulletSpan(8)};
            case "blockquote":
                return new Object[] {new QuoteSpan()};
            case "font":
            case "span":
                String color = value(open.attributes, "color");
                if (color == null) {
                    String style = value(open.attributes, "style");
                    int at = style == null ? -1 : style.indexOf("color:");
                    color = at < 0 ? null : style.substring(at + 6).split(";")[0].trim();
                }
                try {
                    return color == null ? new Object[0] : new Object[] {new ForegroundColorSpan(Color.parseColor(
                            color))};
                } catch (IllegalArgumentException error) {
                    return new Object[0];
                }
            default:
                if (open.tag.length() == 2 && open.tag.charAt(0) == 'h') {
                    float[] sizes = {1.5f, 1.4f, 1.3f, 1.2f, 1.1f, 1};
                    int level = Math.max(1, Math.min(6, open.tag.charAt(1) - '0'));
                    return new Object[] {new RelativeSizeSpan(sizes[level - 1]), new StyleSpan(Typeface.BOLD)};
                }
                return new Object[0];
        }
    }

    private static String value(String attributes, String name) {
        int at = attributes.toLowerCase().indexOf(name + "=");
        if (at < 0) {
            return null;
        }
        String rest = attributes.substring(at + name.length() + 1);
        char quote = rest.isEmpty() ? ' ' : rest.charAt(0);
        if (quote == '"' || quote == '\'') {
            int end = rest.indexOf(quote, 1);
            return entities(rest.substring(1, end < 0 ? rest.length() : end));
        }
        return entities(rest.split("[ />]")[0]);
    }

    private static void addText(SpannableStringBuilder text, String part) {
        StringBuilder clean = new StringBuilder();
        boolean wasSpace = text.length() == 0 || " \n".indexOf(text.charAt(text.length() - 1)) >= 0;
        for (int i = 0; i < part.length(); i++) {
            char letter = part.charAt(i);
            boolean isSpace = letter == ' ' || letter == '\n' || letter == '\t' || letter == '\r';
            if (!isSpace || !wasSpace) {
                clean.append(isSpace ? ' ' : letter);
            }
            wasSpace = isSpace;
        }
        text.append(entities(clean.toString()));
    }

    private static String entities(String text) {
        int at = text.indexOf('&');
        if (at < 0) {
            return text;
        }
        StringBuilder result = new StringBuilder();
        int from = 0;
        while (at >= 0) {
            int end = text.indexOf(';', at);
            String value = end < 0 || end - at > 10 ? null : entity(text.substring(at + 1, end));
            result.append(text, from, at).append(value == null ? "&" : value);
            from = value == null ? at + 1 : end + 1;
            at = text.indexOf('&', from);
        }
        return result.append(text.substring(from)).toString();
    }

    private static String entity(String name) {
        switch (name) {
            case "amp":
                return "&";
            case "lt":
                return "<";
            case "gt":
                return ">";
            case "quot":
                return "\"";
            case "apos":
                return "'";
            case "nbsp":
                return "\u00A0";
            case "copy":
                return "\u00A9";
            case "reg":
                return "\u00AE";
            case "hellip":
                return "\u2026";
            case "mdash":
                return "\u2014";
            case "ndash":
                return "\u2013";
            case "bull":
                return "\u2022";
            default:
                try {
                    int code = name.startsWith("#x") ? Integer.parseInt(name.substring(2), 16)
                            : name.startsWith("#") ? Integer.parseInt(name.substring(1)) : -1;
                    return code < 0 ? null : new String(Character.toChars(code));
                } catch (IllegalArgumentException error) {
                    return null;
                }
        }
    }

    public static String toHtml(Spanned text) {
        return "<p dir=\"ltr\">" + escapeHtml(text).replace("\n", "<br>\n") + "</p>\n";
    }

    public static String toHtml(Spanned text, int flags) {
        return toHtml(text);
    }

    public static String escapeHtml(CharSequence text) {
        return text.toString().replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }
}
