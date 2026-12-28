package android.graphics;

public class Paint {
    public static final int ANTI_ALIAS_FLAG = 1;
    public static final int FILTER_BITMAP_FLAG = 2;
    public static final int DITHER_FLAG = 4;
    public static final int UNDERLINE_TEXT_FLAG = 8;
    public static final int STRIKE_THRU_TEXT_FLAG = 16;
    public static final int FAKE_BOLD_TEXT_FLAG = 32;
    public static final int LINEAR_TEXT_FLAG = 64;
    public static final int SUBPIXEL_TEXT_FLAG = 128;
    public static final int EMBEDDED_BITMAP_TEXT_FLAG = 1024;
    public static final int HINTING_OFF = 0;
    public static final int HINTING_ON = 1;

    public enum Style {
        FILL, STROKE, FILL_AND_STROKE
    }

    public enum Cap {
        BUTT, ROUND, SQUARE
    }

    public enum Join {
        MITER, ROUND, BEVEL
    }

    public enum Align {
        LEFT, CENTER, RIGHT
    }

    public static class FontMetrics {
        public float top;
        public float ascent;
        public float descent;
        public float bottom;
        public float leading;
    }

    public static class FontMetricsInt {
        public int top;
        public int ascent;
        public int descent;
        public int bottom;
        public int leading;

        @Override
        public String toString() {
            return "FontMetricsInt: top=" + top + " ascent=" + ascent + " descent=" + descent + " bottom=" + bottom
                    + " leading=" + leading;
        }
    }

    int flags;
    int color = Color.BLACK;
    private Style style = Style.FILL;
    private float strokeWidth;
    private float strokeMiter = 4;
    private Cap cap = Cap.BUTT;
    private Join join = Join.MITER;
    private Align align = Align.LEFT;
    private float textSize = 12;
    private float textScale = 1;
    private float textSkew;
    private float letterSpacing;
    private Typeface typeface;
    private Shader shader;
    private ColorFilter filter;
    private Xfermode mode;
    private BlendMode blendMode;
    private PathEffect effect;
    private MaskFilter maskFilter;
    float shadowRadius;
    float shadowX;
    float shadowY;
    int shadowColor;

    public Paint() {
    }

    public Paint(int flags) {
        this.flags = flags;
    }

    public Paint(Paint other) {
        set(other);
    }

    public void set(Paint other) {
        flags = other.flags;
        color = other.color;
        style = other.style;
        strokeWidth = other.strokeWidth;
        strokeMiter = other.strokeMiter;
        cap = other.cap;
        join = other.join;
        align = other.align;
        textSize = other.textSize;
        textScale = other.textScale;
        textSkew = other.textSkew;
        letterSpacing = other.letterSpacing;
        typeface = other.typeface;
        shader = other.shader;
        filter = other.filter;
        mode = other.mode;
        blendMode = other.blendMode;
        effect = other.effect;
        maskFilter = other.maskFilter;
        setShadowLayer(other.shadowRadius, other.shadowX, other.shadowY, other.shadowColor);
    }

    public void reset() {
        set(new Paint());
    }

    // What the canvas needs.

    int mode() {
        return blendMode != null ? blendMode.number : mode == null ? 3 : mode.mode;
    }

    int soft() {
        return maskFilter == null ? 0 : Math.max(1, Math.round(maskFilter.radius));
    }

    int[] source(float[] matrix) {
        if (shader != null) {
            return shader.numbers(matrix, Color.alpha(color), true);
        }
        return new int[] {0, color};
    }

    int[] pixels() {
        return shader == null ? null : shader.pixels();
    }

    int[] filter() {
        return filter == null ? null : filter.numbers;
    }

    /** Nothing if the paint fills things. */
    float[] lines() {
        if (style == Style.FILL) {
            return null;
        }
        float[] gaps = effect instanceof DashPathEffect ? ((DashPathEffect) effect).gaps : new float[0];
        float[] lines = new float[5 + gaps.length];
        lines[0] = strokeWidth;
        lines[1] = cap.ordinal();
        lines[2] = join.ordinal();
        lines[3] = strokeMiter;
        lines[4] = gaps.length == 0 ? 0 : ((DashPathEffect) effect).start;
        System.arraycopy(gaps, 0, lines, 5, gaps.length);
        return lines;
    }

    public int font() {
        int font = typeface == null ? 0 : typeface.font;
        if ((flags & FAKE_BOLD_TEXT_FLAG) != 0) {
            font |= 1;
        }
        return textSkew < 0 ? font | 2 : font;
    }

    public int pixelSize() {
        return Math.max(0, Math.round(textSize));
    }

    // Everything that apps can set.

    public int getFlags() {
        return flags;
    }

    public void setFlags(int flags) {
        this.flags = flags;
    }

    private void set(int flag, boolean isOn) {
        flags = isOn ? flags | flag : flags & ~flag;
    }

