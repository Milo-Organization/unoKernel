package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Rect;
import android.util.AttributeSet;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import uno.Drag;

/** Shows a part of a view that is wider than itself. */
public class HorizontalScrollView extends FrameLayout implements Drag.Target {
    private static final int WHEEL_STEP = 48;
    private final Drag drag = new Drag(this, this, true);
    private final OverScroller scroller;
    private boolean fillsWidth;
    private boolean isSmooth = true;
    private int wheelGoal;

    public HorizontalScrollView(Context context) {
        this(context, null);
    }

    public HorizontalScrollView(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.horizontalScrollViewStyle);
    }

    public HorizontalScrollView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public HorizontalScrollView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        scroller = new OverScroller(context);
        setFocusable(true);
        setDescendantFocusability(FOCUS_AFTER_DESCENDANTS);
        setWillNotDraw(false);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.fillViewport},
                fromTheme, style);
        fillsWidth = values.getBoolean(0, false);
        values.recycle();
    }

    @Override
    public void addView(View child, int index, ViewGroup.LayoutParams params) {
        if (getChildCount() > 0) {
            throw new IllegalStateException("HorizontalScrollView can host only one direct child");
        }
        super.addView(child, index, params);
    }

    public boolean isFillViewport() {
        return fillsWidth;
    }

    public void setFillViewport(boolean isOn) {
        fillsWidth = isOn;
        requestLayout();
    }

    public boolean isSmoothScrollingEnabled() {
        return isSmooth;
    }

    public void setSmoothScrollingEnabled(boolean isOn) {
        isSmooth = isOn;
    }

    public int getMaxScrollAmount() {
        return getWidth() / 2;
    }

    public void setEdgeEffectColor(int color) {
    }

    @Override
    protected void measureChild(View child, int widthSpec, int heightSpec) {
        child.measure(MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED), getChildMeasureSpec(heightSpec,
                getPaddingTop() + getPaddingBottom(), child.getLayoutParams().height));
    }

    @Override
    protected void measureChildWithMargins(View child, int widthSpec, int usedWidth, int heightSpec,
            int usedHeight) {
        MarginLayoutParams params = (MarginLayoutParams) child.getLayoutParams();
        child.measure(MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED), getChildMeasureSpec(heightSpec,
                getPaddingTop() + getPaddingBottom() + params.topMargin + params.bottomMargin + usedHeight,
                params.height));
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        super.onMeasure(widthSpec, heightSpec);
        if (!fillsWidth || MeasureSpec.getMode(widthSpec) == MeasureSpec.UNSPECIFIED || getChildCount() == 0) {
            return;
        }
        View child = getChildAt(0);
        LayoutParams params = (LayoutParams) child.getLayoutParams();
        int width = getMeasuredWidth() - getPaddingLeft() - getPaddingRight() - params.leftMargin
                - params.rightMargin;
        if (child.getMeasuredWidth() < width) {
            child.measure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY), getChildMeasureSpec(heightSpec,
                    getPaddingTop() + getPaddingBottom() + params.topMargin + params.bottomMargin, params.height));
        }
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        super.onLayout(isChanged, left, top, right, bottom);
        View child = getChildCount() > 0 ? getChildAt(0) : null;
        if (child != null && child.getMeasuredWidth() > right - left) {
            int x = getPaddingLeft() + ((LayoutParams) child.getLayoutParams()).leftMargin;
            child.layout(x, child.getTop(), x + child.getMeasuredWidth(), child.getBottom());
        }
        scrollTo(getScrollX(), getScrollY());
    }

    private int range() {
        if (getChildCount() == 0) {
            return 0;
        }
        LayoutParams params = (LayoutParams) getChildAt(0).getLayoutParams();
        return Math.max(0, getChildAt(0).getWidth() + params.leftMargin + params.rightMargin - (getWidth()
                - getPaddingLeft() - getPaddingRight()));
    }

    @Override
    public void scrollTo(int x, int y) {
        super.scrollTo(Math.max(0, Math.min(x, range())), 0);
    }

    @Override
    protected int computeHorizontalScrollRange() {
        return range() + getWidth();
    }

    @Override
    public void computeScroll() {
        if (scroller.computeScrollOffset()) {
            scrollTo(scroller.getCurrX(), 0);
            postInvalidateOnAnimation();
        }
    }

    @Override
    public void dragBy(int distance) {
        scrollBy(distance, 0);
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
            scroller.fling(getScrollX(), 0, speed, 0, 0, range(), 0, 0);
            postInvalidateOnAnimation();
        }
    }

    public final void smoothScrollBy(int x, int y) {
        if (getChildCount() == 0) {
            return;
        }
        if (isSmooth && isLaidOut()) {
            int goal = Math.max(0, Math.min(getScrollX() + x, range()));
            scroller.startScroll(getScrollX(), 0, goal - getScrollX(), 0);
            postInvalidateOnAnimation();
        } else {
            scrollBy(x, 0);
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

    /** The wheel scrolls it too, but only while the shift key is held or nothing else needs the wheel. */
    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        float lines = event.getAction() == MotionEvent.ACTION_SCROLL ? event.getAxisValue(
                MotionEvent.AXIS_VSCROLL) : 0;
        if (lines == 0 || range() == 0) {
            return super.onGenericMotionEvent(event);
        }
        if ((event.getMetaState() & KeyEvent.META_SHIFT_ON) == 0) {
            for (android.view.ViewParent each = getParent(); each instanceof View; each = each.getParent()) {
                if (((View) each).canScrollVertically(1) || ((View) each).canScrollVertically(-1)) {
                    return super.onGenericMotionEvent(event);
                }
            }
        }
        int from = scroller.isFinished() ? getScrollX() : wheelGoal;
        int goal = Math.max(0, Math.min(Math.round(from - lines * WHEEL_STEP), range()));
        if (goal == from && scroller.isFinished()) {
            return super.onGenericMotionEvent(event);
        }
        wheelGoal = goal;
        scroller.startScroll(getScrollX(), 0, goal - getScrollX(), 0, 120);
        postInvalidateOnAnimation();
        return true;
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        return super.dispatchKeyEvent(event) || executeKeyEvent(event);
    }

    public boolean executeKeyEvent(KeyEvent event) {
        if (range() == 0 || event.getAction() != KeyEvent.ACTION_DOWN) {
            return false;
        }
        int code = event.getKeyCode();
        return code == KeyEvent.KEYCODE_DPAD_LEFT ? arrowScroll(View.FOCUS_LEFT) : code == KeyEvent.KEYCODE_DPAD_RIGHT
                && arrowScroll(View.FOCUS_RIGHT);
    }

    private boolean jump(int distance) {
        int goal = Math.max(0, Math.min(getScrollX() + distance, range()));
        if (goal == getScrollX()) {
            return false;
        }
        smoothScrollBy(goal - getScrollX(), 0);
        return true;
    }

    public boolean pageScroll(int direction) {
        return jump(direction == View.FOCUS_RIGHT ? getWidth() : -getWidth());
    }

    public boolean fullScroll(int direction) {
        return jump(direction == View.FOCUS_RIGHT ? range() : -range());
    }

    public boolean arrowScroll(int direction) {
        return jump(direction == View.FOCUS_RIGHT ? getMaxScrollAmount() : -getMaxScrollAmount());
    }

    protected int computeScrollDeltaToGetChildRectOnScreen(Rect area) {
        int left = getScrollX();
        int width = getWidth() - getPaddingLeft() - getPaddingRight();
        int result = area.right > left + width && area.left > left ? Math.min(area.right - left - width, area.left
                - left) : area.left < left && area.right < left + width ? Math.max(area.left - left, area.right - left
                - width) : 0;
        return Math.max(-left, Math.min(result, range() - left));
    }

    @Override
    public void requestChildFocus(View child, View focused) {
        if (focused != null && isLaidOut()) {
            Rect area = new Rect();
            focused.getDrawingRect(area);
            offsetDescendantRectToMyCoords(focused, area);
            area.offset(-getPaddingLeft(), 0);
            scrollBy(computeScrollDeltaToGetChildRectOnScreen(area), 0);
        }
        super.requestChildFocus(child, focused);
    }

    @Override
    public boolean requestChildRectangleOnScreen(View child, Rect area, boolean isAtOnce) {
        area.offset(child.getLeft() - child.getScrollX() - getPaddingLeft(), child.getTop() - child.getScrollY());
        int distance = computeScrollDeltaToGetChildRectOnScreen(area);
        area.offset(getPaddingLeft(), 0);
        if (distance == 0) {
            return false;
        }
        if (isAtOnce) {
            scrollBy(distance, 0);
        } else {
            smoothScrollBy(distance, 0);
        }
        return true;
    }

    @Override
    public boolean shouldDelayChildPressedState() {
        return true;
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return HorizontalScrollView.class.getName();
    }
}
