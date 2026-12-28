package android.view;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.PixelFormat;
import android.graphics.Point;
import android.graphics.Rect;
import android.graphics.RectF;
import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.view.accessibility.AccessibilityEvent;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;
import uno.Stage;

/** One of the views that lie on top of each other in the window: a screen of the app, a dialog or a menu. */
public final class ViewRoot implements ViewParent {
    private static final int DIALOG_EDGE = 16;

    final View view;
    WindowManager.LayoutParams params;
    /** Where it is in the window. */
    final Rect frame = new Rect();
    final ViewTreeObserver observer = new ViewTreeObserver();
    final KeyEvent.DispatcherState keys = new KeyEvent.DispatcherState();
    final IBinder token = new Binder();
    final WindowInsetsController bars = new Bars();
    boolean hasFocus;
    private final Stage stage;
    private final Object owner;
    private boolean isShown = true;
    private boolean isAttached;
    private boolean needsLayout = true;
    private boolean needsInsets = true;
    private boolean isLayingOut;
    private boolean hasNewSize;
    private List<View> again = new ArrayList<>();
    private List<View> hovered = new ArrayList<>();
    private boolean isTouched;
    private long pressedAt;
    private Object tooltip;

    /** An app may hide the bars of a phone, but there are none here. */
    private static final class Bars implements WindowInsetsController {
        private int appearance;
        private int behavior = BEHAVIOR_DEFAULT;

        @Override
        public void show(int types) {
        }

        @Override
        public void hide(int types) {
        }

        @Override
        public void setSystemBarsAppearance(int appearance, int mask) {
            this.appearance = this.appearance & ~mask | appearance & mask;
        }

        @Override
        public int getSystemBarsAppearance() {
            return appearance;
        }

        @Override
        public void setSystemBarsBehavior(int behavior) {
            this.behavior = behavior;
        }

        @Override
        public int getSystemBarsBehavior() {
            return behavior;
        }

        @Override
        public void addOnControllableInsetsChangedListener(OnControllableInsetsChangedListener listener) {
        }

        @Override
        public void removeOnControllableInsetsChangedListener(OnControllableInsetsChangedListener listener) {
        }
    }

    public ViewRoot(Stage stage, Object owner, View view, WindowManager.LayoutParams params) {
        this.stage = stage;
        this.owner = owner;
        this.view = view;
        this.params = params;
        view.params = params;
        view.assignParent(this);
    }

    Stage stage() {
        return stage;
    }

    public View view() {
        return view;
    }

    public Object owner() {
        return owner;
    }

    public WindowManager.LayoutParams params() {
        return params;
    }

    public Rect frame() {
        return frame;
    }

    public void change(WindowManager.LayoutParams params) {
        this.params = params;
        view.params = params;
        hasNewSize = true;
        requestLayout();
    }

    public boolean isShown() {
        return isShown;
    }

    public void setShown(boolean isShown) {
        if (this.isShown != isShown) {
            this.isShown = isShown;
            stage.damage(frame);
            if (isAttached) {
                view.dispatchWindowVisibilityChanged(isShown ? View.VISIBLE : View.GONE);
                view.tellShown(isShown);
            }
            requestLayout();
        }
    }

    boolean has(int flag) {
        return (params.flags & flag) != 0;
    }

    public boolean takesKeys() {
        return isShown && !has(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE) && view.visibility == View.VISIBLE;
    }

    public boolean takesMouse() {
        return isShown && !has(WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE) && view.visibility == View.VISIBLE;
    }

    /** Whether nothing below it hears about the mouse. */
    public boolean isModal() {
        return !has(WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL) && !has(
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE);
    }

    public float dim() {
        return has(WindowManager.LayoutParams.FLAG_DIM_BEHIND) ? params.dimAmount : 0;
    }

    /** Whether everything below it is hidden. */
    public boolean coversAll() {
        return isShown && isAttached && view.visibility == View.VISIBLE && view.isOpaque() && view.getAlpha() == 1
                && frame.contains(0, 0, stage.width(), stage.height()) && view.getAnimation() == null;
    }

    // ---- Layout ----

    @Override
    public void requestLayout() {
        needsLayout = true;
        stage.plan();
    }

    @Override
    public boolean isLayoutRequested() {
        return needsLayout;
    }

