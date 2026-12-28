package android.animation;

import android.graphics.PointF;

public class PointFEvaluator implements TypeEvaluator<PointF> {
    @Override
    public PointF evaluate(float share, PointF start, PointF end) {
        return new PointF(start.x + share * (end.x - start.x), start.y + share * (end.y - start.y));
    }
}
