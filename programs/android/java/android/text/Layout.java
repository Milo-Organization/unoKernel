package android.text;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Rect;
import android.graphics.RectF;
import android.text.style.CharacterStyle;
import android.text.style.LeadingMarginSpan;
import android.text.style.LineBackgroundSpan;
import android.text.style.LineHeightSpan;
import android.text.style.MetricAffectingSpan;
import android.text.style.ReplacementSpan;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import uno.Letters;

/** Text in lines. This class can do everything, and the others only have more ways to make one. */
public abstract class Layout {
    public static final int DIR_LEFT_TO_RIGHT = 1;
    public static final int DIR_RIGHT_TO_LEFT = -1;
    public static final int BREAK_STRATEGY_SIMPLE = 0;
    public static final int BREAK_STRATEGY_HIGH_QUALITY = 1;
    public static final int BREAK_STRATEGY_BALANCED = 2;
    public static final int HYPHENATION_FREQUENCY_NONE = 0;
    public static final int HYPHENATION_FREQUENCY_NORMAL = 1;
    public static final int HYPHENATION_FREQUENCY_FULL = 2;
    public static final int JUSTIFICATION_MODE_NONE = 0;
    public static final int JUSTIFICATION_MODE_INTER_WORD = 1;

    public enum Alignment {
        ALIGN_NORMAL, ALIGN_OPPOSITE, ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT
    }

    /** What a line has: where it starts, its top, its baseline, whether it is from right to left. */
    private static final int START = 0;
    private static final int TOP = 1;
    private static final int BASE = 2;
    private static final int BACK = 3;
    private static final int HIDDEN_START = 4;
    private static final int HIDDEN_COUNT = 5;
    private static final int MARGIN = 6;
    private static final int LINE_SIZE = 7;

    private CharSequence text;
    private String letters;
    private Spanned marks;
    private final TextPaint paint;
    private int width;
    private final Alignment alignment;
    private final float spacingMultiplier;
    private final float spacingAdd;
    private int[] lines = new int[4 * LINE_SIZE];
    private int lineCount;
    private float[] widths;
    private byte[] levels;
    private final TextPaint work = new TextPaint();
    private final TextDirectionHeuristic direction;

    protected Layout(CharSequence text, TextPaint paint, int width, Alignment alignment, float spacingMultiplier,
            float spacingAdd) {
        this(text, paint, width, alignment, spacingMultiplier, spacingAdd, null, width, Integer.MAX_VALUE, null);
    }

    Layout(CharSequence text, TextPaint paint, int width, Alignment alignment, float spacingMultiplier,
            float spacingAdd, TextUtils.TruncateAt ellipsize, int ellipsizedWidth, int mostLines,
            TextDirectionHeuristic direction) {
        if (width < 0) {
            throw new IllegalArgumentException("Layout: " + width + " < 0");
        }
        this.text = text;
        this.paint = paint;
        this.width = width;
        this.alignment = alignment;
        this.spacingMultiplier = spacingMultiplier;
        this.spacingAdd = spacingAdd;
        this.direction = direction == null ? TextDirectionHeuristics.FIRSTSTRONG_LTR : direction;
        letters = text.toString();
        marks = text instanceof Spanned ? (Spanned) text : null;
        measure();
        breakLines(ellipsize, ellipsizedWidth, mostLines);
    }

    /** Measures all letters, each with the marks that it has. */
    private void measure() {
        int length = letters.length();
        widths = new float[length + 1];
        for (int start = 0; start < length;) {
            int end = marks == null ? length : marks.nextSpanTransition(start, length, MetricAffectingSpan.class);
            ReplacementSpan replacement = style(start, end, true);
            if (replacement != null) {
                widths[start] = replacement.getSize(work, text, start, end, null);
            } else {
                work.getAdvances(letters, start, end, widths, start);
            }
            start = end;
        }
        for (int i = 0; i < length; i++) {
            char letter = letters.charAt(i);
            if (letter == '\n') {
                widths[i] = 0;
            } else if (letter == '\t') {
                widths[i] = paint.measureText("    ");
            }
        }
    }

