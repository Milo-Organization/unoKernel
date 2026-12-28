package android.view;

import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.view.animation.AnimationUtils;

/** The bars that show how far a view is scrolled. */
final class ScrollBars {
    private static final int LEAST = 32;
    private final View view;
    boolean isVertical;
    boolean isHorizontal;
    boolean isFading = true;
    int size = 8;
    int style;
    int position;
    int delay = 900;
    int fade = 250;
    Drawable thumb;
    Drawable track;
    Drawable flatThumb;
    Drawable flatTrack;
    /** When they begin to disappear. */
    private long until;

    ScrollBars(View view) {
        this.view = view;
        TypedArray values = view.getContext().obtainStyledAttributes(new int[] {
            android.R.attr.scrollbarThumbVertical, android.R.attr.scrollbarThumbHorizontal,
            android.R.attr.scrollbarSize});
        thumb = values.getDrawable(0);
        flatThumb = values.getDrawable(1);
        size = values.getDimensionPixelSize(2, size);
        values.recycle();
    }

    boolean show(int milliseconds) {
        if (!isVertical && !isHorizontal) {
            return false;
        }
        until = AnimationUtils.currentAnimationTimeMillis() + milliseconds;
        view.invalidateBars();
        return true;
    }

    void draw(Canvas canvas) {
        int alpha = 255;
        if (isFading) {
            long rest = until + fade - AnimationUtils.currentAnimationTimeMillis();
            if (rest <= 0) {
                return;
            }
            if (rest <= fade) {
                alpha = (int) (255 * rest / fade);
                view.invalidateBars();
            } else {
                view.postDelayed(view::invalidateBars, rest - fade);
            }
        }
        int width = view.getWidth();
        int height = view.getHeight();
        int x = view.getScrollX();
        int y = view.getScrollY();
        if (isVertical) {
            boolean isLeft = position == View.SCROLLBAR_POSITION_LEFT || position == View.SCROLLBAR_POSITION_DEFAULT
                    && view.getLayoutDirection() == View.LAYOUT_DIRECTION_RTL;
            int left = x + (isLeft ? 0 : width - size);
            draw(canvas, track, thumb, alpha, left, y, left + size, y + height, view.computeVerticalScrollRange(),
                    view.computeVerticalScrollOffset(), view.computeVerticalScrollExtent(), true);
        }
        if (isHorizontal) {
            int top = y + height - size;
            draw(canvas, flatTrack, flatThumb, alpha, x, top, x + width - (isVertical ? size : 0), top + size,
                    view.computeHorizontalScrollRange(), view.computeHorizontalScrollOffset(),
                    view.computeHorizontalScrollExtent(), false);
        }
    }

    private static void draw(Canvas canvas, Drawable track, Drawable thumb, int alpha, int left, int top, int right,
            int bottom, int range, int offset, int extent, boolean isVertical) {
        if (extent <= 0 || range <= extent || thumb == null) {
            return;
        }
        if (track != null) {
            track.setBounds(left, top, right, bottom);
            track.setAlpha(alpha);
            track.draw(canvas);
        }
        int length = isVertical ? bottom - top : right - left;
        int size = Math.min(length, Math.max(LEAST, Math.round(length * (float) extent / range)));
        int start = Math.round((length - size) * (float) Math.max(0, Math.min(offset, range - extent)) / (range
                - extent));
        if (isVertical) {
            thumb.setBounds(left, top + start, right, top + start + size);
        } else {
            thumb.setBounds(left + start, top, left + start + size, bottom);
        }
        thumb.setAlpha(alpha);
        thumb.draw(canvas);
    }
}
