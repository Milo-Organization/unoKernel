package android.graphics.drawable.shapes;

import android.graphics.Canvas;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;

public class RoundRectShape extends RectShape {
    private final float[] outer;
    private final RectF inset;
    private final float[] inner;
    private Path path = new Path();

    public RoundRectShape(float[] outer, RectF inset, float[] inner) {
        this.outer = outer;
        this.inset = inset;
        this.inner = inner;
    }

    @Override
    public void draw(Canvas canvas, Paint paint) {
        canvas.drawPath(path, paint);
    }

    @Override
    protected void onResize(float width, float height) {
        super.onResize(width, height);
        path.reset();
        RectF area = rect();
        if (outer == null) {
            path.addRect(area, Path.Direction.CW);
        } else {
            path.addRoundRect(area, outer, Path.Direction.CW);
        }
        if (inset != null) {
            RectF hole = new RectF(area.left + inset.left, area.top + inset.top, area.right - inset.right,
                    area.bottom - inset.bottom);
            if (inner == null) {
                path.addRect(hole, Path.Direction.CCW);
            } else {
                path.addRoundRect(hole, inner, Path.Direction.CCW);
            }
        }
    }

    @Override
    public void getOutline(Outline outline) {
        if (inset == null) {
            outline.setPath(path);
        }
    }

    @Override
    public RoundRectShape clone() throws CloneNotSupportedException {
        RoundRectShape copy = (RoundRectShape) super.clone();
        copy.path = new Path(path);
        return copy;
    }
}