    /** Gets the paint ready for a part. Returns a mark that draws something else instead of the text. */
    private ReplacementSpan style(int start, int end, boolean onlySizes) {
        work.set(paint);
        if (marks == null) {
            return null;
        }
        ReplacementSpan replacement = null;
        for (CharacterStyle mark : marks.getSpans(start, end, CharacterStyle.class)) {
            if (mark instanceof ReplacementSpan) {
                replacement = (ReplacementSpan) mark;
            } else if (mark instanceof MetricAffectingSpan && onlySizes) {
                ((MetricAffectingSpan) mark).updateMeasureState(work);
            } else if (!onlySizes) {
                mark.updateDrawState(work);
            }
        }
        return replacement;
    }

    private static boolean isWide(char letter) {
        return letter >= 0x2E80 && letter < 0xA000 || letter >= 0xAC00 && letter < 0xD7B0 || letter >= 0xF900
                && letter < 0xFB00 || letter >= 0xFF00 && letter < 0xFF61;
    }

    private void breakLines(TextUtils.TruncateAt ellipsize, int ellipsizedWidth, int mostLines) {
        int length = letters.length();
        levels = new byte[length];
        boolean hasBack = false;
        int y = 0;
        int start = 0;
        do {
            int newLine = letters.indexOf('\n', start);
            int end = newLine < 0 ? length : newLine;
            boolean isBack = direction.isRtl(letters, start, end - start);
            hasBack |= Letters.levels(letters, start, end, isBack, levels, start);
            LeadingMarginSpan[] margins = marks == null ? new LeadingMarginSpan[0] : marks.getSpans(start, end,
                    LeadingMarginSpan.class);
            boolean isFirst = true;
            int at = start;
            do {
                int margin = 0;
                for (LeadingMarginSpan each : margins) {
                    margin += each.getLeadingMargin(isFirst);
                }
                int next = lineCount + 1 >= mostLines && ellipsize != null ? end : fit(at, end, width - margin);
                boolean isLast = lineCount + 1 >= mostLines;
                y = addLine(at, next, y, isBack, margin);
                if (ellipsize != null && (isLast || mostLines == Integer.MAX_VALUE)) {
                    hide(lineCount - 1, at, next, ellipsize, ellipsizedWidth - margin, isLast && next < length
                            && newLine >= 0);
                }
                at = next;
                isFirst = false;
                if (isLast) {
                    finish(isLast ? at : length, y);
                    levels = hasBack ? levels : null;
                    return;
                }
            } while (at < end);
            start = end + 1;
        } while (start <= length);
        finish(length, y);
        levels = hasBack ? levels : null;
    }

    private void finish(int end, int y) {
        makeRoom();
        lines[lineCount * LINE_SIZE + START] = end;
        lines[lineCount * LINE_SIZE + TOP] = y;
    }

    private void makeRoom() {
        if ((lineCount + 1) * LINE_SIZE > lines.length) {
            lines = Arrays.copyOf(lines, lines.length * 2);
        }
    }

    /** Where a line ends that starts at a place. */
    private int fit(int start, int end, float room) {
        float sum = 0;
        int last = -1;
        for (int i = start; i < end; i++) {
            char letter = letters.charAt(i);
            if (letter == ' ' || letter == '\t') {
                // Spaces at the end of a line need no room.
                sum += widths[i];
                last = i + 1;
                continue;
            }
            if (i > start && isWide(letter)) {
                last = i;
            }
            sum += widths[i];
            if (sum > room + 0.5f && i > start) {
                return last > start ? last : Character.isLowSurrogate(letter) && i > start + 1 ? i - 1 : i;
            }
            if (letter == '-' || letter == '\u00AD' || letter == '\u200B' || letter == '/' || isWide(letter)) {
                last = i + 1;
            }
        }
        return end;
    }

    private int addLine(int start, int end, int y, boolean isBack, int margin) {
        makeRoom();
        Paint.FontMetricsInt metrics = new Paint.FontMetricsInt();
        paint.getFontMetricsInt(metrics);
        if (marks != null) {
            for (int from = start; from < end;) {
                int to = marks.nextSpanTransition(from, end, MetricAffectingSpan.class);
                ReplacementSpan replacement = style(from, to, true);
                Paint.FontMetricsInt part = new Paint.FontMetricsInt();
                work.getFontMetricsInt(part);
                if (replacement != null) {
                    replacement.getSize(work, text, from, to, part);
                }
                metrics.ascent = Math.min(metrics.ascent, part.ascent + work.baselineShift);
                metrics.descent = Math.max(metrics.descent, part.descent + work.baselineShift);
                from = to;
            }
            for (LineHeightSpan mark : marks.getSpans(start, end, LineHeightSpan.class)) {
                mark.chooseHeight(text, start, end, getLineStart(0), y, metrics);
            }
        }
        int height = metrics.descent - metrics.ascent;
        int extra = Math.round(height * (spacingMultiplier - 1) + spacingAdd);
        int at = lineCount * LINE_SIZE;
        lines[at + START] = start;
        lines[at + TOP] = y;
        lines[at + BASE] = y - metrics.ascent;
        lines[at + BACK] = isBack ? 1 : 0;
        lines[at + HIDDEN_START] = 0;
        lines[at + HIDDEN_COUNT] = 0;
        lines[at + MARGIN] = margin;
        lineCount++;
        return y + height + extra;
    }

