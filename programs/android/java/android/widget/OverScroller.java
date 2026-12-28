package android.widget;

import android.content.Context;
import android.view.animation.Interpolator;

/** Like a scroller. It never goes over the end, because that looks odd with a mouse. */
public class OverScroller {
    private final Scroller scroller;

    public OverScroller(Context context) {
        this(context, null);
    }

    public OverScroller(Context context, Interpolator interpolator) {
        scroller = new Scroller(context, interpolator);
    }

    public OverScroller(Context context, Interpolator interpolator, float bounceX, float bounceY) {
        this(context, interpolator);
    }

    public OverScroller(Context context, Interpolator interpolator, float bounceX, float bounceY,
            boolean isFlywheel) {
        this(context, interpolator);
    }

    public final void setFriction(float friction) {
        scroller.setFriction(friction);
    }

    public final boolean isFinished() {
        return scroller.isFinished();
    }

    public final void forceFinished(boolean isFinished) {
        scroller.forceFinished(isFinished);
    }

    public final int getCurrX() {
        return scroller.getCurrX();
    }

    public final int getCurrY() {
        return scroller.getCurrY();
    }

    public float getCurrVelocity() {
        return scroller.getCurrVelocity();
    }

    public final int getStartX() {
        return scroller.getStartX();
    }

    public final int getStartY() {
        return scroller.getStartY();
    }

    public final int getFinalX() {
        return scroller.getFinalX();
    }

    public final int getFinalY() {
        return scroller.getFinalY();
    }

    public boolean computeScrollOffset() {
        return scroller.computeScrollOffset();
    }

    public void startScroll(int x, int y, int distanceX, int distanceY) {
        scroller.startScroll(x, y, distanceX, distanceY);
    }

    public void startScroll(int x, int y, int distanceX, int distanceY, int milliseconds) {
        scroller.startScroll(x, y, distanceX, distanceY, milliseconds);
    }

    public boolean springBack(int x, int y, int leastX, int mostX, int leastY, int mostY) {
        int toX = Math.max(leastX, Math.min(x, mostX));
        int toY = Math.max(leastY, Math.min(y, mostY));
        if (toX == x && toY == y) {
            return false;
        }
        scroller.startScroll(x, y, toX - x, toY - y);
        return true;
    }

    public void fling(int x, int y, int speedX, int speedY, int leastX, int mostX, int leastY, int mostY) {
        scroller.fling(x, y, speedX, speedY, leastX, mostX, leastY, mostY);
    }

    public void fling(int x, int y, int speedX, int speedY, int leastX, int mostX, int leastY, int mostY, int overX,
            int overY) {
        scroller.fling(x, y, speedX, speedY, leastX, mostX, leastY, mostY);
    }

    public void notifyHorizontalEdgeReached(int startX, int finalX, int overX) {
    }

    public void notifyVerticalEdgeReached(int startY, int finalY, int overY) {
    }

    public boolean isOverScrolled() {
        return false;
    }

    public void abortAnimation() {
        scroller.abortAnimation();
    }
}
