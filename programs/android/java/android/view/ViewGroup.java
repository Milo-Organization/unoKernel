package android.view;

import android.animation.LayoutTransition;
import android.content.Context;
import android.content.res.Configuration;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.Point;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Region;
import android.os.Bundle;
import android.os.Parcelable;
import android.util.AttributeSet;
import android.util.SparseArray;
import android.view.accessibility.AccessibilityEvent;
import android.view.animation.Animation;
import android.view.animation.LayoutAnimationController;
import android.view.animation.Transformation;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;

/** A view with other views inside. */
public abstract class ViewGroup extends View implements ViewParent, ViewManager {
    public static final int FOCUS_AFTER_DESCENDANTS = 262144;
    public static final int FOCUS_BEFORE_DESCENDANTS = 131072;
    public static final int FOCUS_BLOCK_DESCENDANTS = 393216;
    public static final int LAYOUT_MODE_CLIP_BOUNDS = 0;
    public static final int LAYOUT_MODE_OPTICAL_BOUNDS = 1;
    public static final int PERSISTENT_ALL_CACHES = 3;
    public static final int PERSISTENT_ANIMATION_CACHE = 1;
    public static final int PERSISTENT_NO_CACHE = 0;
    public static final int PERSISTENT_SCROLLING_CACHE = 2;
    private static final int[] ATTRIBUTES = {android.R.attr.clipChildren, android.R.attr.clipToPadding,
        android.R.attr.descendantFocusability, android.R.attr.addStatesFromChildren,
        android.R.attr.animateLayoutChanges, android.R.attr.splitMotionEvents, android.R.attr.layoutMode,
        android.R.attr.transitionGroup};

    public interface OnHierarchyChangeListener {
        void onChildViewAdded(View parent, View child);

        void onChildViewRemoved(View parent, View child);
    }

    public static class LayoutParams {
        public static final int FILL_PARENT = -1;
        public static final int MATCH_PARENT = -1;
        public static final int WRAP_CONTENT = -2;
        public int width;
        public int height;
        public LayoutAnimationController.AnimationParameters layoutAnimationParameters;