    boolean isLayingOut() {
        return isLayingOut;
    }

    void layOutAgain(View view) {
        again.add(view);
    }

    void requestInsets() {
        needsInsets = true;
        requestLayout();
    }

    /** The window has another size. */
    public void resize() {
        hasNewSize = true;
        view.forceLayout();
        requestLayout();
    }

    private static int spec(int wanted, int most) {
        return wanted >= 0 ? View.MeasureSpec.makeMeasureSpec(wanted, View.MeasureSpec.EXACTLY)
                : View.MeasureSpec.makeMeasureSpec(most, wanted == ViewGroup.LayoutParams.WRAP_CONTENT
                ? View.MeasureSpec.AT_MOST : View.MeasureSpec.EXACTLY);
    }

    /** Attaches what is new and gives everything its place. */
    public void layout() {
        if (!isAttached) {
            isAttached = true;
            view.attach(this, isShown ? View.VISIBLE : View.GONE);
            observer.tellAttached(true);
        }
        if (!needsLayout || !isShown) {
            return;
        }
        if (needsInsets) {
            needsInsets = false;
            view.dispatchApplyWindowInsets(new WindowInsets());
        }
        for (int round = 0; needsLayout && round < 3; round++) {
            needsLayout = false;
            isLayingOut = true;
            layoutOnce();
            isLayingOut = false;
            List<View> more = again;
            again = new ArrayList<>();
            for (View each : more) {
                if (each.root == this) {
                    each.requestLayout();
                }
            }
        }
        observer.dispatchOnGlobalLayout();
        if (needsLayout) {
            stage.plan();
        }
    }

    private void layoutOnce() {
        int width = stage.width();
        int height = stage.height();
        boolean isAnywhere = has(WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS);
        // Some of the screen stays visible around dialogs.
        int edge = dim() > 0 ? 2 * DIALOG_EDGE : 0;
        int mostWidth = isAnywhere ? 0x3FFFFFFF >> 8 : Math.max(1, width - edge);
        int mostHeight = isAnywhere ? 0x3FFFFFFF >> 8 : Math.max(1, height - edge);
        view.measure(spec(params.width, params.width == ViewGroup.LayoutParams.MATCH_PARENT ? width : mostWidth),
                spec(params.height, params.height == ViewGroup.LayoutParams.MATCH_PARENT ? height : mostHeight));
        Rect whole = new Rect(0, 0, width, height);
        Rect place = new Rect();
        int gravity = params.gravity == 0 ? Gravity.CENTER : params.gravity;
        Gravity.apply(gravity, view.getMeasuredWidth(), view.getMeasuredHeight(), whole, (int) (params.x
                + params.horizontalMargin * width), (int) (params.y + params.verticalMargin * height), place,
                view.getLayoutDirection());
        if (!isAnywhere) {
            Gravity.applyDisplay(gravity, whole, place);
        }
        if (!place.equals(frame) || hasNewSize) {
            hasNewSize = false;
            damageAll();
            frame.set(place);
            damageAll();
        }
        view.layout(0, 0, view.getMeasuredWidth(), view.getMeasuredHeight());
    }

    private void damageAll() {
        Rect area = new Rect(frame);
        // Its shadow lies around it.
        int more = (int) (view.getZ() * 2);
        area.inset(-more, -more);
        stage.damage(dim() > 0 ? new Rect(0, 0, stage.width(), stage.height()) : area);
    }

    /** Takes it off the window for good. */
    public void close() {
        damageAll();
        if (isAttached) {
            isAttached = false;
            view.detach();
            observer.tellAttached(false);
        }
        observer.kill();
        view.parent = null;
    }

    // ---- Drawing ----

    void damage(RectF area) {
        stage.damage((int) Math.floor(area.left) + frame.left, (int) Math.floor(area.top) + frame.top, (int) Math
                .ceil(area.right) + frame.left, (int) Math.ceil(area.bottom) + frame.top);
    }

    /** Whether someone wants to wait with drawing. */
    public boolean waitsWithDrawing() {
        return isShown && observer.dispatchOnPreDraw();
    }

