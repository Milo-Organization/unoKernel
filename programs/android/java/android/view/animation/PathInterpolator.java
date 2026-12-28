package android.view.animation;

import android.graphics.Path;
import android.graphics.PathMeasure;

public class PathInterpolator extends BaseInterpolator {
    private final float[] xs;
    private final float[] ys;

    public PathInterpolator(Path path) {
        PathMeasure measure = new PathMeasure(path, false);
        int count = 200;
        xs = new float[count + 1];
        ys = new float[count + 1];
        float[] place = new float[2];
        for (int i = 0; i <= count; i++) {
            measure.getPosTan(measure.getLength() * i / count, place, null);
            xs[i] = place[0];
            ys[i] = place[1];
        }
    }

    public PathInterpolator(float x, float y) {
        this(2f / 3 * x, 2f / 3 * y, 2f / 3 * x + 1f / 3, 2f / 3 * y + 1f / 3);
    }

    public PathInterpolator(float x1, float y1, float x2, float y2) {
        int count = 100;
        xs = new float[count + 1];
        ys = new float[count + 1];
        for (int i = 0; i <= count; i++) {
            float t = i / (float) count;
            float r = 1 - t;
            xs[i] = 3 * r * r * t * x1 + 3 * r * t * t * x2 + t * t * t;
            ys[i] = 3 * r * r * t * y1 + 3 * r * t * t * y2 + t * t * t;
        }
    }

    @Override
    public float getInterpolation(float share) {
        if (share <= 0 || share >= 1) {
            return share <= 0 ? 0 : 1;
        }
        int low = 0;
        int high = xs.length - 1;
        while (high - low > 1) {
            int middle = (low + high) / 2;
            if (share < xs[middle]) {
                high = middle;
            } else {
                low = middle;
            }
        }
        float distance = xs[high] - xs[low];
        return distance == 0 ? ys[low] : ys[low] + (share - xs[low]) / distance * (ys[high] - ys[low]);
    }
}
