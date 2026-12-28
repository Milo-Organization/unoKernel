package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Matrix;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import android.graphics.Shader;
import android.util.AttributeSet;
import android.util.DisplayMetrics;
import android.view.Gravity;
import java.io.IOException;
import java.io.InputStream;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class BitmapDrawable extends Drawable {
    private Bitmap bitmap;
    private Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG | Paint.DITHER_FLAG);
    private int gravity = Gravity.FILL;
    private int density = 160;
    private Shader.TileMode tileX;
    private Shader.TileMode tileY;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;
    private ColorFilter filter;
    private boolean isMirrored;

    public BitmapDrawable() {
    }

    public BitmapDrawable(Bitmap bitmap) {
        this(null, bitmap);
    }

    public BitmapDrawable(Resources resources) {
        this(resources, (Bitmap) null);
    }

    public BitmapDrawable(Resources resources, Bitmap bitmap) {
        this.bitmap = bitmap;
        density = resources != null ? resources.getDisplayMetrics().densityDpi : bitmap != null
                && bitmap.getDensity() > 0 ? bitmap.getDensity() : 160;
    }

    public BitmapDrawable(String path) {
        this(null, BitmapFactory.decodeFile(path));
    }

    public BitmapDrawable(Resources resources, String path) {
        this(resources, BitmapFactory.decodeFile(path));
    }

    public BitmapDrawable(Resources resources, InputStream stream) {
        this(resources, BitmapFactory.decodeStream(stream));
    }

    @Override
    protected Drawable copy() {
        BitmapDrawable copy = (BitmapDrawable) super.copy();
        copy.paint = new Paint(paint);
        return copy;
    }

    public final Bitmap getBitmap() {
        return bitmap;
    }

    public void setBitmap(Bitmap bitmap) {
        this.bitmap = bitmap;
        paint.setShader(null);
        invalidateSelf();
    }

    public final Paint getPaint() {
        return paint;
    }

    public void setTargetDensity(int density) {
        this.density = density;
        invalidateSelf();
    }

    public void setTargetDensity(DisplayMetrics metrics) {
        setTargetDensity(metrics.densityDpi);
    }

    public void setTargetDensity(Canvas canvas) {
        setTargetDensity(canvas.getDensity());
    }

    public int getGravity() {
        return gravity;
    }

    public void setGravity(int gravity) {
        this.gravity = gravity;
        invalidateSelf();
    }

    public void setAntiAlias(boolean isOn) {
        paint.setAntiAlias(isOn);
    }

    public Shader.TileMode getTileModeX() {
        return tileX;
    }

    public Shader.TileMode getTileModeY() {
        return tileY;
    }

    public void setTileModeX(Shader.TileMode mode) {
        setTileModeXY(mode, tileY);
    }

    public final void setTileModeY(Shader.TileMode mode) {
        setTileModeXY(tileX, mode);
    }

    public void setTileModeXY(Shader.TileMode x, Shader.TileMode y) {
        tileX = x;
        tileY = y;
        paint.setShader(null);
        invalidateSelf();
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.src,
            android.R.attr.gravity, android.R.attr.tileMode, android.R.attr.tileModeX, android.R.attr.tileModeY,
            android.R.attr.tint, android.R.attr.tintMode, android.R.attr.alpha, android.R.attr.autoMirrored,
            android.R.attr.antialias, android.R.attr.filter});
        Drawable source = values.getDrawable(0);
        if (source instanceof BitmapDrawable) {
            bitmap = ((BitmapDrawable) source).bitmap;
        } else if (source != null) {
            bitmap = Bitmap.createBitmap(Math.max(1, source.getIntrinsicWidth()), Math.max(1,
                    source.getIntrinsicHeight()), Bitmap.Config.ARGB_8888);
            source.setBounds(0, 0, bitmap.getWidth(), bitmap.getHeight());
            source.draw(new Canvas(bitmap));
        }
        density = resources.getDisplayMetrics().densityDpi;
        gravity = values.getInt(1, Gravity.FILL);
        int both = values.getInt(2, -2);
        tileX = tile(values.getInt(3, both));
        tileY = tile(values.getInt(4, both));
        tint = values.getColorStateList(5);
        tintMode = tintMode(values.getInt(6, -1));
        paint.setAlpha(Math.round(values.getFloat(7, 1) * 255));
        isMirrored = values.getBoolean(8, false);
        paint.setAntiAlias(values.getBoolean(9, false));
        paint.setFilterBitmap(values.getBoolean(10, true));
        values.recycle();
    }

    private static Shader.TileMode tile(int number) {
        return number < 0 ? null : Shader.TileMode.values()[number];
    }

    @Override
    public void draw(Canvas canvas) {
        if (bitmap == null) {
            return;
        }
        Rect bounds = getBounds();
        paint.setColorFilter(filter == null ? tint(tint, tintMode, getState()) : filter);
        if (tileX != null || tileY != null) {
            if (paint.getShader() == null) {
                paint.setShader(new BitmapShader(bitmap, tileX == null ? Shader.TileMode.CLAMP : tileX, tileY == null
                        ? Shader.TileMode.CLAMP : tileY));
            }
            Matrix matrix = new Matrix();
            matrix.setTranslate(bounds.left, bounds.top);
            paint.getShader().setLocalMatrix(matrix);
            canvas.drawRect(bounds, paint);
            return;
        }
        Rect place = new Rect();
        Gravity.apply(gravity, getIntrinsicWidth(), getIntrinsicHeight(), bounds, place, getLayoutDirection());
        if (isMirrored && getLayoutDirection() == 1) {
            canvas.save();
            canvas.scale(-1, 1, bounds.exactCenterX(), 0);
            canvas.drawBitmap(bitmap, null, place, paint);
            canvas.restore();
        } else {
            canvas.drawBitmap(bitmap, null, place, paint);
        }
    }

    @Override
    public void setAlpha(int alpha) {
        paint.setAlpha(alpha);
        invalidateSelf();
    }

    @Override
    public int getAlpha() {
        return paint.getAlpha();
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        this.filter = filter;
        invalidateSelf();
    }

    @Override
    public ColorFilter getColorFilter() {
        return filter;
    }

    @Override
    public void setTintList(ColorStateList colors) {
        tint = colors;
        invalidateSelf();
    }

    @Override
    public void setTintMode(PorterDuff.Mode mode) {
        tintMode = mode;
        invalidateSelf();
    }

    @Override
    public void setFilterBitmap(boolean isOn) {
        paint.setFilterBitmap(isOn);
        invalidateSelf();
    }

    @Override
    public void setAutoMirrored(boolean isOn) {
        isMirrored = isOn;
        invalidateSelf();
    }

    @Override
    public final boolean isAutoMirrored() {
        return isMirrored;
    }

    @Override
    public boolean isStateful() {
        return tint != null && tint.isStateful();
    }

    @Override
    protected boolean onStateChange(int[] states) {
        if (isStateful()) {
            invalidateSelf();
            return true;
        }
        return false;
    }

    @Override
    public int getIntrinsicWidth() {
        return bitmap == null ? -1 : bitmap.getScaledWidth(density);
    }

    @Override
    public int getIntrinsicHeight() {
        return bitmap == null ? -1 : bitmap.getScaledHeight(density);
    }

    @Override
    public int getOpacity() {
        return bitmap == null || bitmap.hasAlpha() || gravity != Gravity.FILL || paint.getAlpha() < 255
                ? PixelFormat.TRANSLUCENT : PixelFormat.OPAQUE;
    }

    @Override
    public void getOutline(Outline outline) {
        super.getOutline(outline);
        outline.setAlpha(getOpacity() == PixelFormat.OPAQUE ? 1 : 0);
    }
}