    public void draw(Canvas canvas) {
        observer.dispatchOnDraw();
        int count = canvas.save();
        canvas.translate(frame.left, frame.top);
        if (params.alpha < 1) {
            canvas.saveLayerAlpha(null, (int) (params.alpha * 255));
        }
        if (view.visibility == View.VISIBLE) {
            view.drawInParent(canvas, null);
        }
        canvas.restoreToCount(count);
    }

    // ---- Focus and keys ----

    public void setFocused(boolean isFocused) {
        if (hasFocus == isFocused) {
            return;
        }
        hasFocus = isFocused;
        view.dispatchWindowFocusChanged(isFocused);
        observer.tellWindowFocus(isFocused);
    }

    public void tellTouchMode(boolean isOn) {
        View focused = view.findFocus();
        if (isOn && focused != null && !focused.isFocusableInTouchMode()) {
            focused.clearFocus();
        }
        observer.tellTouchMode(isOn);
        if (focused != null) {
            focused.invalidate();
        }
    }

    private static int direction(KeyEvent event) {
        switch (event.getKeyCode()) {
            case KeyEvent.KEYCODE_DPAD_LEFT:
                return View.FOCUS_LEFT;
            case KeyEvent.KEYCODE_DPAD_RIGHT:
                return View.FOCUS_RIGHT;
            case KeyEvent.KEYCODE_DPAD_UP:
                return View.FOCUS_UP;
            case KeyEvent.KEYCODE_DPAD_DOWN:
                return View.FOCUS_DOWN;
            case KeyEvent.KEYCODE_TAB:
                return event.isShiftPressed() ? View.FOCUS_BACKWARD : View.FOCUS_FORWARD;
            default:
                return 0;
        }
    }

    public boolean key(KeyEvent event) {
        if (view.dispatchKeyEventPreIme(event) || view.dispatchKeyEvent(event) || view.dispatchUnhandledKey(event)) {
            return true;
        }
        if (event.getAction() != KeyEvent.ACTION_DOWN) {
            return false;
        }
        if (event.isCtrlPressed() && view.dispatchKeyShortcutEvent(event)) {
            return true;
        }
        int direction = direction(event);
        return direction != 0 && moveFocus(direction);
    }

    private boolean moveFocus(int direction) {
        boolean wasTouched = stage.isInTouchMode();
        stage.setTouchMode(false);
        View focused = view.findFocus();
        if (focused == null) {
            return view.requestFocus(direction, null);
        }
        if (wasTouched && !focused.isFocusableInTouchMode()) {
            return true;
        }
        View next = focused.focusSearch(direction);
        if (next != null && next != focused) {
            Rect from = new Rect();
            focused.getFocusedRect(from);
            if (view instanceof ViewGroup) {
                ((ViewGroup) view).offsetDescendantRectToMyCoords(focused, from);
                ((ViewGroup) view).offsetRectIntoDescendantCoords(next, from);
            }
            if (next.requestFocus(direction, from)) {
                Rect area = new Rect();
                next.getFocusedRect(area);
                next.requestRectangleOnScreen(area);
                return true;
            }
        }
        return view.dispatchUnhandledMove(focused, direction);
    }

    // ---- The mouse ----

    public boolean contains(float x, float y) {
        return frame.contains((int) x, (int) y);
    }

    public boolean isTouched() {
        return isTouched;
    }