    /** Puts dots where a line is too long. */
    private void hide(int line, int start, int end, TextUtils.TruncateAt where, float room, boolean hasMore) {
        float sum = 0;
        for (int i = start; i < end; i++) {
            sum += widths[i];
        }
        if (sum <= room + 0.5f && !hasMore || where == TextUtils.TruncateAt.MARQUEE) {
            return;
        }
        room -= paint.measureText("\u2026");
        int from = start;
        int to = end;
        if (where == TextUtils.TruncateAt.START) {
            float used = 0;
            while (to > start && used + widths[to - 1] <= room) {
                used += widths[--to];
            }
        } else if (where == TextUtils.TruncateAt.MIDDLE) {
            float used = 0;
            while (from < end && used + widths[from] <= room / 2) {
                used += widths[from++];
            }
            while (to > from && used + widths[to - 1] <= room) {
                used += widths[--to];
            }
        } else {
            float used = 0;
            while (from < end && used + widths[from] <= room) {
                used += widths[from++];
            }
        }
        lines[line * LINE_SIZE + HIDDEN_START] = from - start;
        lines[line * LINE_SIZE + HIDDEN_COUNT] = to - from;
    }

    // What there is.

    public final CharSequence getText() {
        return text;
    }

    public final TextPaint getPaint() {
        return paint;
    }

    public final int getWidth() {
        return width;
    }

    public final void increaseWidthTo(int width) {
        this.width = Math.max(this.width, width);
    }

    public int getEllipsizedWidth() {
        return width;
    }

    public int getHeight() {
        return getLineTop(lineCount);
    }

    public final Alignment getAlignment() {
        return alignment;
    }

    public final float getSpacingMultiplier() {
        return spacingMultiplier;
    }

    public final float getSpacingAdd() {
        return spacingAdd;
    }

    public int getLineCount() {
        return lineCount;
    }

    public int getLineTop(int line) {
        return lines[line * LINE_SIZE + TOP];
    }

    public final int getLineBottom(int line) {
        return getLineTop(line + 1);
    }

    public final int getLineBaseline(int line) {
        return lines[line * LINE_SIZE + BASE];
    }

    public int getLineDescent(int line) {
        return getLineBottom(line) - getLineBaseline(line);
    }

    public final int getLineAscent(int line) {
        return getLineTop(line) - getLineBaseline(line);
    }

    public int getLineStart(int line) {
        return lines[line * LINE_SIZE + START];
    }

    public final int getLineEnd(int line) {
        return getLineStart(line + 1);
    }

    public int getLineVisibleEnd(int line) {
        int end = getLineEnd(line);
        int start = getLineStart(line);
        while (end > start && line < lineCount - 1 && " \t\n".indexOf(letters.charAt(end - 1)) >= 0) {
            end--;
        }
        return end > start && letters.charAt(end - 1) == '\n' ? end - 1 : end;
    }

    public int getEllipsisStart(int line) {
        return lines[line * LINE_SIZE + HIDDEN_START];
    }

    public int getEllipsisCount(int line) {
        return lines[line * LINE_SIZE + HIDDEN_COUNT];
    }

    public int getParagraphDirection(int line) {
        return lines[line * LINE_SIZE + BACK] != 0 ? DIR_RIGHT_TO_LEFT : DIR_LEFT_TO_RIGHT;
    }

    public boolean getLineContainsTab(int line) {
        return false;
    }

    public int getTopPadding() {
        return 0;
    }

    public int getBottomPadding() {
        return 0;
    }

