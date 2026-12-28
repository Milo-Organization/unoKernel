package android.widget;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.TypedArray;
import android.graphics.Bitmap;
import android.graphics.BlendMode;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Matrix;
import android.graphics.PorterDuff;
import android.graphics.PorterDuffColorFilter;
import android.graphics.RectF;
import android.graphics.drawable.BitmapDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.util.AttributeSet;
import android.view.View;

public class ImageView extends View {
    public enum ScaleType {
        MATRIX, FIT_XY, FIT_START, FIT_CENTER, FIT_END, CENTER, CENTER_CROP, CENTER_INSIDE
    }

    private Drawable picture;
    private ScaleType scaleType = ScaleType.FIT_CENTER;
    private Matrix matrix = new Matrix();
    private Matrix placed;
    private int width = -1;
    private int height = -1;
    private int mostWide = Integer.MAX_VALUE;
    private int mostHigh = Integer.MAX_VALUE;
    private boolean fitsBounds;
    private boolean cropsToPadding;
    private int alpha = 255;
    private int level;
    private int[] state;
    private boolean mergesState;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;
    private ColorFilter filter;
    private boolean isBaselineBottom;
    private int baseline = -1;
    private boolean isReady;

    public ImageView(Context context) {
        this(context, null);
    }

    public ImageView(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public ImageView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public ImageView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        isReady = true;
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.src,
            android.R.attr.scaleType, android.R.attr.adjustViewBounds, android.R.attr.maxWidth,
            android.R.attr.maxHeight, android.R.attr.tint, android.R.attr.tintMode, android.R.attr.cropToPadding,
            android.R.attr.baselineAlignBottom, android.R.attr.baseline}, fromTheme,
                style);
        isBaselineBottom = values.getBoolean(8, false);
        baseline = values.getDimensionPixelSize(9, -1);
        setAdjustViewBounds(values.getBoolean(2, false));
        setMaxWidth(values.getDimensionPixelSize(3, Integer.MAX_VALUE));
        setMaxHeight(values.getDimensionPixelSize(4, Integer.MAX_VALUE));
        int type = values.getInt(1, -1);
        if (type >= 0) {
            setScaleType(ScaleType.values()[type]);
        }
        if (values.hasValue(5)) {
            tint = values.getColorStateList(5);
            tintMode = PorterDuff.Mode.SRC_ATOP;
        }
        if (values.hasValue(6)) {
            tintMode = values.hasValue(6) ? Drawable.tintMode(values.getInt(6, 3)) : tintMode;
        }
        cropsToPadding = values.getBoolean(7, false);
        Drawable drawable = values.getDrawable(0);
        values.recycle();
        if (drawable != null) {
            setImageDrawable(drawable);
        }
    }

    // ---- The picture ----

    public Drawable getDrawable() {
        return picture;
    }

    public void setImageDrawable(Drawable drawable) {
        if (picture == drawable) {
            return;
        }
        int oldWidth = width;
        int oldHeight = height;
        if (picture != null) {
            picture.setCallback(null);
            unscheduleDrawable(picture);
            if (isAttachedToWindow()) {
                picture.setVisible(false, false);
            }
        }
        picture = drawable;
        width = -1;
        height = -1;
        if (drawable != null) {
            drawable.setCallback(this);
            drawable.setLayoutDirection(getLayoutDirection());
            if (drawable.isStateful()) {
                drawable.setState(getDrawableState());
            }
            if (isAttachedToWindow()) {
                drawable.setVisible(getWindowVisibility() == VISIBLE && isShown(), true);
            }
            drawable.setLevel(level);
            width = drawable.getIntrinsicWidth();
            height = drawable.getIntrinsicHeight();
            paintPicture();
            place();
        }
        if (oldWidth != width || oldHeight != height) {
            requestLayout();
        }
        invalidate();
    }

    public void setImageResource(int id) {
        setImageDrawable(id == 0 ? null : getContext().getDrawable(id));
    }

    public void setImageBitmap(Bitmap bitmap) {
        setImageDrawable(bitmap == null ? null : new BitmapDrawable(getResources(), bitmap));
    }

    public void setImageIcon(Icon icon) {
        setImageDrawable(icon == null ? null : icon.loadDrawable(getContext()));
    }

    public void setImageURI(Uri uri) {
        if (uri == null) {
            setImageDrawable(null);
            return;
        }
        try (java.io.InputStream input = getContext().getContentResolver().openInputStream(uri)) {
            setImageDrawable(Drawable.createFromStream(input, uri.toString()));
        } catch (java.io.IOException | RuntimeException error) {
            android.util.Log.w("ImageView", "Cannot open " + uri, error);
            setImageDrawable(null);
        }
    }

    public void setImageLevel(int level) {
        this.level = level;
        if (picture != null && picture.setLevel(level)) {
            sizeChanged();
            invalidate();
        }
    }

    public void setImageState(int[] state, boolean merges) {
        this.state = state;
        mergesState = merges;
        if (picture != null) {
            refreshDrawableState();
            sizeChanged();
        }
    }

    /** The picture inside may have another size now. */
    private void sizeChanged() {
        if (picture != null && (picture.getIntrinsicWidth() != width || picture.getIntrinsicHeight() != height)) {
            width = picture.getIntrinsicWidth();
            height = picture.getIntrinsicHeight();
            place();
            requestLayout();
        }
    }

    // ---- Color ----

    private void paintPicture() {
        if (picture == null) {
            return;
        }
        if (tint != null || filter != null || alpha != 255) {
            picture = picture.mutate();
        }
        if (tint != null) {
            picture.setTintList(tint);
            if (tintMode != null) {
                picture.setTintMode(tintMode);
            }
            if (picture.isStateful()) {
                picture.setState(getDrawableState());
            }
        }
        if (filter != null) {
            picture.setColorFilter(filter);
        }
        if (alpha != 255) {
            picture.setAlpha(alpha);
        }
    }

    public void setImageTintList(ColorStateList tint) {
        this.tint = tint;
        if (tint == null && picture != null) {
            picture.setTintList(null);
        }
        paintPicture();
        invalidate();
    }

    public ColorStateList getImageTintList() {
        return tint;
    }

    public void setImageTintMode(PorterDuff.Mode mode) {
        tintMode = mode;
        paintPicture();
        invalidate();
    }

    public PorterDuff.Mode getImageTintMode() {
        return tintMode;
    }

    public void setImageTintBlendMode(BlendMode mode) {
    }

    public BlendMode getImageTintBlendMode() {
        return null;
    }

    public final void setColorFilter(int color) {
        setColorFilter(color, PorterDuff.Mode.SRC_ATOP);
    }

    public final void setColorFilter(int color, PorterDuff.Mode mode) {
        setColorFilter(new PorterDuffColorFilter(color, mode));
    }

    public final void clearColorFilter() {
        setColorFilter(null);
    }

    public void setColorFilter(ColorFilter filter) {
        if (this.filter != filter) {
            this.filter = filter;
            if (picture != null) {
                picture = picture.mutate();
                picture.setColorFilter(filter);
            }
            invalidate();
        }
    }

    public ColorFilter getColorFilter() {
        return filter;
    }

    public int getImageAlpha() {
        return alpha;
    }

    public void setImageAlpha(int alpha) {
        this.alpha = alpha & 255;
        if (picture != null) {
            picture = picture.mutate();
            picture.setAlpha(this.alpha);
        }
        invalidate();
    }

    @Deprecated
    public void setAlpha(int alpha) {
        setImageAlpha(alpha);
    }

    // ---- Size and place ----

    public void setAdjustViewBounds(boolean isOn) {
        fitsBounds = isOn;
        if (isOn) {
            setScaleType(ScaleType.FIT_CENTER);
        }
    }

    public boolean getAdjustViewBounds() {
        return fitsBounds;
    }

    public void setMaxWidth(int width) {
        mostWide = width;
    }

    public int getMaxWidth() {
        return mostWide;
    }

    public void setMaxHeight(int height) {
        mostHigh = height;
    }

    public int getMaxHeight() {
        return mostHigh;
    }

    public void setScaleType(ScaleType type) {
        if (type == null) {
            throw new NullPointerException();
        }
        if (scaleType != type) {
            scaleType = type;
            place();
            requestLayout();
            invalidate();
        }
    }

    public ScaleType getScaleType() {
        return scaleType;
    }

    public void setImageMatrix(Matrix given) {
        matrix = given == null ? new Matrix() : new Matrix(given);
        place();
        invalidate();
    }

    public Matrix getImageMatrix() {
        return placed == null ? new Matrix() : placed;
    }

    public void animateTransform(Matrix given) {
        if (given == null) {
            place();
        } else {
            placed = new Matrix(given);
            if (picture != null) {
                picture.setBounds(0, 0, Math.max(0, width), Math.max(0, height));
            }
        }
        invalidate();
    }

    public void setCropToPadding(boolean isOn) {
        cropsToPadding = isOn;
        invalidate();
    }

    public boolean getCropToPadding() {
        return cropsToPadding;
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        sizeChanged();
        int besides = getPaddingLeft() + getPaddingRight();
        int around = getPaddingTop() + getPaddingBottom();
        int wide = Math.max(0, width);
        int high = Math.max(0, height);
        int widthMode = MeasureSpec.getMode(widthSpec);
        int heightMode = MeasureSpec.getMode(heightSpec);
        boolean canWidth = fitsBounds && widthMode != MeasureSpec.EXACTLY;
        boolean canHeight = fitsBounds && heightMode != MeasureSpec.EXACTLY;
        if (wide > 0 && high > 0 && (canWidth || canHeight)) {
            float ratio = (float) wide / high;
            int resultWidth = limit(wide + besides, mostWide, widthSpec);
            int resultHeight = limit(high + around, mostHigh, heightSpec);
            float now = (float) (resultWidth - besides) / (resultHeight - around);
            if (Math.abs(now - ratio) > 0.0000001) {
                boolean isDone = false;
                if (canWidth) {
                    int next = Math.round(ratio * (resultHeight - around)) + besides;
                    if (!canHeight) {
                        resultWidth = limit(next, mostWide, widthSpec);
                    }
                    if (next <= resultWidth) {
                        resultWidth = next;
                        isDone = true;
                    }
                }
                if (!isDone && canHeight) {
                    int next = Math.round((resultWidth - besides) / ratio) + around;
                    if (!canWidth) {
                        resultHeight = limit(next, mostHigh, heightSpec);
                    }
                    if (next <= resultHeight) {
                        resultHeight = next;
                    }
                }
            }
            setMeasuredDimension(resultWidth, resultHeight);
            return;
        }
        int wantedWidth = Math.max(wide + besides, getSuggestedMinimumWidth());
        int wantedHeight = Math.max(high + around, getSuggestedMinimumHeight());
        setMeasuredDimension(resolveSizeAndState(wantedWidth, widthSpec, 0), resolveSizeAndState(wantedHeight,
                heightSpec, 0));
    }

    private static int limit(int wanted, int most, int spec) {
        int size = MeasureSpec.getSize(spec);
        switch (MeasureSpec.getMode(spec)) {
            case MeasureSpec.EXACTLY:
                return size;
            case MeasureSpec.AT_MOST:
                return Math.min(Math.min(wanted, size), most);
            default:
                return Math.min(wanted, most);
        }
    }

    @Override
    protected boolean setFrame(int left, int top, int right, int bottom) {
        boolean isChanged = super.setFrame(left, top, right, bottom);
        place();
        return isChanged;
    }

    @Override
    public void setPadding(int left, int top, int right, int bottom) {
        super.setPadding(left, top, right, bottom);
        if (isReady) {
            place();
        }
    }

    /** Works out where the picture goes. */
    private void place() {
        if (picture == null || !isReady) {
            return;
        }
        int roomWidth = getWidth() - getPaddingLeft() - getPaddingRight();
        int roomHeight = getHeight() - getPaddingTop() - getPaddingBottom();
        if (width <= 0 || height <= 0 || scaleType == ScaleType.FIT_XY) {
            picture.setBounds(0, 0, Math.max(0, roomWidth), Math.max(0, roomHeight));
            placed = null;
            return;
        }
        picture.setBounds(0, 0, width, height);
        if (scaleType == ScaleType.MATRIX) {
            placed = matrix.isIdentity() ? null : matrix;
            return;
        }
        if (width == roomWidth && height == roomHeight) {
            placed = null;
            return;
        }
        placed = new Matrix();
        float scaleX = (float) roomWidth / width;
        float scaleY = (float) roomHeight / height;
        float scale = 1;
        switch (scaleType) {
            case CENTER:
                break;
            case CENTER_CROP:
                scale = Math.max(scaleX, scaleY);
                break;
            case CENTER_INSIDE:
                scale = Math.min(1, Math.min(scaleX, scaleY));
                break;
            default:
                Matrix.ScaleToFit fit = scaleType == ScaleType.FIT_START ? Matrix.ScaleToFit.START : scaleType
                        == ScaleType.FIT_END ? Matrix.ScaleToFit.END : Matrix.ScaleToFit.CENTER;
                placed.setRectToRect(new RectF(0, 0, width, height), new RectF(0, 0, roomWidth, roomHeight), fit);
                return;
        }
        placed.setScale(scale, scale);
        placed.postTranslate(Math.round((roomWidth - width * scale) / 2), Math.round((roomHeight - height * scale)
                / 2));
    }

    // ---- Drawing ----

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        if (picture == null || width == 0 || height == 0) {
            return;
        }
        canvas.save();
        if (cropsToPadding) {
            int x = getScrollX();
            int y = getScrollY();
            canvas.clipRect(x + getPaddingLeft(), y + getPaddingTop(), x + getWidth() - getPaddingRight(), y
                    + getHeight() - getPaddingBottom());
        }
        canvas.translate(getPaddingLeft(), getPaddingTop());
        if (placed != null) {
            canvas.concat(placed);
        }
        picture.draw(canvas);
        canvas.restore();
    }

    @Override
    public int getBaseline() {
        return isBaselineBottom ? getMeasuredHeight() : baseline;
    }

    public void setBaseline(int baseline) {
        this.baseline = baseline;
        requestLayout();
    }

    public void setBaselineAlignBottom(boolean isOn) {
        isBaselineBottom = isOn;
        requestLayout();
    }

    public boolean getBaselineAlignBottom() {
        return isBaselineBottom;
    }

    @Override
    public boolean hasOverlappingRendering() {
        return getBackground() != null && getBackground().getCurrent() != null;
    }

    @Override
    protected boolean verifyDrawable(Drawable drawable) {
        return drawable != null && drawable == picture || super.verifyDrawable(drawable);
    }

    @Override
    public void invalidateDrawable(Drawable drawable) {
        if (drawable != null && drawable == picture) {
            sizeChanged();
            invalidate();
        } else {
            super.invalidateDrawable(drawable);
        }
    }

    @Override
    protected void drawableStateChanged() {
        super.drawableStateChanged();
        if (picture != null && picture.isStateful() && picture.setState(getDrawableState())) {
            sizeChanged();
            invalidate();
        }
    }

    @Override
    public void drawableHotspotChanged(float x, float y) {
        super.drawableHotspotChanged(x, y);
        if (picture != null) {
            picture.setHotspot(x, y);
        }
    }

    @Override
    public void jumpDrawablesToCurrentState() {
        super.jumpDrawablesToCurrentState();
        if (picture != null) {
            picture.jumpToCurrentState();
        }
    }

    @Override
    public int[] onCreateDrawableState(int extra) {
        if (state == null) {
            return super.onCreateDrawableState(extra);
        }
        return mergesState ? mergeDrawableStates(super.onCreateDrawableState(extra + state.length), state) : state;
    }

    @Override
    public void setSelected(boolean isSelected) {
        super.setSelected(isSelected);
        sizeChanged();
    }

    @Override
    public void onRtlPropertiesChanged(int direction) {
        super.onRtlPropertiesChanged(direction);
        if (picture != null) {
            picture.setLayoutDirection(direction);
        }
    }

    @Override
    public void onVisibilityAggregated(boolean isVisible) {
        super.onVisibilityAggregated(isVisible);
        if (picture != null) {
            picture.setVisible(isVisible, false);
        }
    }

    @Override
    protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        if (picture != null) {
            picture.setVisible(false, false);
        }
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return ImageView.class.getName();
    }
}
