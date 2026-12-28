package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import android.graphics.Shader;
import android.graphics.drawable.shapes.Shape;

public class ShapeDrawable extends Drawable {
    public abstract static class ShaderFactory {
        public abstract Shader resize(int width, int height);
    }

    private Shape shape;
    private Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private Rect padding;
    private int width;
    private int height;
    private int alpha = 255;
    private ShaderFactory factory;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;

    public ShapeDrawable() {
    }

    public ShapeDrawable(Shape shape) {
        this.shape = shape;
    }

    @Override
    protected Drawable copy() {
        ShapeDrawable copy = (ShapeDrawable) super.copy();
        copy.paint = new Paint(paint);
        try {
            copy.shape = shape == null ? null : shape.clone();
        } catch (CloneNotSupportedException error) {
            copy.shape = shape;
        }
        return copy;
    }

    public Shape getShape() {
        return shape;
    }

    public void setShape(Shape shape) {
        this.shape = shape;
        onBoundsChange(getBounds());
        invalidateSelf();
    }

    public Paint getPaint() {
        return paint;
    }

    public void setShaderFactory(ShaderFactory factory) {
        this.factory = factory;
    }

    public ShaderFactory getShaderFactory() {
        return factory;
    }

    public void setPadding(int left, int top, int right, int bottom) {
        padding = new Rect(left, top, right, bottom);
        invalidateSelf();
    }

    public void setPadding(Rect padding) {
        this.padding = padding == null ? null : new Rect(padding);
        invalidateSelf();
    }

    public void setIntrinsicWidth(int width) {
        this.width = width;
        invalidateSelf();
    }

    public void setIntrinsicHeight(int height) {
        this.height = height;
        invalidateSelf();
    }

    @Override
    public int getIntrinsicWidth() {
        return width;
    }

    @Override
    public int getIntrinsicHeight() {
        return height;
    }

    @Override
    public boolean getPadding(Rect result) {
        if (padding == null) {
            return super.getPadding(result);
        }
        result.set(padding);
        return true;
    }

    protected void onDraw(Shape shape, Canvas canvas, Paint paint) {
        shape.draw(canvas, paint);
    }

    @Override
    public void draw(Canvas canvas) {
        Rect bounds = getBounds();
        int old = paint.getAlpha();
        ColorFilter filter = paint.getColorFilter();
        paint.setAlpha(old * (alpha + (alpha >> 7)) >> 8);
        if (filter == null) {
            paint.setColorFilter(tint(tint, tintMode, getState()));
        }
        if (shape == null) {
            canvas.drawRect(bounds, paint);
        } else {
            canvas.save();
            canvas.translate(bounds.left, bounds.top);
            onDraw(shape, canvas, paint);
            canvas.restore();
        }
        paint.setAlpha(old);
        paint.setColorFilter(filter);
    }

    @Override
    protected void onBoundsChange(Rect bounds) {
        if (shape != null) {
            shape.resize(bounds.width(), bounds.height());
        }
        if (factory != null) {
            paint.setShader(factory.resize(bounds.width(), bounds.height()));
        }
    }

    @Override
    public void setAlpha(int alpha) {
        this.alpha = alpha;
        invalidateSelf();
    }

    @Override
    public int getAlpha() {
        return alpha;
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        paint.setColorFilter(filter);
        invalidateSelf();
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
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }

    @Override
    public void getOutline(Outline outline) {
        if (shape != null) {
            shape.getOutline(outline);
            outline.offset(getBounds().left, getBounds().top);
            outline.setAlpha(paint.getAlpha() / 255f);
        }
    }
}