    public final Alignment getParagraphAlignment(int line) {
        if (marks != null) {
            android.text.style.AlignmentSpan[] all = marks.getSpans(getLineStart(line), getLineEnd(line),
                    android.text.style.AlignmentSpan.class);
            if (all.length > 0) {
                return all[all.length - 1].getAlignment();
            }
        }
        return alignment;
    }

    public boolean isRtlCharAt(int offset) {
        return levels != null && offset < levels.length && (levels[offset] & 1) != 0;
    }

    /** One part of a line: where it is in the text, where it is drawn, and which way it goes. */
    private static final class Run {
        int start;
        int end;
        boolean isBack;
        boolean isDots;
        float x;
        float width;
    }

    /** The parts of a line from left to right, starting at 0. */
    private List<Run> runs(int line) {
        int start = getLineStart(line);
        int end = getLineVisibleEnd(line);
        int hiddenStart = start + getEllipsisStart(line);
        int hiddenEnd = hiddenStart + getEllipsisCount(line);
        List<Run> runs = new ArrayList<>();
        List<Byte> depths = new ArrayList<>();
        for (int from = start; from < end;) {
            Run run = new Run();
            run.start = from;
            int limit = marks == null ? end : marks.nextSpanTransition(from, end, CharacterStyle.class);
            if (hiddenEnd > hiddenStart) {
                if (from < hiddenStart) {
                    limit = Math.min(limit, hiddenStart);
                } else if (from < hiddenEnd) {
                    limit = hiddenEnd;
                    run.isDots = true;
                }
            }
            byte level = levels == null ? 0 : levels[from];
            int to = from + 1;
            boolean isTab = letters.charAt(from) == '\t';
            while (to < limit && (run.isDots || !isTab && letters.charAt(to) != '\t' && (levels == null
                    || levels[to] == level))) {
                to++;
            }
            run.end = to;
            run.isBack = (level & 1) != 0;
            if (run.isDots) {
                run.width = paint.measureText("\u2026");
            } else {
                for (int i = from; i < to; i++) {
                    run.width += widths[i];
                }
            }
            runs.add(run);
            depths.add(level);
            from = to;
        }
        if (levels != null) {
            reorder(runs, depths);
        }
        float x = 0;
        for (Run run : runs) {
            run.x = x;
            x += run.width;
        }
        return runs;
    }

    /** Turns the order around for parts from right to left, the deepest ones first. */
    private static void reorder(List<Run> runs, List<Byte> depths) {
        int most = 0;
        for (byte depth : depths) {
            most = Math.max(most, depth);
        }
        for (int level = most; level > 0; level--) {
            for (int i = 0; i < runs.size(); i++) {
                int to = i;
                while (to < runs.size() && depths.get(to) >= level) {
                    to++;
                }
                java.util.Collections.reverse(runs.subList(i, to));
                java.util.Collections.reverse(depths.subList(i, to));
                i = Math.max(i, to - 1);
            }
        }
    }

    private static float width(List<Run> runs) {
        return runs.isEmpty() ? 0 : runs.get(runs.size() - 1).x + runs.get(runs.size() - 1).width;
    }

    private float left(int line, float used) {
        boolean isBack = getParagraphDirection(line) == DIR_RIGHT_TO_LEFT;
        int margin = lines[line * LINE_SIZE + MARGIN];
        float room = width - margin - used;
        float shift;
        switch (getParagraphAlignment(line)) {
            case ALIGN_CENTER:
                shift = (int) (room / 2);
                break;
            case ALIGN_OPPOSITE:
                shift = isBack ? 0 : room;
                break;
            case ALIGN_LEFT:
                shift = 0;
                break;
            case ALIGN_RIGHT:
                shift = room;
                break;
            default:
                shift = isBack ? room : 0;
        }
        return isBack ? shift : margin + shift;
    }

    public float getLineLeft(int line) {
        return left(line, getLineMax(line));
    }

    public float getLineRight(int line) {
        float used = getLineMax(line);
        return left(line, used) + used;
    }

    public float getLineMax(int line) {
        return width(runs(line));
    }

    public float getLineWidth(int line) {
        float sum = 0;
        for (int i = getLineStart(line); i < getLineEnd(line); i++) {
            sum += widths[i];
        }
        return sum;
    }

    public int getLineForVertical(int y) {
        int low = 0;
        int high = lineCount;
        while (high - low > 1) {
            int middle = (low + high) / 2;
            if (getLineTop(middle) > y) {
                high = middle;
            } else {
                low = middle;
            }
        }
        return low;
    }

