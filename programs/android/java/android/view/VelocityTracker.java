package android.view;

/** Tells how fast something moved. */
public final class VelocityTracker {
    private static final int COUNT = 20;
    private static final long WINDOW = 100;
    private final float[] xs = new float[COUNT];
    private final float[] ys = new float[COUNT];
    private final long[] times = new long[COUNT];
    private int count;
    private float speedX;
    private float speedY;

    public static VelocityTracker obtain() {
        return new VelocityTracker();
    }

    public void recycle() {
        clear();
    }

    public void clear() {
        count = 0;
        speedX = 0;
        speedY = 0;
    }

    public void addMovement(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            clear();
        }
        int at = count++ % COUNT;
        xs[at] = event.getX();
        ys[at] = event.getY();
        times[at] = event.getEventTime();
    }

    public void computeCurrentVelocity(int unit) {
        computeCurrentVelocity(unit, Float.MAX_VALUE);
    }

    public void computeCurrentVelocity(int unit, float most) {
        speedX = 0;
        speedY = 0;
        if (count < 2) {
            return;
        }
        int last = (count - 1) % COUNT;
        int first = last;
        for (int i = 1; i < Math.min(count, COUNT); i++) {
            int at = (count - 1 - i) % COUNT;
            if (times[last] - times[at] > WINDOW) {
                break;
            }
            first = at;
        }
        long time = times[last] - times[first];
        if (time > 0) {
            speedX = Math.max(-most, Math.min(most, (xs[last] - xs[first]) * unit / time));
            speedY = Math.max(-most, Math.min(most, (ys[last] - ys[first]) * unit / time));
        }
    }

    public float getXVelocity() {
        return speedX;
    }

    public float getYVelocity() {
        return speedY;
    }

    public float getXVelocity(int id) {
        return speedX;
    }

    public float getYVelocity(int id) {
        return speedY;
    }

    public float getAxisVelocity(int axis) {
        return axis == MotionEvent.AXIS_X ? speedX : axis == MotionEvent.AXIS_Y ? speedY : 0;
    }

    public float getAxisVelocity(int axis, int id) {
        return getAxisVelocity(axis);
    }

    public boolean isAxisSupported(int axis) {
        return axis == MotionEvent.AXIS_X || axis == MotionEvent.AXIS_Y;
    }
}