    public final boolean isAntiAlias() {
        return (flags & ANTI_ALIAS_FLAG) != 0;
    }

    public void setAntiAlias(boolean isOn) {
        set(ANTI_ALIAS_FLAG, isOn);
    }

    public final boolean isDither() {
        return (flags & DITHER_FLAG) != 0;
    }

    public void setDither(boolean isOn) {
        set(DITHER_FLAG, isOn);
    }

    public final boolean isFilterBitmap() {
        return (flags & FILTER_BITMAP_FLAG) != 0;
    }

    public void setFilterBitmap(boolean isOn) {
        set(FILTER_BITMAP_FLAG, isOn);
    }

    public final boolean isUnderlineText() {
        return (flags & UNDERLINE_TEXT_FLAG) != 0;
    }

    public void setUnderlineText(boolean isOn) {
        set(UNDERLINE_TEXT_FLAG, isOn);
    }

    public final boolean isStrikeThruText() {
        return (flags & STRIKE_THRU_TEXT_FLAG) != 0;
    }

    public void setStrikeThruText(boolean isOn) {
        set(STRIKE_THRU_TEXT_FLAG, isOn);
    }

    public final boolean isFakeBoldText() {
        return (flags & FAKE_BOLD_TEXT_FLAG) != 0;
    }

    public void setFakeBoldText(boolean isOn) {
        set(FAKE_BOLD_TEXT_FLAG, isOn);
    }

    public final boolean isLinearText() {
        return (flags & LINEAR_TEXT_FLAG) != 0;
    }

    public void setLinearText(boolean isOn) {
        set(LINEAR_TEXT_FLAG, isOn);
    }

    public final boolean isSubpixelText() {
        return (flags & SUBPIXEL_TEXT_FLAG) != 0;
    }

    public void setSubpixelText(boolean isOn) {
        set(SUBPIXEL_TEXT_FLAG, isOn);
    }

    public void setHinting(int hinting) {
    }

    public int getColor() {
        return color;
    }

    public void setColor(int color) {
        this.color = color;
    }

    public void setColor(long color) {
        this.color = (int) (color >>> 32);
    }

    public int getAlpha() {
        return color >>> 24;
    }

    public void setAlpha(int alpha) {
        color = color & 0xFFFFFF | alpha << 24;
    }

    public void setARGB(int alpha, int red, int green, int blue) {
        color = Color.argb(alpha, red, green, blue);
    }

    public Style getStyle() {
        return style;
    }

    public void setStyle(Style style) {
        this.style = style;
    }

    public float getStrokeWidth() {
        return strokeWidth;
    }

    public void setStrokeWidth(float width) {
        strokeWidth = width;
    }

    public float getStrokeMiter() {
        return strokeMiter;
    }

    public void setStrokeMiter(float miter) {
        strokeMiter = miter;
    }

    public Cap getStrokeCap() {
        return cap;
    }

    public void setStrokeCap(Cap cap) {
        this.cap = cap;
    }

    public Join getStrokeJoin() {
        return join;
    }

    public void setStrokeJoin(Join join) {
        this.join = join;
    }

    public Shader getShader() {
        return shader;
    }

    public Shader setShader(Shader shader) {
        this.shader = shader;
        return shader;
    }

    public ColorFilter getColorFilter() {
        return filter;
    }

    public ColorFilter setColorFilter(ColorFilter filter) {
        this.filter = filter;
        return filter;
    }

    public Xfermode getXfermode() {
        return mode;
    }

    public Xfermode setXfermode(Xfermode mode) {
        this.mode = mode;
        blendMode = null;
        return mode;
    }

    public BlendMode getBlendMode() {
        return blendMode;
    }

    public void setBlendMode(BlendMode mode) {
        blendMode = mode;
    }

    public PathEffect getPathEffect() {
        return effect;
    }

    public PathEffect setPathEffect(PathEffect effect) {
        this.effect = effect;
        return effect;
    }

    public MaskFilter getMaskFilter() {
        return maskFilter;
    }

    public MaskFilter setMaskFilter(MaskFilter filter) {
        maskFilter = filter;
        return filter;
    }

    public void setShadowLayer(float radius, float x, float y, int color) {
        shadowRadius = radius;
        shadowX = x;
        shadowY = y;
        shadowColor = color;
    }

    public void clearShadowLayer() {
        shadowRadius = 0;
    }

    // Text.

    public Typeface getTypeface() {
        return typeface;
    }

    public Typeface setTypeface(Typeface typeface) {
        this.typeface = typeface;
        return typeface;
    }

    public Align getTextAlign() {
        return align;
    }

    public void setTextAlign(Align align) {
        this.align = align;
    }

    public float getTextSize() {
        return textSize;
    }

    public void setTextSize(float size) {
        textSize = size;
    }

    public float getTextScaleX() {
        return textScale;
    }

    public void setTextScaleX(float scale) {
        textScale = scale;
    }

