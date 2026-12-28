package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import java.util.ArrayList;
import java.util.List;

/** Puts its views next to each other or next to its own edges, as their rules say. */
public class RelativeLayout extends ViewGroup {
    public static final int ABOVE = 2;
    public static final int ALIGN_BASELINE = 4;
    public static final int ALIGN_BOTTOM = 8;
    public static final int ALIGN_END = 19;
    public static final int ALIGN_LEFT = 5;
    public static final int ALIGN_PARENT_BOTTOM = 12;
    public static final int ALIGN_PARENT_END = 21;
    public static final int ALIGN_PARENT_LEFT = 9;
    public static final int ALIGN_PARENT_RIGHT = 11;
    public static final int ALIGN_PARENT_START = 20;
    public static final int ALIGN_PARENT_TOP = 10;
    public static final int ALIGN_RIGHT = 7;
    public static final int ALIGN_START = 18;
    public static final int ALIGN_TOP = 6;
    public static final int BELOW = 3;
    public static final int CENTER_HORIZONTAL = 14;
    public static final int CENTER_IN_PARENT = 13;
    public static final int CENTER_VERTICAL = 15;
    public static final int END_OF = 17;
    public static final int LEFT_OF = 0;
    public static final int RIGHT_OF = 1;
    public static final int START_OF = 16;
    public static final int TRUE = -1;
    private static final int COUNT = 22;
    private static final int NONE = Integer.MIN_VALUE;
    private static final int[] RULES = {android.R.attr.layout_toLeftOf, android.R.attr.layout_toRightOf,
        android.R.attr.layout_above, android.R.attr.layout_below, android.R.attr.layout_alignBaseline,
        android.R.attr.layout_alignLeft, android.R.attr.layout_alignTop, android.R.attr.layout_alignRight,
        android.R.attr.layout_alignBottom, android.R.attr.layout_alignParentLeft,
        android.R.attr.layout_alignParentTop, android.R.attr.layout_alignParentRight,
        android.R.attr.layout_alignParentBottom, android.R.attr.layout_centerInParent,
        android.R.attr.layout_centerHorizontal, android.R.attr.layout_centerVertical,
        android.R.attr.layout_toStartOf, android.R.attr.layout_toEndOf, android.R.attr.layout_alignStart,
        android.R.attr.layout_alignEnd, android.R.attr.layout_alignParentStart,
        android.R.attr.layout_alignParentEnd, android.R.attr.layout_alignWithParentIfMissing};
    /** For each rule about a start or an end: what it is when the text goes to the right, and to the left. */
    private static final int[][] TURNED = {{START_OF, LEFT_OF, RIGHT_OF}, {END_OF, RIGHT_OF, LEFT_OF},
        {ALIGN_START, ALIGN_LEFT, ALIGN_RIGHT}, {ALIGN_END, ALIGN_RIGHT, ALIGN_LEFT},
        {ALIGN_PARENT_START, ALIGN_PARENT_LEFT, ALIGN_PARENT_RIGHT},
        {ALIGN_PARENT_END, ALIGN_PARENT_RIGHT, ALIGN_PARENT_LEFT}};
    private static final int[] ACROSS = {LEFT_OF, RIGHT_OF, ALIGN_LEFT, ALIGN_RIGHT};
    private static final int[] DOWN = {ABOVE, BELOW, ALIGN_BASELINE, ALIGN_TOP, ALIGN_BOTTOM};

    public static class LayoutParams extends MarginLayoutParams {
        public boolean alignWithParent;
        private final int[] rules = new int[COUNT];
        private int[] turned = rules;
        private int left;
        private int top;
        private int right;
        private int bottom;

        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
            TypedArray values = context.obtainStyledAttributes(attributes, RULES);
            for (int rule = 0; rule < COUNT; rule++) {
                boolean isParent = rule >= ALIGN_PARENT_LEFT && rule <= CENTER_VERTICAL || rule
                        >= ALIGN_PARENT_START;
                rules[rule] = isParent ? values.getBoolean(rule, false) ? TRUE : 0 : values.getResourceId(rule, 0);
            }
            alignWithParent = values.getBoolean(COUNT, false);
            values.recycle();
        }

        public LayoutParams(int width, int height) {
            super(width, height);
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
        }

        public LayoutParams(MarginLayoutParams other) {
            super(other);
        }

