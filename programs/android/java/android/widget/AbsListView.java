package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;
import android.os.Parcelable;
import android.util.AttributeSet;
import android.util.LongSparseArray;
import android.util.SparseBooleanArray;
import android.view.ActionMode;
import android.view.ContextMenu;
import android.view.HapticFeedbackConstants;
import android.view.KeyEvent;
import android.view.Menu;
import android.view.MenuItem;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.ViewGroup;
import java.util.ArrayList;
import java.util.List;
import uno.Drag;

/** Rows of views, of which only the visible ones exist. The others are made when they are scrolled to. */
public abstract class AbsListView extends AdapterView<ListAdapter> implements Drag.Target, Filter.FilterListener {
    public static final int CHOICE_MODE_MULTIPLE = 2;
    public static final int CHOICE_MODE_MULTIPLE_MODAL = 3;
    public static final int CHOICE_MODE_NONE = 0;
    public static final int CHOICE_MODE_SINGLE = 1;
    public static final int TRANSCRIPT_MODE_ALWAYS_SCROLL = 2;
    public static final int TRANSCRIPT_MODE_DISABLED = 0;
    public static final int TRANSCRIPT_MODE_NORMAL = 1;
    private static final int WHEEL_STEP = 48;

    public interface OnScrollListener {
        int SCROLL_STATE_IDLE = 0;
        int SCROLL_STATE_TOUCH_SCROLL = 1;
        int SCROLL_STATE_FLING = 2;

        void onScrollStateChanged(AbsListView view, int state);

        void onScroll(AbsListView view, int first, int visible, int total);
    }

    public interface RecyclerListener {
        void onMovedToScrapHeap(View view);
    }

    public interface MultiChoiceModeListener extends ActionMode.Callback {
        void onItemCheckedStateChanged(ActionMode mode, int position, long id, boolean isChecked);
    }

    public interface SelectionBoundsAdjuster {
        void adjustListItemSelectionBounds(Rect bounds);
    }

    public static class LayoutParams extends ViewGroup.LayoutParams {
        int type;
        boolean isUsed;

        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
        }

        public LayoutParams(int width, int height) {
            super(width, height);
        }

