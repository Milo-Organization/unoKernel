package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewTreeObserver;
import android.view.WindowManager;

/** A view that floats over the others. */
public class PopupWindow {
    public static final int INPUT_METHOD_FROM_FOCUSABLE = 0;
    public static final int INPUT_METHOD_NEEDED = 1;
    public static final int INPUT_METHOD_NOT_NEEDED = 2;
    private static final int EDGE = 8;

    public interface OnDismissListener {
        void onDismiss();
    }

    /** Holds the content, and closes the popup on the back key and on clicks next to it. */
    private final class Holder extends FrameLayout {
        Holder(Context context) {
            super(context);
        }

        @Override
        public boolean dispatchKeyEvent(KeyEvent event) {
            if (super.dispatchKeyEvent(event)) {
                return true;
            }
            if (event.getKeyCode() == KeyEvent.KEYCODE_BACK || event.getKeyCode() == KeyEvent.KEYCODE_ESCAPE) {
                if (event.getAction() == KeyEvent.ACTION_UP) {
                    dismiss();
                }
                return true;
            }
            return false;
        }

        @Override
        public boolean dispatchTouchEvent(MotionEvent event) {
            return interceptor != null && interceptor.onTouch(this, event) || super.dispatchTouchEvent(event);
        }

        @Override
        public boolean onTouchEvent(MotionEvent event) {
            boolean isInside = event.getX() >= 0 && event.getX() < getWidth() && event.getY() >= 0 && event.getY()
                    < getHeight();
            if (event.getAction() == MotionEvent.ACTION_OUTSIDE || event.getAction() == MotionEvent.ACTION_DOWN
                    && !isInside) {
                dismiss();
                return true;
            }
            return super.onTouchEvent(event);
        }
    }

    private Context context;
    private WindowManager windows;
    private View content;
    private Holder holder;
    private Drawable background;
    private float elevation;
    private int width = ViewGroup.LayoutParams.WRAP_CONTENT;
    private int height = ViewGroup.LayoutParams.WRAP_CONTENT;
    private boolean isFocusable;
    private boolean isTouchable = true;
    private boolean closesOutside;
    private boolean isShowing;
    private boolean isAbove;
    private boolean overlaps;
    private boolean isClipping = true;
    private int animation = -1;
    private int inputMode;
    private int softMode;
    private int type = WindowManager.LayoutParams.TYPE_APPLICATION_PANEL;
    private OnDismissListener onDismiss;
    private View.OnTouchListener interceptor;
    private View anchor;
    private int anchorX;
    private int anchorY;
    private int anchorGravity;
    private WindowManager.LayoutParams params;
    private final ViewTreeObserver.OnScrollChangedListener onScroll = this::follow;
    private final View.OnAttachStateChangeListener onDetach = new View.OnAttachStateChangeListener() {
        @Override
        public void onViewAttachedToWindow(View view) {
        }

        @Override
        public void onViewDetachedFromWindow(View view) {
            dismiss();
        }
    };

    public PopupWindow(Context context) {
        this(context, null);
    }

