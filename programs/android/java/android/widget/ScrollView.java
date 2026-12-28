package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Rect;
import android.os.Parcelable;
import android.util.AttributeSet;
import android.view.FocusFinder;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import uno.Drag;

/** Shows a part of a view that is higher than itself. */
public class ScrollView extends FrameLayout implements Drag.Target {
    private static final int WHEEL_STEP = 48;
    private final Drag drag = new Drag(this, this, false);
    private final OverScroller scroller;
    private boolean fillsHeight;
    private boolean isSmooth = true;
    private View waiting;
    private int wheelGoal;

    /** What stays when the screen is built anew. */
    static class SavedState extends BaseSavedState {
        int place;

        SavedState(Parcelable above) {
            super(above);
        }
    }

    public ScrollView(Context context) {
        this(context, null);
    }

    public ScrollView(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.scrollViewStyle);
    }

    public ScrollView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public ScrollView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        scroller = new OverScroller(context);
        setFocusable(true);
        setDescendantFocusability(FOCUS_AFTER_DESCENDANTS);
        setWillNotDraw(false);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.fillViewport},
                fromTheme, style);
        fillsHeight = values.getBoolean(0, false);
        values.recycle();
    }

    private void checkSingle() {
        if (getChildCount() > 0) {
            throw new IllegalStateException("ScrollView can host only one direct child");
        }
    }

    @Override
    public void addView(View child) {
        checkSingle();
        super.addView(child);
    }

    @Override
    public void addView(View child, int index) {
        checkSingle();
        super.addView(child, index);
    }

    @Override
    public void addView(View child, ViewGroup.LayoutParams params) {
        checkSingle();
        super.addView(child, params);
    }

    @Override
    public void addView(View child, int index, ViewGroup.LayoutParams params) {
        checkSingle();
        super.addView(child, index, params);
    }

    public boolean isFillViewport() {
        return fillsHeight;
    }

    public void setFillViewport(boolean isOn) {
        if (fillsHeight != isOn) {
            fillsHeight = isOn;
            requestLayout();
        }
    }

    public boolean isSmoothScrollingEnabled() {
        return isSmooth;
    }

    public void setSmoothScrollingEnabled(boolean isOn) {
        isSmooth = isOn;
    }

    public int getMaxScrollAmount() {
        return (getBottom() - getTop()) / 2;
    }

    public void setEdgeEffectColor(int color) {
    }

    public void setTopEdgeEffectColor(int color) {
    }

    public void setBottomEdgeEffectColor(int color) {
    }

    // ---- Size ----

    @Override
    protected void measureChild(View child, int widthSpec, int heightSpec) {
        ViewGroup.LayoutParams params = child.getLayoutParams();
        child.measure(getChildMeasureSpec(widthSpec, getPaddingLeft() + getPaddingRight(), params.width), MeasureSpec
                .makeMeasureSpec(0, MeasureSpec.UNSPECIFIED));
    }

    @Override
    protected void measureChildWithMargins(View child, int widthSpec, int usedWidth, int heightSpec,
            int usedHeight) {
        MarginLayoutParams params = (MarginLayoutParams) child.getLayoutParams();
        child.measure(getChildMeasureSpec(widthSpec, getPaddingLeft() + getPaddingRight() + params.leftMargin
                + params.rightMargin + usedWidth, params.width), MeasureSpec.makeMeasureSpec(0,
                MeasureSpec.UNSPECIFIED));
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        super.onMeasure(widthSpec, heightSpec);
        if (!fillsHeight || MeasureSpec.getMode(heightSpec) == MeasureSpec.UNSPECIFIED || getChildCount() == 0) {
            return;
        }
        View child = getChildAt(0);
        LayoutParams params = (LayoutParams) child.getLayoutParams();
        int height = getMeasuredHeight() - getPaddingTop() - getPaddingBottom() - params.topMargin
                - params.bottomMargin;
        if (child.getMeasuredHeight() < height) {
            child.measure(getChildMeasureSpec(widthSpec, getPaddingLeft() + getPaddingRight() + params.leftMargin
                    + params.rightMargin, params.width), MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY));
        }
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        super.onLayout(isChanged, left, top, right, bottom);
        View child = getChildCount() > 0 ? getChildAt(0) : null;
        if (child != null) {
            // The child starts at the top even if it does not fit.
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int y = getPaddingTop() + params.topMargin;
            if (child.getTop() < y || child.getMeasuredHeight() > bottom - top) {
                child.layout(child.getLeft(), y, child.getRight(), y + child.getMeasuredHeight());
            }
        }
        if (waiting != null && waiting.isLaidOut()) {
            scrollToDescendant(waiting);
        }
        waiting = null;
        scrollTo(getScrollX(), getScrollY());
    }

    private int range() {
        if (getChildCount() == 0) {
            return 0;
        }
        View child = getChildAt(0);
        int height = child.getHeight() + ((LayoutParams) child.getLayoutParams()).topMargin + ((LayoutParams) child
                .getLayoutParams()).bottomMargin;
        return Math.max(0, height - (getHeight() - getPaddingTop() - getPaddingBottom()));
    }

    @Override
    public void scrollTo(int x, int y) {
        super.scrollTo(0, Math.max(0, Math.min(y, range())));
    }

    @Override
    protected int computeVerticalScrollRange() {
        return range() + getHeight();
    }

    // ---- Moving ----

    @Override
    public void computeScroll() {
        if (scroller.computeScrollOffset()) {
            scrollTo(0, scroller.getCurrY());
            postInvalidateOnAnimation();
        }
    }

    @Override
    public void dragBy(int distance) {
        scrollBy(0, distance);
    }

    @Override
    public void flingBy(int speed) {
        fling(speed);
    }

    @Override
    public boolean canDrag() {
        return range() > 0;
    }

    @Override
    public boolean stop() {
        boolean isMoving = !scroller.isFinished();
        scroller.forceFinished(true);
        return isMoving;
    }

    public void fling(int speed) {
        if (getChildCount() > 0) {
            scroller.fling(0, getScrollY(), 0, speed, 0, 0, 0, range());
            postInvalidateOnAnimation();
        }
    }

    public final void smoothScrollBy(int x, int y) {
        if (getChildCount() == 0) {
            return;
        }
        if (isSmooth && isLaidOut()) {
            int goal = Math.max(0, Math.min(getScrollY() + y, range()));
            scroller.startScroll(0, getScrollY(), 0, goal - getScrollY());
            postInvalidateOnAnimation();
        } else {
            scrollBy(0, y);
        }
    }

    public final void smoothScrollTo(int x, int y) {
        smoothScrollBy(x - getScrollX(), y - getScrollY());
    }

    @Override
    public boolean onInterceptTouchEvent(MotionEvent event) {
        return drag.intercept(event);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        drag.touch(event);
        return getChildCount() > 0;
    }

    @Override
    public void requestDisallowInterceptTouchEvent(boolean isDisallowed) {
        if (isDisallowed) {
            drag.end();
        }
        super.requestDisallowInterceptTouchEvent(isDisallowed);
    }

    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        float lines = event.getAction() == MotionEvent.ACTION_SCROLL ? event.getAxisValue(
                MotionEvent.AXIS_VSCROLL) : 0;
        if (lines == 0 || range() == 0) {
            return super.onGenericMotionEvent(event);
        }
        // Several steps of the wheel add up, also while the last one still moves.
        int from = scroller.isFinished() ? getScrollY() : wheelGoal;
        int goal = Math.max(0, Math.min(Math.round(from - lines * WHEEL_STEP), range()));
        if (goal == from && scroller.isFinished()) {
            return super.onGenericMotionEvent(event);
        }
        wheelGoal = goal;
        scroller.startScroll(0, getScrollY(), 0, goal - getScrollY(), 120);
        postInvalidateOnAnimation();
        return true;
    }

    // ---- Keys and focus ----

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        return super.dispatchKeyEvent(event) || executeKeyEvent(event);
    }

    public boolean executeKeyEvent(KeyEvent event) {
        if (range() == 0 || event.getAction() != KeyEvent.ACTION_DOWN) {
            return false;
        }
        switch (event.getKeyCode()) {
            case KeyEvent.KEYCODE_DPAD_UP:
                return event.isAltPressed() ? fullScroll(View.FOCUS_UP) : arrowScroll(View.FOCUS_UP);
            case KeyEvent.KEYCODE_DPAD_DOWN:
                return event.isAltPressed() ? fullScroll(View.FOCUS_DOWN) : arrowScroll(View.FOCUS_DOWN);
            case KeyEvent.KEYCODE_PAGE_UP:
                return pageScroll(View.FOCUS_UP);
            case KeyEvent.KEYCODE_PAGE_DOWN:
                return pageScroll(View.FOCUS_DOWN);
            case KeyEvent.KEYCODE_SPACE:
                return pageScroll(event.isShiftPressed() ? View.FOCUS_UP : View.FOCUS_DOWN);
            case KeyEvent.KEYCODE_MOVE_HOME:
                return fullScroll(View.FOCUS_UP);
            case KeyEvent.KEYCODE_MOVE_END:
                return fullScroll(View.FOCUS_DOWN);
            default:
                return false;
        }
    }

    private boolean jump(int distance) {
        int goal = Math.max(0, Math.min(getScrollY() + distance, range()));
        if (goal == getScrollY()) {
            return false;
        }
        smoothScrollBy(0, goal - getScrollY());
        return true;
    }

    public boolean pageScroll(int direction) {
        int height = getHeight();
        return jump(direction == View.FOCUS_DOWN ? height : -height);
    }

    public boolean fullScroll(int direction) {
        return jump(direction == View.FOCUS_DOWN ? range() : -range());
    }

    public boolean arrowScroll(int direction) {
        View now = findFocus();
        View next = FocusFinder.getInstance().findNextFocus(this, now == this ? null : now, direction);
        if (next != null) {
            Rect area = new Rect();
            next.getDrawingRect(area);
            offsetDescendantRectToMyCoords(next, area);
            int distance = computeScrollDeltaToGetChildRectOnScreen(area);
            if (Math.abs(distance) <= getMaxScrollAmount()) {
                jump(distance);
                next.requestFocus(direction);
                return true;
            }
        }
        return jump(direction == View.FOCUS_DOWN ? getMaxScrollAmount() : -getMaxScrollAmount());
    }

    protected int computeScrollDeltaToGetChildRectOnScreen(Rect area) {
        int height = getHeight() - getPaddingTop() - getPaddingBottom();
        int top = getScrollY();
        int bottom = top + height;
        if (getChildCount() == 0 || height <= 0) {
            return 0;
        }
        int result = 0;
        if (area.bottom > bottom && area.top > top) {
            result = area.height() > height ? area.top - top : area.bottom - bottom;
        } else if (area.top < top && area.bottom < bottom) {
            result = area.height() > height ? area.bottom - bottom : area.top - top;
        }
        return Math.max(-top, Math.min(result, range() - top));
    }

    public void scrollToDescendant(View child) {
        if (!isLaidOut()) {
            waiting = child;
            return;
        }
        Rect area = new Rect();
        child.getDrawingRect(area);
        offsetDescendantRectToMyCoords(child, area);
        area.offset(0, -getPaddingTop());
        int distance = computeScrollDeltaToGetChildRectOnScreen(area);
        if (distance != 0) {
            scrollBy(0, distance);
        }
    }

    @Override
    public void requestChildFocus(View child, View focused) {
        if (focused != null && focused.getRevealOnFocusHint()) {
            if (isLayoutRequested()) {
                waiting = focused;
            } else {
                scrollToDescendant(focused);
            }
        }
        super.requestChildFocus(child, focused);
    }

    @Override
    public boolean requestChildRectangleOnScreen(View child, Rect area, boolean isAtOnce) {
        area.offset(child.getLeft() - child.getScrollX(), child.getTop() - child.getScrollY() - getPaddingTop());
        int distance = computeScrollDeltaToGetChildRectOnScreen(area);
        area.offset(0, getPaddingTop());
        if (distance == 0) {
            return false;
        }
        if (isAtOnce) {
            scrollBy(0, distance);
        } else {
            smoothScrollBy(0, distance);
        }
        return true;
    }

    @Override
    public boolean shouldDelayChildPressedState() {
        return true;
    }

    @Override
    protected Parcelable onSaveInstanceState() {
        SavedState state = new SavedState(super.onSaveInstanceState());
        state.place = getScrollY();
        return state;
    }

    @Override
    protected void onRestoreInstanceState(Parcelable saved) {
        if (!(saved instanceof SavedState)) {
            super.onRestoreInstanceState(saved);
            return;
        }
        super.onRestoreInstanceState(((SavedState) saved).getSuperState());
        int place = ((SavedState) saved).place;
        post(() -> scrollTo(0, place));
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return ScrollView.class.getName();
    }
}
