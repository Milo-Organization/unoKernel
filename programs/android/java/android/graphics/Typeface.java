package android.graphics;

public class Typeface {
    public static final int NORMAL = 0;
    public static final int BOLD = 1;
    public static final int ITALIC = 2;
    public static final int BOLD_ITALIC = 3;

    public static final Typeface DEFAULT = new Typeface(0);
    public static final Typeface DEFAULT_BOLD = new Typeface(1);
    public static final Typeface SANS_SERIF = DEFAULT;
    public static final Typeface SERIF = DEFAULT;
    public static final Typeface MONOSPACE = new Typeface(4);

    /** 1 for bold, 2 for slanted, 4 for mono and 8 for medium. */
    final int font;

    private Typeface(int font) {
        this.font = font;
    }

    public static Typeface defaultFromStyle(int style) {
        return create(DEFAULT, style);
    }

    public static Typeface create(Typeface family, int style) {
        int font = family == null ? 0 : family.font;
        int result = font & 4 | style & 3 | ((style & 1) == 0 ? font & 8 : 0);
        return result == font ? family == null ? DEFAULT : family : new Typeface(result);
    }

    public static Typeface create(Typeface family, int weight, boolean isItalic) {
        int bold = weight >= 600 ? 1 : weight >= 500 ? 8 : 0;
        return new Typeface((family == null ? 0 : family.font & 4) | bold | (isItalic ? 2 : 0));
    }

    public static Typeface create(String family, int style) {
        String name = family == null ? "" : family;
        Typeface base = name.contains("mono") ? MONOSPACE : name.contains("medium") ? new Typeface(8)
                : name.contains("black") || name.contains("bold") ? DEFAULT_BOLD : DEFAULT;
        return create(base, base.font & 3 | style);
    }

    /** Fonts of apps do not work yet, so they look like the one of the system. */
    public static Typeface createFromAsset(android.content.res.AssetManager assets, String path) {
        return create(path.toLowerCase(), 0);
    }

    public static Typeface createFromFile(String path) {
        return DEFAULT;
    }

    public static Typeface createFromFile(java.io.File file) {
        return DEFAULT;
    }

    public final boolean isBold() {
        return (font & 1) != 0;
    }

    public final boolean isItalic() {
        return (font & 2) != 0;
    }

    public int getStyle() {
        return font & 3;
    }

    public int getWeight() {
        return isBold() ? 700 : (font & 8) != 0 ? 500 : 400;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Typeface && ((Typeface) other).font == font;
    }

    @Override
    public int hashCode() {
        return font;
    }
}
