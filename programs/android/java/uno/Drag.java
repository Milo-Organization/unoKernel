package uno;

import android.view.MotionEvent;
import android.view.VelocityTracker;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.ViewParent;

/** Finds out from presses and moves that the user drags something that can scroll. */
public final class Drag {
    /** Something that can be dragged along one line. */
    public interface Target {
        /** Scrolls by some pixels. Positive ones show what is further down or right. */
        void dragBy(int distance);

        void flingBy(int speed);

        boolean canDrag();

        /** Whether it moves on its own right now. If it does, a press stops it. */
        boolean stop();
    }

    private final View view;
    private final Target target;
    private final boolean isAcross;
    private VelocityTracker speed;
    private float last;
    private float lastOther;
    private boolean isDragging;

    public Drag(View view, Target target, boolean isAcross) {
        this.view = view;
        this.target = target;
        this.isAcross = isAcross;
    }

    public boolean isDragging() {
        return isDragging;
    }

    private float at(MotionEvent event) {
        return isAcross ? event.getX() : event.getY();
    }

    private void begin(MotionEvent event) {
        last = at(event);
        lastOther = isAcross ? event.getY() : event.getX();
        speed = VelocityTracker.obtain();
        speed.addMovement(event);
        isDragging = target.stop();
    }

    public void end() {
        isDragging = false;
        speed = null;
    }

    /** Whether the event belongs to a drag, so that no view inside should get it. */
    public boolean intercept(MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                begin(event);
                break;
            case MotionEvent.ACTION_MOVE:
                move(event, false);
                break;
            default:
                end();
        }
        return isDragging;
    }

    private void move(MotionEvent event, boolean isMine) {
        if (speed == null) {
            begin(event);
            return;
        }
        speed.addMovement(event);
        float now = at(event);
        int slop = ViewConfiguration.get(view.getContext()).getScaledTouchSlop();
        if (!isDragging && target.canDrag()) {
            float distance = Math.abs(now - last);
            float other = Math.abs((isAcross ? event.getY() : event.getX()) - lastOther);
            if (distance > slop && (isMine || distance > other)) {
                isDragging = true;
                last += now > last ? slop : -slop;
                ViewParent parent = view.getParent();
                if (parent != null) {
                    parent.requestDisallowInterceptTouchEvent(true);
                }
            }
        }
        if (isDragging) {
            int distance = Math.round(last - now);
            if (distance != 0) {
                last = now;
                target.dragBy(distance);
            }
        }
    }

    /** Handles an event that the view got. Returns whether it dragged. */
    public boolean touch(MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                begin(event);
                break;
            case MotionEvent.ACTION_MOVE:
                move(event, true);
                break;
            case MotionEvent.ACTION_UP:
                boolean wasDragging = isDragging;
                if (isDragging && speed != null) {
                    speed.addMovement(event);
                    ViewConfiguration rules = ViewConfiguration.get(view.getContext());
                    speed.computeCurrentVelocity(1000, rules.getScaledMaximumFlingVelocity());
                    int now = -Math.round(isAcross ? speed.getXVelocity() : speed.getYVelocity());
                    if (Math.abs(now) > rules.getScaledMinimumFlingVelocity()) {
                        target.flingBy(now);
                    }
                }
                end();
                return wasDragging;
            case MotionEvent.ACTION_CANCEL:
                end();
                break;
            default:
        }
        return isDragging;
    }
}