    public PopupWindow(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.popupWindowStyle);
    }

    public PopupWindow(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public PopupWindow(Context context, AttributeSet attributes, int fromTheme, int style) {
        this.context = context;
        windows = (WindowManager) context.getSystemService(Context.WINDOW_SERVICE);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.popupBackground,
            android.R.attr.popupElevation, android.R.attr.overlapAnchor}, fromTheme, style);
        background = values.getDrawable(0);
        elevation = values.getDimension(1, 0);
        overlaps = values.getBoolean(2, false);
        values.recycle();
    }

    public PopupWindow() {
        this(null, 0, 0);
    }

    public PopupWindow(View content) {
        this(content, 0, 0);
    }

    public PopupWindow(int width, int height) {
        this(null, width, height);
    }

    public PopupWindow(View content, int width, int height) {
        this(content, width, height, false);
    }

    public PopupWindow(View content, int width, int height, boolean isFocusable) {
        setContentView(content);
        this.width = width;
        this.height = height;
        this.isFocusable = isFocusable;
    }

    public void setContentView(View content) {
        if (isShowing) {
            return;
        }
        this.content = content;
        if (context == null && content != null) {
            context = content.getContext();
            windows = (WindowManager) context.getSystemService(Context.WINDOW_SERVICE);
        }
    }

    public View getContentView() {
        return content;
    }

    // ---- Showing ----

    private void show(View owner, int x, int y, int wide, int high) {
        if (content == null) {
            throw new IllegalStateException("You must specify a valid content view by calling setContentView() before "
                    + "attempting to show the popup.");
        }
        isShowing = true;
        holder = new Holder(context);
        if (background != null) {
            holder.setBackground(background);
        }
        holder.setElevation(elevation);
        if (content.getParent() instanceof ViewGroup) {
            ((ViewGroup) content.getParent()).removeView(content);
        }
        int inside = high == ViewGroup.LayoutParams.WRAP_CONTENT ? high : ViewGroup.LayoutParams.MATCH_PARENT;
        int across = wide == ViewGroup.LayoutParams.WRAP_CONTENT ? wide : ViewGroup.LayoutParams.MATCH_PARENT;
        holder.addView(content, new FrameLayout.LayoutParams(across, inside));
        params = new WindowManager.LayoutParams(wide, high, x, y, type, flags(), android.graphics.PixelFormat
                .TRANSLUCENT);
        params.gravity = Gravity.TOP | Gravity.LEFT;
        params.softInputMode = softMode;
        params.token = owner.getApplicationWindowToken();
        windows.addView(holder, params);
        if (isFocusable) {
            holder.requestFocus();
        }
    }

    private int flags() {
        int flags = WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS;
        if (!isFocusable) {
            flags |= WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE;
        }
        if (!isTouchable) {
            flags |= WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE;
        }
        if (closesOutside) {
            flags |= WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH;
        }
        return flags;
    }

    private int[] measure(int most) {
        int screenWidth = uno.Stage.get().width();
        int across = width > 0 ? View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY)
                : View.MeasureSpec.makeMeasureSpec(screenWidth, width == ViewGroup.LayoutParams.MATCH_PARENT
                ? View.MeasureSpec.EXACTLY : View.MeasureSpec.AT_MOST);
        int down = height > 0 ? View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY)
                : View.MeasureSpec.makeMeasureSpec(most, View.MeasureSpec.AT_MOST);
        if (content.getLayoutParams() == null) {
            content.setLayoutParams(new ViewGroup.LayoutParams(width, height));
        }
        Rect padding = new Rect();
        if (background != null) {
            background.getPadding(padding);
        }
        content.measure(across, down);
        int wide = width > 0 ? width : width == ViewGroup.LayoutParams.MATCH_PARENT ? screenWidth : content
                .getMeasuredWidth() + padding.left + padding.right;
        int high = height > 0 ? height : content.getMeasuredHeight() + padding.top + padding.bottom;
        return new int[] {wide, Math.min(high, most)};
    }

    public void showAtLocation(View parent, int gravity, int x, int y) {
        if (isShowing || content == null) {
            return;
        }
        int[] size = measure(uno.Stage.get().height());
        Rect all = new Rect(0, 0, uno.Stage.get().width(), uno.Stage.get().height());
        Rect place = new Rect();
        Gravity.apply(gravity == Gravity.NO_GRAVITY ? Gravity.TOP | Gravity.START : gravity, size[0], size[1], all, x,
                y, place, parent.getLayoutDirection());
        show(parent, place.left, place.top, size[0], size[1]);
    }

    public void showAsDropDown(View anchor) {
        showAsDropDown(anchor, 0, 0);
    }

    public void showAsDropDown(View anchor, int x, int y) {
        showAsDropDown(anchor, x, y, Gravity.TOP | Gravity.START);
    }

    public void showAsDropDown(View anchor, int x, int y, int gravity) {
        if (isShowing || content == null) {
            return;
        }
        this.anchor = anchor;
        anchorX = x;
        anchorY = y;
        anchorGravity = gravity;
        int[] place = place();
        show(anchor, place[0], place[1], place[2], place[3]);
        anchor.getViewTreeObserver().addOnScrollChangedListener(onScroll);
        anchor.addOnAttachStateChangeListener(onDetach);
    }

    /** Where the popup goes next to its view: below it, or above it if there is more room. */
    private int[] place() {
        int[] at = new int[2];
        anchor.getLocationOnScreen(at);
        int screenWidth = uno.Stage.get().width();
        int screenHeight = uno.Stage.get().height();
        int top = at[1] + (overlaps ? 0 : anchor.getHeight()) + anchorY;
        int below = screenHeight - EDGE - top;
        int over = at[1] + (overlaps ? anchor.getHeight() : 0) - anchorY - EDGE;
        int[] size = measure(Math.max(48, Math.max(below, over)));
        isAbove = size[1] > below && over > below;
        int high = Math.min(size[1], Math.max(48, isAbove ? over : below));
        int side = Gravity.getAbsoluteGravity(anchorGravity, anchor.getLayoutDirection())
                & Gravity.HORIZONTAL_GRAVITY_MASK;
        int left = at[0] + anchorX + (side == Gravity.RIGHT ? anchor.getWidth() - size[0] : 0);
        if (isClipping) {
            left = Math.max(0, Math.min(left, screenWidth - size[0]));
        }
        return new int[] {left, isAbove ? over + EDGE - high : top, size[0], high};
    }

    private void follow() {
        if (isShowing && anchor != null) {
            int[] place = place();
            move(place[0], place[1], place[2], place[3]);
        }
    }

    private void move(int x, int y, int wide, int high) {
        if (params.x != x || params.y != y || params.width != wide || params.height != high || params.flags
                != flags()) {
            params.x = x;
            params.y = y;
            params.width = wide;
            params.height = high;
            params.flags = flags();
            windows.updateViewLayout(holder, params);
        }
    }

    public void update() {
        if (isShowing) {
            if (anchor != null) {
                follow();
            } else {
                move(params.x, params.y, params.width, params.height);
            }
        }
    }

    public void update(int width, int height) {
        if (isShowing) {
            update(params.x, params.y, width, height, false);
        }
    }

    public void update(int x, int y, int width, int height) {
        update(x, y, width, height, false);
    }

    public void update(int x, int y, int width, int height, boolean isForced) {
        this.width = width >= 0 ? width : this.width;
        this.height = height >= 0 ? height : this.height;
        if (isShowing) {
            move(x, y, width >= 0 ? width : params.width, height >= 0 ? height : params.height);
        }
    }

    public void update(View anchor, int width, int height) {
        update(anchor, anchorX, anchorY, width, height);
    }

    public void update(View anchor, int x, int y, int width, int height) {
        if (isShowing) {
            this.anchor = anchor;
            anchorX = x;
            anchorY = y;
            this.width = width == -1 ? this.width : width;
            this.height = height == -1 ? this.height : height;
            follow();
        }
    }

    public void dismiss() {
        if (!isShowing) {
            return;
        }
        isShowing = false;
        if (anchor != null) {
            anchor.getViewTreeObserver().removeOnScrollChangedListener(onScroll);
            anchor.removeOnAttachStateChangeListener(onDetach);
            anchor = null;
        }
        Holder old = holder;
        holder = null;
        if (uno.Stage.get().find(old) != null) {
            windows.removeViewImmediate(old);
        }
        old.removeAllViews();
        if (onDismiss != null) {
            onDismiss.onDismiss();
        }
    }

    public boolean isShowing() {
        return isShowing;
    }

    public void setOnDismissListener(OnDismissListener listener) {
        onDismiss = listener;
    }

    public void setTouchInterceptor(View.OnTouchListener listener) {
        interceptor = listener;
    }

    public int getMaxAvailableHeight(View anchor) {
        return getMaxAvailableHeight(anchor, 0);
    }

    public int getMaxAvailableHeight(View anchor, int y) {
        return getMaxAvailableHeight(anchor, y, false);
    }

    public int getMaxAvailableHeight(View anchor, int y, boolean ignoresKeyboard) {
        int[] at = new int[2];
        anchor.getLocationOnScreen(at);
        return Math.max(uno.Stage.get().height() - at[1] - anchor.getHeight() - y, at[1] + y);
    }

    // ---- How it is ----

    public Drawable getBackground() {
        return background;
    }

    public void setBackgroundDrawable(Drawable drawable) {
        background = drawable;
        if (holder != null) {
            holder.setBackground(drawable);
        }
    }

    public float getElevation() {
        return elevation;
    }

    public void setElevation(float elevation) {
        this.elevation = elevation;
        if (holder != null) {
            holder.setElevation(elevation);
        }
    }

    public int getWidth() {
        return width;
    }

    public void setWidth(int width) {
        this.width = width;
    }

    public int getHeight() {
        return height;
    }

    public void setHeight(int height) {
        this.height = height;
    }

    @Deprecated
    public void setWindowLayoutMode(int width, int height) {
        this.width = width;
        this.height = height;
    }

    public boolean isFocusable() {
        return isFocusable;
    }

    public void setFocusable(boolean isOn) {
        isFocusable = isOn;
    }

    public boolean isTouchable() {
        return isTouchable;
    }

    public void setTouchable(boolean isOn) {
        isTouchable = isOn;
    }

    public boolean isOutsideTouchable() {
        return closesOutside;
    }

    public void setOutsideTouchable(boolean isOn) {
        closesOutside = isOn;
    }

    public boolean isAboveAnchor() {
        return isAbove;
    }

    public void setOverlapAnchor(boolean isOn) {
        overlaps = isOn;
    }

    public boolean getOverlapAnchor() {
        return overlaps;
    }

    public boolean isClippingEnabled() {
        return isClipping;
    }

    public void setClippingEnabled(boolean isOn) {
        isClipping = isOn;
    }

    public void setIsClippedToScreen(boolean isOn) {
    }

    public boolean isClippedToScreen() {
        return true;
    }

    public void setIsLaidOutInScreen(boolean isOn) {
    }

    public boolean isLaidOutInScreen() {
        return true;
    }

    public void setAttachedInDecor(boolean isOn) {
    }

    public boolean isAttachedInDecor() {
        return true;
    }

    public void setSplitTouchEnabled(boolean isOn) {
    }

    public boolean isSplitTouchEnabled() {
        return true;
    }

    public void setTouchModal(boolean isOn) {
    }

    public boolean isTouchModal() {
        return isFocusable;
    }

    public void setIgnoreCheekPress() {
    }

    public int getAnimationStyle() {
        return animation;
    }

    public void setAnimationStyle(int style) {
        animation = style;
    }

    public int getInputMethodMode() {
        return inputMode;
    }

    public void setInputMethodMode(int mode) {
        inputMode = mode;
    }

    public int getSoftInputMode() {
        return softMode;
    }

    public void setSoftInputMode(int mode) {
        softMode = mode;
    }

    public int getWindowLayoutType() {
        return type;
    }

    public void setWindowLayoutType(int type) {
        this.type = type;
    }

    public void setEpicenterBounds(Rect bounds) {
    }

    public Rect getEpicenterBounds() {
        return null;
    }
}
