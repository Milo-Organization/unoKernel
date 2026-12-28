package android.graphics.drawable.shapes;

import android.graphics.Canvas;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.RectF;

public class RectShape extends Shape {
    private RectF area = new RectF();

    @Override
    public void draw(Canvas canvas, Paint paint) {
        canvas.drawRect(area, paint);
    }

    @Override
    public void getOutline(Outline outline) {
        outline.setRect((int) area.left, (int) area.top, (int) area.right, (int) area.bottom);
    }

    @Override
    protected void onResize(float width, float height) {
        area.set(0, 0, width, height);
    }

    protected final RectF rect() {
        return area;
    }

    @Override
    public RectShape clone() throws CloneNotSupportedException {
        RectShape copy = (RectShape) super.clone();
        copy.area = new RectF(area);
        return copy;
    }
}
