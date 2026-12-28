package android.graphics;

import android.content.res.Resources;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

public class BitmapFactory {
    public static class Options {
        public Bitmap inBitmap;
        public boolean inMutable;
        public boolean inJustDecodeBounds;
        public int inSampleSize;
        public Bitmap.Config inPreferredConfig = Bitmap.Config.ARGB_8888;
        public boolean inDither;
        public int inDensity;
        public int inTargetDensity;
        public int inScreenDensity;
        public boolean inScaled = true;
        public boolean inPurgeable;
        public boolean inInputShareable;
        public boolean inPremultiplied = true;
        public boolean inPreferQualityOverSpeed;
        public int outWidth;
        public int outHeight;
        public String outMimeType;
        public Bitmap.Config outConfig;
        public byte[] inTempStorage;
        public boolean mCancel;
    }

    public static Bitmap decodeByteArray(byte[] data, int start, int count) {
        return decodeByteArray(data, start, count, null);
    }

    public static Bitmap decodeByteArray(byte[] data, int start, int count, Options options) {
        byte[] file = start == 0 && count == data.length ? data : java.util.Arrays.copyOfRange(data, start,
                start + count);
        boolean onlySize = options != null && options.inJustDecodeBounds;
        int[] picture = uno.Picture.read(file, onlySize);
        if (picture == null) {
            if (options != null) {
                options.outWidth = -1;
                options.outHeight = -1;
            }
            return null;
        }
        int width = picture[0];
        int height = picture[1];
        float scale = 1;
        if (options != null) {
            options.outMimeType = "image/png";
            options.outConfig = Bitmap.Config.ARGB_8888;
            scale = options.inSampleSize > 1 ? 1f / options.inSampleSize : 1;
            if (options.inScaled && options.inDensity > 0 && options.inTargetDensity > 0) {
                scale *= options.inTargetDensity / (float) options.inDensity;
            }
            options.outWidth = Math.max(1, Math.round(width * scale));
            options.outHeight = Math.max(1, Math.round(height * scale));
            if (onlySize) {
                return null;
            }
        }
        Bitmap bitmap = new Bitmap(width, height, java.util.Arrays.copyOfRange(picture, 2, picture.length),
                options != null && options.inMutable);
        boolean hasAlpha = false;
        for (int i = 0; i < bitmap.pixels.length && !hasAlpha; i++) {
            hasAlpha = bitmap.pixels[i] >>> 24 != 255;
        }
        bitmap.setHasAlpha(hasAlpha);
        return scale == 1 ? bitmap : Bitmap.createScaledBitmap(bitmap, options.outWidth, options.outHeight, true);
    }

    public static Bitmap decodeStream(InputStream stream) {
        return decodeStream(stream, null, null);
    }

    public static Bitmap decodeStream(InputStream stream, Rect padding, Options options) {
        if (stream == null) {
            return null;
        }
        try {
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            for (int count = stream.read(buffer); count >= 0; count = stream.read(buffer)) {
                all.write(buffer, 0, count);
            }
            return decodeByteArray(all.toByteArray(), 0, all.size(), options);
        } catch (IOException error) {
            return null;
        }
    }

    public static Bitmap decodeFile(String path) {
        return decodeFile(path, null);
    }

    public static Bitmap decodeFile(String path, Options options) {
        try (InputStream stream = new java.io.FileInputStream(path)) {
            return decodeStream(stream, null, options);
        } catch (IOException error) {
            return null;
        }
    }

    public static Bitmap decodeResource(Resources resources, int id) {
        return decodeResource(resources, id, null);
    }

    public static Bitmap decodeResource(Resources resources, int id, Options options) {
        android.util.TypedValue value = new android.util.TypedValue();
        try (InputStream stream = resources.openRawResource(id, value)) {
            if (options == null) {
                options = new Options();
            }
            if (options.inDensity == 0) {
                options.inDensity = value.density == 0 ? 160 : value.density >= 0xFFFE ? 0 : value.density;
            }
            if (options.inTargetDensity == 0) {
                options.inTargetDensity = resources.getDisplayMetrics().densityDpi;
            }
            return decodeStream(stream, null, options);
        } catch (IOException error) {
            return null;
        }
    }
}