    public int getLineForOffset(int offset) {
        int low = 0;
        int high = lineCount;
        while (high - low > 1) {
            int middle = (low + high) / 2;
            if (getLineStart(middle) > offset) {
                high = middle;
            } else {
                low = middle;
            }
        }
        return low;
    }

    public float getPrimaryHorizontal(int offset) {
        int line = getLineForOffset(offset);
        List<Run> runs = runs(line);
        float left = left(line, width(runs));
        int end = getLineVisibleEnd(line);
        if (runs.isEmpty()) {
            return left;
        }
        if (offset > end) {
            // Spaces that hang over the end.
            return left + width(runs) + (line == lineCount - 1 ? 0 : widths[end]);
        }
        for (Run run : runs) {
            boolean isIn = offset >= run.start && offset < run.end;
            if (isIn || offset == end && run.end == end) {
                float before = 0;
                for (int i = run.start; !run.isDots && i < offset; i++) {
                    before += widths[i];
                }
                return left + run.x + (run.isBack ? run.width - before : before);
            }
        }
        return left;
    }

    public float getSecondaryHorizontal(int offset) {
        return getPrimaryHorizontal(offset);
    }

    public int getOffsetForHorizontal(int line, float x) {
        List<Run> runs = runs(line);
        float at = x - left(line, width(runs));
        if (runs.isEmpty()) {
            return getLineStart(line);
        }
        Run found = runs.get(at < 0 ? 0 : runs.size() - 1);
        for (Run run : runs) {
            if (at >= run.x && at < run.x + run.width) {
                found = run;
            }
        }
        float into = found.isBack ? found.x + found.width - at : at - found.x;
        int offset = found.start;
        while (offset < found.end && into > widths[offset] / 2) {
            into -= widths[offset++];
        }
        while (offset > found.start && offset < letters.length() && widths[offset] == 0 && Character.isLowSurrogate(
                letters.charAt(offset))) {
            offset++;
        }
        return offset;
    }

    public int getOffsetToLeftOf(int offset) {
        return step(offset, isRtlCharAt(Math.max(0, offset - 1)) ? 1 : -1);
    }

    public int getOffsetToRightOf(int offset) {
        return step(offset, isRtlCharAt(offset) ? -1 : 1);
    }

    private int step(int offset, int by) {
        int next = Math.max(0, Math.min(letters.length(), offset + by));
        if (next > 0 && next < letters.length() && Character.isLowSurrogate(letters.charAt(next))) {
            next += by;
        }
        return next;
    }

    public final int getParagraphLeft(int line) {
        return getParagraphDirection(line) == DIR_RIGHT_TO_LEFT ? 0 : lines[line * LINE_SIZE + MARGIN];
    }

    public final int getParagraphRight(int line) {
        return width;
    }

    public int getLineBounds(int line, Rect bounds) {
        if (bounds != null) {
            bounds.set(0, getLineTop(line), width, getLineBottom(line));
        }
        return getLineBaseline(line);
    }

    public void getCursorPath(int offset, Path result, CharSequence text) {
        result.reset();
        int line = getLineForOffset(offset);
        float x = getPrimaryHorizontal(offset);
        result.addRect(x, getLineTop(line), x + 2, getLineBottom(line), Path.Direction.CW);
    }

    /** The areas behind the letters of a part. */
    public void getSelectionPath(int start, int end, Path result) {
        result.reset();
        int from = Math.min(start, end);
        int to = Math.max(start, end);
        if (from == to) {
            return;
        }
        int last = getLineForOffset(to);
        for (int line = getLineForOffset(from); line <= last; line++) {
            List<Run> runs = runs(line);
            float left = left(line, width(runs));
            for (Run run : runs) {
                int first = Math.max(from, run.start);
                int behind = Math.min(to, run.end);
                if (first >= behind) {
                    continue;
                }
                float before = 0;
                float inside = 0;
                for (int i = run.start; i < behind; i++) {
                    if (i < first) {
                        before += widths[i];
                    } else {
                        inside += widths[i];
                    }
                }
                if (run.isDots) {
                    before = 0;
                    inside = run.width;
                }
                float x = left + run.x + (run.isBack ? run.width - before - inside : before);
                result.addRect(x, getLineTop(line), x + inside, getLineBottom(line), Path.Direction.CW);
            }
            if (to > getLineVisibleEnd(line) && line < last) {
                float x = left + width(runs);
                result.addRect(x, getLineTop(line), x + 6, getLineBottom(line), Path.Direction.CW);
            }
        }
    }

