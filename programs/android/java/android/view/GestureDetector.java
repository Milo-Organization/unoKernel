package android.view;

import android.content.Context;
import android.os.Handler;

public class GestureDetector {
    public interface OnGestureListener {
        boolean onDown(MotionEvent event);

        void onShowPress(MotionEvent event);

        boolean onSingleTapUp(MotionEvent event);

        boolean onScroll(MotionEvent first, MotionEvent now, float x, float y);

        void onLongPress(MotionEvent event);

        boolean onFling(MotionEvent first, MotionEvent now, float x, float y);
    }

    public interface OnDoubleTapListener {
        boolean onSingleTapConfirmed(MotionEvent event);

        boolean onDoubleTap(MotionEvent event);

        boolean onDoubleTapEvent(MotionEvent event);
    }

    public interface OnContextClickListener {
        boolean onContextClick(MotionEvent event);
    }

    public static class SimpleOnGestureListener implements OnGestureListener, OnDoubleTapListener,
            OnContextClickListener {
        @Override
        public boolean onSingleTapUp(MotionEvent event) {
            return false;
        }

        @Override
        public void onLongPress(MotionEvent event) {
        }

        @Override
        public boolean onScroll(MotionEvent first, MotionEvent now, float x, float y) {
            return false;
        }

        @Override
        public boolean onFling(MotionEvent first, MotionEvent now, float x, float y) {
            return false;
        }

        @Override
        public void onShowPress(MotionEvent event) {
        }

        @Override
        public boolean onDown(MotionEvent event) {
            return false;
        }

        @Override
        public boolean onDoubleTap(MotionEvent event) {
            return false;
        }

        @Override
        public boolean onDoubleTapEvent(MotionEvent event) {
            return false;
        }

        @Override
        public boolean onSingleTapConfirmed(MotionEvent event) {
            return false;
        }

        @Override
        public boolean onContextClick(MotionEvent event) {
            return false;
        }
    }

    private final Handler handler;
    private final OnGestureListener listener;
    private OnDoubleTapListener doubleListener;
    private boolean hasLongPress = true;
    private boolean isStill;
    private boolean wasLong;
    private boolean isDouble;
    private MotionEvent down;
    private MotionEvent lastUp;
    private float lastX;
    private float lastY;
    private final VelocityTracker speed = VelocityTracker.obtain();
    private final Runnable showPress = this::showPress;
    private final Runnable longPress = this::longPress;
    private final Runnable singleTap = this::singleTap;

    public GestureDetector(OnGestureListener listener, Handler handler) {
        this(null, listener, handler);
    }

    public GestureDetector(OnGestureListener listener) {
        this(null, listener, null);
    }

    public GestureDetector(Context context, OnGestureListener listener) {
        this(context, listener, null);
    }

    public GestureDetector(Context context, OnGestureListener listener, Handler handler) {
        this.listener = listener;
        this.handler = handler == null ? new Handler() : new Handler(handler.getLooper());
        if (listener instanceof OnDoubleTapListener) {
            doubleListener = (OnDoubleTapListener) listener;
        }
    }

    public GestureDetector(Context context, OnGestureListener listener, Handler handler, boolean unused) {
        this(context, listener, handler);
    }

    public void setOnDoubleTapListener(OnDoubleTapListener listener) {
        doubleListener = listener;
    }

    public void setContextClickListener(OnContextClickListener listener) {
    }

    public void setIsLongpressEnabled(boolean isOn) {
        hasLongPress = isOn;
    }

    public boolean isLongpressEnabled() {
        return hasLongPress;
    }

    private void showPress() {
        listener.onShowPress(down);
    }

    private void longPress() {
        wasLong = true;
        listener.onLongPress(down);
    }

    private void singleTap() {
        if (doubleListener != null && lastUp != null) {
            doubleListener.onSingleTapConfirmed(down);
            lastUp = null;
        }
    }

    private void stopWaiting() {
        handler.removeCallbacks(showPress);
        handler.removeCallbacks(longPress);
    }

    public boolean onGenericMotionEvent(MotionEvent event) {
        return false;
    }

    public boolean onTouchEvent(MotionEvent event) {
        speed.addMovement(event);
        float x = event.getX();
        float y = event.getY();
        boolean isHandled = false;
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                if (doubleListener != null && lastUp != null) {
                    handler.removeCallbacks(singleTap);
                    boolean isNear = Math.hypot(x - lastUp.getX(), y - lastUp.getY()) < 100;
                    if (isNear && event.getEventTime() - lastUp.getEventTime() < ViewConfiguration
                            .getDoubleTapTimeout()) {
                        isDouble = true;
                        isHandled = doubleListener.onDoubleTap(down) | doubleListener.onDoubleTapEvent(event);
                    }
                    lastUp = null;
                }
                lastX = x;
                lastY = y;
                down = MotionEvent.obtain(event);
                isStill = true;
                wasLong = false;
                stopWaiting();
                handler.postDelayed(showPress, ViewConfiguration.getTapTimeout());
                if (hasLongPress) {
                    handler.postDelayed(longPress, ViewConfiguration.getLongPressTimeout());
                }
                return isHandled | listener.onDown(event);
            case MotionEvent.ACTION_MOVE:
                if (wasLong || down == null) {
                    return false;
                }
                if (isDouble) {
                    return doubleListener.onDoubleTapEvent(event);
                }
                float movedX = lastX - x;
                float movedY = lastY - y;
                boolean isFar = Math.hypot(x - down.getX(), y - down.getY()) > ViewConfiguration.getTouchSlop();
                if (isStill ? isFar : movedX != 0 || movedY != 0) {
                    isHandled = listener.onScroll(down, event, movedX, movedY);
                    lastX = x;
                    lastY = y;
                    isStill = false;
                    stopWaiting();
                }
                return isHandled;
            case MotionEvent.ACTION_UP:
                stopWaiting();
                if (isDouble) {
                    isDouble = false;
                    return doubleListener.onDoubleTapEvent(event);
                }
                if (wasLong || down == null) {
                    wasLong = false;
                    return false;
                }
                if (isStill) {
                    isHandled = listener.onSingleTapUp(event);
                    lastUp = MotionEvent.obtain(event);
                    if (doubleListener != null) {
                        handler.postDelayed(singleTap, ViewConfiguration.getDoubleTapTimeout());
                    }
                    return isHandled;
                }
                speed.computeCurrentVelocity(1000, ViewConfiguration.getMaximumFlingVelocity());
                float speedX = speed.getXVelocity();
                float speedY = speed.getYVelocity();
                int least = ViewConfiguration.getMinimumFlingVelocity();
                return (Math.abs(speedX) > least || Math.abs(speedY) > least) && listener.onFling(down, event, speedX,
                        speedY);
            case MotionEvent.ACTION_CANCEL:
                stopWaiting();
                handler.removeCallbacks(singleTap);
                isDouble = false;
                wasLong = false;
                down = null;
                return false;
            default:
                return false;
        }
    }
}
