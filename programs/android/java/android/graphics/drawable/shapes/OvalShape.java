package android.graphics.drawable.shapes;

import android.graphics.Canvas;
import android.graphics.Outline;
import android.graphics.Paint;

public class OvalShape extends RectShape {
    @Override
    public void draw(Canvas canvas, Paint paint) {
        canvas.drawOval(rect(), paint);
    }

    @Override
    public void getOutline(Outline outline) {
        outline.setOval(0, 0, (int) rect().right, (int) rect().bottom);
    }

    @Override
    public OvalShape clone() throws CloneNotSupportedException {
        return (OvalShape) super.clone();
    }
}
