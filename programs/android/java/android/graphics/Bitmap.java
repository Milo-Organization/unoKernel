package android.graphics;

import java.util.Arrays;

public final class Bitmap implements android.os.Parcelable {
    public static final int DENSITY_NONE = 0;

    public enum Config {
        ALPHA_8, RGB_565, ARGB_4444, ARGB_8888, RGBA_F16, HARDWARE
    }

    public enum CompressFormat {
        JPEG, PNG, WEBP, WEBP_LOSSY, WEBP_LOSSLESS
    }

    final int width;
    final int height;
    /** Colors that are multiplied with their alpha. */
    int[] pixels;
    /** The same, half as large. It helps when the picture gets a lot smaller. */
    private Bitmap half;
    private Config config;
    private boolean hasAlpha = true;
    private final boolean isMutable;
    private boolean isRecycled;
    private int density = 160;
    private int version;

    Bitmap(int width, int height, int[] pixels, boolean isMutable) {
        this.width = width;
        this.height = height;
        this.pixels = pixels;
        this.isMutable = isMutable;
        config = Config.ARGB_8888;
    }

    /** For the window, which has nothing below it. */
    public static Bitmap createScreen(int width, int height) {
        Bitmap bitmap = new Bitmap(width, height, new int[width * height], true);
        bitmap.hasAlpha = false;
        bitmap.isScreen = true;
        return bitmap;
    }

    boolean isScreen;

    public int[] screenPixels() {
        return pixels;
    }

    public static Bitmap createBitmap(int width, int height, Config config) {
        if (width <= 0 || height <= 0) {
            throw new IllegalArgumentException("width and height must be > 0");
        }
        Bitmap bitmap = new Bitmap(width, height, new int[width * height], true);
        bitmap.config = config;
        if (config == Config.RGB_565) {
            bitmap.hasAlpha = false;
            Arrays.fill(bitmap.pixels, Color.BLACK);
        }
        return bitmap;
    }

    public static Bitmap createBitmap(int width, int height, Config config, boolean hasAlpha) {
        Bitmap bitmap = createBitmap(width, height, config);
        bitmap.hasAlpha = hasAlpha;
        return bitmap;
    }

    public static Bitmap createBitmap(android.util.DisplayMetrics metrics, int width, int height, Config config) {
        return createBitmap(width, height, config);
    }

    public static Bitmap createBitmap(int[] colors, int width, int height, Config config) {
        return createBitmap(colors, 0, width, width, height, config);
    }

    public static Bitmap createBitmap(int[] colors, int start, int stride, int width, int height, Config config) {
        Bitmap bitmap = createBitmap(width, height, config);
        bitmap.setPixels(colors, start, stride, 0, 0, width, height);
        return bitmap;
    }

    public static Bitmap createBitmap(Bitmap from) {
        return createBitmap(from, 0, 0, from.width, from.height);
    }

    public static Bitmap createBitmap(Bitmap from, int x, int y, int width, int height) {
        return createBitmap(from, x, y, width, height, null, false);
    }

    public static Bitmap createBitmap(Bitmap from, int x, int y, int width, int height, Matrix matrix,
            boolean isSmooth) {
        if (x < 0 || y < 0 || width <= 0 || height <= 0 || x + width > from.width || y + height > from.height) {
            throw new IllegalArgumentException("the part is not in the picture");
        }
        if (matrix == null || matrix.isIdentity()) {
            Bitmap bitmap = createBitmap(width, height, from.config);
            bitmap.hasAlpha = from.hasAlpha;
            for (int row = 0; row < height; row++) {
                System.arraycopy(from.pixels, (y + row) * from.width + x, bitmap.pixels, row * width, width);
            }
            return bitmap;
        }
        RectF area = new RectF(0, 0, width, height);
        matrix.mapRect(area);
        Bitmap bitmap = createBitmap(Math.max(1, Math.round(area.width())), Math.max(1, Math.round(area.height())),
                Config.ARGB_8888);
        Canvas canvas = new Canvas(bitmap);
        canvas.translate(-area.left, -area.top);
        canvas.concat(matrix);
        Paint paint = new Paint(isSmooth ? Paint.FILTER_BITMAP_FLAG : 0);
        canvas.drawBitmap(from, new Rect(x, y, x + width, y + height), new Rect(0, 0, width, height), paint);
        return bitmap;
    }

    public static Bitmap createScaledBitmap(Bitmap from, int width, int height, boolean isSmooth) {
        if (width == from.width && height == from.height) {
            return from;
        }
        Bitmap bitmap = createBitmap(width, height, Config.ARGB_8888);
        bitmap.hasAlpha = from.hasAlpha;
        new Canvas(bitmap).drawBitmap(from, null, new Rect(0, 0, width, height),
                new Paint(isSmooth ? Paint.FILTER_BITMAP_FLAG : 0));
        return bitmap;
    }

    /** This picture or a smaller one, for drawing it at a size. */
    Bitmap near(float scale) {
        Bitmap result = this;
        while (scale < 0.55f && result.width > 1 && result.height > 1) {
            if (result.half == null || result.half.version != result.version) {
                int[] smaller = new int[(result.width / 2) * (result.height / 2)];
                uno.Raster.halve(result.pixels, result.width, result.height, smaller);
                result.half = new Bitmap(result.width / 2, result.height / 2, smaller, false);
                result.half.version = result.version;
            }
            result = result.half;
            scale *= 2;
        }
        return result;
    }

    /** Someone has changed the pixels. */
    public void change() {
        version++;
    }