    public float getTextSkewX() {
        return textSkew;
    }

    public void setTextSkewX(float skew) {
        textSkew = skew;
    }

    public float getLetterSpacing() {
        return letterSpacing;
    }

    public void setLetterSpacing(float spacing) {
        letterSpacing = spacing;
    }

    public void setTextLocale(java.util.Locale locale) {
    }

    public java.util.Locale getTextLocale() {
        return java.util.Locale.getDefault();
    }

    public void setFontFeatureSettings(String settings) {
    }

    public boolean setFontVariationSettings(String settings) {
        return false;
    }

    public float ascent() {
        return -uno.Letters.ascent(font(), pixelSize());
    }

    public float descent() {
        return uno.Letters.height(font(), pixelSize()) + ascent();
    }

    public float getFontSpacing() {
        return uno.Letters.height(font(), pixelSize());
    }

    public float getFontMetrics(FontMetrics metrics) {
        if (metrics != null) {
            metrics.ascent = ascent();
            metrics.top = metrics.ascent;
            metrics.descent = descent();
            metrics.bottom = metrics.descent;
        }
        return getFontSpacing();
    }

    public FontMetrics getFontMetrics() {
        FontMetrics metrics = new FontMetrics();
        getFontMetrics(metrics);
        return metrics;
    }

    public int getFontMetricsInt(FontMetricsInt metrics) {
        if (metrics != null) {
            metrics.ascent = (int) ascent();
            metrics.top = metrics.ascent;
            metrics.descent = (int) descent();
            metrics.bottom = metrics.descent;
        }
        return (int) getFontSpacing();
    }

    public FontMetricsInt getFontMetricsInt() {
        FontMetricsInt metrics = new FontMetricsInt();
        getFontMetricsInt(metrics);
        return metrics;
    }

    public float measureText(String text) {
        return measureText(text, 0, text.length());
    }

    public float measureText(String text, int start, int end) {
        float width = uno.Letters.width(text, start, end, font(), pixelSize());
        return (width + letterSpacing * textSize * (end - start)) * textScale;
    }

    public float measureText(CharSequence text, int start, int end) {
        return measureText(text.toString(), start, end);
    }

    public float measureText(char[] text, int start, int count) {
        return measureText(new String(text, start, count));
    }

    /** Fills in how wide each letter is. */
    public void getAdvances(String text, int start, int end, float[] widths, int place) {
        uno.Letters.advances(text, start, end, font(), pixelSize(), widths, place);
        if (letterSpacing != 0 || textScale != 1) {
            for (int i = 0; i < end - start; i++) {
                widths[place + i] = (widths[place + i] + letterSpacing * textSize) * textScale;
            }
        }
    }

    public int getTextWidths(String text, float[] widths) {
        getAdvances(text, 0, text.length(), widths, 0);
        return text.length();
    }

    public int getTextWidths(CharSequence text, int start, int end, float[] widths) {
        getAdvances(text.toString(), start, end, widths, 0);
        return end - start;
    }

    public int breakText(String text, boolean isForward, float room, float[] measured) {
        return breakText(text, 0, text.length(), isForward, room, measured);
    }

    public int breakText(CharSequence text, int start, int end, boolean isForward, float room, float[] measured) {
        float[] widths = new float[end - start];
        getAdvances(text.toString(), start, end, widths, 0);
        float sum = 0;
        int count = 0;
        while (count < widths.length) {
            float next = widths[isForward ? count : widths.length - 1 - count];
            if (sum + next > room) {
                break;
            }
            sum += next;
            count++;
        }
        if (measured != null) {
            measured[0] = sum;
        }
        return count;
    }

    public void getTextBounds(String text, int start, int end, Rect bounds) {
        int size = pixelSize();
        boolean isLow = false;
        boolean isHigh = false;
        for (int i = start; i < end; i++) {
            char letter = text.charAt(i);
            isLow |= "gjpqy,;()[]{}|Q_".indexOf(letter) >= 0;
            isHigh |= !(letter >= 'a' && letter <= 'z' && "bdfhiklt".indexOf(letter) < 0) && ".,_".indexOf(letter) < 0;
        }
        int height = Math.round(size * (isHigh ? 0.72f : 0.53f));
        bounds.set(0, end > start ? -height : 0, Math.round(measureText(text, start, end)),
                isLow ? Math.round(size * 0.21f) : 0);
    }

    public void getTextBounds(CharSequence text, int start, int end, Rect bounds) {
        getTextBounds(text.toString(), start, end, bounds);
    }

    public void getTextBounds(char[] text, int start, int count, Rect bounds) {
        getTextBounds(new String(text, start, count), 0, count, bounds);
    }

    public boolean hasGlyph(String text) {
        return true;
    }

    public boolean getFillPath(Path from, Path to) {
        to.set(from);
        return style != Style.STROKE;
    }
}
