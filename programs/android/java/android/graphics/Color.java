package android.graphics;

public class Color {
    public static final int BLACK = 0xFF000000;
    public static final int DKGRAY = 0xFF444444;
    public static final int GRAY = 0xFF888888;
    public static final int LTGRAY = 0xFFCCCCCC;
    public static final int WHITE = 0xFFFFFFFF;
    public static final int RED = 0xFFFF0000;
    public static final int GREEN = 0xFF00FF00;
    public static final int BLUE = 0xFF0000FF;
    public static final int YELLOW = 0xFFFFFF00;
    public static final int CYAN = 0xFF00FFFF;
    public static final int MAGENTA = 0xFFFF00FF;
    public static final int TRANSPARENT = 0;

    private static final String[] NAMES = {"black", "darkgray", "gray", "lightgray", "white", "red", "green", "blue",
        "yellow", "cyan", "magenta", "aqua", "fuchsia", "darkgrey", "grey", "lightgrey", "lime", "maroon", "navy",
        "olive", "purple", "silver", "teal"};
    private static final int[] VALUES = {BLACK, DKGRAY, GRAY, LTGRAY, WHITE, RED, GREEN, BLUE, YELLOW, CYAN, MAGENTA,
        CYAN, MAGENTA, DKGRAY, GRAY, LTGRAY, GREEN, 0xFF800000, 0xFF000080, 0xFF808000, 0xFF800080, 0xFFC0C0C0,
        0xFF008080};

    private final int color;

    public Color() {
        this(0);
    }

    private Color(int color) {
        this.color = color;
    }

    public static Color valueOf(int color) {
        return new Color(color);
    }

    public static Color valueOf(float red, float green, float blue) {
        return new Color(rgb(red, green, blue));
    }

    public static Color valueOf(float red, float green, float blue, float alpha) {
        return new Color(argb(alpha, red, green, blue));
    }

    public int toArgb() {
        return color;
    }

    public float red() {
        return red(color) / 255f;
    }

    public float green() {
        return green(color) / 255f;
    }

    public float blue() {
        return blue(color) / 255f;
    }

    public float alpha() {
        return alpha(color) / 255f;
    }

    public static int alpha(int color) {
        return color >>> 24;
    }

    public static int red(int color) {
        return color >> 16 & 0xFF;
    }

    public static int green(int color) {
        return color >> 8 & 0xFF;
    }

    public static int blue(int color) {
        return color & 0xFF;
    }

    public static int rgb(int red, int green, int blue) {
        return 0xFF000000 | red << 16 | green << 8 | blue;
    }

    public static int argb(int alpha, int red, int green, int blue) {
        return alpha << 24 | red << 16 | green << 8 | blue;
    }

    private static int whole(float part) {
        return (int) (part * 255 + 0.5f);
    }

    public static int rgb(float red, float green, float blue) {
        return argb(1, red, green, blue);
    }

    public static int argb(float alpha, float red, float green, float blue) {
        return whole(alpha) << 24 | whole(red) << 16 | whole(green) << 8 | whole(blue);
    }

    public static float luminance(int color) {
        double sum = 0;
        double[] shares = {0.2126, 0.7152, 0.0722};
        for (int i = 0; i < 3; i++) {
            double part = (color >> 16 - 8 * i & 0xFF) / 255.0;
            sum += shares[i] * (part <= 0.04045 ? part / 12.92 : Math.pow((part + 0.055) / 1.055, 2.4));
        }
        return (float) sum;
    }

    public static int parseColor(String text) {
        if (text.startsWith("#")) {
            long color = Long.parseLong(text.substring(1), 16);
            if (text.length() == 7) {
                return (int) color | 0xFF000000;
            }
            if (text.length() == 9) {
                return (int) color;
            }
        }
        for (int i = 0; i < NAMES.length; i++) {
            if (NAMES[i].equalsIgnoreCase(text)) {
                return VALUES[i];
            }
        }
        throw new IllegalArgumentException("Unknown color");
    }

    public static void RGBToHSV(int red, int green, int blue, float[] hsv) {
        int most = Math.max(red, Math.max(green, blue));
        int least = Math.min(red, Math.min(green, blue));
        float range = most - least;
        hsv[2] = most / 255f;
        hsv[1] = most == 0 ? 0 : range / most;
        float hue = 0;
        if (range > 0) {
            hue = red == most ? (green - blue) / range : green == most ? 2 + (blue - red) / range
                    : 4 + (red - green) / range;
        }
        hsv[0] = hue < 0 ? hue * 60 + 360 : hue * 60;
    }

    public static void colorToHSV(int color, float[] hsv) {
        RGBToHSV(red(color), green(color), blue(color), hsv);
    }

    public static int HSVToColor(float[] hsv) {
        return HSVToColor(255, hsv);
    }

    public static int HSVToColor(int alpha, float[] hsv) {
        float hue = (hsv[0] % 360 + 360) % 360 / 60;
        float strength = Math.max(0, Math.min(1, hsv[1]));
        float value = Math.max(0, Math.min(1, hsv[2]));
        int part = (int) hue;
        float rest = hue - part;
        float low = value * (1 - strength);
        float down = value * (1 - strength * rest);
        float up = value * (1 - strength * (1 - rest));
        float[][] all = {{value, up, low}, {down, value, low}, {low, value, up}, {low, down, value}, {up, low, value},
            {value, low, down}};
        float[] rgb = all[part % 6];
        return argb(alpha / 255f, rgb[0], rgb[1], rgb[2]);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Color && ((Color) other).color == color;
    }

    @Override
    public int hashCode() {
        return color;
    }
}
