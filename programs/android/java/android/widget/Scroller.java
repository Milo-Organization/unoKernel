package android.widget;

import android.content.Context;
import android.view.animation.AnimationUtils;
import android.view.animation.Interpolator;

/** Works out where something is that scrolls smoothly. */
public class Scroller {
    private static final float SLOWING = 0.35f;
    private final Interpolator interpolator;
    private boolean isFinished = true;
    private boolean isFling;
    private int startX;
    private int startY;
    private int finalX;
    private int finalY;
    private int nowX;
    private int nowY;
    private long start;
    private int duration;
    private float velocity;
    private float friction = 1;

    public Scroller(Context context) {
        this(context, null);
    }

    public Scroller(Context context, Interpolator interpolator) {
        this(context, interpolator, true);
    }

    public Scroller(Context context, Interpolator interpolator, boolean isFlywheel) {
        this.interpolator = interpolator;
    }

    public final void setFriction(float friction) {
        this.friction = Math.max(0.1f, friction / 0.015f);
    }

    public final boolean isFinished() {
        return isFinished;
    }

    public final void forceFinished(boolean isFinished) {
        this.isFinished = isFinished;
    }

    public final int getDuration() {
        return duration;
    }

    public final int getCurrX() {
        return nowX;
    }

    public final int getCurrY() {
        return nowY;
    }

    public final int getStartX() {
        return startX;
    }

    public final int getStartY() {
        return startY;
    }

    public final int getFinalX() {
        return finalX;
    }

    public final int getFinalY() {
        return finalY;
    }

    public void setFinalX(int x) {
        finalX = x;
        isFinished = false;
    }

    public void setFinalY(int y) {
        finalY = y;
        isFinished = false;
    }

    public int timePassed() {
        return (int) (AnimationUtils.currentAnimationTimeMillis() - start);
    }

    public void extendDuration(int more) {
        duration = timePassed() + more;
        isFinished = false;
    }

    public float getCurrVelocity() {
        float rest = duration == 0 ? 0 : Math.max(0, 1 - (float) timePassed() / duration);
        return velocity * rest * rest;
    }

    public void startScroll(int x, int y, int distanceX, int distanceY) {
        startScroll(x, y, distanceX, distanceY, 250);
    }

    public void startScroll(int x, int y, int distanceX, int distanceY, int milliseconds) {
        begin(x, y, x + distanceX, y + distanceY, milliseconds);
        isFling = false;
        velocity = milliseconds == 0 ? 0 : (float) Math.hypot(distanceX, distanceY) * 1000 / milliseconds;
    }

    private void begin(int x, int y, int toX, int toY, int milliseconds) {
        startX = x;
        startY = y;
        nowX = x;
        nowY = y;
        finalX = toX;
        finalY = toY;
        duration = milliseconds;
        start = AnimationUtils.currentAnimationTimeMillis();
        isFinished = false;
    }

    /** Lets it go on with a speed, which gets less until it stands still. */
    public void fling(int x, int y, int speedX, int speedY, int leastX, int mostX, int leastY, int mostY) {
        float speed = (float) Math.hypot(speedX, speedY);
        // The faster it is, the longer it takes to stop.
        double time = 1000 * Math.pow(Math.max(1, speed) / 700, 0.55) / friction;
        float distance = (float) (speed * time / 1000 * SLOWING);
        int toX = x + Math.round(speed == 0 ? 0 : distance * speedX / speed);
        int toY = y + Math.round(speed == 0 ? 0 : distance * speedY / speed);
        begin(x, y, Math.max(leastX, Math.min(toX, mostX)), Math.max(leastY, Math.min(toY, mostY)), (int) time);
        isFling = true;
        velocity = speed;
    }

    public boolean computeScrollOffset() {
        if (isFinished) {
            return false;
        }
        int passed = timePassed();
        if (passed >= duration) {
            nowX = finalX;
            nowY = finalY;
            isFinished = true;
            return true;
        }
        float time = (float) passed / duration;
        float way;
        if (isFling || interpolator == null) {
            float rest = 1 - time;
            way = 1 - rest * rest * rest;
        } else {
            way = interpolator.getInterpolation(time);
        }
        nowX = startX + Math.round(way * (finalX - startX));
        nowY = startY + Math.round(way * (finalY - startY));
        if (isFling && nowX == finalX && nowY == finalY) {
            isFinished = true;
        }
        return true;
    }

    public void abortAnimation() {
        nowX = finalX;
        nowY = finalY;
        isFinished = true;
    }
}