        public LayoutParams(LayoutParams other) {
            super((MarginLayoutParams) other);
            alignWithParent = other.alignWithParent;
            System.arraycopy(other.rules, 0, rules, 0, COUNT);
        }

        public void addRule(int rule) {
            addRule(rule, TRUE);
        }

        public void addRule(int rule, int subject) {
            rules[rule] = subject;
        }

        public void removeRule(int rule) {
            rules[rule] = 0;
        }

        public int getRule(int rule) {
            return rules[rule];
        }

        public int[] getRules() {
            return turned;
        }

        public String debug(String above) {
            return above + "ViewGroup.LayoutParams={ width=" + width + ", height=" + height + " }";
        }

        /** Makes left and right out of start and end. */
        @Override
        public void resolveLayoutDirection(int direction) {
            super.resolveLayoutDirection(direction);
            turned = rules.clone();
            for (int[] each : TURNED) {
                if (rules[each[0]] != 0) {
                    turned[each[direction == LAYOUT_DIRECTION_RTL ? 2 : 1]] = rules[each[0]];
                }
            }
        }
    }

    private int gravity = Gravity.START | Gravity.TOP;
    private int ignored;
    private int baseline = -1;

    public RelativeLayout(Context context) {
        this(context, null);
    }

    public RelativeLayout(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public RelativeLayout(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public RelativeLayout(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.gravity,
            android.R.attr.ignoreGravity}, fromTheme, style);
        ignored = values.getResourceId(1, 0);
        setGravity(values.getInt(0, gravity));
        values.recycle();
    }

    public void setGravity(int wanted) {
        int next = wanted;
        if ((next & Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK) == 0) {
            next |= Gravity.START;
        }
        if ((next & Gravity.VERTICAL_GRAVITY_MASK) == 0) {
            next |= Gravity.TOP;
        }
        gravity = next;
        requestLayout();
    }

    public int getGravity() {
        return gravity;
    }

    public void setHorizontalGravity(int side) {
        setGravity(gravity & ~Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK | side
                & Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK);
    }

    public void setVerticalGravity(int side) {
        setGravity(gravity & ~Gravity.VERTICAL_GRAVITY_MASK | side & Gravity.VERTICAL_GRAVITY_MASK);
    }

    public void setIgnoreGravity(int id) {
        ignored = id;
    }

    public int getIgnoreGravity() {
        return ignored;
    }

    private View child(int id) {
        for (int i = 0; i < getChildCount(); i++) {
            if (getChildAt(i).getId() == id) {
                return getChildAt(i);
            }
        }
        return null;
    }

    /** The view that a rule is about. Views that are gone pass on to the one that they were next to. */
    private View subject(int[] rules, int rule) {
        int id = rules[rule];
        for (int tries = 0; id != 0 && tries < getChildCount() + 1; tries++) {
            View found = child(id);
            if (found == null || found.getVisibility() != GONE) {
                return found;
            }
            id = ((LayoutParams) found.getLayoutParams()).turned[rule];
        }
        return null;
    }

    /** Puts views after the ones that their rules are about. */
    private List<View> sorted(int[] rules) {
        List<View> result = new ArrayList<>();
        List<View> waiting = new ArrayList<>();
        for (int i = 0; i < getChildCount(); i++) {
            waiting.add(getChildAt(i));
        }
        while (!waiting.isEmpty()) {
            int before = waiting.size();
            for (int i = 0; i < waiting.size();) {
                View view = waiting.get(i);
                boolean isReady = true;
                for (int rule : rules) {
                    int id = ((LayoutParams) view.getLayoutParams()).turned[rule];
                    View other = id == 0 ? null : child(id);
                    isReady &= other == null || other == view || result.contains(other);
                }
                if (isReady) {
                    result.add(view);
                    waiting.remove(i);
                } else {
                    i++;
                }
            }
            if (waiting.size() == before) {
                throw new IllegalStateException("Circular dependencies cannot exist in RelativeLayout");
            }
        }
        return result;
    }

    private static LayoutParams of(View view) {
        return (LayoutParams) view.getLayoutParams();
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        int widthMode = MeasureSpec.getMode(widthSpec);
        int heightMode = MeasureSpec.getMode(heightSpec);
        int mine = widthMode == MeasureSpec.UNSPECIFIED ? -1 : MeasureSpec.getSize(widthSpec);
        int mineHigh = heightMode == MeasureSpec.UNSPECIFIED ? -1 : MeasureSpec.getSize(heightSpec);
        for (int i = 0; i < getChildCount(); i++) {
            of(getChildAt(i)).resolveLayoutDirection(getLayoutDirection());
        }
        List<View> across = sorted(ACROSS);
        List<View> down = sorted(DOWN);
        boolean isWrapped = widthMode != MeasureSpec.EXACTLY;
        boolean isWrappedHigh = heightMode != MeasureSpec.EXACTLY;
        for (View child : across) {
            if (child.getVisibility() != GONE) {
                LayoutParams params = of(child);
                rulesAcross(params, mine);
                int width = spec(params.left, params.right, params.width, params.leftMargin, params.rightMargin,
                        getPaddingLeft(), getPaddingRight(), mine);
                int most = mineHigh < 0 ? 0 : Math.max(0, mineHigh - getPaddingTop() - getPaddingBottom()
                        - params.topMargin - params.bottomMargin);
                int height = mineHigh < 0 ? params.height >= 0 ? MeasureSpec.makeMeasureSpec(params.height,
                        MeasureSpec.EXACTLY) : MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED) : MeasureSpec
                        .makeMeasureSpec(most, params.width == LayoutParams.MATCH_PARENT ? MeasureSpec.EXACTLY
                        : MeasureSpec.AT_MOST);
                child.measure(width, height);
                placeAcross(child, params, mine, isWrapped);
            }
        }
        int widest = 0;
        int highest = 0;
        for (View child : down) {
            if (child.getVisibility() != GONE) {
                LayoutParams params = of(child);
                rulesDown(params, mineHigh, child.getBaseline());
                int width = MeasureSpec.makeMeasureSpec(Math.max(0, params.right - params.left),
                        MeasureSpec.EXACTLY);
                int height = spec(params.top, params.bottom, params.height, params.topMargin, params.bottomMargin,
                        getPaddingTop(), getPaddingBottom(), mineHigh);
                child.measure(width, height);
                placeDown(child, params, mineHigh, isWrappedHigh);
                widest = Math.max(widest, params.right + params.rightMargin);
                highest = Math.max(highest, params.bottom + params.bottomMargin);
            }
        }
        int width = mine;
        int height = mineHigh;
        if (isWrapped) {
            width = resolveSize(Math.max(widest + getPaddingRight(), getSuggestedMinimumWidth()), widthSpec);
            int added = getLayoutParams() != null && getLayoutParams().width >= 0 ? Math.max(width, getLayoutParams()
                    .width) : width;
            width = resolveSize(added, widthSpec);
        }
        if (isWrappedHigh) {
            height = resolveSize(Math.max(highest + getPaddingBottom(), getSuggestedMinimumHeight()), heightSpec);
        }
        settle(width, height, isWrapped, isWrappedHigh);
        align(width, height);
        baseline = -1;
        for (View child : down) {
            if (child.getVisibility() != GONE && baseline < 0 && child.getBaseline() >= 0) {
                baseline = of(child).top + child.getBaseline();
            }
        }
        setMeasuredDimension(width, height);
    }

    /** Now that the size is known, views at the right or bottom edge and centered ones get their place. */
    private void settle(int width, int height, boolean isWrapped, boolean isWrappedHigh) {
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = of(child);
            int[] rules = params.turned;
            if (isWrapped) {
                int childWidth = child.getMeasuredWidth();
                if (rules[CENTER_IN_PARENT] != 0 || rules[CENTER_HORIZONTAL] != 0) {
                    params.left = (width - childWidth) / 2;
                    params.right = params.left + childWidth;
                } else if (rules[ALIGN_PARENT_RIGHT] != 0) {
                    params.left = width - getPaddingRight() - childWidth;
                    params.right = params.left + childWidth;
                }
            }
            if (isWrappedHigh) {
                int childHeight = child.getMeasuredHeight();
                if (rules[CENTER_IN_PARENT] != 0 || rules[CENTER_VERTICAL] != 0) {
                    params.top = (height - childHeight) / 2;
                    params.bottom = params.top + childHeight;
                } else if (rules[ALIGN_PARENT_BOTTOM] != 0) {
                    params.top = height - getPaddingBottom() - childHeight;
                    params.bottom = params.top + childHeight;
                }
            }
        }
    }

    private void align(int width, int height) {
        int side = Gravity.getAbsoluteGravity(gravity, getLayoutDirection());
        boolean isMovedAcross = (side & Gravity.HORIZONTAL_GRAVITY_MASK) != Gravity.LEFT;
        boolean isMovedDown = (side & Gravity.VERTICAL_GRAVITY_MASK) != Gravity.TOP;
        if (!isMovedAcross && !isMovedDown) {
            return;
        }
        int left = Integer.MAX_VALUE;
        int top = Integer.MAX_VALUE;
        int right = Integer.MIN_VALUE;
        int bottom = Integer.MIN_VALUE;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() != GONE && (ignored == 0 || child.getId() != ignored)) {
                LayoutParams params = of(child);
                left = Math.min(left, params.left - params.leftMargin);
                top = Math.min(top, params.top - params.topMargin);
                right = Math.max(right, params.right + params.rightMargin);
                bottom = Math.max(bottom, params.bottom + params.bottomMargin);
            }
        }
        if (left == Integer.MAX_VALUE) {
            return;
        }
        android.graphics.Rect inside = new android.graphics.Rect(getPaddingLeft(), getPaddingTop(), width
                - getPaddingRight(), height - getPaddingBottom());
        android.graphics.Rect result = new android.graphics.Rect();
        Gravity.apply(gravity, right - left, bottom - top, inside, result, getLayoutDirection());
        int x = isMovedAcross ? result.left - left : 0;
        int y = isMovedDown ? result.top - top : 0;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() != GONE && (ignored == 0 || child.getId() != ignored)) {
                LayoutParams params = of(child);
                params.left += x;
                params.right += x;
                params.top += y;
                params.bottom += y;
            }
        }
    }

    private void rulesAcross(LayoutParams params, int mine) {
        int[] rules = params.turned;
        params.left = NONE;
        params.right = NONE;
        View other = subject(rules, LEFT_OF);
        if (other != null) {
            params.right = of(other).left - of(other).leftMargin - params.rightMargin;
        } else if (params.alignWithParent && rules[LEFT_OF] != 0 && mine >= 0) {
            params.right = mine - getPaddingRight() - params.rightMargin;
        }
        other = subject(rules, RIGHT_OF);
        if (other != null) {
            params.left = of(other).right + of(other).rightMargin + params.leftMargin;
        } else if (params.alignWithParent && rules[RIGHT_OF] != 0) {
            params.left = getPaddingLeft() + params.leftMargin;
        }
        other = subject(rules, ALIGN_LEFT);
        if (other != null) {
            params.left = of(other).left + params.leftMargin;
        } else if (params.alignWithParent && rules[ALIGN_LEFT] != 0) {
            params.left = getPaddingLeft() + params.leftMargin;
        }
        other = subject(rules, ALIGN_RIGHT);
        if (other != null) {
            params.right = of(other).right - params.rightMargin;
        } else if (params.alignWithParent && rules[ALIGN_RIGHT] != 0 && mine >= 0) {
            params.right = mine - getPaddingRight() - params.rightMargin;
        }
        if (rules[ALIGN_PARENT_LEFT] != 0) {
            params.left = getPaddingLeft() + params.leftMargin;
        }
        if (rules[ALIGN_PARENT_RIGHT] != 0 && mine >= 0) {
            params.right = mine - getPaddingRight() - params.rightMargin;
        }
    }

    private void rulesDown(LayoutParams params, int mine, int base) {
        int[] rules = params.turned;
        params.top = NONE;
        params.bottom = NONE;
        View level = subject(rules, ALIGN_BASELINE);
        if (level != null && level.getBaseline() >= 0) {
            params.top = of(level).top + level.getBaseline() - Math.max(0, base);
            return;
        }
        View other = subject(rules, ABOVE);
        if (other != null) {
            params.bottom = of(other).top - of(other).topMargin - params.bottomMargin;
        } else if (params.alignWithParent && rules[ABOVE] != 0 && mine >= 0) {
            params.bottom = mine - getPaddingBottom() - params.bottomMargin;
        }
        other = subject(rules, BELOW);
        if (other != null) {
            params.top = of(other).bottom + of(other).bottomMargin + params.topMargin;
        } else if (params.alignWithParent && rules[BELOW] != 0) {
            params.top = getPaddingTop() + params.topMargin;
        }
        other = subject(rules, ALIGN_TOP);
        if (other != null) {
            params.top = of(other).top + params.topMargin;
        } else if (params.alignWithParent && rules[ALIGN_TOP] != 0) {
            params.top = getPaddingTop() + params.topMargin;
        }
        other = subject(rules, ALIGN_BOTTOM);
        if (other != null) {
            params.bottom = of(other).bottom - params.bottomMargin;
        } else if (params.alignWithParent && rules[ALIGN_BOTTOM] != 0 && mine >= 0) {
            params.bottom = mine - getPaddingBottom() - params.bottomMargin;
        }
        if (rules[ALIGN_PARENT_TOP] != 0) {
            params.top = getPaddingTop() + params.topMargin;
        }
        if (rules[ALIGN_PARENT_BOTTOM] != 0 && mine >= 0) {
            params.bottom = mine - getPaddingBottom() - params.bottomMargin;
        }
    }

    private static int spec(int start, int end, int size, int startMargin, int endMargin, int startPadding,
            int endPadding, int mine) {
        if (mine < 0) {
            if (start != NONE && end != NONE) {
                return MeasureSpec.makeMeasureSpec(Math.max(0, end - start), MeasureSpec.EXACTLY);
            }
            return size >= 0 ? MeasureSpec.makeMeasureSpec(size, MeasureSpec.EXACTLY) : MeasureSpec.makeMeasureSpec(0,
                    MeasureSpec.UNSPECIFIED);
        }
        int from = start == NONE ? startPadding + startMargin : start;
        int to = end == NONE ? mine - endPadding - endMargin : end;
        int room = Math.max(0, to - from);
        if (start != NONE && end != NONE) {
            return MeasureSpec.makeMeasureSpec(room, MeasureSpec.EXACTLY);
        }
        if (size >= 0) {
            return MeasureSpec.makeMeasureSpec(Math.min(room, size), MeasureSpec.EXACTLY);
        }
        return MeasureSpec.makeMeasureSpec(room, size == LayoutParams.MATCH_PARENT ? MeasureSpec.EXACTLY
                : MeasureSpec.AT_MOST);
    }

    private void placeAcross(View child, LayoutParams params, int mine, boolean isWrapped) {
        int width = child.getMeasuredWidth();
        if (params.left == NONE && params.right != NONE) {
            params.left = params.right - width;
        } else if (params.left != NONE && params.right == NONE) {
            params.right = params.left + width;
        } else if (params.left == NONE) {
            int[] rules = params.turned;
            boolean isCentered = rules[CENTER_IN_PARENT] != 0 || rules[CENTER_HORIZONTAL] != 0;
            if (isCentered && !isWrapped) {
                params.left = (mine - width) / 2;
            } else if (getLayoutDirection() == LAYOUT_DIRECTION_RTL && !isWrapped) {
                params.left = mine - getPaddingRight() - params.rightMargin - width;
            } else {
                params.left = getPaddingLeft() + params.leftMargin;
            }
            params.right = params.left + width;
        }
    }

    private void placeDown(View child, LayoutParams params, int mine, boolean isWrapped) {
        int height = child.getMeasuredHeight();
        if (params.top == NONE && params.bottom != NONE) {
            params.top = params.bottom - height;
        } else if (params.top != NONE && params.bottom == NONE) {
            params.bottom = params.top + height;
        } else if (params.top == NONE) {
            int[] rules = params.turned;
            boolean isCentered = rules[CENTER_IN_PARENT] != 0 || rules[CENTER_VERTICAL] != 0;
            params.top = isCentered && !isWrapped ? (mine - height) / 2 : getPaddingTop() + params.topMargin;
            params.bottom = params.top + height;
        }
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() != GONE) {
                LayoutParams params = of(child);
                child.layout(params.left, params.top, params.right, params.bottom);
            }
        }
    }

    @Override
    public int getBaseline() {
        return baseline >= 0 ? baseline : super.getBaseline();
    }

    @Override
    public LayoutParams generateLayoutParams(AttributeSet attributes) {
        return new LayoutParams(getContext(), attributes);
    }

    @Override
    protected ViewGroup.LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
    }

    @Override
    protected ViewGroup.LayoutParams generateLayoutParams(ViewGroup.LayoutParams params) {
        if (params instanceof LayoutParams) {
            return new LayoutParams((LayoutParams) params);
        }
        return params instanceof MarginLayoutParams ? new LayoutParams((MarginLayoutParams) params)
                : new LayoutParams(params);
    }

    @Override
    protected boolean checkLayoutParams(ViewGroup.LayoutParams params) {
        return params instanceof LayoutParams;
    }

    @Override
    public boolean shouldDelayChildPressedState() {
        return false;
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return RelativeLayout.class.getName();
    }
}