    // Drawing.

    public void draw(Canvas canvas) {
        draw(canvas, null, null, 0);
    }

    public void draw(Canvas canvas, Path highlight, Paint highlightPaint, int down) {
        Rect clip = new Rect();
        if (!canvas.getClipBounds(clip)) {
            return;
        }
        int first = getLineForVertical(Math.max(0, clip.top));
        int last = getLineForVertical(Math.max(0, clip.bottom));
        if (marks != null) {
            drawBehind(canvas, first, last);
        }
        if (highlight != null && highlightPaint != null) {
            canvas.save();
            canvas.translate(0, down);
            canvas.drawPath(highlight, highlightPaint);
            canvas.restore();
        }
        for (int line = first; line <= last; line++) {
            drawLine(canvas, line);
        }
    }

    private void drawBehind(Canvas canvas, int first, int last) {
        for (int line = first; line <= last; line++) {
            int start = getLineStart(line);
            int end = getLineEnd(line);
            for (LineBackgroundSpan mark : marks.getSpans(start, end, LineBackgroundSpan.class)) {
                mark.drawBackground(canvas, paint, 0, width, getLineTop(line), getLineBaseline(line),
                        getLineBottom(line), text, start, end, line);
            }
        }
    }

    private void drawLine(Canvas canvas, int line) {
        int start = getLineStart(line);
        int end = getLineEnd(line);
        int base = getLineBaseline(line);
        int top = getLineTop(line);
        int bottom = getLineBottom(line);
        boolean isBack = getParagraphDirection(line) == DIR_RIGHT_TO_LEFT;
        if (marks != null) {
            int x = isBack ? width : 0;
            boolean isFirst = start == 0 || letters.charAt(start - 1) == '\n';
            for (LeadingMarginSpan mark : marks.getSpans(start, end, LeadingMarginSpan.class)) {
                mark.drawLeadingMargin(canvas, paint, x, isBack ? -1 : 1, top, base, bottom, text, start, end,
                        isFirst, this);
                x += (isBack ? -1 : 1) * mark.getLeadingMargin(isFirst);
            }
        }
        List<Run> runs = runs(line);
        float left = left(line, width(runs));
        for (Run run : runs) {
            float x = left + run.x;
            if (run.isDots) {
                canvas.drawRun("\u2026", 0, 1, x, base, false, paint);
                continue;
            }
            if (letters.charAt(run.start) == '\t') {
                continue;
            }
            TextPaint used = paint;
            if (marks != null) {
                ReplacementSpan replacement = style(run.start, run.end, false);
                used = work;
                if (replacement != null) {
                    replacement.draw(canvas, text, run.start, run.end, x, top, base, bottom, work);
                    continue;
                }
                if (work.bgColor != 0) {
                    Paint behind = new Paint();
                    behind.setColor(work.bgColor);
                    canvas.drawRect(x, top, x + run.width, bottom, behind);
                }
            }
            canvas.drawRun(letters, run.start, run.end, x, base + used.baselineShift, run.isBack, used);
        }
    }

    // Measuring without lines.

    public static float getDesiredWidth(CharSequence text, TextPaint paint) {
        return getDesiredWidth(text, 0, text.length(), paint);
    }

    /** How wide the longest paragraph is. */
    public static float getDesiredWidth(CharSequence text, int start, int end, TextPaint paint) {
        if (!(text instanceof Spanned)) {
            String all = text.toString();
            float most = 0;
            for (int from = start; from <= end;) {
                int next = all.indexOf('\n', from);
                int to = next < 0 || next > end ? end : next;
                most = Math.max(most, paint.measureText(all, from, to));
                from = to + 1;
            }
            return most;
        }
        Layout layout = new StaticLayout(text.subSequence(start, end), paint, 1 << 24, Alignment.ALIGN_NORMAL, 1, 0,
                true);
        float most = 0;
        for (int line = 0; line < layout.getLineCount(); line++) {
            most = Math.max(most, layout.getLineWidth(line) + layout.lines[line * LINE_SIZE + MARGIN]);
        }
        return most;
    }

    /** The place of all text, for selecting words. */
    public void getBounds(RectF result) {
        result.set(0, 0, width, getHeight());
    }
}
