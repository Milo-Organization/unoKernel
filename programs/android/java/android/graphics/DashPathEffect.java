package android.graphics;

public class DashPathEffect extends PathEffect {
    final float[] gaps;
    final float start;

    public DashPathEffect(float[] gaps, float start) {
        this.gaps = gaps.clone();
        this.start = start;
    }
}
