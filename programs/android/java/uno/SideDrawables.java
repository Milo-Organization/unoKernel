package uno;

import android.graphics.Canvas;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;
import android.view.View;

/** The small pictures around a text: left, above, right and below. */
public final class SideDrawables {
    public final Drawable[] all = new Drawable[4];
    /** What was set for the start and the end of the text, which are left or right. */
    public final Drawable[] relative = new Drawable[2];
    public int space;

    public boolean isEmpty() {
        return all[0] == null && all[1] == null && all[2] == null && all[3] == null;
    }

    /** How much room one of them needs next to the text. */
    public int room(int side) {
        Drawable drawable = all[side];
        if (drawable == null) {
            return 0;
        }
        Rect bounds = drawable.getBounds();
        return (side % 2 == 0 ? bounds.width() : bounds.height()) + space;
    }

    public int width(int side) {
        return all[side] == null ? 0 : all[side].getBounds().width();
    }

    public int height(int side) {
        return all[side] == null ? 0 : all[side].getBounds().height();
    }

    public void draw(Canvas canvas, View view, int top, int bottom, int left, int right) {
        int width = view.getWidth();
        int height = view.getHeight();
        for (int side = 0; side < 4; side++) {
            Drawable drawable = all[side];
            if (drawable == null) {
                continue;
            }
            int x = view.getScrollX();
            int y = view.getScrollY();
            if (side % 2 == 0) {
                x += side == 0 ? view.getPaddingLeft() : width - view.getPaddingRight() - width(2);
                y += top + (bottom - top - height(side)) / 2;
            } else {
                x += left + (right - left - width(side)) / 2;
                y += side == 1 ? view.getPaddingTop() : height - view.getPaddingBottom() - height(3);
            }
            canvas.save();
            canvas.translate(x, y);
            drawable.draw(canvas);
            canvas.restore();
        }
    }
}
