package android.view;

import android.content.Context;
import android.os.Handler;

/** For two fingers. The wheel of a mouse with Ctrl does the same. */
public class ScaleGestureDetector {
    public interface OnScaleGestureListener {
        boolean onScale(ScaleGestureDetector detector);

        boolean onScaleBegin(ScaleGestureDetector detector);

        void onScaleEnd(ScaleGestureDetector detector);
    }

    public static class SimpleOnScaleGestureListener implements OnScaleGestureListener {
        @Override
        public boolean onScale(ScaleGestureDetector detector) {
            return false;
        }

        @Override
        public boolean onScaleBegin(ScaleGestureDetector detector) {
            return true;
        }

        @Override
        public void onScaleEnd(ScaleGestureDetector detector) {
        }
    }

    private final OnScaleGestureListener listener;
    private float x;
    private float y;
    private float span;
    private float before;
    private long time;
    private long last;
    private boolean isRunning;

    public ScaleGestureDetector(Context context, OnScaleGestureListener listener) {
        this.listener = listener;
    }

    public ScaleGestureDetector(Context context, OnScaleGestureListener listener, Handler handler) {
        this(context, listener);
    }

    public boolean onTouchEvent(MotionEvent event) {
        int action = event.getActionMasked();
        boolean isOver = event.getPointerCount() < 2 || action == MotionEvent.ACTION_CANCEL || action
                == MotionEvent.ACTION_POINTER_UP;
        if (isOver) {
            if (isRunning) {
                isRunning = false;
                listener.onScaleEnd(this);
            }
            return true;
        }
        x = (event.getX(0) + event.getX(1)) / 2;
        y = (event.getY(0) + event.getY(1)) / 2;
        span = (float) Math.hypot(event.getX(0) - event.getX(1), event.getY(0) - event.getY(1));
        time = event.getEventTime();
        if (!isRunning) {
            before = span;
            last = time;
            isRunning = listener.onScaleBegin(this);
        } else if (listener.onScale(this)) {
            before = span;
            last = time;
        }
        return true;
    }

    public boolean isInProgress() {
        return isRunning;
    }

    public void setQuickScaleEnabled(boolean isOn) {
    }

    public float getFocusX() {
        return x;
    }

    public float getFocusY() {
        return y;
    }

    public float getCurrentSpan() {
        return span;
    }

    public float getPreviousSpan() {
        return before;
    }

    public float getScaleFactor() {
        return before > 0 ? span / before : 1;
    }

    public long getTimeDelta() {
        return time - last;
    }

    public long getEventTime() {
        return time;
    }
}