    /** A button of the mouse went down or up or the mouse moved while it was down. */
    public boolean touch(int action, float x, float y, int held, int buttons) {
        long now = View.now();
        if (action == MotionEvent.ACTION_DOWN) {
            pressedAt = now;
            isTouched = true;
        }
        MotionEvent event = MotionEvent.ofMouse(pressedAt, now, action, x, y, held, buttons, 0);
        event.offsetLocation(-frame.left, -frame.top);
        if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
            isTouched = false;
        }
        return view.dispatchTouchEvent(event);
    }

    /** The mouse went down somewhere else. */
    public void touchOutside(float x, float y) {
        if (has(WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH)) {
            MotionEvent event = MotionEvent.ofMouse(View.now(), View.now(), MotionEvent.ACTION_OUTSIDE, x - frame.left,
                    y - frame.top, 0, 0, 0);
            view.dispatchTouchEvent(event);
        }
    }

    private List<View> under(float x, float y) {
        List<View> result = new ArrayList<>();
        view.collectUnder(x - frame.left, y - frame.top, result);
        return result;
    }

    /** The right button asks for a menu. */
    public boolean ask(float x, float y) {
        List<View> all = under(x, y);
        for (int i = all.size() - 1; i >= 0; i--) {
            View each = all.get(i);
            if (!each.isEnabled()) {
                continue;
            }
            int[] place = new int[2];
            each.getLocationOnScreen(place);
            float insideX = x - place[0];
            float insideY = y - place[1];
            if (each.isContextClickable() && each.performContextClick(insideX, insideY) || each.isLongClickable()
                    && each.performLongClick(insideX, insideY)) {
                return true;
            }
        }
        return false;
    }

    public boolean wheel(float x, float y, float lines, int held) {
        MotionEvent event = MotionEvent.ofMouse(View.now(), View.now(), MotionEvent.ACTION_SCROLL, x - frame.left, y
                - frame.top, held, 0, lines);
        return view.dispatchGenericMotionEvent(event);
    }

    /** The mouse is over a place, or nowhere if it is below 0. */
    public void hover(float x, float y, int held) {
        List<View> now = x < 0 ? new ArrayList<>() : under(x, y);
        for (View each : hovered) {
            if (!now.contains(each) && each.root == this) {
                hover(each, MotionEvent.ACTION_HOVER_EXIT, x, y, held);
            }
        }
        for (View each : now) {
            hover(each, hovered.contains(each) ? MotionEvent.ACTION_HOVER_MOVE : MotionEvent.ACTION_HOVER_ENTER, x, y,
                    held);
        }
        hovered = now;
    }

    private static void hover(View view, int action, float x, float y, int held) {
        int[] place = new int[2];
        view.getLocationOnScreen(place);
        view.dispatchGenericMotionEvent(MotionEvent.ofMouse(View.now(), View.now(), action, x - place[0], y
                - place[1], held, 0, 0));
    }

    /** The text of a view that explains it, from the deepest one that has a text. */
    public View explained() {
        for (int i = hovered.size() - 1; i >= 0; i--) {
            CharSequence text = hovered.get(i).getTooltipText();
            if (text != null && text.length() > 0) {
                return hovered.get(i);
            }
        }
        return null;
    }

    public void showTooltip(View anchor, CharSequence text) {
        hideTooltip();
        Context context = anchor.getContext();
        TextView label = new TextView(context);
        label.setText(text);
        label.setTextSize(13);
        label.setPadding(12, 6, 12, 6);
        label.setMaxWidth(320);
        android.graphics.drawable.GradientDrawable back = new android.graphics.drawable.GradientDrawable();
        back.setCornerRadius(8);
        back.setColor(0xF0303030);
        label.setTextColor(0xFFF0F0F0);
        label.setBackground(back);
        label.measure(0, 0);
        int[] place = new int[2];
        anchor.getLocationOnScreen(place);
        WindowManager.LayoutParams where = new WindowManager.LayoutParams(-2, -2, WindowManager.LayoutParams.TYPE_TOAST,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE,
                PixelFormat.TRANSLUCENT);
        where.gravity = Gravity.TOP | Gravity.LEFT;
        where.x = place[0] + (anchor.getWidth() - label.getMeasuredWidth()) / 2;
        boolean fitsBelow = place[1] + anchor.getHeight() + label.getMeasuredHeight() + 8 < stage.height();
        where.y = fitsBelow ? place[1] + anchor.getHeight() + 6 : place[1] - label.getMeasuredHeight() - 6;
        tooltip = stage.add(owner, label, where);
    }

    public void hideTooltip() {
        if (tooltip != null) {
            stage.remove((ViewRoot) tooltip);
            tooltip = null;
        }
    }

    // ---- As the parent of the highest view ----

    @Override
    public void requestTransparentRegion(View child) {
    }

    @Override
    public void invalidateChild(View child, Rect area) {
        child.invalidate();
    }

    @Override
    public ViewParent invalidateChildInParent(int[] place, Rect area) {
        return null;
    }

    @Override
    public void onDescendantInvalidated(View child, View target) {
    }

    @Override
    public ViewParent getParent() {
        return null;
    }

    @Override
    public void requestChildFocus(View child, View focused) {
    }

    @Override
    public void recomputeViewAttributes(View child) {
    }

    @Override
    public void clearChildFocus(View child) {
    }

    @Override
    public boolean getChildVisibleRect(View child, Rect area, Point offset) {
        return area.intersect(0, 0, view.getWidth(), view.getHeight());
    }

    @Override
    public View focusSearch(View from, int direction) {
        return view instanceof ViewGroup ? FocusFinder.getInstance().findNextFocus((ViewGroup) view, from, direction)
                : null;
    }

    @Override
    public View keyboardNavigationClusterSearch(View from, int direction) {
        return null;
    }

    @Override
    public void bringChildToFront(View child) {
    }

    @Override
    public void focusableViewAvailable(View view) {
    }

    @Override
    public boolean showContextMenuForChild(View child) {
        return showContextMenuForChild(child, child.getWidth() / 2f, child.getHeight() / 2f);
    }

    @Override
    public boolean showContextMenuForChild(View child, float x, float y) {
        uno.MenuList menu = new uno.MenuList(child.getContext());
        child.createContextMenu(menu);
        if (menu.size() == 0) {
            return false;
        }
        Window.Callback callback = view instanceof uno.Frame ? ((uno.Frame) view).callback() : null;
        menu.setListener(item -> callback != null && callback.onMenuItemSelected(Window.FEATURE_CONTEXT_MENU, item));
        uno.MenuPopup popup = new uno.MenuPopup(child.getContext(), menu, child);
        popup.setOnClose(() -> {
            if (callback != null) {
                callback.onPanelClosed(Window.FEATURE_CONTEXT_MENU, menu);
            }
        });
        popup.showAt((int) x, (int) y);
        return true;
    }

    @Override
    public void createContextMenu(ContextMenu menu) {
    }

    @Override
    public ActionMode startActionModeForChild(View child, ActionMode.Callback callback) {
        return null;
    }

    @Override
    public ActionMode startActionModeForChild(View child, ActionMode.Callback callback, int type) {
        return null;
    }

    @Override
    public void childDrawableStateChanged(View child) {
    }

    @Override
    public void requestDisallowInterceptTouchEvent(boolean isDisallowed) {
    }

    @Override
    public boolean requestChildRectangleOnScreen(View child, Rect area, boolean isAtOnce) {
        return false;
    }

    @Override
    public boolean requestSendAccessibilityEvent(View child, AccessibilityEvent event) {
        return false;
    }

    @Override
    public void childHasTransientStateChanged(View child, boolean hasState) {
    }

    @Override
    public void requestFitSystemWindows() {
        requestInsets();
    }

    @Override
    public ViewParent getParentForAccessibility() {
        return null;
    }

    @Override
    public void notifySubtreeAccessibilityStateChanged(View child, View source, int kind) {
    }

    @Override
    public boolean canResolveLayoutDirection() {
        return true;
    }

    @Override
    public boolean isLayoutDirectionResolved() {
        return true;
    }

    @Override
    public int getLayoutDirection() {
        return View.LAYOUT_DIRECTION_LTR;
    }

    @Override
    public boolean canResolveTextDirection() {
        return true;
    }

    @Override
    public boolean isTextDirectionResolved() {
        return true;
    }

    @Override
    public int getTextDirection() {
        return View.TEXT_DIRECTION_FIRST_STRONG;
    }

    @Override
    public boolean canResolveTextAlignment() {
        return true;
    }

    @Override
    public boolean isTextAlignmentResolved() {
        return true;
    }

    @Override
    public int getTextAlignment() {
        return View.TEXT_ALIGNMENT_GRAVITY;
    }

    @Override
    public boolean onStartNestedScroll(View child, View target, int axes) {
        return false;
    }

    @Override
    public void onNestedScrollAccepted(View child, View target, int axes) {
    }

    @Override
    public void onStopNestedScroll(View target) {
    }

    @Override
    public void onNestedScroll(View target, int usedX, int usedY, int restX, int restY) {
    }

    @Override
    public void onNestedPreScroll(View target, int x, int y, int[] used) {
    }

    @Override
    public boolean onNestedFling(View target, float x, float y, boolean isUsed) {
        return false;
    }

    @Override
    public boolean onNestedPreFling(View target, float x, float y) {
        return false;
    }

    @Override
    public boolean onNestedPrePerformAccessibilityAction(View target, int action, Bundle arguments) {
        return false;
    }
}