        public LayoutParams(int width, int height, int type) {
            super(width, height);
            this.type = type;
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
        }
    }

    /** What stays when the screen is built anew. */
    static class SavedState extends BaseSavedState {
        int first;
        int top;
        SparseBooleanArray checked;

        SavedState(Parcelable above) {
            super(above);
        }
    }

    ListAdapter adapter;
    Drawable selector;
    private boolean isSelectorOnTop;
    private final Rect selectorArea = new Rect();
    private int selectorPosition = INVALID_POSITION;
    private List<View>[] spare;
    private final Drag drag = new Drag(this, this, false);
    private final OverScroller scroller;
    private int flungFrom;
    private int state;
    private OnScrollListener onScroll;
    private RecyclerListener onRecycle;
    private Watcher watcher;
    private boolean hasChanged = true;
    private int wantedFirst = -1;
    private int wantedTop;
    private int widthSpec;
    private int pressed = INVALID_POSITION;
    private Runnable press;
    private Runnable longPress;
    private boolean hasLongPressed;
    private int choiceMode;
    private SparseBooleanArray checked = new SparseBooleanArray();
    private final LongSparseArray<Integer> checkedIds = new LongSparseArray<>();
    private MultiChoiceModeListener onMultiChoice;
    private ActionMode mode;
    private int transcript;
    private boolean startsAtEnd;
    private boolean canFilter;
    private CharSequence filterText;
    private ContextMenu.ContextMenuInfo menuInfo;
    private boolean usesKeys;

    public AbsListView(Context context) {
        this(context, null);
    }

    public AbsListView(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.absListViewStyle);
    }

    public AbsListView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public AbsListView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        scroller = new OverScroller(context);
        setClickable(true);
        setFocusable(true);
        setFocusableInTouchMode(true);
        setWillNotDraw(false);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.listSelector,
            android.R.attr.drawSelectorOnTop, android.R.attr.stackFromBottom, android.R.attr.transcriptMode,
            android.R.attr.choiceMode, android.R.attr.textFilterEnabled}, fromTheme, style);
        if (values.getDrawable(0) != null) {
            setSelector(values.getDrawable(0));
        }
        isSelectorOnTop = values.getBoolean(1, false);
        startsAtEnd = values.getBoolean(2, false);
        transcript = values.getInt(3, TRANSCRIPT_MODE_DISABLED);
        choiceMode = values.getInt(4, CHOICE_MODE_NONE);
        canFilter = values.getBoolean(5, false);
        values.recycle();
    }

    // ---- What lists and grids do differently ----

    /** How many things are next to each other. */
    int columns() {
        return 1;
    }

    /** The empty room between two rows. */
    int gap() {
        return 0;
    }

    int columnWidth() {
        return Math.max(0, getWidth() - getPaddingLeft() - getPaddingRight());
    }

    int columnX(int column) {
        return getPaddingLeft();
    }

    // ---- The adapter ----

    @Override
    public ListAdapter getAdapter() {
        return adapter;
    }

    @Override
    @SuppressWarnings("unchecked")
    public void setAdapter(ListAdapter next) {
        if (adapter != null && watcher != null) {
            adapter.unregisterDataSetObserver(watcher);
        }
        stop();
        detachAll();
        adapter = next;
        spare = new List[next == null ? 1 : Math.max(1, next.getViewTypeCount())];
        first = 0;
        wantedFirst = -1;
        selected = INVALID_POSITION;
        hideSelector();
        clearChoices();
        if (next != null) {
            watcher = new Watcher();
            next.registerDataSetObserver(watcher);
        }
        hasChanged = true;
        checkEmpty();
        requestLayout();
        invalidate();
    }

    @Override
    void dataChanged() {
        hasChanged = true;
        keepChoices();
        super.dataChanged();
        checkSelection();
    }

    protected void handleDataChanged() {
    }

    public void invalidateViews() {
        hasChanged = true;
        requestLayout();
        invalidate();
    }

    // ---- Views that can be used again ----

    private void keep(View view) {
        LayoutParams params = (LayoutParams) view.getLayoutParams();
        if (params.type < 0 || params.type >= spare.length) {
            return;
        }
        if (spare[params.type] == null) {
            spare[params.type] = new ArrayList<>();
        }
        spare[params.type].add(view);
        if (onRecycle != null) {
            onRecycle.onMovedToScrapHeap(view);
        }
    }

    private void drop(int index) {
        View child = getChildAt(index);
        child.setPressed(false);
        super.removeViewsInLayout(index, 1);
        keep(child);
    }

    private void detachAll() {
        while (getChildCount() > 0) {
            drop(getChildCount() - 1);
        }
        removeAllViewsInLayout();
    }

    public void setRecyclerListener(RecyclerListener listener) {
        onRecycle = listener;
    }

    public void reclaimViews(List<View> result) {
        for (List<View> each : spare) {
            if (each != null) {
                result.addAll(each);
                each.clear();
            }
        }
    }

    /** Gets the view of a thing, measured but without a place. */
    private View make(int position, int width) {
        int type = adapter.getItemViewType(position);
        View old = null;
        if (type >= 0 && type < spare.length && spare[type] != null && !spare[type].isEmpty()) {
            old = spare[type].remove(spare[type].size() - 1);
        }
        View view = adapter.getView(position, old, this);
        if (old != null && view != old) {
            spare[type].add(old);
        }
        ViewGroup.LayoutParams given = view.getLayoutParams();
        LayoutParams params = given instanceof LayoutParams ? (LayoutParams) given : given == null ? new LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT) : new LayoutParams(given);
        params.type = type;
        if (params != given) {
            view.setLayoutParams(params);
        }
        showChecked(view, position);
        view.setSelected(position == selected && usesKeys && !isInTouchMode());
        measure(view, width);
        return view;
    }

    private static void measure(View view, int width) {
        ViewGroup.LayoutParams params = view.getLayoutParams();
        int height = params.height > 0 ? MeasureSpec.makeMeasureSpec(params.height, MeasureSpec.EXACTLY) : MeasureSpec
                .makeMeasureSpec(0, MeasureSpec.UNSPECIFIED);
        view.measure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY), height);
    }

    // ---- Size ----

    /** The height of some of the first rows, for lists that are as high as what they show. */
    int measureRows(int width, int most) {
        int height = 0;
        int count = getCount();
        int columns = columns();
        for (int position = 0; position < count && height < most; position += columns) {
            int row = 0;
            for (int column = 0; column < columns && position + column < count; column++) {
                View view = make(position + column, width);
                row = Math.max(row, view.getMeasuredHeight());
                keep(view);
            }
            height += row + (position == 0 ? 0 : gap());
        }
        return Math.min(height, most);
    }

    /** The width of the widest of the first things, for drop-down lists. */
    int measureWidest(int most) {
        int widest = 0;
        for (int position = 0; position < Math.min(getCount(), 100); position++) {
            View view = make(position, most);
            view.measure(MeasureSpec.makeMeasureSpec(most, MeasureSpec.AT_MOST), 0);
            widest = Math.max(widest, view.getMeasuredWidth());
            keep(view);
        }
        return widest;
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        this.widthSpec = widthSpec;
        int width = MeasureSpec.getSize(widthSpec);
        int height = MeasureSpec.getSize(heightSpec);
        int besides = getPaddingLeft() + getPaddingRight();
        if (MeasureSpec.getMode(widthSpec) == MeasureSpec.UNSPECIFIED) {
            width = (adapter == null ? 0 : measureWidest(1 << 16)) + besides;
        }
        if (MeasureSpec.getMode(heightSpec) != MeasureSpec.EXACTLY) {
            int around = getPaddingTop() + getPaddingBottom();
            // Without a limit a list is only as high as its first row, as inside a scroll view.
            int most = MeasureSpec.getMode(heightSpec) == MeasureSpec.UNSPECIFIED ? 1 : height - around;
            int rows = adapter == null || getCount() == 0 ? 0 : most == 1 ? firstRow(widthOfColumn(width - besides))
                    : measureRows(widthOfColumn(width - besides), Math.max(0, most));
            height = rows + around;
        }
        setMeasuredDimension(width, Math.max(height, getSuggestedMinimumHeight()));
    }

    int widthOfColumn(int room) {
        return Math.max(0, room);
    }

    private int firstRow(int width) {
        View view = make(0, width);
        int height = view.getMeasuredHeight();
        keep(view);
        return height;
    }

    // ---- Placing the rows ----

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        if (isChanged) {
            hasChanged = true;
        }
        layoutChildren();
    }

    @Override
    protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
        super.onSizeChanged(width, height, oldWidth, oldHeight);
        hasChanged = true;
    }

    private int startOfRow(int position) {
        return position - position % columns();
    }

    private int innerBottom() {
        return getHeight() - getPaddingBottom();
    }

    protected void layoutChildren() {
        if (adapter == null || getCount() == 0) {
            detachAll();
            first = 0;
            hideSelector();
            tellScrolled();
            return;
        }
        int count = getCount();
        boolean wasAtEnd = getChildCount() > 0 && !canScrollDown();
        int start = first;
        int top = getChildCount() > 0 ? getChildAt(0).getTop() : getPaddingTop();
        boolean isAtStart = getChildCount() == 0;
        if (wantedFirst >= 0) {
            start = wantedFirst;
            top = getPaddingTop() + wantedTop;
            wantedFirst = -1;
        } else if (hasChanged && wasAtEnd && transcript != TRANSCRIPT_MODE_DISABLED || transcript
                == TRANSCRIPT_MODE_ALWAYS_SCROLL && hasChanged || isAtStart && startsAtEnd) {
            start = count - 1;
            top = innerBottom();
        }
        hasChanged = false;
        detachAll();
        first = startOfRow(Math.max(0, Math.min(start, count - 1)));
        fillDown(first, top);
        settle();
        selected = selected >= count ? INVALID_POSITION : selected;
        followSelector();
        tellScrolled();
        invalidate();
    }

    /** Makes sure that there are no holes at the top or at the bottom. */
    private void settle() {
        fillUp();
        int rest = innerBottom() - lowest();
        if (rest > 0) {
            // More fits at the end, so everything goes down as far as there are rows above.
            move(rest);
            fillUp();
        }
        int high = getChildCount() == 0 ? 0 : getChildAt(0).getTop() - getPaddingTop();
        if (first == 0 && high > 0) {
            move(-high);
            fillDown(first + getChildCount(), lowest() + gap());
        }
        while (getChildCount() > columns() && bottomOfRow(0) <= 0) {
            dropFirstRow();
        }
    }

    private void move(int distance) {
        for (int i = 0; i < getChildCount(); i++) {
            getChildAt(i).offsetTopAndBottom(distance);
        }
    }

    private int bottomOfRow(int index) {
        int bottom = 0;
        for (int i = index; i < Math.min(getChildCount(), index + columns()); i++) {
            bottom = Math.max(bottom, getChildAt(i).getBottom());
        }
        return bottom;
    }

    private int lowest() {
        int count = getChildCount();
        return count == 0 ? getPaddingTop() : bottomOfRow(startOfRow(count - 1));
    }

    private void dropFirstRow() {
        int count = Math.min(columns(), getChildCount());
        for (int i = 0; i < count; i++) {
            drop(0);
        }
        first += count;
    }

    private void dropLastRow() {
        int from = startOfRow(getChildCount() - 1);
        while (getChildCount() > from) {
            drop(getChildCount() - 1);
        }
    }

    /** Adds rows from a position on until the view is full. */
    private void fillDown(int from, int at) {
        int count = getCount();
        int y = at;
        for (int position = from; position < count && y < getHeight(); position += columns()) {
            y += addRow(position, y, getChildCount(), true) + gap();
        }
    }

    private void fillUp() {
        while (first > 0 && getChildCount() > 0 && getChildAt(0).getTop() - gap() > 0) {
            int bottom = getChildAt(0).getTop() - gap();
            int position = first - columns();
            addRow(position, bottom, 0, false);
            first = position;
        }
        if (getChildCount() == 0 && getCount() > 0) {
            fillDown(first, getPaddingTop());
        }
    }

    /** Adds the views of a row. The place is its top, or its bottom when it goes above the others. */
    private int addRow(int position, int at, int index, boolean isDown) {
        int columns = columns();
        int count = Math.min(columns, getCount() - position);
        int width = columnWidth();
        View[] views = new View[count];
        int height = 0;
        for (int i = 0; i < count; i++) {
            views[i] = make(position + i, width);
            height = Math.max(height, views[i].getMeasuredHeight());
        }
        int y = isDown ? at : at - height;
        for (int i = 0; i < count; i++) {
            View view = views[i];
            if (view.getParent() != null) {
                throw new IllegalStateException("The adapter returned a view that is already shown: position "
                        + (position + i));
            }
            addViewInLayout(view, index + i, view.getLayoutParams(), true);
            if (view.isLayoutRequested()) {
                measure(view, width);
            }
            int x = columnX(i);
            view.layout(x, y, x + view.getMeasuredWidth(), y + view.getMeasuredHeight());
        }
        return height;
    }

    // ---- Scrolling ----

    private boolean canScrollDown() {
        return getChildCount() > 0 && (first + getChildCount() < getCount() || lowest() > innerBottom());
    }

    private boolean canScrollUp() {
        return getChildCount() > 0 && (first > 0 || getChildAt(0).getTop() < getPaddingTop());
    }

    public boolean canScrollList(int direction) {
        return direction > 0 ? canScrollDown() : canScrollUp();
    }

    @Override
    public boolean canScrollVertically(int direction) {
        return canScrollList(direction);
    }

    /** Scrolls and returns how far it went. */
    private int scroll(int distance) {
        if (getChildCount() == 0 || distance == 0) {
            return 0;
        }
        int wanted = distance;
        // One step is never higher than the view, so that all rows on the way are made and measured.
        int step = Math.max(1, getHeight() - 1);
        int done = 0;
        while (wanted != 0) {
            int now = Math.max(-step, Math.min(wanted, step));
            int went = scrollStep(now);
            done += went;
            if (went != now) {
                break;
            }
            wanted -= now;
        }
        if (done != 0) {
            followSelector();
            onScrollChanged(0, 0, 0, 0);
            tellScrolled();
            if (!awakenScrollBars()) {
                invalidate();
            }
            invalidate();
        }
        return done;
    }

    private int scrollStep(int distance) {
        int went = distance;
        if (distance > 0) {
            fillDown(first + getChildCount(), lowest() + gap(), distance);
            if (first + getChildCount() >= getCount()) {
                went = Math.max(0, Math.min(distance, lowest() - innerBottom()));
            }
            move(-went);
            while (getChildCount() > columns() && bottomOfRow(0) + gap() <= 0) {
                dropFirstRow();
            }
        } else {
            int top = getChildAt(0).getTop();
            while (first > 0 && top - gap() > distance) {
                int position = first - columns();
                addRow(position, top - gap(), 0, false);
                first = position;
                top = topOfFirst();
            }
            if (first == 0) {
                went = -Math.max(0, Math.min(-distance, getPaddingTop() - topOfFirst()));
            }
            move(-went);
            while (getChildCount() > columns() && getChildAt(startOfRow(getChildCount() - 1)).getTop() > getHeight()) {
                dropLastRow();
            }
        }
        return went;
    }

    private int topOfFirst() {
        return getChildAt(0).getTop();
    }

    private void fillDown(int from, int at, int more) {
        int y = at;
        for (int position = from; position < getCount() && y < getHeight() + more; position += columns()) {
            y += addRow(position, y, getChildCount(), true) + gap();
        }
    }

    public void scrollListBy(int distance) {
        scroll(distance);
    }

    private void tellScrolled() {
        if (onScroll != null) {
            onScroll.onScroll(this, first, getChildCount(), getCount());
        }
    }

    private void setState(int next) {
        if (state != next) {
            state = next;
            if (onScroll != null) {
                onScroll.onScrollStateChanged(this, next);
            }
        }
    }

    public void setOnScrollListener(OnScrollListener listener) {
        onScroll = listener;
        tellScrolled();
    }

    @Override
    public void computeScroll() {
        if (scroller.computeScrollOffset()) {
            int distance = scroller.getCurrY() - flungFrom;
            flungFrom = scroller.getCurrY();
            if (distance != 0 && scroll(distance) != distance) {
                scroller.forceFinished(true);
            }
            if (scroller.isFinished()) {
                setState(OnScrollListener.SCROLL_STATE_IDLE);
            }
            postInvalidateOnAnimation();
        }
    }

    @Override
    public void dragBy(int distance) {
        cancelPress();
        setState(OnScrollListener.SCROLL_STATE_TOUCH_SCROLL);
        scroll(distance);
    }

    @Override
    public void flingBy(int speed) {
        fling(speed);
    }

    public void fling(int speed) {
        flungFrom = 0;
        scroller.fling(0, 0, 0, speed, 0, 0, Integer.MIN_VALUE / 2, Integer.MAX_VALUE / 2);
        setState(OnScrollListener.SCROLL_STATE_FLING);
        postInvalidateOnAnimation();
    }

    @Override
    public boolean canDrag() {
        return canScrollDown() || canScrollUp();
    }

    @Override
    public boolean stop() {
        boolean isMoving = !scroller.isFinished();
        scroller.forceFinished(true);
        if (isMoving) {
            setState(OnScrollListener.SCROLL_STATE_IDLE);
        }
        return isMoving;
    }

    public void smoothScrollBy(int distance, int milliseconds) {
        if (distance == 0 || !canScrollList(distance)) {
            stop();
            return;
        }
        flungFrom = 0;
        scroller.startScroll(0, 0, 0, distance, milliseconds);
        setState(OnScrollListener.SCROLL_STATE_FLING);
        postInvalidateOnAnimation();
    }

    public void smoothScrollToPosition(int position) {
        smoothScrollToPosition(position, INVALID_POSITION);
    }

    public void smoothScrollToPosition(int position, int bound) {
        post(() -> smoothScrollBy(distanceTo(position), 250));
    }

    public void smoothScrollToPositionFromTop(int position, int offset) {
        smoothScrollToPositionFromTop(position, offset, 250);
    }

    public void smoothScrollToPositionFromTop(int position, int offset, int milliseconds) {
        post(() -> {
            View view = getChildAt(position - first);
            int distance = view != null ? view.getTop() : (startOfRow(position) - first) / columns() * rowHeight()
                    + (getChildCount() > 0 ? getChildAt(0).getTop() : 0);
            smoothScrollBy(distance - getPaddingTop() - offset, milliseconds);
        });
    }

    public void smoothScrollByOffset(int positions) {
        smoothScrollToPosition(positions < 0 ? Math.max(0, first + positions) : Math.min(getCount() - 1,
                getLastVisiblePosition() + positions));
    }

    private int rowHeight() {
        int rows = (getChildCount() + columns() - 1) / columns();
        return rows == 0 ? 0 : (lowest() - getChildAt(0).getTop() + gap()) / rows;
    }

    /** How far a thing is outside the visible part. It is a guess when its row does not exist yet. */
    private int distanceTo(int position) {
        View view = getChildAt(position - first);
        if (view != null) {
            return view.getTop() < getPaddingTop() ? view.getTop() - getPaddingTop() : view.getBottom()
                    > innerBottom() ? view.getBottom() - innerBottom() : 0;
        }
        if (getChildCount() == 0) {
            return 0;
        }
        int rows = (startOfRow(position) - first) / columns();
        int top = getChildAt(0).getTop() + rows * rowHeight();
        return rows < 0 ? top - getPaddingTop() : top + rowHeight() - innerBottom();
    }

    private void reveal(int position) {
        for (int tries = 0; tries < 50; tries++) {
            int distance = distanceTo(position);
            if (distance == 0 || scroll(distance) == 0) {
                return;
            }
        }
    }

    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        float lines = event.getAction() == MotionEvent.ACTION_SCROLL ? event.getAxisValue(
                MotionEvent.AXIS_VSCROLL) : 0;
        int distance = -Math.round(lines * WHEEL_STEP);
        if (distance == 0 || !canScrollList(distance)) {
            return super.onGenericMotionEvent(event);
        }
        // What is left of the last step is added to this one.
        int rest = scroller.isFinished() ? 0 : scroller.getFinalY() - flungFrom;
        smoothScrollBy(Math.abs(rest) > 4000 || rest > 0 != distance > 0 ? distance : distance + rest, 120);
        return true;
    }

    @Override
    protected int computeVerticalScrollExtent() {
        int count = getChildCount();
        if (count == 0) {
            return 0;
        }
        int extent = count * 100;
        int height = Math.max(1, getChildAt(0).getHeight());
        extent += Math.min(0, getChildAt(0).getTop()) * 100 / height;
        int below = getChildAt(count - 1).getBottom() - getHeight();
        extent -= Math.max(0, below) * 100 / Math.max(1, getChildAt(count - 1).getHeight());
        return extent / columns();
    }

    @Override
    protected int computeVerticalScrollOffset() {
        if (getChildCount() == 0) {
            return 0;
        }
        int height = Math.max(1, getChildAt(0).getHeight());
        return first / columns() * 100 - Math.min(0, getChildAt(0).getTop()) * 100 / height;
    }

    @Override
    protected int computeVerticalScrollRange() {
        return (getCount() + columns() - 1) / columns() * 100;
    }

    // ---- Selection ----

    @Override
    public void setSelection(int position) {
        setSelectionFromTop(position, 0);
    }

    public void setSelectionFromTop(int position, int top) {
        if (adapter == null) {
            return;
        }
        selected = Math.max(0, Math.min(position, getCount() - 1));
        wantedFirst = selected;
        wantedTop = top;
        stop();
        requestLayout();
        checkSelection();
    }

    @Override
    public View getSelectedView() {
        return selected < 0 ? null : getChildAt(selected - first);
    }

    public void setSelector(int id) {
        setSelector(getContext().getDrawable(id));
    }

    public void setSelector(Drawable drawable) {
        if (selector != null) {
            selector.setCallback(null);
            unscheduleDrawable(selector);
        }
        selector = drawable;
        if (drawable != null) {
            drawable.setCallback(this);
        }
    }

    public Drawable getSelector() {
        return selector;
    }

    public void setDrawSelectorOnTop(boolean isOn) {
        isSelectorOnTop = isOn;
    }

    public boolean isDrawSelectorOnTop() {
        return isSelectorOnTop;
    }

    private void showSelector(int position, boolean isPressed) {
        View view = getChildAt(position - first);
        if (view == null || selector == null) {
            return;
        }
        selectorPosition = position;
        followSelector();
        int[] now = isPressed ? new int[] {android.R.attr.state_enabled, android.R.attr.state_pressed,
            android.R.attr.state_window_focused} : new int[] {android.R.attr.state_enabled,
                android.R.attr.state_focused, android.R.attr.state_window_focused};
        selector.setState(now);
        invalidate();
    }

    private void hideSelector() {
        if (selector != null && selectorPosition >= 0) {
            selector.setState(new int[] {android.R.attr.state_enabled});
        }
        selectorPosition = INVALID_POSITION;
    }

    private void followSelector() {
        View view = selectorPosition < 0 ? null : getChildAt(selectorPosition - first);
        if (view == null) {
            selectorArea.setEmpty();
            return;
        }
        selectorArea.set(view.getLeft(), view.getTop(), view.getRight(), view.getBottom());
        if (view instanceof SelectionBoundsAdjuster) {
            ((SelectionBoundsAdjuster) view).adjustListItemSelectionBounds(selectorArea);
        }
    }

    private void drawSelector(Canvas canvas) {
        if (selector != null && !selectorArea.isEmpty()) {
            selector.setBounds(selectorArea);
            selector.draw(canvas);
        }
    }

    @Override
    protected void dispatchDraw(Canvas canvas) {
        if (!isSelectorOnTop) {
            drawSelector(canvas);
        }
        super.dispatchDraw(canvas);
        if (isSelectorOnTop) {
            drawSelector(canvas);
        }
    }

    @Override
    protected boolean verifyDrawable(Drawable drawable) {
        return drawable != null && drawable == selector || super.verifyDrawable(drawable);
    }

    @Override
    public void invalidateDrawable(Drawable drawable) {
        if (drawable == selector) {
            invalidate();
        } else {
            super.invalidateDrawable(drawable);
        }
    }

    // ---- Pressing ----

    public int pointToPosition(int x, int y) {
        for (int i = getChildCount() - 1; i >= 0; i--) {
            View child = getChildAt(i);
            if (child.getVisibility() == VISIBLE && x >= child.getLeft() && x < child.getRight() && y >= child.getTop()
                    && y < child.getBottom()) {
                return first + i;
            }
        }
        return INVALID_POSITION;
    }

    public long pointToRowId(int x, int y) {
        int position = pointToPosition(x, y);
        return position < 0 ? INVALID_ROW_ID : adapter.getItemId(position);
    }

    private void cancelPress() {
        removeCallbacks(press);
        removeCallbacks(longPress);
        View view = pressed < 0 ? null : getChildAt(pressed - first);
        if (view != null) {
            view.setPressed(false);
        }
        if (pressed >= 0) {
            hideSelector();
            followSelector();
            setPressed(false);
            invalidate();
        }
        pressed = INVALID_POSITION;
    }

    @Override
    public boolean onInterceptTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            hasLongPressed = false;
        }
        return drag.intercept(event);
    }

    @Override
    public void requestDisallowInterceptTouchEvent(boolean isDisallowed) {
        if (isDisallowed) {
            drag.end();
            cancelPress();
        }
        super.requestDisallowInterceptTouchEvent(isDisallowed);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        if (!isEnabled()) {
            return isClickable() || isLongClickable();
        }
        boolean wasDragged = drag.touch(event);
        int x = (int) event.getX();
        int y = (int) event.getY();
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                if (!wasDragged) {
                    begin(pointToPosition(x, y), x, y);
                }
                break;
            case MotionEvent.ACTION_MOVE:
                if (wasDragged || pressed >= 0 && pointToPosition(x, y) != pressed) {
                    cancelPress();
                }
                break;
            case MotionEvent.ACTION_UP:
                int position = pressed;
                if (!wasDragged && position >= 0 && !hasLongPressed) {
                    View view = getChildAt(position - first);
                    removeCallbacks(press);
                    removeCallbacks(longPress);
                    if (view != null) {
                        light(position, x, y);
                        // The click comes a moment later, so that one can see what was pressed.
                        postDelayed(() -> {
                            cancelPress();
                            if (isAttachedToWindow() && position < getCount()) {
                                performItemClick(view, position, adapter.getItemId(position));
                            }
                        }, ViewConfiguration.getPressedStateDuration());
                    }
                } else {
                    cancelPress();
                }
                if (scroller.isFinished()) {
                    setState(OnScrollListener.SCROLL_STATE_IDLE);
                }
                break;
            default:
                cancelPress();
                setState(OnScrollListener.SCROLL_STATE_IDLE);
        }
        return true;
    }

    private void light(int position, int x, int y) {
        View view = getChildAt(position - first);
        if (view == null) {
            return;
        }
        setPressed(true);
        view.setPressed(true);
        showSelector(position, true);
        if (selector != null) {
            selector.setHotspot(x, y);
        }
    }

    private void begin(int position, int x, int y) {
        pressed = INVALID_POSITION;
        hasLongPressed = false;
        usesKeys = false;
        if (position < 0 || !adapter.isEnabled(position) || getChildAt(position - first).hasExplicitFocusable()) {
            return;
        }
        pressed = position;
        press = () -> light(position, x, y);
        postDelayed(press, ViewConfiguration.getTapTimeout());
        if (isLongClickable()) {
            longPress = () -> {
                View view = getChildAt(position - first);
                if (view != null && pressed == position && longPress(view, position, x, y)) {
                    hasLongPressed = true;
                    cancelPress();
                }
            };
            postDelayed(longPress, ViewConfiguration.getLongPressTimeout());
        }
    }

    private boolean longPress(View view, int position, float x, float y) {
        long id = adapter.getItemId(position);
        if (choiceMode == CHOICE_MODE_MULTIPLE_MODAL) {
            if (mode == null && startMode()) {
                setItemChecked(position, true);
                performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
            }
            return true;
        }
        OnItemLongClickListener listener = getOnItemLongClickListener();
        if (listener != null && listener.onItemLongClick(this, view, position, id)) {
            return true;
        }
        menuInfo = new AdapterContextMenuInfo(view, position, id);
        return super.showContextMenu(x, y);
    }

    @Override
    protected ContextMenu.ContextMenuInfo getContextMenuInfo() {
        return menuInfo;
    }

    /** The right button does the same as a long press. */
    @Override
    public boolean performLongClick(float x, float y) {
        int position = pointToPosition((int) x, (int) y);
        if (position >= 0 && adapter.isEnabled(position)) {
            return longPress(getChildAt(position - first), position, x, y);
        }
        return super.performLongClick(x, y);
    }

    @Override
    public boolean showContextMenuForChild(View child, float x, float y) {
        int position = getPositionForView(child);
        if (position < 0) {
            return super.showContextMenuForChild(child, x, y);
        }
        menuInfo = new AdapterContextMenuInfo(getChildAt(position - first), position, adapter.getItemId(position));
        return super.showContextMenuForChild(child, x, y);
    }

    @Override
    public boolean showContextMenuForChild(View child) {
        int position = getPositionForView(child);
        if (position < 0) {
            return false;
        }
        View row = getChildAt(position - first);
        OnItemLongClickListener listener = getOnItemLongClickListener();
        if (listener != null && listener.onItemLongClick(this, row, position, adapter.getItemId(position))) {
            return true;
        }
        menuInfo = new AdapterContextMenuInfo(row, position, adapter.getItemId(position));
        return super.showContextMenuForChild(child);
    }

    // ---- Keys ----

    private boolean select(int position, int direction) {
        int count = getCount();
        int next = position;
        while (next >= 0 && next < count && !adapter.isEnabled(next)) {
            next += direction;
        }
        if (next < 0 || next >= count) {
            return false;
        }
        View old = getSelectedView();
        selected = next;
        usesKeys = true;
        reveal(next);
        if (old != null) {
            old.setSelected(false);
        }
        View now = getSelectedView();
        if (now != null) {
            now.setSelected(true);
        }
        showSelector(next, false);
        checkSelection();
        return true;
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (adapter == null || !isEnabled() || getCount() == 0) {
            return super.onKeyDown(code, event);
        }
        int columns = columns();
        boolean isNew = selected < 0 || !usesKeys && getSelectedView() == null;
        int now = isNew ? first : selected;
        int page = Math.max(1, getChildCount() / columns - 1) * columns;
        switch (code) {
            case KeyEvent.KEYCODE_DPAD_DOWN:
                return select(isNew ? now : now + columns, 1) || super.onKeyDown(code, event);
            case KeyEvent.KEYCODE_DPAD_UP:
                return select(isNew ? now : now - columns, -1) || super.onKeyDown(code, event);
            case KeyEvent.KEYCODE_DPAD_LEFT:
            case KeyEvent.KEYCODE_DPAD_RIGHT:
                boolean isBack = code == KeyEvent.KEYCODE_DPAD_LEFT;
                return columns > 1 && select(isBack ? now - 1 : now + 1, isBack ? -1 : 1) || super.onKeyDown(code,
                        event);
            case KeyEvent.KEYCODE_PAGE_DOWN:
                return select(Math.min(getCount() - 1, now + page), -1);
            case KeyEvent.KEYCODE_PAGE_UP:
                return select(Math.max(0, now - page), 1);
            case KeyEvent.KEYCODE_MOVE_HOME:
                return select(0, 1);
            case KeyEvent.KEYCODE_MOVE_END:
                return select(getCount() - 1, -1);
            case KeyEvent.KEYCODE_ENTER:
            case KeyEvent.KEYCODE_NUMPAD_ENTER:
            case KeyEvent.KEYCODE_DPAD_CENTER:
            case KeyEvent.KEYCODE_SPACE:
                if (getSelectedView() != null && usesKeys) {
                    if (event.getRepeatCount() == 0) {
                        performItemClick(getSelectedView(), selected, adapter.getItemId(selected));
                    }
                    return true;
                }
                return super.onKeyDown(code, event);
            default:
                return super.onKeyDown(code, event);
        }
    }

    @Override
    protected void onFocusChanged(boolean hasFocus, int direction, Rect from) {
        super.onFocusChanged(hasFocus, direction, from);
        if (hasFocus && !isInTouchMode() && adapter != null && getChildCount() > 0) {
            select(selected >= first && getSelectedView() != null ? selected : first, 1);
        } else if (!hasFocus) {
            hideSelector();
            followSelector();
            invalidate();
        }
    }

    // ---- Things that are chosen ----

    public void setChoiceMode(int next) {
        choiceMode = next;
        if (mode != null) {
            mode.finish();
            mode = null;
        }
        if (next == CHOICE_MODE_MULTIPLE_MODAL) {
            clearChoices();
            setLongClickable(true);
        }
    }

    public int getChoiceMode() {
        return choiceMode;
    }

    public void setMultiChoiceModeListener(MultiChoiceModeListener listener) {
        onMultiChoice = listener;
    }

    private boolean startMode() {
        mode = onMultiChoice == null ? null : startActionMode(new ActionMode.Callback() {
            @Override
            public boolean onCreateActionMode(ActionMode mode, Menu menu) {
                return onMultiChoice.onCreateActionMode(mode, menu);
            }

            @Override
            public boolean onPrepareActionMode(ActionMode mode, Menu menu) {
                return onMultiChoice.onPrepareActionMode(mode, menu);
            }

            @Override
            public boolean onActionItemClicked(ActionMode mode, MenuItem item) {
                return onMultiChoice.onActionItemClicked(mode, item);
            }

            @Override
            public void onDestroyActionMode(ActionMode ended) {
                onMultiChoice.onDestroyActionMode(ended);
                mode = null;
                clearChoices();
                showAllChecked();
                requestLayout();
            }
        });
        return mode != null;
    }

    private void showChecked(View view, int position) {
        if (choiceMode == CHOICE_MODE_NONE) {
            return;
        }
        boolean isOn = checked.get(position, false);
        if (view instanceof Checkable) {
            ((Checkable) view).setChecked(isOn);
        } else {
            view.setActivated(isOn);
        }
    }

    private void showAllChecked() {
        for (int i = 0; i < getChildCount(); i++) {
            showChecked(getChildAt(i), first + i);
        }
    }

    public void setItemChecked(int position, boolean isOn) {
        if (choiceMode == CHOICE_MODE_NONE) {
            return;
        }
        if (isOn && choiceMode == CHOICE_MODE_MULTIPLE_MODAL && mode == null && !startMode()) {
            return;
        }
        boolean hasIds = adapter != null && adapter.hasStableIds();
        if (choiceMode == CHOICE_MODE_SINGLE) {
            if (isOn || isItemChecked(position)) {
                checked.clear();
                checkedIds.clear();
            }
            if (isOn) {
                checked.put(position, true);
            }
        } else {
            boolean wasOn = checked.get(position, false);
            checked.put(position, isOn);
            if (mode != null && wasOn != isOn) {
                onMultiChoice.onItemCheckedStateChanged(mode, position, adapter.getItemId(position), isOn);
                if (getCheckedItemCount() == 0) {
                    mode.finish();
                }
            }
        }
        if (hasIds) {
            if (isOn) {
                checkedIds.put(adapter.getItemId(position), position);
            } else {
                checkedIds.delete(adapter.getItemId(position));
            }
        }
        showAllChecked();
    }

    /** After a change the chosen things may be at other positions. */
    private void keepChoices() {
        if (adapter == null || !adapter.hasStableIds() || checkedIds.size() == 0) {
            return;
        }
        checked = new SparseBooleanArray();
        for (int position = 0; position < adapter.getCount(); position++) {
            if (checkedIds.get(adapter.getItemId(position)) != null) {
                checked.put(position, true);
            }
        }
    }

    public boolean isItemChecked(int position) {
        return choiceMode != CHOICE_MODE_NONE && checked.get(position, false);
    }

    public int getCheckedItemCount() {
        int count = 0;
        for (int i = 0; i < checked.size(); i++) {
            count += checked.valueAt(i) ? 1 : 0;
        }
        return count;
    }

    public int getCheckedItemPosition() {
        return choiceMode == CHOICE_MODE_SINGLE && checked.size() == 1 ? checked.keyAt(0) : INVALID_POSITION;
    }

    public SparseBooleanArray getCheckedItemPositions() {
        return choiceMode == CHOICE_MODE_NONE ? null : checked;
    }

    public long[] getCheckedItemIds() {
        if (choiceMode == CHOICE_MODE_NONE || adapter == null) {
            return new long[0];
        }
        long[] result = new long[getCheckedItemCount()];
        int place = 0;
        for (int i = 0; i < checked.size(); i++) {
            if (checked.valueAt(i)) {
                result[place++] = adapter.getItemId(checked.keyAt(i));
            }
        }
        return result;
    }

    public void clearChoices() {
        checked.clear();
        checkedIds.clear();
    }

    @Override
    public boolean performItemClick(View view, int position, long id) {
        boolean isHandled = false;
        if (choiceMode == CHOICE_MODE_MULTIPLE || choiceMode == CHOICE_MODE_MULTIPLE_MODAL && mode != null) {
            setItemChecked(position, !checked.get(position, false));
            isHandled = true;
            if (mode != null) {
                return true;
            }
        } else if (choiceMode == CHOICE_MODE_SINGLE) {
            setItemChecked(position, true);
            isHandled = true;
        }
        return super.performItemClick(view, position, id) | isHandled;
    }

    // ---- Smaller things ----

    public void setTranscriptMode(int mode) {
        transcript = mode;
    }

    public int getTranscriptMode() {
        return transcript;
    }

    public void setStackFromBottom(boolean isOn) {
        startsAtEnd = isOn;
        requestLayout();
    }

    public boolean isStackFromBottom() {
        return startsAtEnd;
    }

    public void setTextFilterEnabled(boolean isOn) {
        canFilter = isOn;
    }

    public boolean isTextFilterEnabled() {
        return canFilter;
    }

    public void setFilterText(String text) {
        filterText = text;
        if (canFilter && adapter instanceof Filterable && ((Filterable) adapter).getFilter() != null) {
            ((Filterable) adapter).getFilter().filter(text, this);
        }
    }

    public CharSequence getTextFilter() {
        return filterText;
    }

    public void clearTextFilter() {
        setFilterText(null);
    }

    public boolean hasTextFilter() {
        return filterText != null && filterText.length() > 0;
    }

    @Override
    public void onFilterComplete(int count) {
    }

    public void setFastScrollEnabled(boolean isOn) {
    }

    public boolean isFastScrollEnabled() {
        return false;
    }

    public void setFastScrollAlwaysVisible(boolean isOn) {
    }

    public boolean isFastScrollAlwaysVisible() {
        return false;
    }

    public void setFastScrollStyle(int style) {
    }

    public void setSmoothScrollbarEnabled(boolean isOn) {
    }

    public boolean isSmoothScrollbarEnabled() {
        return true;
    }

    public void setScrollingCacheEnabled(boolean isOn) {
    }

    public boolean isScrollingCacheEnabled() {
        return false;
    }

    public void setCacheColorHint(int color) {
    }

    public int getCacheColorHint() {
        return 0;
    }

    public void setFriction(float friction) {
        scroller.setFriction(friction);
    }

    public void setVelocityScale(float scale) {
    }

    public void setEdgeEffectColor(int color) {
    }

    public void setTopEdgeEffectColor(int color) {
    }

    public void setBottomEdgeEffectColor(int color) {
    }

    public void setScrollIndicators(View up, View down) {
    }

    public int getListPaddingTop() {
        return getPaddingTop();
    }

    public int getListPaddingBottom() {
        return getPaddingBottom();
    }

    public int getListPaddingLeft() {
        return getPaddingLeft();
    }

    public int getListPaddingRight() {
        return getPaddingRight();
    }

    @Override
    protected ViewGroup.LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT, 0);
    }

    @Override
    protected ViewGroup.LayoutParams generateLayoutParams(ViewGroup.LayoutParams params) {
        return new LayoutParams(params);
    }

    @Override
    public LayoutParams generateLayoutParams(AttributeSet attributes) {
        return new LayoutParams(getContext(), attributes);
    }

    @Override
    protected boolean checkLayoutParams(ViewGroup.LayoutParams params) {
        return params instanceof LayoutParams;
    }

    @Override
    protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        scroller.forceFinished(true);
        cancelPress();
    }

    @Override
    public Parcelable onSaveInstanceState() {
        SavedState state = new SavedState(super.onSaveInstanceState());
        state.first = first;
        state.top = getChildCount() > 0 ? getChildAt(0).getTop() - getPaddingTop() : 0;
        state.checked = checked.clone();
        return state;
    }

    @Override
    public void onRestoreInstanceState(Parcelable saved) {
        SavedState state = (SavedState) saved;
        super.onRestoreInstanceState(state.getSuperState());
        wantedFirst = state.first;
        wantedTop = state.top;
        if (choiceMode != CHOICE_MODE_NONE && state.checked != null) {
            checked = state.checked;
        }
        hasChanged = true;
        requestLayout();
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return AbsListView.class.getName();
    }
}