    private void check(int x, int y) {
        if (isRecycled) {
            throw new IllegalStateException("Can't use a recycled bitmap");
        }
        if (x < 0 || y < 0 || x >= width || y >= height) {
            throw new IllegalArgumentException("x, y must be in the bitmap");
        }
    }

    public int getWidth() {
        return width;
    }

    public int getHeight() {
        return height;
    }

    public int getScaledWidth(int density) {
        return width;
    }

    public int getScaledHeight(int density) {
        return height;
    }

    public int getScaledWidth(android.util.DisplayMetrics metrics) {
        return width;
    }

    public int getScaledHeight(android.util.DisplayMetrics metrics) {
        return height;
    }

    public int getScaledWidth(Canvas canvas) {
        return width;
    }

    public int getScaledHeight(Canvas canvas) {
        return height;
    }

    public Config getConfig() {
        return config;
    }

    public int getDensity() {
        return density;
    }

    public void setDensity(int density) {
        this.density = density;
    }

    public boolean isMutable() {
        return isMutable;
    }

    public boolean hasAlpha() {
        return hasAlpha;
    }

    public void setHasAlpha(boolean hasAlpha) {
        this.hasAlpha = hasAlpha;
    }

    public boolean isPremultiplied() {
        return hasAlpha;
    }

    public void setPremultiplied(boolean isPremultiplied) {
    }

    public boolean isRecycled() {
        return isRecycled;
    }

    public void recycle() {
        isRecycled = true;
        pixels = new int[0];
        half = null;
    }

    public void prepareToDraw() {
    }

    public int getGenerationId() {
        return version;
    }

    public int getRowBytes() {
        return width * 4;
    }

    public int getByteCount() {
        return width * height * 4;
    }

    public int getAllocationByteCount() {
        return getByteCount();
    }

    private static int divided(int color) {
        int alpha = color >>> 24;
        if (alpha == 0 || alpha == 255) {
            return color;
        }
        int red = Math.min(255, ((color >> 16 & 0xFF) * 255 + alpha / 2) / alpha);
        int green = Math.min(255, ((color >> 8 & 0xFF) * 255 + alpha / 2) / alpha);
        int blue = Math.min(255, ((color & 0xFF) * 255 + alpha / 2) / alpha);
        return Color.argb(alpha, red, green, blue);
    }

    private static int multiplied(int color) {
        int alpha = color >>> 24;
        if (alpha == 255) {
            return color;
        }
        int red = ((color >> 16 & 0xFF) * alpha + 127) / 255;
        int green = ((color >> 8 & 0xFF) * alpha + 127) / 255;
        int blue = ((color & 0xFF) * alpha + 127) / 255;
        return Color.argb(alpha, red, green, blue);
    }

    public int getPixel(int x, int y) {
        check(x, y);
        return divided(pixels[y * width + x]);
    }

    public Color getColor(int x, int y) {
        return Color.valueOf(getPixel(x, y));
    }

    public void setPixel(int x, int y, int color) {
        check(x, y);
        if (!isMutable) {
            throw new IllegalStateException();
        }
        pixels[y * width + x] = hasAlpha ? multiplied(color) : color | 0xFF000000;
        version++;
    }

    public void getPixels(int[] result, int start, int stride, int x, int y, int width, int height) {
        if (width == 0 || height == 0) {
            return;
        }
        check(x, y);
        check(x + width - 1, y + height - 1);
        for (int row = 0; row < height; row++) {
            int from = (y + row) * this.width + x;
            int to = start + row * stride;
            for (int i = 0; i < width; i++) {
                int color = pixels[from + i];
                result[to + i] = color >>> 24 == 255 ? color : divided(color);
            }
        }
    }

    public void setPixels(int[] colors, int start, int stride, int x, int y, int width, int height) {
        if (width == 0 || height == 0) {
            return;
        }
        check(x, y);
        check(x + width - 1, y + height - 1);
        for (int row = 0; row < height; row++) {
            int from = start + row * stride;
            int to = (y + row) * this.width + x;
            for (int i = 0; i < width; i++) {
                int color = colors[from + i];
                pixels[to + i] = color >>> 24 == 255 ? color : hasAlpha ? multiplied(color) : color | 0xFF000000;
            }
        }
        version++;
    }

    public void eraseColor(int color) {
        Arrays.fill(pixels, hasAlpha ? multiplied(color) : color | 0xFF000000);
        version++;
    }

    public Bitmap copy(Config config, boolean isMutable) {
        Bitmap bitmap = new Bitmap(width, height, pixels.clone(), isMutable);
        bitmap.config = config;
        bitmap.hasAlpha = hasAlpha;
        return bitmap;
    }

    public Bitmap extractAlpha() {
        Bitmap bitmap = createBitmap(width, height, Config.ALPHA_8);
        for (int i = 0; i < pixels.length; i++) {
            bitmap.pixels[i] = pixels[i] & 0xFF000000;
        }
        return bitmap;
    }

    public boolean sameAs(Bitmap other) {
        return other != null && other.width == width && other.height == height && Arrays.equals(other.pixels, pixels);
    }

    /** Always writes PNG, without making it small. */
    public boolean compress(CompressFormat format, int quality, java.io.OutputStream stream) {
        try {
            uno.PngWriter.write(this, stream);
            return true;
        } catch (java.io.IOException error) {
            return false;
        }
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(android.os.Parcel parcel, int flags) {
        parcel.writeValue(this);
    }
}