        public LayoutParams(Context context, AttributeSet attributes) {
            TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.layout_width,
                android.R.attr.layout_height});
            setBaseAttributes(values, 0, 1);
            values.recycle();
        }

        public LayoutParams(int width, int height) {
            this.width = width;
            this.height = height;
        }

        public LayoutParams(LayoutParams other) {
            width = other.width;
            height = other.height;
        }

        LayoutParams() {
        }

        protected void setBaseAttributes(TypedArray values, int widthAt, int heightAt) {
            width = values.getLayoutDimension(widthAt, "layout_width");
            height = values.getLayoutDimension(heightAt, "layout_height");
        }

        public void resolveLayoutDirection(int direction) {
        }
    }

    public static class MarginLayoutParams extends LayoutParams {
        private static final int NONE = Integer.MIN_VALUE;
        public int leftMargin;
        public int topMargin;
        public int rightMargin;
        public int bottomMargin;
        private int start = NONE;
        private int end = NONE;
        private int direction;

        public MarginLayoutParams(Context context, AttributeSet attributes) {
            TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.layout_width,
                android.R.attr.layout_height, android.R.attr.layout_margin, android.R.attr.layout_marginHorizontal,
                android.R.attr.layout_marginVertical, android.R.attr.layout_marginLeft,
                android.R.attr.layout_marginTop, android.R.attr.layout_marginRight,
                android.R.attr.layout_marginBottom, android.R.attr.layout_marginStart,
                android.R.attr.layout_marginEnd});
            setBaseAttributes(values, 0, 1);
            int all = values.getDimensionPixelSize(2, NONE);
            if (all != NONE) {
                leftMargin = all;
                topMargin = all;
                rightMargin = all;
                bottomMargin = all;
            } else {
                int sides = values.getDimensionPixelSize(3, NONE);
                int ends = values.getDimensionPixelSize(4, NONE);
                leftMargin = sides != NONE ? sides : values.getDimensionPixelSize(5, 0);
                rightMargin = sides != NONE ? sides : values.getDimensionPixelSize(7, 0);
                topMargin = ends != NONE ? ends : values.getDimensionPixelSize(6, 0);
                bottomMargin = ends != NONE ? ends : values.getDimensionPixelSize(8, 0);
                if (sides == NONE) {
                    start = values.getDimensionPixelSize(9, NONE);
                    end = values.getDimensionPixelSize(10, NONE);
                    resolve();
                }
            }
            values.recycle();
        }

        public MarginLayoutParams(int width, int height) {
            super(width, height);
        }

        public MarginLayoutParams(MarginLayoutParams other) {
            super(other);
            leftMargin = other.leftMargin;
            topMargin = other.topMargin;
            rightMargin = other.rightMargin;
            bottomMargin = other.bottomMargin;
            start = other.start;
            end = other.end;
            direction = other.direction;
        }

        public MarginLayoutParams(LayoutParams other) {
            super(other);
        }

        public void setMargins(int left, int top, int right, int bottom) {
            leftMargin = left;
            topMargin = top;
            rightMargin = right;
            bottomMargin = bottom;
            start = NONE;
            end = NONE;
        }

        private void resolve() {
            boolean isTurned = direction == LAYOUT_DIRECTION_RTL;
            int left = isTurned ? end : start;
            int right = isTurned ? start : end;
            leftMargin = left == NONE ? leftMargin : left;
            rightMargin = right == NONE ? rightMargin : right;
        }

        public void setMarginStart(int margin) {
            start = margin;
            resolve();
        }

        public int getMarginStart() {
            return start != NONE ? start : direction == LAYOUT_DIRECTION_RTL ? rightMargin : leftMargin;
        }

        public void setMarginEnd(int margin) {
            end = margin;
            resolve();
        }

        public int getMarginEnd() {
            return end != NONE ? end : direction == LAYOUT_DIRECTION_RTL ? leftMargin : rightMargin;
        }

        public boolean isMarginRelative() {
            return start != NONE || end != NONE;
        }

        public void setLayoutDirection(int direction) {
            this.direction = direction;
        }

        public int getLayoutDirection() {
            return direction;
        }

        @Override
        public void resolveLayoutDirection(int direction) {
            this.direction = direction;
            resolve();
        }
    }

    private View[] children = new View[4];
    private int count;
    private View focused;
    private View touched;
    private boolean isDisallowed;
    private boolean clipsChildren = true;
    private boolean clipsToPadding = true;
    private boolean takesStates;
    private boolean hasOwnOrder;
    private boolean hasStatic;
    private boolean isSuppressed;
    private boolean wantsLayout;
    private int focusability = FOCUS_BEFORE_DESCENDANTS;
    private int nestedAxes;
    private LayoutTransition transition;
    private LayoutAnimationController layoutAnimation;
    private OnHierarchyChangeListener listener;

    public ViewGroup(Context context) {
        super(context);
        setWillNotDraw(true);
    }

    public ViewGroup(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public ViewGroup(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public ViewGroup(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        setWillNotDraw(true);
        TypedArray values = context.obtainStyledAttributes(attributes, ATTRIBUTES, fromTheme, style);
        clipsChildren = values.getBoolean(0, true);
        clipsToPadding = values.getBoolean(1, true);
        focusability = FOCUS_BEFORE_DESCENDANTS + 0x20000 * values.getInt(2, 0);
        takesStates = values.getBoolean(3, false);
        if (values.getBoolean(4, false)) {
            transition = new LayoutTransition();
        }
        values.recycle();
    }

    // ---- Children ----

    public int getChildCount() {
        return count;
    }

    public View getChildAt(int index) {
        return index < 0 || index >= count ? null : children[index];
    }

    public int indexOfChild(View child) {
        for (int i = 0; i < count; i++) {
            if (children[i] == child) {
                return i;
            }
        }
        return -1;
    }

    public void addView(View child) {
        addView(child, -1);
    }

    public void addView(View child, int index) {
        if (child == null) {
            throw new IllegalArgumentException("Cannot add a null child view to a ViewGroup");
        }
        LayoutParams params = child.getLayoutParams();
        if (params == null) {
            params = generateDefaultLayoutParams();
            if (params == null) {
                throw new IllegalArgumentException("generateDefaultLayoutParams() cannot return null");
            }
        }
        addView(child, index, params);
    }

    public void addView(View child, int width, int height) {
        LayoutParams params = generateDefaultLayoutParams();
        params.width = width;
        params.height = height;
        addView(child, -1, params);
    }

    @Override
    public void addView(View child, LayoutParams params) {
        addView(child, -1, params);
    }

    public void addView(View child, int index, LayoutParams params) {
        if (child == null) {
            throw new IllegalArgumentException("Cannot add a null child view to a ViewGroup");
        }
        requestLayout();
        invalidate(true);
        add(child, index, params, false);
    }

    protected boolean addViewInLayout(View child, int index, LayoutParams params) {
        return addViewInLayout(child, index, params, false);
    }

    protected boolean addViewInLayout(View child, int index, LayoutParams params, boolean isQuiet) {
        child.parent = null;
        add(child, index, params, isQuiet);
        return true;
    }

    private void add(View child, int index, LayoutParams params, boolean isQuiet) {
        if (child.parent != null) {
            throw new IllegalStateException("The specified child already has a parent. You must call removeView() on "
                    + "the child's parent first.");
        }
        if (!checkLayoutParams(params)) {
            params = generateLayoutParams(params);
        }
        child.params = params;
        insert(child, index < 0 ? count : index);
        child.parent = this;
        child.forgetDirection();
        params.resolveLayoutDirection(child.getLayoutDirection());
        if (child.hasFocus()) {
            requestChildFocus(child, child.findFocus());
        }
        if (root != null) {
            child.attach(root, VISIBLE);
        }
        onViewAdded(child);
        if (listener != null) {
            listener.onChildViewAdded(this, child);
        }
        if (takesStates) {
            refreshDrawableState();
        }
    }

    private void insert(View child, int index) {
        if (index > count) {
            throw new IndexOutOfBoundsException("index=" + index + " count=" + count);
        }
        if (count == children.length) {
            children = java.util.Arrays.copyOf(children, count * 2);
        }
        System.arraycopy(children, index, children, index + 1, count - index);
        children[index] = child;
        count++;
    }

    private View take(int index) {
        View child = children[index];
        System.arraycopy(children, index + 1, children, index, count - index - 1);
        children[--count] = null;
        return child;
    }

    @Override
    public void updateViewLayout(View child, LayoutParams params) {
        if (child.parent != this) {
            throw new IllegalArgumentException("Given view not a child of " + this);
        }
        child.setLayoutParams(params);
    }

    @Override
    public void removeView(View child) {
        int index = indexOfChild(child);
        if (index >= 0) {
            removeViewAt(index);
        }
    }

    public void removeViewAt(int index) {
        if (index < 0 || index >= count) {
            throw new NullPointerException("There is no child view at " + index);
        }
        remove(index);
        requestLayout();
        invalidate(true);
    }

    public void removeViewInLayout(View child) {
        int index = indexOfChild(child);
        if (index >= 0) {
            remove(index);
        }
    }

    public void removeViews(int start, int count) {
        removeViewsInLayout(start, count);
        requestLayout();
        invalidate(true);
    }

    public void removeViewsInLayout(int start, int count) {
        for (int i = start + count - 1; i >= start; i--) {
            remove(i);
        }
    }

    public void removeAllViews() {
        removeAllViewsInLayout();
        requestLayout();
        invalidate(true);
    }

    public void removeAllViewsInLayout() {
        for (int i = count - 1; i >= 0; i--) {
            remove(i);
        }
    }

    private void remove(int index) {
        View child = children[index];
        if (child == touched) {
            cancelTouch(child);
        }
        if (child.hasFocus()) {
            child.clearFocus();
        }
        if (focused == child) {
            focused = null;
        }
        if (child.root != null) {
            child.detach();
        }
        int now = index < count && children[index] == child ? index : indexOfChild(child);
        if (now >= 0) {
            take(now);
        }
        child.parent = null;
        child.forgetDirection();
        onViewRemoved(child);
        if (listener != null) {
            listener.onChildViewRemoved(this, child);
        }
    }

    protected void removeDetachedView(View child, boolean isAnimated) {
        if (child == focused) {
            child.clearFocus();
        }
        if (child == touched) {
            cancelTouch(child);
        }
        if (child.root != null) {
            child.detach();
        }
        child.parent = null;
        onViewRemoved(child);
    }

    protected void attachViewToParent(View child, int index, LayoutParams params) {
        child.params = params;
        insert(child, index < 0 ? count : index);
        child.parent = this;
        invalidate(true);
    }

    protected void detachViewFromParent(View child) {
        detachViewFromParent(indexOfChild(child));
    }

    protected void detachViewFromParent(int index) {
        take(index).parent = null;
    }

    protected void detachViewsFromParent(int start, int count) {
        for (int i = 0; i < count; i++) {
            take(start).parent = null;
        }
    }

    protected void detachAllViewsFromParent() {
        while (count > 0) {
            take(count - 1).parent = null;
        }
    }

    protected void cleanupLayoutState(View child) {
    }

    public void onViewAdded(View child) {
    }

    public void onViewRemoved(View child) {
    }

    public void setOnHierarchyChangeListener(OnHierarchyChangeListener listener) {
        this.listener = listener;
    }

    @Override
    public void bringChildToFront(View child) {
        int index = indexOfChild(child);
        if (index >= 0) {
            insert(take(index), count);
            requestLayout();
            invalidate(true);
        }
    }

    void onSetLayoutParams(View child, LayoutParams params) {
    }

    void onChildVisibilityChanged(View child, int old, int now) {
        if (now != VISIBLE && child == touched) {
            cancelTouch(child);
        }
    }

    public LayoutParams generateLayoutParams(AttributeSet attributes) {
        return new LayoutParams(getContext(), attributes);
    }

    protected LayoutParams generateLayoutParams(LayoutParams params) {
        return params;
    }

    protected LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
    }

    protected boolean checkLayoutParams(LayoutParams params) {
        return params != null;
    }

    @Override
    View find(int id) {
        if (id == this.id) {
            return this;
        }
        for (int i = 0; i < count; i++) {
            View found = children[i].find(id);
            if (found != null) {
                return found;
            }
        }
        return null;
    }

    @Override
    View findTag(Object tag) {
        View found = super.findTag(tag);
        for (int i = 0; i < count && found == null; i++) {
            found = children[i].findTag(tag);
        }
        return found;
    }

    @Override
    public void findViewsWithText(ArrayList<View> result, CharSequence text, int flags) {
        super.findViewsWithText(result, text, flags);
        for (int i = 0; i < count; i++) {
            children[i].findViewsWithText(result, text, flags);
        }
    }

    // ---- In a window ----

    @Override
    void attach(ViewRoot root, int visibility) {
        super.attach(root, visibility);
        for (int i = 0; i < count; i++) {
            if (children[i].root == null) {
                children[i].attach(root, visibility);
            }
        }
    }

    @Override
    void detach() {
        cancelTouch(touched);
        for (int i = count - 1; i >= 0; i--) {
            if (i < count && children[i].root != null) {
                children[i].detach();
            }
        }
        super.detach();
    }

    @Override
    void tellShown(boolean isShown) {
        super.tellShown(isShown);
        boolean isInside = isShown && visibility == VISIBLE;
        for (int i = 0; i < count; i++) {
            children[i].tellShown(isInside);
        }
    }

    @Override
    void forgetDirection() {
        super.forgetDirection();
        for (int i = 0; i < count; i++) {
            children[i].forgetDirection();
        }
    }

    @Override
    public void dispatchWindowFocusChanged(boolean hasFocus) {
        super.dispatchWindowFocusChanged(hasFocus);
        for (int i = 0; i < count; i++) {
            children[i].dispatchWindowFocusChanged(hasFocus);
        }
    }

    @Override
    public void dispatchConfigurationChanged(Configuration configuration) {
        super.dispatchConfigurationChanged(configuration);
        for (int i = 0; i < count; i++) {
            children[i].dispatchConfigurationChanged(configuration);
        }
    }

    @Override
    public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
        insets = super.dispatchApplyWindowInsets(insets);
        for (int i = 0; i < count && !insets.isConsumed(); i++) {
            children[i].dispatchApplyWindowInsets(insets);
        }
        return insets;
    }

    @Override
    protected void dispatchVisibilityChanged(View changed, int visibility) {
        super.dispatchVisibilityChanged(changed, visibility);
        for (int i = 0; i < count; i++) {
            children[i].dispatchVisibilityChanged(changed, visibility);
        }
    }

    // ---- Layout ----

    @Override
    protected abstract void onLayout(boolean isChanged, int left, int top, int right, int bottom);

    @Override
    public final void layout(int left, int top, int right, int bottom) {
        if (isSuppressed) {
            wantsLayout = true;
        } else {
            super.layout(left, top, right, bottom);
        }
    }

    public void suppressLayout(boolean isSuppressed) {
        this.isSuppressed = isSuppressed;
        if (!isSuppressed && wantsLayout) {
            wantsLayout = false;
            requestLayout();
        }
    }

    public boolean isLayoutSuppressed() {
        return isSuppressed;
    }

    protected void measureChildren(int widthSpec, int heightSpec) {
        for (int i = 0; i < count; i++) {
            if (children[i].visibility != GONE) {
                measureChild(children[i], widthSpec, heightSpec);
            }
        }
    }

    protected void measureChild(View child, int widthSpec, int heightSpec) {
        LayoutParams params = child.params;
        child.measure(getChildMeasureSpec(widthSpec, getPaddingLeft() + getPaddingRight(), params.width),
                getChildMeasureSpec(heightSpec, getPaddingTop() + getPaddingBottom(), params.height));
    }

    protected void measureChildWithMargins(View child, int widthSpec, int usedWidth, int heightSpec,
            int usedHeight) {
        MarginLayoutParams params = (MarginLayoutParams) child.params;
        child.measure(getChildMeasureSpec(widthSpec, getPaddingLeft() + getPaddingRight() + params.leftMargin
                + params.rightMargin + usedWidth, params.width), getChildMeasureSpec(heightSpec, getPaddingTop()
                + getPaddingBottom() + params.topMargin + params.bottomMargin + usedHeight, params.height));
    }

    public static int getChildMeasureSpec(int spec, int used, int wanted) {
        int mode = MeasureSpec.getMode(spec);
        int size = Math.max(0, MeasureSpec.getSize(spec) - used);
        if (wanted >= 0) {
            return MeasureSpec.makeMeasureSpec(wanted, MeasureSpec.EXACTLY);
        }
        if (wanted == LayoutParams.WRAP_CONTENT && mode == MeasureSpec.EXACTLY) {
            mode = MeasureSpec.AT_MOST;
        }
        return MeasureSpec.makeMeasureSpec(size, mode);
    }

    public void setLayoutTransition(LayoutTransition transition) {
        this.transition = transition;
    }

    public LayoutTransition getLayoutTransition() {
        return transition;
    }

    public void setLayoutAnimation(LayoutAnimationController controller) {
        layoutAnimation = controller;
    }

    public LayoutAnimationController getLayoutAnimation() {
        return layoutAnimation;
    }

    public void setLayoutAnimationListener(Animation.AnimationListener listener) {
    }

    public Animation.AnimationListener getLayoutAnimationListener() {
        return null;
    }

    public void startLayoutAnimation() {
    }

    public void scheduleLayoutAnimation() {
    }

    protected boolean canAnimate() {
        return layoutAnimation != null;
    }

    protected void attachLayoutAnimationParameters(View child, LayoutParams params, int index, int count) {
    }

    public void startViewTransition(View child) {
    }

    public void endViewTransition(View child) {
    }

    public void clearDisappearingChildren() {
    }

    public boolean isTransitionGroup() {
        return getBackground() != null || getTransitionName() != null;
    }

    public void setTransitionGroup(boolean isOn) {
    }

    public int getLayoutMode() {
        return LAYOUT_MODE_CLIP_BOUNDS;
    }

    public void setLayoutMode(int mode) {
    }

    // ---- Drawing ----

    @Override
    protected void dispatchDraw(Canvas canvas) {
        int saved = 0;
        boolean isClipped = clipsToPadding && (getPaddingLeft() | getPaddingTop() | getPaddingRight()
                | getPaddingBottom()) != 0 && hasScrollableContent();
        if (isClipped) {
            saved = canvas.save();
            canvas.clipRect(scrollX + getPaddingLeft(), scrollY + getPaddingTop(), scrollX + getWidth()
                    - getPaddingRight(), scrollY + getHeight() - getPaddingBottom());
        }
        long time = getDrawingTime();
        View[] order = order();
        for (int i = 0; i < count; i++) {
            View child = order[i];
            if (child != null && (child.visibility == VISIBLE || child.getAnimation() != null)) {
                drawChild(canvas, child, time);
            }
        }
        if (isClipped) {
            canvas.restoreToCount(saved);
        }
    }

    /** Whether children may reach into the padding. Only then it pays to keep them out. */
    private boolean hasScrollableContent() {
        if ((scrollX | scrollY) != 0 || clipsPadding()) {
            return true;
        }
        for (int i = 0; i < count; i++) {
            View child = children[i];
            if (child.left < getPaddingLeft() || child.top < getPaddingTop() || child.right > getWidth()
                    - getPaddingRight() || child.bottom > getHeight() - getPaddingBottom() || child.hasMatrix()) {
                return true;
            }
        }
        return false;
    }

    boolean clipsPadding() {
        return false;
    }

    /** The children from the lowest to the highest. */
    private View[] order() {
        boolean hasHeights = false;
        for (int i = 0; i < count && !hasHeights; i++) {
            hasHeights = children[i].getZ() != 0;
        }
        if (!hasHeights && !hasOwnOrder) {
            return children;
        }
        View[] result = new View[count];
        for (int i = 0; i < count; i++) {
            View child = children[hasOwnOrder ? getChildDrawingOrder(count, i) : i];
            int at = i;
            while (at > 0 && result[at - 1].getZ() > child.getZ()) {
                result[at] = result[at - 1];
                at--;
            }
            result[at] = child;
        }
        return result;
    }

    protected boolean drawChild(Canvas canvas, View child, long time) {
        if (hasStatic) {
            Transformation change = new Transformation();
            if (getChildStaticTransformation(child, change)) {
                int saved = canvas.saveLayerAlpha(null, (int) (change.getAlpha() * 255));
                canvas.translate(child.left, child.top);
                canvas.concat(change.getMatrix());
                canvas.translate(-child.left, -child.top);
                child.drawInParent(canvas, this);
                canvas.restoreToCount(saved);
                return false;
            }
        }
        child.drawInParent(canvas, this);
        return child.getAnimation() != null;
    }

    protected void setStaticTransformationsEnabled(boolean isOn) {
        hasStatic = isOn;
    }

    protected boolean getChildStaticTransformation(View child, Transformation result) {
        return false;
    }

    protected boolean isChildrenDrawingOrderEnabled() {
        return hasOwnOrder;
    }

    protected void setChildrenDrawingOrderEnabled(boolean isOn) {
        hasOwnOrder = isOn;
    }

    protected int getChildDrawingOrder(int count, int position) {
        return position;
    }

    public final int getChildDrawingOrder(int position) {
        return getChildDrawingOrder(count, position);
    }

    public boolean getClipChildren() {
        return clipsChildren;
    }

    public void setClipChildren(boolean isOn) {
        clipsChildren = isOn;
        invalidate();
    }

    public boolean getClipToPadding() {
        return clipsToPadding;
    }

    public void setClipToPadding(boolean isOn) {
        clipsToPadding = isOn;
        invalidate();
    }

    @Override
    public ViewGroupOverlay getOverlay() {
        return (ViewGroupOverlay) super.getOverlay();
    }

    @Override
    public final void invalidateChild(View child, Rect area) {
        child.invalidate();
    }

    @Override
    public ViewParent invalidateChildInParent(int[] place, Rect area) {
        return parent;
    }

    @Override
    public void onDescendantInvalidated(View child, View target) {
        if (parent != null) {
            parent.onDescendantInvalidated(this, target);
        }
    }

    @Override
    public void requestTransparentRegion(View child) {
    }

    @Override
    public boolean gatherTransparentRegion(Region region) {
        return true;
    }

    public void setPersistentDrawingCache(int what) {
    }

    public int getPersistentDrawingCache() {
        return PERSISTENT_NO_CACHE;
    }

    public void setAnimationCacheEnabled(boolean isOn) {
    }

    public boolean isAnimationCacheEnabled() {
        return false;
    }

    public void setAlwaysDrawnWithCacheEnabled(boolean isOn) {
    }

    public boolean isAlwaysDrawnWithCacheEnabled() {
        return false;
    }

    protected void setChildrenDrawingCacheEnabled(boolean isOn) {
    }

    protected void setChildrenDrawnWithCacheEnabled(boolean isOn) {
    }

    protected boolean isChildrenDrawnWithCacheEnabled() {
        return false;
    }

    // ---- States ----

    @Override
    protected int[] onCreateDrawableState(int extra) {
        if (!takesStates) {
            return super.onCreateDrawableState(extra);
        }
        int[] all = super.onCreateDrawableState(0);
        for (int i = 0; i < count; i++) {
            int[] more = children[i].getDrawableState();
            int[] both = java.util.Arrays.copyOf(all, all.length + more.length);
            System.arraycopy(more, 0, both, all.length, more.length);
            all = both;
        }
        return java.util.Arrays.copyOf(all, all.length + extra);
    }

    public void setAddStatesFromChildren(boolean isOn) {
        takesStates = isOn;
        refreshDrawableState();
    }

    public boolean addStatesFromChildren() {
        return takesStates;
    }

    @Override
    public void childDrawableStateChanged(View child) {
        if (takesStates) {
            refreshDrawableState();
        }
    }

    @Override
    protected void drawableStateChanged() {
        super.drawableStateChanged();
        for (int i = 0; i < count; i++) {
            if (children[i].isDuplicateParentStateEnabled()) {
                children[i].refreshDrawableState();
            }
        }
    }

    @Override
    public void jumpDrawablesToCurrentState() {
        super.jumpDrawablesToCurrentState();
        for (int i = 0; i < count; i++) {
            children[i].jumpDrawablesToCurrentState();
        }
    }

    @Override
    protected void dispatchSetPressed(boolean isPressed) {
        for (int i = 0; i < count; i++) {
            View child = children[i];
            if (!isPressed || !child.isClickable() && !child.isLongClickable()) {
                child.setPressed(isPressed);
            }
        }
    }

    @Override
    public void dispatchSetSelected(boolean isSelected) {
        for (int i = 0; i < count; i++) {
            children[i].setSelected(isSelected);
        }
    }

    @Override
    public void dispatchSetActivated(boolean isActivated) {
        for (int i = 0; i < count; i++) {
            children[i].setActivated(isActivated);
        }
    }

    @Override
    public void dispatchDrawableHotspotChanged(float x, float y) {
        for (int i = 0; i < count; i++) {
            View child = children[i];
            if (!child.isClickable() && !child.isLongClickable() || child.isDuplicateParentStateEnabled()) {
                child.drawableHotspotChanged(x + scrollX - child.left, y + scrollY - child.top);
            }
        }
    }

    // ---- The mouse ----

    /** Turns a place in this view into one in a child. */
    private float[] inside(View child, float x, float y) {
        float[] place = {x + scrollX - child.left, y + scrollY - child.top};
        if (child.hasMatrix()) {
            android.graphics.Matrix back = new android.graphics.Matrix();
            child.getMatrix().invert(back);
            back.mapPoints(place);
        }
        return place;
    }

    /** The highest child at a place, below the one in the order from the top. */
    private View childAt(float x, float y, View[] order, int below) {
        for (int i = below - 1; i >= 0; i--) {
            View child = order[i];
            if (child == null || child.visibility != VISIBLE && child.getAnimation() == null) {
                continue;
            }
            float[] place = inside(child, x, y);
            if (place[0] >= 0 && place[1] >= 0 && place[0] < child.getWidth() && place[1] < child.getHeight()) {
                return child;
            }
        }
        return null;
    }

    private boolean send(View child, MotionEvent event, int action) {
        MotionEvent copy = MotionEvent.obtain(event);
        copy.setAction(action);
        copy.offsetLocation(scrollX - child.left, scrollY - child.top);
        if (child.hasMatrix()) {
            android.graphics.Matrix back = new android.graphics.Matrix();
            child.getMatrix().invert(back);
            copy.transform(back);
        }
        return child.dispatchTouchEvent(copy);
    }

    private void cancelTouch(View child) {
        if (child != null && touched == child) {
            touched = null;
            long now = now();
            MotionEvent event = MotionEvent.obtain(now, now, MotionEvent.ACTION_CANCEL, 0, 0, 0);
            child.dispatchTouchEvent(event);
        }
    }

    public boolean onInterceptTouchEvent(MotionEvent event) {
        return false;
    }

    @Override
    public void requestDisallowInterceptTouchEvent(boolean isDisallowed) {
        if (this.isDisallowed != isDisallowed) {
            this.isDisallowed = isDisallowed;
            if (parent != null) {
                parent.requestDisallowInterceptTouchEvent(isDisallowed);
            }
        }
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        int action = event.getActionMasked();
        if (action == MotionEvent.ACTION_DOWN) {
            cancelTouch(touched);
            isDisallowed = false;
            stopNestedScroll();
        }
        boolean isTaken = action == MotionEvent.ACTION_DOWN || touched != null;
        if (isTaken && action != MotionEvent.ACTION_CANCEL) {
            isTaken = !isDisallowed && onInterceptTouchEvent(event);
            event.setAction(event.getAction() & ~MotionEvent.ACTION_MASK | action);
        } else {
            isTaken = action != MotionEvent.ACTION_CANCEL;
        }
        boolean isHandled = false;
        if (action == MotionEvent.ACTION_DOWN && !isTaken) {
            View[] order = order();
            int below = count;
            while (touched == null) {
                View child = childAt(event.getX(), event.getY(), order, below);
                if (child == null) {
                    break;
                }
                if (send(child, event, event.getAction())) {
                    touched = child.parent == this ? child : null;
                    isHandled = true;
                    break;
                }
                below = 0;
                while (below < order.length && order[below] != child) {
                    below++;
                }
            }
        }
        if (touched == null) {
            isHandled = isHandled || super.dispatchTouchEvent(event);
        } else if (action != MotionEvent.ACTION_DOWN) {
            View child = touched;
            isHandled = send(child, event, isTaken ? MotionEvent.ACTION_CANCEL : event.getAction());
            if (isTaken) {
                touched = null;
                isHandled = true;
            }
        }
        if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
            touched = null;
            isDisallowed = false;
        }
        return isHandled;
    }

    public boolean shouldDelayChildPressedState() {
        return true;
    }

    public void setMotionEventSplittingEnabled(boolean isOn) {
    }

    public boolean isMotionEventSplittingEnabled() {
        return false;
    }

    public void setTouchscreenBlocksFocus(boolean isOn) {
    }

    public boolean getTouchscreenBlocksFocus() {
        return false;
    }

    public boolean onInterceptHoverEvent(MotionEvent event) {
        return false;
    }

    @Override
    protected boolean dispatchGenericPointerEvent(MotionEvent event) {
        View[] order = order();
        for (int below = count; below > 0;) {
            View child = childAt(event.getX(), event.getY(), order, below);
            if (child == null) {
                return false;
            }
            float[] place = inside(child, event.getX(), event.getY());
            MotionEvent copy = MotionEvent.obtain(event);
            copy.setLocation(place[0], place[1]);
            if (child.dispatchGenericMotionEvent(copy)) {
                return true;
            }
            below = 0;
            while (order[below] != child) {
                below++;
            }
        }
        return false;
    }

    @Override
    void collectUnder(float x, float y, List<View> result) {
        super.collectUnder(x, y, result);
        View child = childAt(x, y, order(), count);
        if (child != null) {
            float[] place = inside(child, x, y);
            child.collectUnder(place[0], place[1], result);
        }
    }

    @Override
    void dispatchCancelPendingInputEvents() {
        super.dispatchCancelPendingInputEvents();
        for (int i = 0; i < count; i++) {
            children[i].dispatchCancelPendingInputEvents();
        }
    }

    @Override
    public boolean showContextMenuForChild(View child) {
        return parent != null && parent.showContextMenuForChild(child);
    }

    @Override
    public boolean showContextMenuForChild(View child, float x, float y) {
        return parent != null && parent.showContextMenuForChild(child, x, y);
    }

    @Override
    public ActionMode startActionModeForChild(View child, ActionMode.Callback callback) {
        return startActionModeForChild(child, callback, ActionMode.TYPE_PRIMARY);
    }

    @Override
    public ActionMode startActionModeForChild(View child, ActionMode.Callback callback, int type) {
        return parent == null ? null : parent.startActionModeForChild(child, callback, type);
    }

    // ---- Keys and focus ----

    @Override
    public boolean dispatchKeyEventPreIme(KeyEvent event) {
        return isFocused() ? super.dispatchKeyEventPreIme(event) : focused != null && focused.dispatchKeyEventPreIme(
                event);
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        return isFocused() ? super.dispatchKeyEvent(event) : focused != null && focused.dispatchKeyEvent(event);
    }

    @Override
    public boolean dispatchKeyShortcutEvent(KeyEvent event) {
        return isFocused() ? super.dispatchKeyShortcutEvent(event) : focused != null && focused
                .dispatchKeyShortcutEvent(event);
    }

    @Override
    boolean dispatchUnhandledKey(KeyEvent event) {
        for (int i = count - 1; i >= 0; i--) {
            if (children[i].visibility == VISIBLE && children[i].dispatchUnhandledKey(event)) {
                return true;
            }
        }
        return super.dispatchUnhandledKey(event);
    }

    public View getFocusedChild() {
        return focused;
    }

    @Override
    public boolean hasFocus() {
        return isFocused() || focused != null;
    }

    @Override
    public View findFocus() {
        return isFocused() ? this : focused == null ? null : focused.findFocus();
    }

    @Override
    public boolean hasFocusable() {
        if (super.hasFocusable()) {
            return true;
        }
        if (visibility != VISIBLE || focusability == FOCUS_BLOCK_DESCENDANTS) {
            return false;
        }
        for (int i = 0; i < count; i++) {
            if (children[i].hasFocusable()) {
                return true;
            }
        }
        return false;
    }

    public int getDescendantFocusability() {
        return focusability;
    }

    public void setDescendantFocusability(int focusability) {
        this.focusability = focusability;
    }

    @Override
    public boolean requestFocus(int direction, Rect from) {
        switch (focusability) {
            case FOCUS_BLOCK_DESCENDANTS:
                return focusMyself(direction, from);
            case FOCUS_AFTER_DESCENDANTS:
                return onRequestFocusInDescendants(direction, from) || focusMyself(direction, from);
            default:
                return focusMyself(direction, from) || onRequestFocusInDescendants(direction, from);
        }
    }

    protected boolean onRequestFocusInDescendants(int direction, Rect from) {
        boolean isForward = (direction & FOCUS_FORWARD) != 0;
        for (int i = 0; i < count; i++) {
            View child = children[isForward ? i : count - 1 - i];
            if (child.visibility == VISIBLE && child.requestFocus(direction, from)) {
                return true;
            }
        }
        return false;
    }

    @Override
    public void requestChildFocus(View child, View target) {
        if (focusability == FOCUS_BLOCK_DESCENDANTS) {
            return;
        }
        loseFocusMyself();
        if (focused != child) {
            if (focused != null) {
                focused.loseFocus();
            }
            focused = child;
        }
        if (parent != null) {
            parent.requestChildFocus(this, target);
        }
    }

    private void loseFocusMyself() {
        super.loseFocus();
    }

    @Override
    void loseFocus() {
        if (focused == null) {
            super.loseFocus();
        } else {
            View old = focused;
            focused = null;
            old.loseFocus();
        }
    }

    @Override
    public void clearFocus() {
        if (focused == null) {
            super.clearFocus();
        } else {
            View old = focused;
            focused = null;
            old.clearFocus();
        }
    }

    @Override
    public void clearChildFocus(View child) {
        focused = null;
        if (parent != null) {
            parent.clearChildFocus(this);
        }
    }

    @Override
    public void focusableViewAvailable(View view) {
        if (parent != null && focusability != FOCUS_BLOCK_DESCENDANTS && !isFocused()) {
            parent.focusableViewAvailable(view);
        }
    }

    @Override
    public View focusSearch(View from, int direction) {
        return parent instanceof ViewGroup ? parent.focusSearch(from, direction) : FocusFinder.getInstance()
                .findNextFocus(this, from, direction);
    }

    @Override
    public void addFocusables(ArrayList<View> result, int direction, int mode) {
        if (visibility != VISIBLE) {
            return;
        }
        int before = result.size();
        if (focusability == FOCUS_BEFORE_DESCENDANTS || focusability == FOCUS_BLOCK_DESCENDANTS) {
            super.addFocusables(result, direction, mode);
        }
        if (focusability != FOCUS_BLOCK_DESCENDANTS) {
            for (int i = 0; i < count; i++) {
                if (children[i].visibility == VISIBLE) {
                    children[i].addFocusables(result, direction, mode);
                }
            }
        }
        if (focusability == FOCUS_AFTER_DESCENDANTS && before == result.size()) {
            super.addFocusables(result, direction, mode);
        }
    }

    @Override
    public void addKeyboardNavigationClusters(Collection<View> result, int direction) {
    }

    @Override
    public void addTouchables(ArrayList<View> result) {
        super.addTouchables(result);
        for (int i = 0; i < count; i++) {
            if (children[i].visibility == VISIBLE) {
                children[i].addTouchables(result);
            }
        }
    }

    @Override
    public boolean dispatchUnhandledMove(View from, int direction) {
        return focused != null && focused.dispatchUnhandledMove(from, direction);
    }

    // ---- Scrolling ----

    @Override
    public boolean requestChildRectangleOnScreen(View child, Rect area, boolean isAtOnce) {
        return false;
    }

    public final void offsetDescendantRectToMyCoords(View child, Rect area) {
        View view = child;
        while (view != this) {
            area.offset(view.left - (view == child ? 0 : view.scrollX), view.top - (view == child ? 0
                    : view.scrollY));
            if (!(view.parent instanceof View)) {
                throw new IllegalArgumentException("parameter must be a descendant of this view");
            }
            view = (View) view.parent;
        }
    }

    public final void offsetRectIntoDescendantCoords(View child, Rect area) {
        Rect way = new Rect();
        offsetDescendantRectToMyCoords(child, way);
        area.offset(-way.left, -way.top);
    }

    @Override
    public boolean getChildVisibleRect(View child, Rect area, Point offset) {
        RectF place = new RectF(area);
        if (child.hasMatrix()) {
            child.getMatrix().mapRect(place);
        }
        int x = child.left - scrollX;
        int y = child.top - scrollY;
        place.offset(x, y);
        if (offset != null) {
            offset.set(offset.x + x, offset.y + y);
        }
        boolean isVisible = !clipsChildren || place.intersect(0, 0, getWidth(), getHeight());
        if (!isVisible) {
            area.setEmpty();
            return false;
        }
        place.round(area);
        return parent == null || parent.getChildVisibleRect(this, area, offset == null ? null : offset);
    }

    @Override
    public boolean onStartNestedScroll(View child, View target, int axes) {
        return false;
    }

    @Override
    public void onNestedScrollAccepted(View child, View target, int axes) {
        nestedAxes = axes;
    }

    @Override
    public void onStopNestedScroll(View child) {
        stopNestedScroll();
        nestedAxes = 0;
    }

    @Override
    public void onNestedScroll(View target, int usedX, int usedY, int restX, int restY) {
        dispatchNestedScroll(usedX, usedY, restX, restY, null);
    }

    @Override
    public void onNestedPreScroll(View target, int x, int y, int[] used) {
        dispatchNestedPreScroll(x, y, used, null);
    }

    @Override
    public boolean onNestedFling(View target, float x, float y, boolean isUsed) {
        return dispatchNestedFling(x, y, isUsed);
    }

    @Override
    public boolean onNestedPreFling(View target, float x, float y) {
        return dispatchNestedPreFling(x, y);
    }

    public int getNestedScrollAxes() {
        return nestedAxes;
    }

    // ---- The rest ----

    @Override
    protected void dispatchSaveInstanceState(SparseArray<Parcelable> result) {
        super.dispatchSaveInstanceState(result);
        for (int i = 0; i < count; i++) {
            if (children[i].isSaveFromParentEnabled()) {
                children[i].dispatchSaveInstanceState(result);
            }
        }
    }

    protected void dispatchFreezeSelfOnly(SparseArray<Parcelable> result) {
        super.dispatchSaveInstanceState(result);
    }

    @Override
    protected void dispatchRestoreInstanceState(SparseArray<Parcelable> states) {
        super.dispatchRestoreInstanceState(states);
        for (int i = 0; i < count; i++) {
            children[i].dispatchRestoreInstanceState(states);
        }
    }

    protected void dispatchThawSelfOnly(SparseArray<Parcelable> states) {
        super.dispatchRestoreInstanceState(states);
    }

    @Override
    public void dispatchStartTemporaryDetach() {
        super.dispatchStartTemporaryDetach();
        for (int i = 0; i < count; i++) {
            children[i].dispatchStartTemporaryDetach();
        }
    }

    @Override
    public void dispatchFinishTemporaryDetach() {
        super.dispatchFinishTemporaryDetach();
        for (int i = 0; i < count; i++) {
            children[i].dispatchFinishTemporaryDetach();
        }
    }

    @Override
    public void recomputeViewAttributes(View child) {
    }

    @Override
    public void childHasTransientStateChanged(View child, boolean hasState) {
    }

    @Override
    public boolean hasTransientState() {
        boolean result = super.hasTransientState();
        for (int i = 0; i < count && !result; i++) {
            result = children[i].hasTransientState();
        }
        return result;
    }

    @Override
    public boolean requestSendAccessibilityEvent(View child, AccessibilityEvent event) {
        return false;
    }

    public boolean onRequestSendAccessibilityEvent(View child, AccessibilityEvent event) {
        return true;
    }

    @Override
    public void addChildrenForAccessibility(ArrayList<View> result) {
        for (int i = 0; i < count; i++) {
            result.add(children[i]);
        }
    }

    @Override
    public void notifySubtreeAccessibilityStateChanged(View child, View source, int kind) {
    }

    @Override
    public boolean onNestedPrePerformAccessibilityAction(View target, int action, Bundle arguments) {
        return false;
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return ViewGroup.class.getName();
    }

    protected void debug(int depth) {
    }
}
