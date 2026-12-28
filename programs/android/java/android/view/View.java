package android.view;

import android.animation.StateListAnimator;
import android.content.ClipData;
import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Bitmap;
import android.graphics.BlendMode;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Point;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Region;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Parcel;
import android.os.Parcelable;
import android.os.SystemClock;
import android.util.AttributeSet;
import android.util.FloatProperty;
import android.util.Property;
import android.util.SparseArray;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityEventSource;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.animation.Animation;
import android.view.animation.AnimationUtils;
import android.view.animation.Transformation;
import android.view.autofill.AutofillId;
import android.view.autofill.AutofillValue;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;

/** A rectangle on the screen that draws itself and hears about keys and the mouse. */
public class View implements Drawable.Callback, KeyEvent.Callback, AccessibilityEventSource {
    public static final int ACCESSIBILITY_DATA_SENSITIVE_AUTO = 0;
    public static final int ACCESSIBILITY_DATA_SENSITIVE_NO = 2;
    public static final int ACCESSIBILITY_DATA_SENSITIVE_YES = 1;
    public static final int ACCESSIBILITY_LIVE_REGION_ASSERTIVE = 2;
    public static final int ACCESSIBILITY_LIVE_REGION_NONE = 0;
    public static final int ACCESSIBILITY_LIVE_REGION_POLITE = 1;
    public static final int AUTOFILL_FLAG_INCLUDE_NOT_IMPORTANT_VIEWS = 1;
    public static final String AUTOFILL_HINT_CREDIT_CARD_EXPIRATION_DATE = "creditCardExpirationDate";
    public static final String AUTOFILL_HINT_CREDIT_CARD_EXPIRATION_DAY = "creditCardExpirationDay";
    public static final String AUTOFILL_HINT_CREDIT_CARD_EXPIRATION_MONTH = "creditCardExpirationMonth";
    public static final String AUTOFILL_HINT_CREDIT_CARD_EXPIRATION_YEAR = "creditCardExpirationYear";
    public static final String AUTOFILL_HINT_CREDIT_CARD_NUMBER = "creditCardNumber";
    public static final String AUTOFILL_HINT_CREDIT_CARD_SECURITY_CODE = "creditCardSecurityCode";
    public static final String AUTOFILL_HINT_EMAIL_ADDRESS = "emailAddress";
    public static final String AUTOFILL_HINT_NAME = "name";
    public static final String AUTOFILL_HINT_PASSWORD = "password";
    public static final String AUTOFILL_HINT_PHONE = "phone";
    public static final String AUTOFILL_HINT_POSTAL_ADDRESS = "postalAddress";
    public static final String AUTOFILL_HINT_POSTAL_CODE = "postalCode";
    public static final String AUTOFILL_HINT_USERNAME = "username";
    public static final int AUTOFILL_TYPE_DATE = 4;
    public static final int AUTOFILL_TYPE_LIST = 3;
    public static final int AUTOFILL_TYPE_NONE = 0;
    public static final int AUTOFILL_TYPE_TEXT = 1;
    public static final int AUTOFILL_TYPE_TOGGLE = 2;
    public static final int CONTENT_SENSITIVITY_AUTO = 0;
    public static final int CONTENT_SENSITIVITY_NOT_SENSITIVE = 2;
    public static final int CONTENT_SENSITIVITY_SENSITIVE = 1;
    public static final int DRAG_FLAG_ACCESSIBILITY_ACTION = 1024;
    public static final int DRAG_FLAG_GLOBAL = 256;
    public static final int DRAG_FLAG_GLOBAL_PERSISTABLE_URI_PERMISSION = 64;
    public static final int DRAG_FLAG_GLOBAL_PREFIX_URI_PERMISSION = 128;
    public static final int DRAG_FLAG_GLOBAL_SAME_APPLICATION = 4096;
    public static final int DRAG_FLAG_GLOBAL_URI_READ = 1;
    public static final int DRAG_FLAG_GLOBAL_URI_WRITE = 2;
    public static final int DRAG_FLAG_HIDE_CALLING_TASK_ON_DRAG_START = 16384;
    public static final int DRAG_FLAG_OPAQUE = 512;
    public static final int DRAG_FLAG_START_INTENT_SENDER_ON_UNHANDLED_DRAG = 8192;
    public static final int DRAWING_CACHE_QUALITY_AUTO = 0;
    public static final int DRAWING_CACHE_QUALITY_HIGH = 1048576;
    public static final int DRAWING_CACHE_QUALITY_LOW = 524288;
    public static final int FIND_VIEWS_WITH_CONTENT_DESCRIPTION = 2;
    public static final int FIND_VIEWS_WITH_TEXT = 1;
    public static final int FOCUSABLE = 1;
    public static final int FOCUSABLES_ALL = 0;
    public static final int FOCUSABLES_TOUCH_MODE = 1;
    public static final int FOCUSABLE_AUTO = 16;
    public static final int FOCUS_BACKWARD = 1;
    public static final int FOCUS_DOWN = 130;
    public static final int FOCUS_FORWARD = 2;
    public static final int FOCUS_LEFT = 17;
    public static final int FOCUS_RIGHT = 66;
    public static final int FOCUS_UP = 33;
    public static final int GONE = 8;
    public static final int HAPTIC_FEEDBACK_ENABLED = 268435456;
    public static final int IMPORTANT_FOR_ACCESSIBILITY_AUTO = 0;
    public static final int IMPORTANT_FOR_ACCESSIBILITY_NO = 2;
    public static final int IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS = 4;
    public static final int IMPORTANT_FOR_ACCESSIBILITY_YES = 1;
    public static final int IMPORTANT_FOR_AUTOFILL_AUTO = 0;
    public static final int IMPORTANT_FOR_AUTOFILL_NO = 2;
    public static final int IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS = 8;
    public static final int IMPORTANT_FOR_AUTOFILL_YES = 1;
    public static final int IMPORTANT_FOR_AUTOFILL_YES_EXCLUDE_DESCENDANTS = 4;
    public static final int IMPORTANT_FOR_CONTENT_CAPTURE_AUTO = 0;
    public static final int IMPORTANT_FOR_CONTENT_CAPTURE_NO = 2;
    public static final int IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS = 8;
    public static final int IMPORTANT_FOR_CONTENT_CAPTURE_YES = 1;
    public static final int IMPORTANT_FOR_CONTENT_CAPTURE_YES_EXCLUDE_DESCENDANTS = 4;
    public static final int INVISIBLE = 4;
    public static final int KEEP_SCREEN_ON = 67108864;
    public static final int LAYER_TYPE_HARDWARE = 2;
    public static final int LAYER_TYPE_NONE = 0;
    public static final int LAYER_TYPE_SOFTWARE = 1;
    public static final int LAYOUT_DIRECTION_INHERIT = 2;
    public static final int LAYOUT_DIRECTION_LOCALE = 3;
    public static final int LAYOUT_DIRECTION_LTR = 0;
    public static final int LAYOUT_DIRECTION_RTL = 1;
    public static final int MEASURED_HEIGHT_STATE_SHIFT = 16;
    public static final int MEASURED_SIZE_MASK = 16777215;
    public static final int MEASURED_STATE_MASK = -16777216;
    public static final int MEASURED_STATE_TOO_SMALL = 16777216;
    public static final int NOT_FOCUSABLE = 0;
    public static final int NO_ID = -1;
    public static final int OVER_SCROLL_ALWAYS = 0;
    public static final int OVER_SCROLL_IF_CONTENT_SCROLLS = 1;
    public static final int OVER_SCROLL_NEVER = 2;
    public static final int POINTER_CAPTURE_MODE_ABSOLUTE = 1;
    public static final int POINTER_CAPTURE_MODE_RELATIVE = 2;
    public static final int POINTER_CAPTURE_MODE_UNCAPTURED = 0;
    public static final int RECTANGLE_ON_SCREEN_REQUEST_SOURCE_INPUT_FOCUS = 3;
    public static final int RECTANGLE_ON_SCREEN_REQUEST_SOURCE_SCROLL_ONLY = 1;
    public static final int RECTANGLE_ON_SCREEN_REQUEST_SOURCE_TEXT_CURSOR = 2;
    public static final int RECTANGLE_ON_SCREEN_REQUEST_SOURCE_UNDEFINED = 0;
    public static final float REQUESTED_FRAME_RATE_CATEGORY_DEFAULT = Float.NaN;
    public static final float REQUESTED_FRAME_RATE_CATEGORY_HIGH = -4.0f;
    public static final float REQUESTED_FRAME_RATE_CATEGORY_LOW = -2.0f;
    public static final float REQUESTED_FRAME_RATE_CATEGORY_NORMAL = -3.0f;
    public static final float REQUESTED_FRAME_RATE_CATEGORY_NO_PREFERENCE = -1.0f;
    public static final int SCREEN_STATE_OFF = 0;
    public static final int SCREEN_STATE_ON = 1;
    public static final int SCROLLBARS_INSIDE_INSET = 16777216;
    public static final int SCROLLBARS_INSIDE_OVERLAY = 0;
    public static final int SCROLLBARS_OUTSIDE_INSET = 50331648;
    public static final int SCROLLBARS_OUTSIDE_OVERLAY = 33554432;
    public static final int SCROLLBAR_POSITION_DEFAULT = 0;
    public static final int SCROLLBAR_POSITION_LEFT = 1;
    public static final int SCROLLBAR_POSITION_RIGHT = 2;
    public static final int SCROLL_AXIS_HORIZONTAL = 1;
    public static final int SCROLL_AXIS_NONE = 0;
    public static final int SCROLL_AXIS_VERTICAL = 2;
    public static final int SCROLL_CAPTURE_HINT_AUTO = 0;
    public static final int SCROLL_CAPTURE_HINT_EXCLUDE = 1;
    public static final int SCROLL_CAPTURE_HINT_EXCLUDE_DESCENDANTS = 4;
    public static final int SCROLL_CAPTURE_HINT_INCLUDE = 2;
    public static final int SCROLL_INDICATOR_BOTTOM = 2;
    public static final int SCROLL_INDICATOR_END = 32;
    public static final int SCROLL_INDICATOR_LEFT = 4;
    public static final int SCROLL_INDICATOR_RIGHT = 8;
    public static final int SCROLL_INDICATOR_START = 16;
    public static final int SCROLL_INDICATOR_TOP = 1;
    public static final int SOUND_EFFECTS_ENABLED = 134217728;
    public static final int STATUS_BAR_HIDDEN = 1;
    public static final int STATUS_BAR_VISIBLE = 0;
    public static final int SYSTEM_UI_FLAG_FULLSCREEN = 4;
    public static final int SYSTEM_UI_FLAG_HIDE_NAVIGATION = 2;
    public static final int SYSTEM_UI_FLAG_IMMERSIVE = 2048;
    public static final int SYSTEM_UI_FLAG_IMMERSIVE_STICKY = 4096;
    public static final int SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN = 1024;
    public static final int SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION = 512;
    public static final int SYSTEM_UI_FLAG_LAYOUT_STABLE = 256;
    public static final int SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR = 16;
    public static final int SYSTEM_UI_FLAG_LIGHT_STATUS_BAR = 8192;
    public static final int SYSTEM_UI_FLAG_LOW_PROFILE = 1;
    public static final int SYSTEM_UI_FLAG_VISIBLE = 0;
    public static final int SYSTEM_UI_LAYOUT_FLAGS = 1536;
    public static final int TEXT_ALIGNMENT_CENTER = 4;
    public static final int TEXT_ALIGNMENT_GRAVITY = 1;
    public static final int TEXT_ALIGNMENT_INHERIT = 0;
    public static final int TEXT_ALIGNMENT_TEXT_END = 3;
    public static final int TEXT_ALIGNMENT_TEXT_START = 2;
    public static final int TEXT_ALIGNMENT_VIEW_END = 6;
    public static final int TEXT_ALIGNMENT_VIEW_START = 5;
    public static final int TEXT_DIRECTION_ANY_RTL = 2;
    public static final int TEXT_DIRECTION_FIRST_STRONG = 1;
    public static final int TEXT_DIRECTION_FIRST_STRONG_LTR = 6;
    public static final int TEXT_DIRECTION_FIRST_STRONG_RTL = 7;
    public static final int TEXT_DIRECTION_INHERIT = 0;
    public static final int TEXT_DIRECTION_LOCALE = 5;
    public static final int TEXT_DIRECTION_LTR = 3;
    public static final int TEXT_DIRECTION_RTL = 4;
    public static final int VISIBLE = 0;

    public interface OnClickListener {
        void onClick(View view);
    }

    public interface OnLongClickListener {
        boolean onLongClick(View view);

        default boolean onLongClickUseDefaultHapticFeedback(View view) {
            return true;
        }
    }

    public interface OnContextClickListener {
        boolean onContextClick(View view);
    }

    public interface OnTouchListener {
        boolean onTouch(View view, MotionEvent event);
    }

    public interface OnHoverListener {
        boolean onHover(View view, MotionEvent event);
    }

    public interface OnGenericMotionListener {
        boolean onGenericMotion(View view, MotionEvent event);
    }

    public interface OnCapturedPointerListener {
        boolean onCapturedPointer(View view, MotionEvent event);
    }

    public interface OnKeyListener {
        boolean onKey(View view, int code, KeyEvent event);
    }

    public interface OnUnhandledKeyEventListener {
        boolean onUnhandledKeyEvent(View view, KeyEvent event);
    }

    public interface OnFocusChangeListener {
        void onFocusChange(View view, boolean hasFocus);
    }

    public interface OnCreateContextMenuListener {
        void onCreateContextMenu(ContextMenu menu, View view, ContextMenu.ContextMenuInfo info);
    }

    public interface OnDragListener {
        boolean onDrag(View view, DragEvent event);
    }

    public interface OnLayoutChangeListener {
        void onLayoutChange(View view, int left, int top, int right, int bottom, int oldLeft, int oldTop,
                int oldRight, int oldBottom);
    }

    public interface OnScrollChangeListener {
        void onScrollChange(View view, int x, int y, int oldX, int oldY);
    }

    public interface OnAttachStateChangeListener {
        void onViewAttachedToWindow(View view);

        void onViewDetachedFromWindow(View view);
    }

    public interface OnApplyWindowInsetsListener {
        WindowInsets onApplyWindowInsets(View view, WindowInsets insets);
    }

    public interface OnSystemUiVisibilityChangeListener {
        void onSystemUiVisibilityChange(int visibility);
    }

    /** How big a parent wants a view to be: a mode in the two highest bits and a size. */
    public static class MeasureSpec {
        public static final int UNSPECIFIED = 0;
        public static final int EXACTLY = 1 << 30;
        public static final int AT_MOST = 2 << 30;

        public static int makeMeasureSpec(int size, int mode) {
            return size & 0x3FFFFFFF | mode & 0xC0000000;
        }

        public static int getMode(int spec) {
            return spec & 0xC0000000;
        }

        public static int getSize(int spec) {
            return spec & 0x3FFFFFFF;
        }

        public static String toString(int spec) {
            int mode = getMode(spec);
            return "MeasureSpec: " + (mode == EXACTLY ? "EXACTLY " : mode == AT_MOST ? "AT_MOST " : "UNSPECIFIED ")
                    + getSize(spec);
        }
    }

    public static class BaseSavedState extends AbsSavedState {
        public static final Parcelable.Creator<BaseSavedState> CREATOR = new Parcelable.Creator<BaseSavedState>() {
            @Override
            public BaseSavedState createFromParcel(Parcel parcel) {
                return new BaseSavedState(parcel);
            }

            @Override
            public BaseSavedState[] newArray(int size) {
                return new BaseSavedState[size];
            }
        };

        public BaseSavedState(Parcel parcel) {
            super(parcel);
        }

        public BaseSavedState(Parcel parcel, ClassLoader loader) {
            super(parcel, loader);
        }

        public BaseSavedState(Parcelable above) {
            super(above);
        }
    }

    public static class DragShadowBuilder {
        private final View view;

        public DragShadowBuilder() {
            this(null);
        }

        public DragShadowBuilder(View view) {
            this.view = view;
        }

        public final View getView() {
            return view;
        }

        public void onProvideShadowMetrics(Point size, Point touch) {
            if (view != null) {
                size.set(view.getWidth(), view.getHeight());
                touch.set(size.x / 2, size.y / 2);
            }
        }

        public void onDrawShadow(Canvas canvas) {
            if (view != null) {
                view.draw(canvas);
            }
        }
    }

    public static class AccessibilityDelegate {
        public void sendAccessibilityEvent(View host, int type) {
        }

        public boolean performAccessibilityAction(View host, int action, Bundle arguments) {
            return host.performActionItself(action);
        }

        public void sendAccessibilityEventUnchecked(View host, AccessibilityEvent event) {
        }

        public boolean dispatchPopulateAccessibilityEvent(View host, AccessibilityEvent event) {
            return false;
        }

        public void onPopulateAccessibilityEvent(View host, AccessibilityEvent event) {
        }

        public void onInitializeAccessibilityEvent(View host, AccessibilityEvent event) {
        }

        public void onInitializeAccessibilityNodeInfo(View host, AccessibilityNodeInfo info) {
        }

        public void addExtraDataToAccessibilityNodeInfo(View host, AccessibilityNodeInfo info, String key,
                Bundle arguments) {
        }

        public boolean onRequestSendAccessibilityEvent(ViewGroup host, View child, AccessibilityEvent event) {
            return false;
        }

        public AccessibilityNodeProvider getAccessibilityNodeProvider(View host) {
            return null;
        }
    }

    /** Calls the method that a layout names in `android:onClick`. */
    private static final class NamedClick implements OnClickListener {
        private final View owner;
        private final String name;
        private Method method;
        private Context target;

        NamedClick(View owner, String name) {
            this.owner = owner;
            this.name = name;
        }

        private void find() {
            for (Context each = owner.context; each != null; each = each instanceof android.content.ContextWrapper
                    ? ((android.content.ContextWrapper) each).getBaseContext() : null) {
                try {
                    method = each.getClass().getMethod(name, View.class);
                    target = each;
                    return;
                } catch (NoSuchMethodException error) {
                    // Maybe the next one has it.
                }
            }
            throw new IllegalStateException("Could not find method " + name + "(View) in a parent or ancestor Context "
                    + "for android:onClick attribute defined on view " + owner.getClass());
        }

        @Override
        public void onClick(View view) {
            if (method == null) {
                find();
            }
            try {
                method.invoke(target, view);
            } catch (IllegalAccessException error) {
                throw new IllegalStateException("Could not execute non-public method for android:onClick", error);
            } catch (InvocationTargetException error) {
                throw new IllegalStateException("Could not execute method for android:onClick", error);
            }
        }
    }

    protected static final int[] EMPTY_STATE_SET = {};
    protected static final int[] ENABLED_STATE_SET = {android.R.attr.state_enabled};
    protected static final int[] FOCUSED_STATE_SET = {android.R.attr.state_focused};
    protected static final int[] SELECTED_STATE_SET = {android.R.attr.state_selected};
    protected static final int[] PRESSED_STATE_SET = {android.R.attr.state_pressed};
    protected static final int[] WINDOW_FOCUSED_STATE_SET = {android.R.attr.state_window_focused};
    protected static final int[] ENABLED_FOCUSED_STATE_SET = {android.R.attr.state_enabled,
        android.R.attr.state_focused};
    protected static final int[] ENABLED_SELECTED_STATE_SET = {android.R.attr.state_enabled,
        android.R.attr.state_selected};
    protected static final int[] PRESSED_ENABLED_STATE_SET = {android.R.attr.state_pressed,
        android.R.attr.state_enabled};
    protected static final int[] FOCUSED_SELECTED_STATE_SET = {android.R.attr.state_focused,
        android.R.attr.state_selected};
    protected static final int[] ENABLED_FOCUSED_SELECTED_STATE_SET = {android.R.attr.state_enabled,
        android.R.attr.state_focused, android.R.attr.state_selected};

    private abstract static class Part extends FloatProperty<View> {
        Part(String name) {
            super(name);
        }
    }

    public static final Property<View, Float> ALPHA = new Part("alpha") {
        @Override
        public void setValue(View view, float value) {
            view.setAlpha(value);
        }

        @Override
        public Float get(View view) {
            return view.getAlpha();
        }
    };
    public static final Property<View, Float> TRANSLATION_X = new Part("translationX") {
        @Override
        public void setValue(View view, float value) {
            view.setTranslationX(value);
        }

        @Override
        public Float get(View view) {
            return view.getTranslationX();
        }
    };
    public static final Property<View, Float> TRANSLATION_Y = new Part("translationY") {
        @Override
        public void setValue(View view, float value) {
            view.setTranslationY(value);
        }

        @Override
        public Float get(View view) {
            return view.getTranslationY();
        }
    };
    public static final Property<View, Float> TRANSLATION_Z = new Part("translationZ") {
        @Override
        public void setValue(View view, float value) {
            view.setTranslationZ(value);
        }

        @Override
        public Float get(View view) {
            return view.getTranslationZ();
        }
    };
    public static final Property<View, Float> X = new Part("x") {
        @Override
        public void setValue(View view, float value) {
            view.setX(value);
        }

        @Override
        public Float get(View view) {
            return view.getX();
        }
    };
    public static final Property<View, Float> Y = new Part("y") {
        @Override
        public void setValue(View view, float value) {
            view.setY(value);
        }

        @Override
        public Float get(View view) {
            return view.getY();
        }
    };
    public static final Property<View, Float> Z = new Part("z") {
        @Override
        public void setValue(View view, float value) {
            view.setZ(value);
        }

        @Override
        public Float get(View view) {
            return view.getZ();
        }
    };
    public static final Property<View, Float> ROTATION = new Part("rotation") {
        @Override
        public void setValue(View view, float value) {
            view.setRotation(value);
        }

        @Override
        public Float get(View view) {
            return view.getRotation();
        }
    };
    public static final Property<View, Float> ROTATION_X = new Part("rotationX") {
        @Override
        public void setValue(View view, float value) {
            view.setRotationX(value);
        }

        @Override
        public Float get(View view) {
            return view.getRotationX();
        }
    };
    public static final Property<View, Float> ROTATION_Y = new Part("rotationY") {
        @Override
        public void setValue(View view, float value) {
            view.setRotationY(value);
        }

        @Override
        public Float get(View view) {
            return view.getRotationY();
        }
    };
    public static final Property<View, Float> SCALE_X = new Part("scaleX") {
        @Override
        public void setValue(View view, float value) {
            view.setScaleX(value);
        }

        @Override
        public Float get(View view) {
            return view.getScaleX();
        }
    };
    public static final Property<View, Float> SCALE_Y = new Part("scaleY") {
        @Override
        public void setValue(View view, float value) {
            view.setScaleY(value);
        }

        @Override
        public Float get(View view) {
            return view.getScaleY();
        }
    };

    static final int[] ATTRIBUTES = {android.R.attr.id, android.R.attr.tag, android.R.attr.background,
        android.R.attr.padding, android.R.attr.paddingHorizontal, android.R.attr.paddingVertical,
        android.R.attr.paddingLeft, android.R.attr.paddingTop, android.R.attr.paddingRight,
        android.R.attr.paddingBottom, android.R.attr.paddingStart, android.R.attr.paddingEnd,
        android.R.attr.visibility, android.R.attr.clickable, android.R.attr.longClickable,
        android.R.attr.contextClickable, android.R.attr.focusable, android.R.attr.focusableInTouchMode,
        android.R.attr.minWidth, android.R.attr.minHeight, android.R.attr.onClick, android.R.attr.alpha,
        android.R.attr.contentDescription, android.R.attr.elevation, android.R.attr.translationX,
        android.R.attr.translationY, android.R.attr.translationZ, android.R.attr.rotation,
        android.R.attr.rotationX, android.R.attr.rotationY, android.R.attr.scaleX, android.R.attr.scaleY,
        android.R.attr.transformPivotX, android.R.attr.transformPivotY, android.R.attr.scrollbars,
        android.R.attr.scrollbarStyle, android.R.attr.scrollbarSize, android.R.attr.scrollbarThumbVertical,
        android.R.attr.scrollbarThumbHorizontal, android.R.attr.scrollbarTrackVertical,
        android.R.attr.scrollbarTrackHorizontal, android.R.attr.fadeScrollbars, android.R.attr.scrollX,
        android.R.attr.scrollY, android.R.attr.duplicateParentState, android.R.attr.layoutDirection,
        android.R.attr.textDirection, android.R.attr.textAlignment, android.R.attr.foreground,
        android.R.attr.foregroundGravity, android.R.attr.foregroundTint, android.R.attr.foregroundTintMode,
        android.R.attr.backgroundTint, android.R.attr.backgroundTintMode, android.R.attr.outlineProvider,
        android.R.attr.clipToOutline, android.R.attr.stateListAnimator, android.R.attr.transitionName,
        android.R.attr.saveEnabled, android.R.attr.keepScreenOn, android.R.attr.soundEffectsEnabled,
        android.R.attr.hapticFeedbackEnabled, android.R.attr.fitsSystemWindows, android.R.attr.nextFocusLeft,
        android.R.attr.nextFocusRight, android.R.attr.nextFocusUp, android.R.attr.nextFocusDown,
        android.R.attr.nextFocusForward, android.R.attr.tooltipText, android.R.attr.overScrollMode,
        android.R.attr.importantForAccessibility, android.R.attr.nestedScrollingEnabled,
        android.R.attr.theme, android.R.attr.defaultFocusHighlightEnabled};

    private static final AtomicInteger NEXT_ID = new AtomicInteger(1);
    private static final RectF AREA = new RectF();
    private static Handler handler;

    final Context context;
    private final Resources resources;
    int id = NO_ID;
    Object tag;
    private SparseArray<Object> tags;
    ViewParent parent;
    private boolean revealsOnFocus = true;
    ViewRoot root;
    ViewGroup.LayoutParams params;
    int left;
    int top;
    int right;
    int bottom;
    int scrollX;
    int scrollY;
    private int paddingLeft;
    private int paddingTop;
    private int paddingRight;
    private int paddingBottom;
    private int paddingStart = Integer.MIN_VALUE;
    private int paddingEnd = Integer.MIN_VALUE;
    private int minimumWidth;
    private int minimumHeight;
    private int measuredWidth;
    private int measuredHeight;
    private int lastWidthSpec = Integer.MIN_VALUE;
    private int lastHeightSpec = Integer.MIN_VALUE;
    private boolean needsLayout = true;
    private boolean needsMeasure;
    private boolean isMeasured;
    private boolean wasLaidOut;
    int visibility;
    private boolean isShownWell;
    private Placement placement;
    private boolean willNotDraw;
    private boolean isInvalid;
    private Drawable background;
    private Drawable foreground;
    private int foregroundGravity = Gravity.FILL;
    private ColorStateList backgroundTint;
    private PorterDuff.Mode backgroundMode;
    private ColorStateList foregroundTint;
    private PorterDuff.Mode foregroundMode;
    private boolean areBoundsOld = true;
    private ScrollBars bars;
    private ViewOverlay overlay;
    private ViewOutlineProvider outlineProvider = ViewOutlineProvider.BACKGROUND;
    private boolean clipsToOutline;
    private Rect clip;
    private Paint layerPaint;
    private int layerType;
    private Animation animation;
    private Matrix animationMatrix;
    private StateListAnimator stateAnimator;
    private ViewPropertyAnimator animator;
    private boolean isEnabled = true;
    private boolean isClickable;
    private boolean isLongClickable;
    private boolean isContextClickable;
    private boolean isPressed;
    private boolean isSelected;
    private boolean isActivated;
    private boolean isHovered;
    private boolean isFocused;
    private int focusable = FOCUSABLE_AUTO;
    private boolean isFocusableInTouchMode;
    private boolean copiesParentState;
    private int[] states;
    private boolean areStatesOld = true;
    private boolean hasLongPressed;
    private Runnable longPress;
    private boolean savesState = true;
    private int direction = LAYOUT_DIRECTION_INHERIT;
    private int knownDirection = -1;
    private int textDirection;
    private int textAlignment = TEXT_ALIGNMENT_GRAVITY;
    private final int[] nextFocus = {NO_ID, NO_ID, NO_ID, NO_ID, NO_ID};
    private CharSequence description;
    private CharSequence tooltip;
    private CharSequence stateText;
    private CharSequence paneTitle;
    private String transitionName;
    private boolean fitsWindows;
    private boolean keepsScreenOn;
    private boolean hasFocusHighlight = true;
    private boolean isNestedScroller;
    private ViewParent nestedParent;
    private int overScrollMode;
    private int uiVisibility;
    private int important;
    private int transients;
    private boolean isScrollContainer;
    private TouchDelegate touchDelegate;
    private ViewTreeObserver observer;
    private List<Runnable> waiting;
    private AccessibilityDelegate delegate;
    private OnClickListener onClick;
    private OnLongClickListener onLongClick;
    private OnContextClickListener onContextClick;
    private OnTouchListener onTouch;
    private OnHoverListener onHover;
    private OnGenericMotionListener onGenericMotion;
    private OnKeyListener onKey;
    private OnFocusChangeListener onFocusChange;
    private OnCreateContextMenuListener onCreateContextMenu;
    private OnDragListener onDrag;
    private OnScrollChangeListener onScrollChange;
    private OnApplyWindowInsetsListener onApplyInsets;
    private List<OnLayoutChangeListener> layoutListeners;
    private List<OnAttachStateChangeListener> attachListeners;
    private List<OnUnhandledKeyEventListener> keyListeners;

    public View(Context context) {
        this.context = context;
        resources = context == null ? null : context.getResources();
    }

    public View(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public View(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public View(Context context, AttributeSet attributes, int fromTheme, int style) {
        this(context);
        TypedArray values = context.obtainStyledAttributes(attributes, ATTRIBUTES, fromTheme, style);
        read(values);
        values.recycle();
    }

    private void read(TypedArray values) {
        int all = -1;
        int sides = -1;
        int ends = -1;
        int[] own = {-1, -1, -1, -1};
        int start = Integer.MIN_VALUE;
        int end = Integer.MIN_VALUE;
        int x = 0;
        int y = 0;
        for (int i = 0; i < values.getIndexCount(); i++) {
            int at = values.getIndex(i);
            switch (ATTRIBUTES[at]) {
                case android.R.attr.id:
                    id = values.getResourceId(at, NO_ID);
                    break;
                case android.R.attr.tag:
                    tag = values.getText(at);
                    break;
                case android.R.attr.background:
                    background = values.getDrawable(at);
                    break;
                case android.R.attr.padding:
                    all = values.getDimensionPixelSize(at, -1);
                    break;
                case android.R.attr.paddingHorizontal:
                    sides = values.getDimensionPixelSize(at, -1);
                    break;
                case android.R.attr.paddingVertical:
                    ends = values.getDimensionPixelSize(at, -1);
                    break;
                case android.R.attr.paddingLeft:
                    own[0] = values.getDimensionPixelSize(at, -1);
                    break;
                case android.R.attr.paddingTop:
                    own[1] = values.getDimensionPixelSize(at, -1);
                    break;
                case android.R.attr.paddingRight:
                    own[2] = values.getDimensionPixelSize(at, -1);
                    break;
                case android.R.attr.paddingBottom:
                    own[3] = values.getDimensionPixelSize(at, -1);
                    break;
                case android.R.attr.paddingStart:
                    start = values.getDimensionPixelSize(at, 0);
                    break;
                case android.R.attr.paddingEnd:
                    end = values.getDimensionPixelSize(at, 0);
                    break;
                case android.R.attr.visibility:
                    visibility = values.getInt(at, 0) * 4;
                    break;
                case android.R.attr.clickable:
                    isClickable = values.getBoolean(at, false);
                    break;
                case android.R.attr.longClickable:
                    isLongClickable = values.getBoolean(at, false);
                    break;
                case android.R.attr.contextClickable:
                    isContextClickable = values.getBoolean(at, false);
                    break;
                case android.R.attr.focusable:
                    focusable = values.getType(at) == android.util.TypedValue.TYPE_INT_BOOLEAN ? values.getBoolean(at,
                            false) ? FOCUSABLE : NOT_FOCUSABLE : values.getInt(at, FOCUSABLE_AUTO);
                    break;
                case android.R.attr.focusableInTouchMode:
                    isFocusableInTouchMode = values.getBoolean(at, false);
                    focusable = isFocusableInTouchMode ? FOCUSABLE : focusable;
                    break;
                case android.R.attr.minWidth:
                    minimumWidth = values.getDimensionPixelSize(at, 0);
                    break;
                case android.R.attr.minHeight:
                    minimumHeight = values.getDimensionPixelSize(at, 0);
                    break;
                case android.R.attr.onClick:
                    String name = values.getString(at);
                    if (name != null) {
                        setOnClickListener(new NamedClick(this, name));
                    }
                    break;
                case android.R.attr.alpha:
                    placement().alpha = values.getFloat(at, 1);
                    break;
                case android.R.attr.contentDescription:
                    description = values.getText(at);
                    break;
                case android.R.attr.elevation:
                    placement().elevation = values.getDimension(at, 0);
                    break;
                case android.R.attr.translationX:
                    placement().x = values.getDimension(at, 0);
                    break;
                case android.R.attr.translationY:
                    placement().y = values.getDimension(at, 0);
                    break;
                case android.R.attr.translationZ:
                    placement().z = values.getDimension(at, 0);
                    break;
                case android.R.attr.rotation:
                    placement().rotation = values.getFloat(at, 0);
                    break;
                case android.R.attr.rotationX:
                    placement().rotationX = values.getFloat(at, 0);
                    break;
                case android.R.attr.rotationY:
                    placement().rotationY = values.getFloat(at, 0);
                    break;
                case android.R.attr.scaleX:
                    placement().scaleX = values.getFloat(at, 1);
                    break;
                case android.R.attr.scaleY:
                    placement().scaleY = values.getFloat(at, 1);
                    break;
                case android.R.attr.transformPivotX:
                    setPivotX(values.getDimension(at, 0));
                    break;
                case android.R.attr.transformPivotY:
                    setPivotY(values.getDimension(at, 0));
                    break;
                case android.R.attr.scrollbars:
                    int which = values.getInt(at, 0);
                    if (which != 0) {
                        bars().isHorizontal = (which & 0x100) != 0;
                        bars().isVertical = (which & 0x200) != 0;
                    }
                    break;
                case android.R.attr.scrollbarStyle:
                    if (values.getInt(at, 0) != 0) {
                        bars().style = values.getInt(at, 0);
                    }
                    break;
                case android.R.attr.fadeScrollbars:
                    if (!values.getBoolean(at, true)) {
                        bars().isFading = false;
                    }
                    break;
                case android.R.attr.scrollbarSize:
                    if (bars != null) {
                        bars.size = values.getDimensionPixelSize(at, bars.size);
                    }
                    break;
                case android.R.attr.scrollbarThumbVertical:
                    if (bars != null) {
                        bars.thumb = values.getDrawable(at);
                    }
                    break;
                case android.R.attr.scrollbarThumbHorizontal:
                    if (bars != null) {
                        bars.flatThumb = values.getDrawable(at);
                    }
                    break;
                case android.R.attr.scrollbarTrackVertical:
                    if (bars != null) {
                        bars.track = values.getDrawable(at);
                    }
                    break;
                case android.R.attr.scrollbarTrackHorizontal:
                    if (bars != null) {
                        bars.flatTrack = values.getDrawable(at);
                    }
                    break;
                case android.R.attr.scrollX:
                    x = values.getDimensionPixelOffset(at, 0);
                    break;
                case android.R.attr.scrollY:
                    y = values.getDimensionPixelOffset(at, 0);
                    break;
                case android.R.attr.duplicateParentState:
                    copiesParentState = values.getBoolean(at, false);
                    break;
                case android.R.attr.layoutDirection:
                    direction = values.getInt(at, LAYOUT_DIRECTION_INHERIT);
                    break;
                case android.R.attr.textDirection:
                    textDirection = values.getInt(at, 0);
                    break;
                case android.R.attr.textAlignment:
                    textAlignment = values.getInt(at, TEXT_ALIGNMENT_GRAVITY);
                    break;
                case android.R.attr.foreground:
                    foreground = values.getDrawable(at);
                    break;
                case android.R.attr.foregroundGravity:
                    foregroundGravity = values.getInt(at, Gravity.FILL);
                    break;
                case android.R.attr.foregroundTint:
                    foregroundTint = values.getColorStateList(at);
                    break;
                case android.R.attr.foregroundTintMode:
                    foregroundMode = Drawable.tintMode(values.getInt(at, 3));
                    break;
                case android.R.attr.backgroundTint:
                    backgroundTint = values.getColorStateList(at);
                    break;
                case android.R.attr.backgroundTintMode:
                    backgroundMode = Drawable.tintMode(values.getInt(at, 3));
                    break;
                case android.R.attr.outlineProvider:
                    int kind = values.getInt(at, 0);
                    outlineProvider = kind == 1 ? null : kind == 2 ? ViewOutlineProvider.BOUNDS : kind == 3
                            ? ViewOutlineProvider.PADDED_BOUNDS : ViewOutlineProvider.BACKGROUND;
                    break;
                case android.R.attr.clipToOutline:
                    clipsToOutline = values.getBoolean(at, false);
                    break;
                case android.R.attr.stateListAnimator:
                    int animator = values.getResourceId(at, 0);
                    if (animator != 0) {
                        setStateListAnimator(android.animation.AnimatorInflater.loadStateListAnimator(context,
                                animator));
                    }
                    break;
                case android.R.attr.transitionName:
                    transitionName = values.getString(at);
                    break;
                case android.R.attr.saveEnabled:
                    savesState = values.getBoolean(at, true);
                    break;
                case android.R.attr.keepScreenOn:
                    keepsScreenOn = values.getBoolean(at, false);
                    break;
                case android.R.attr.fitsSystemWindows:
                    fitsWindows = values.getBoolean(at, false);
                    break;
                case android.R.attr.nextFocusLeft:
                    nextFocus[0] = values.getResourceId(at, NO_ID);
                    break;
                case android.R.attr.nextFocusRight:
                    nextFocus[1] = values.getResourceId(at, NO_ID);
                    break;
                case android.R.attr.nextFocusUp:
                    nextFocus[2] = values.getResourceId(at, NO_ID);
                    break;
                case android.R.attr.nextFocusDown:
                    nextFocus[3] = values.getResourceId(at, NO_ID);
                    break;
                case android.R.attr.nextFocusForward:
                    nextFocus[4] = values.getResourceId(at, NO_ID);
                    break;
                case android.R.attr.tooltipText:
                    tooltip = values.getText(at);
                    break;
                case android.R.attr.overScrollMode:
                    overScrollMode = values.getInt(at, OVER_SCROLL_IF_CONTENT_SCROLLS);
                    break;
                case android.R.attr.importantForAccessibility:
                    important = values.getInt(at, 0);
                    break;
                case android.R.attr.nestedScrollingEnabled:
                    isNestedScroller = values.getBoolean(at, false);
                    break;
                case android.R.attr.defaultFocusHighlightEnabled:
                    hasFocusHighlight = values.getBoolean(at, true);
                    break;
                default:
                    break;
            }
        }
        if (background != null) {
            Drawable first = background;
            background = null;
            setBackgroundDrawable(first);
        }
        if (foreground != null) {
            Drawable first = foreground;
            foreground = null;
            setForeground(first);
        }
        int[] now = {paddingLeft, paddingTop, paddingRight, paddingBottom};
        for (int i = 0; i < 4; i++) {
            int both = i % 2 == 0 ? sides : ends;
            now[i] = all >= 0 ? all : both >= 0 ? both : own[i] >= 0 ? own[i] : now[i];
        }
        paddingLeft = now[0];
        paddingTop = now[1];
        paddingRight = now[2];
        paddingBottom = now[3];
        if (all < 0 && sides < 0 && (start != Integer.MIN_VALUE || end != Integer.MIN_VALUE)) {
            paddingStart = start;
            paddingEnd = end;
            resolvePadding();
        }
        if (x != 0 || y != 0) {
            scrollTo(x, y);
        }
        if (stateAnimator != null) {
            stateAnimator.setState(getDrawableState());
        }
    }

    protected void initializeScrollbars(TypedArray values) {
    }

    // ---- What it is ----

    public final Context getContext() {
        return context;
    }

    public Resources getResources() {
        return resources;
    }

    public int getId() {
        return id;
    }

    public void setId(int id) {
        this.id = id;
    }

    public static int generateViewId() {
        return NEXT_ID.getAndIncrement();
    }

    public Object getTag() {
        return tag;
    }

    public void setTag(Object tag) {
        this.tag = tag;
    }

    public Object getTag(int key) {
        return tags == null ? null : tags.get(key);
    }

    public void setTag(int key, Object tag) {
        if (key >>> 24 < 2) {
            throw new IllegalArgumentException("The key must be an application-specific resource id.");
        }
        tags = tags == null ? new SparseArray<>() : tags;
        tags.put(key, tag);
    }

    public final <T extends View> T findViewById(int id) {
        return id == NO_ID ? null : (T) find(id);
    }

    public final <T extends View> T requireViewById(int id) {
        T view = findViewById(id);
        if (view == null) {
            throw new IllegalArgumentException("ID does not reference a View inside this View");
        }
        return view;
    }

    View find(int id) {
        return id == this.id ? this : null;
    }

    public final <T extends View> T findViewWithTag(Object tag) {
        return tag == null ? null : (T) findTag(tag);
    }

    View findTag(Object tag) {
        return tag.equals(this.tag) ? this : null;
    }

    public void findViewsWithText(ArrayList<View> result, CharSequence text, int flags) {
        if ((flags & FIND_VIEWS_WITH_CONTENT_DESCRIPTION) != 0 && description != null && description.toString()
                .toLowerCase().contains(text.toString().toLowerCase())) {
            result.add(this);
        }
    }

    public static View inflate(Context context, int id, ViewGroup root) {
        return LayoutInflater.from(context).inflate(id, root);
    }

    protected void onFinishInflate() {
    }

    public boolean isInEditMode() {
        return false;
    }

    public int getSourceLayoutResId() {
        return 0;
    }

    public final void saveAttributeDataForStyleable(Context context, int[] names, AttributeSet attributes,
            TypedArray values, int fromTheme, int style) {
    }

    // ---- Where it hangs ----

    public final ViewParent getParent() {
        return parent;
    }

    void assignParent(ViewParent parent) {
        if (this.parent != null && parent != null) {
            throw new RuntimeException("view " + this + " being added, but it already has a parent");
        }
        this.parent = parent;
    }

    public View getRootView() {
        View view = this;
        while (view.parent instanceof View) {
            view = (View) view.parent;
        }
        return view;
    }

    public boolean isAttachedToWindow() {
        return root != null;
    }

    void attach(ViewRoot root, int visibility) {
        this.root = root;
        isInvalid = false;
        areStatesOld = true;
        knownDirection = -1;
        if (observer != null) {
            root.observer.merge(observer);
            observer = null;
        }
        if (waiting != null) {
            for (Runnable each : waiting) {
                handler().post(each);
            }
            waiting = null;
        }
        onAttachedToWindow();
        if (attachListeners != null) {
            for (OnAttachStateChangeListener listener : new ArrayList<>(attachListeners)) {
                listener.onViewAttachedToWindow(this);
            }
        }
        onWindowVisibilityChanged(visibility);
        tellShown(isShown());
        refreshDrawableState();
    }

    void detach() {
        onWindowVisibilityChanged(GONE);
        tellShown(false);
        cancelLongPress();
        onDetachedFromWindow();
        if (attachListeners != null) {
            for (OnAttachStateChangeListener listener : new ArrayList<>(attachListeners)) {
                listener.onViewDetachedFromWindow(this);
            }
        }
        root = null;
        isInvalid = false;
        wasLaidOut = false;
    }

    protected void onAttachedToWindow() {
    }

    protected void onDetachedFromWindow() {
    }

    public void addOnAttachStateChangeListener(OnAttachStateChangeListener listener) {
        attachListeners = attachListeners == null ? new ArrayList<>() : attachListeners;
        attachListeners.add(listener);
    }

    public void removeOnAttachStateChangeListener(OnAttachStateChangeListener listener) {
        if (attachListeners != null) {
            attachListeners.remove(listener);
        }
    }

    public ViewTreeObserver getViewTreeObserver() {
        if (root != null) {
            return root.observer;
        }
        observer = observer == null ? new ViewTreeObserver() : observer;
        return observer;
    }

    protected int getWindowAttachCount() {
        return root == null ? 0 : 1;
    }

    public IBinder getWindowToken() {
        return root == null ? null : root.token;
    }

    public IBinder getApplicationWindowToken() {
        return getWindowToken();
    }

    public Display getDisplay() {
        return root == null ? null : new Display();
    }

    public WindowInsets getRootWindowInsets() {
        return root == null ? null : new WindowInsets();
    }

    public WindowInsetsController getWindowInsetsController() {
        return root == null ? null : root.bars;
    }

    public boolean hasWindowFocus() {
        return root != null && root.hasFocus;
    }

    public void dispatchWindowFocusChanged(boolean hasFocus) {
        onWindowFocusChanged(hasFocus);
    }

    public void onWindowFocusChanged(boolean hasFocus) {
        if (!hasFocus && isPressed) {
            setPressed(false);
        }
        refreshDrawableState();
    }

    public void dispatchWindowVisibilityChanged(int visibility) {
        onWindowVisibilityChanged(visibility);
    }

    protected void onWindowVisibilityChanged(int visibility) {
    }

    public int getWindowVisibility() {
        return root == null ? GONE : VISIBLE;
    }

    public void getWindowVisibleDisplayFrame(Rect result) {
        uno.Stage stage = uno.Stage.get();
        result.set(0, 0, stage.width(), stage.height());
    }

    public void dispatchConfigurationChanged(Configuration configuration) {
        onConfigurationChanged(configuration);
    }

    protected void onConfigurationChanged(Configuration configuration) {
    }

    public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
        return onApplyInsets == null ? onApplyWindowInsets(insets) : onApplyInsets.onApplyWindowInsets(this, insets);
    }

    public WindowInsets onApplyWindowInsets(WindowInsets insets) {
        fitSystemWindows(new Rect());
        return insets;
    }

    public void setOnApplyWindowInsetsListener(OnApplyWindowInsetsListener listener) {
        onApplyInsets = listener;
    }

    public void setWindowInsetsAnimationCallback(WindowInsetsAnimation.Callback callback) {
    }

    public WindowInsets computeSystemWindowInsets(WindowInsets insets, Rect result) {
        result.setEmpty();
        return insets;
    }

    protected boolean fitSystemWindows(Rect insets) {
        return false;
    }

    public void setFitsSystemWindows(boolean fits) {
        fitsWindows = fits;
    }

    public boolean getFitsSystemWindows() {
        return fitsWindows;
    }

    public void requestApplyInsets() {
        if (root != null) {
            root.requestInsets();
        }
    }

    public void requestFitSystemWindows() {
        requestApplyInsets();
    }

    public int getSystemUiVisibility() {
        return uiVisibility;
    }

    public void setSystemUiVisibility(int visibility) {
        uiVisibility = visibility;
    }

    public int getWindowSystemUiVisibility() {
        return uiVisibility;
    }

    public void setOnSystemUiVisibilityChangeListener(OnSystemUiVisibilityChangeListener listener) {
    }

    public void setKeepScreenOn(boolean isOn) {
        keepsScreenOn = isOn;
    }

    public boolean getKeepScreenOn() {
        return keepsScreenOn;
    }

    // ---- Running something later ----

    private static Handler handler() {
        if (handler == null) {
            handler = new Handler(Looper.getMainLooper());
        }
        return handler;
    }

    public Handler getHandler() {
        return root == null ? null : handler();
    }

    public boolean post(Runnable what) {
        if (root == null) {
            // It may count on being on the screen, so it waits for that.
            waiting = waiting == null ? new ArrayList<>() : waiting;
            waiting.add(what);
            return true;
        }
        return handler().post(what);
    }

    public boolean postDelayed(Runnable what, long delay) {
        return handler().postDelayed(what, delay);
    }

    public void postOnAnimation(Runnable what) {
        postOnAnimationDelayed(what, 0);
    }

    public void postOnAnimationDelayed(Runnable what, long delay) {
        if (root == null) {
            postDelayed(what, delay);
        } else {
            root.stage().nextFrame(what, delay);
        }
    }

    public boolean removeCallbacks(Runnable what) {
        if (what != null) {
            if (waiting != null) {
                waiting.remove(what);
            }
            handler().removeCallbacks(what);
            uno.Stage.get().forget(what);
        }
        return true;
    }

    // ---- Size and place ----

    public ViewGroup.LayoutParams getLayoutParams() {
        return params;
    }

    public void setLayoutParams(ViewGroup.LayoutParams params) {
        if (params == null) {
            throw new NullPointerException("Layout parameters cannot be null");
        }
        this.params = params;
        params.resolveLayoutDirection(getLayoutDirection());
        if (parent instanceof ViewGroup) {
            ((ViewGroup) parent).onSetLayoutParams(this, params);
        }
        requestLayout();
    }

    public final void measure(int widthSpec, int heightSpec) {
        boolean isSame = widthSpec == lastWidthSpec && heightSpec == lastHeightSpec;
        if (!isSame && isMeasured && !needsLayout) {
            // An exact size that it has already is nothing new either.
            isSame = MeasureSpec.getMode(widthSpec) == MeasureSpec.EXACTLY && MeasureSpec.getMode(heightSpec)
                    == MeasureSpec.EXACTLY && MeasureSpec.getMode(lastWidthSpec) == MeasureSpec.EXACTLY && MeasureSpec
                    .getMode(lastHeightSpec) == MeasureSpec.EXACTLY && MeasureSpec.getSize(widthSpec)
                    == getMeasuredWidth() && MeasureSpec.getSize(heightSpec) == getMeasuredHeight();
        }
        if (needsLayout || !isSame) {
            resolveDirection();
            isMeasured = false;
            onMeasure(widthSpec, heightSpec);
            if (!isMeasured) {
                throw new IllegalStateException("View with id " + id + ": " + getClass().getName()
                        + "#onMeasure() did not set the measured dimension by calling setMeasuredDimension()");
            }
            needsMeasure = true;
        }
        lastWidthSpec = widthSpec;
        lastHeightSpec = heightSpec;
    }

    protected void onMeasure(int widthSpec, int heightSpec) {
        setMeasuredDimension(getDefaultSize(getSuggestedMinimumWidth(), widthSpec), getDefaultSize(
                getSuggestedMinimumHeight(), heightSpec));
    }

    protected final void setMeasuredDimension(int width, int height) {
        measuredWidth = width;
        measuredHeight = height;
        isMeasured = true;
    }

    public final int getMeasuredWidth() {
        return measuredWidth & MEASURED_SIZE_MASK;
    }

    public final int getMeasuredHeight() {
        return measuredHeight & MEASURED_SIZE_MASK;
    }

    public final int getMeasuredWidthAndState() {
        return measuredWidth;
    }

    public final int getMeasuredHeightAndState() {
        return measuredHeight;
    }

    public final int getMeasuredState() {
        return measuredWidth & MEASURED_STATE_MASK | measuredHeight >> MEASURED_HEIGHT_STATE_SHIFT
                & MEASURED_STATE_MASK >> MEASURED_HEIGHT_STATE_SHIFT;
    }

    public static int combineMeasuredStates(int one, int two) {
        return one | two;
    }

    public static int resolveSize(int size, int spec) {
        return resolveSizeAndState(size, spec, 0) & MEASURED_SIZE_MASK;
    }

    public static int resolveSizeAndState(int size, int spec, int childState) {
        int most = MeasureSpec.getSize(spec);
        int mode = MeasureSpec.getMode(spec);
        int result = mode == MeasureSpec.EXACTLY ? most : mode == MeasureSpec.AT_MOST && most < size ? most
                | MEASURED_STATE_TOO_SMALL : size;
        return result | childState & MEASURED_STATE_MASK;
    }

    public static int getDefaultSize(int size, int spec) {
        return MeasureSpec.getMode(spec) == MeasureSpec.UNSPECIFIED ? size : MeasureSpec.getSize(spec);
    }

    protected int getSuggestedMinimumWidth() {
        return background == null ? minimumWidth : Math.max(minimumWidth, background.getMinimumWidth());
    }

    protected int getSuggestedMinimumHeight() {
        return background == null ? minimumHeight : Math.max(minimumHeight, background.getMinimumHeight());
    }

    public int getMinimumWidth() {
        return minimumWidth;
    }

    public void setMinimumWidth(int width) {
        minimumWidth = width;
        requestLayout();
    }

    public int getMinimumHeight() {
        return minimumHeight;
    }

    public void setMinimumHeight(int height) {
        minimumHeight = height;
        requestLayout();
    }

    public void layout(int left, int top, int right, int bottom) {
        int oldLeft = this.left;
        int oldTop = this.top;
        int oldRight = this.right;
        int oldBottom = this.bottom;
        boolean isChanged = setFrame(left, top, right, bottom);
        if (isChanged || needsMeasure) {
            onLayout(isChanged, left, top, right, bottom);
            needsMeasure = false;
            if (layoutListeners != null) {
                for (OnLayoutChangeListener listener : new ArrayList<>(layoutListeners)) {
                    listener.onLayoutChange(this, left, top, right, bottom, oldLeft, oldTop, oldRight, oldBottom);
                }
            }
        }
        needsLayout = false;
        wasLaidOut = true;
    }

    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
    }

    protected boolean setFrame(int left, int top, int right, int bottom) {
        if (this.left == left && this.top == top && this.right == right && this.bottom == bottom) {
            return false;
        }
        int oldWidth = this.right - this.left;
        int oldHeight = this.bottom - this.top;
        int width = right - left;
        int height = bottom - top;
        invalidate(true);
        this.left = left;
        this.top = top;
        this.right = right;
        this.bottom = bottom;
        if (width != oldWidth || height != oldHeight) {
            areBoundsOld = true;
            onSizeChanged(width, height, oldWidth, oldHeight);
        }
        invalidate(true);
        return true;
    }

    public final void setLeftTopRightBottom(int left, int top, int right, int bottom) {
        setFrame(left, top, right, bottom);
    }

    protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
    }

    public void addOnLayoutChangeListener(OnLayoutChangeListener listener) {
        layoutListeners = layoutListeners == null ? new ArrayList<>() : layoutListeners;
        if (!layoutListeners.contains(listener)) {
            layoutListeners.add(listener);
        }
    }

    public void removeOnLayoutChangeListener(OnLayoutChangeListener listener) {
        if (layoutListeners != null) {
            layoutListeners.remove(listener);
        }
    }

    public void requestLayout() {
        if (root != null && root.isLayingOut()) {
            root.layOutAgain(this);
        }
        forceLayout();
        isInvalid = false;
        if (parent != null && !parent.isLayoutRequested()) {
            parent.requestLayout();
        }
    }

    public void forceLayout() {
        needsLayout = true;
        lastWidthSpec = Integer.MIN_VALUE;
    }

    public boolean isLayoutRequested() {
        return needsLayout;
    }

    public boolean isInLayout() {
        return root != null && root.isLayingOut();
    }

    public boolean isLaidOut() {
        return wasLaidOut;
    }

    public final int getLeft() {
        return left;
    }

    public final int getTop() {
        return top;
    }

    public final int getRight() {
        return right;
    }

    public final int getBottom() {
        return bottom;
    }

    public final void setLeft(int left) {
        setFrame(left, top, right, bottom);
    }

    public final void setTop(int top) {
        setFrame(left, top, right, bottom);
    }

    public final void setRight(int right) {
        setFrame(left, top, right, bottom);
    }

    public final void setBottom(int bottom) {
        setFrame(left, top, right, bottom);
    }

    public void offsetLeftAndRight(int distance) {
        if (distance != 0) {
            invalidate(true);
            left += distance;
            right += distance;
            invalidate(true);
        }
    }

    public void offsetTopAndBottom(int distance) {
        if (distance != 0) {
            invalidate(true);
            top += distance;
            bottom += distance;
            invalidate(true);
        }
    }

    public final int getWidth() {
        return right - left;
    }

    public final int getHeight() {
        return bottom - top;
    }

    public int getBaseline() {
        return -1;
    }

    public int getPaddingLeft() {
        return paddingLeft;
    }

    public int getPaddingTop() {
        return paddingTop;
    }

    public int getPaddingRight() {
        return paddingRight;
    }

    public int getPaddingBottom() {
        return paddingBottom;
    }

    public int getPaddingStart() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? paddingRight : paddingLeft;
    }

    public int getPaddingEnd() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? paddingLeft : paddingRight;
    }

    public boolean isPaddingRelative() {
        return paddingStart != Integer.MIN_VALUE || paddingEnd != Integer.MIN_VALUE;
    }

    public void setPadding(int left, int top, int right, int bottom) {
        paddingStart = Integer.MIN_VALUE;
        paddingEnd = Integer.MIN_VALUE;
        changePadding(left, top, right, bottom);
    }

    public void setPaddingRelative(int start, int top, int end, int bottom) {
        boolean isTurned = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        changePadding(isTurned ? end : start, top, isTurned ? start : end, bottom);
        paddingStart = start;
        paddingEnd = end;
    }

    private void changePadding(int left, int top, int right, int bottom) {
        if (paddingLeft != left || paddingTop != top || paddingRight != right || paddingBottom != bottom) {
            paddingLeft = left;
            paddingTop = top;
            paddingRight = right;
            paddingBottom = bottom;
            requestLayout();
            invalidate();
        }
    }

    private void resolvePadding() {
        if (isPaddingRelative()) {
            boolean isTurned = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
            int leftSide = isTurned ? paddingEnd : paddingStart;
            int rightSide = isTurned ? paddingStart : paddingEnd;
            paddingLeft = leftSide == Integer.MIN_VALUE ? paddingLeft : leftSide;
            paddingRight = rightSide == Integer.MIN_VALUE ? paddingRight : rightSide;
        }
    }

    protected boolean isPaddingOffsetRequired() {
        return false;
    }

    protected int getLeftPaddingOffset() {
        return 0;
    }

    protected int getRightPaddingOffset() {
        return 0;
    }

    protected int getTopPaddingOffset() {
        return 0;
    }

    protected int getBottomPaddingOffset() {
        return 0;
    }

    // ---- Left to right and right to left ----

    private static int localeDirection() {
        return Resources.getSystem().getConfiguration().getLayoutDirection();
    }

    public int getLayoutDirection() {
        if (knownDirection >= 0) {
            return knownDirection;
        }
        int result = direction == LAYOUT_DIRECTION_LTR || direction == LAYOUT_DIRECTION_RTL ? direction : direction
                == LAYOUT_DIRECTION_INHERIT && parent instanceof View ? parent.getLayoutDirection()
                : resources == null ? LAYOUT_DIRECTION_LTR : localeDirection();
        if (root != null) {
            knownDirection = result;
        }
        return result;
    }

    public void setLayoutDirection(int direction) {
        if (this.direction != direction) {
            this.direction = direction;
            forgetDirection();
            requestLayout();
            invalidate();
        }
    }

    void forgetDirection() {
        knownDirection = -1;
        isDirectionKnown = false;
        areBoundsOld = true;
        forceLayout();
    }

    private boolean isDirectionKnown;

    /** Works out what depends on the direction, once before the first layout. */
    private void resolveDirection() {
        if (isDirectionKnown) {
            return;
        }
        isDirectionKnown = true;
        int now = getLayoutDirection();
        resolvePadding();
        if (params != null) {
            params.resolveLayoutDirection(now);
        }
        if (background != null) {
            background.setLayoutDirection(now);
        }
        if (foreground != null) {
            foreground.setLayoutDirection(now);
        }
        onRtlPropertiesChanged(now);
    }

    public void onRtlPropertiesChanged(int direction) {
    }

    public boolean canResolveLayoutDirection() {
        return true;
    }

    public boolean isLayoutDirectionResolved() {
        return true;
    }

    boolean isRtl() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL;
    }

    public int getTextDirection() {
        return textDirection != TEXT_DIRECTION_INHERIT ? textDirection : parent instanceof View ? parent
                .getTextDirection() : TEXT_DIRECTION_FIRST_STRONG;
    }

    public void setTextDirection(int direction) {
        textDirection = direction;
        requestLayout();
        invalidate();
    }

    public boolean canResolveTextDirection() {
        return true;
    }

    public boolean isTextDirectionResolved() {
        return true;
    }

    public int getTextAlignment() {
        return textAlignment != TEXT_ALIGNMENT_INHERIT ? textAlignment : parent instanceof View ? parent
                .getTextAlignment() : TEXT_ALIGNMENT_GRAVITY;
    }

    public void setTextAlignment(int alignment) {
        textAlignment = alignment;
        requestLayout();
        invalidate();
    }

    public boolean canResolveTextAlignment() {
        return true;
    }

    public boolean isTextAlignmentResolved() {
        return true;
    }

    // ---- Moving, turning and fading ----

    private Placement placement() {
        if (placement == null) {
            placement = new Placement();
        }
        return placement;
    }

    private void moved() {
        placement.change();
        invalidate(true);
    }

    /** Whether nothing would change. If it would, the old place is drawn again. */
    private boolean isSame(float now, float next) {
        if (now == next) {
            return true;
        }
        invalidate(true);
        return false;
    }

    boolean hasMatrix() {
        return placement != null && !placement.isPlain();
    }

    public Matrix getMatrix() {
        return hasMatrix() ? placement.matrix(right - left, bottom - top) : new Matrix();
    }

    public float getAlpha() {
        return placement == null ? 1 : placement.alpha;
    }

    public void setAlpha(float alpha) {
        if (!isSame(getAlpha(), alpha)) {
            placement().alpha = alpha;
            invalidate(true);
        }
    }

    public float getTransitionAlpha() {
        return placement == null ? 1 : placement.extraAlpha;
    }

    public void setTransitionAlpha(float alpha) {
        if (!isSame(getTransitionAlpha(), alpha)) {
            placement().extraAlpha = alpha;
            invalidate(true);
        }
    }

    protected boolean onSetAlpha(int alpha) {
        return false;
    }

    public boolean hasOverlappingRendering() {
        return true;
    }

    public final boolean getHasOverlappingRendering() {
        return hasOverlappingRendering();
    }

    public void forceHasOverlappingRendering(boolean isOverlapping) {
    }

    public float getTranslationX() {
        return placement == null ? 0 : placement.x;
    }

    public void setTranslationX(float x) {
        if (!isSame(getTranslationX(), x)) {
            placement().x = x;
            moved();
        }
    }

    public float getTranslationY() {
        return placement == null ? 0 : placement.y;
    }

    public void setTranslationY(float y) {
        if (!isSame(getTranslationY(), y)) {
            placement().y = y;
            moved();
        }
    }

    public float getTranslationZ() {
        return placement == null ? 0 : placement.z;
    }

    public void setTranslationZ(float z) {
        if (!isSame(getTranslationZ(), z)) {
            placement().z = z;
            moved();
        }
    }

    public float getElevation() {
        return placement == null ? 0 : placement.elevation;
    }

    public void setElevation(float elevation) {
        if (!isSame(getElevation(), elevation)) {
            placement().elevation = elevation;
            moved();
        }
    }

    public float getX() {
        return left + getTranslationX();
    }

    public void setX(float x) {
        setTranslationX(x - left);
    }

    public float getY() {
        return top + getTranslationY();
    }

    public void setY(float y) {
        setTranslationY(y - top);
    }

    public float getZ() {
        return placement == null ? 0 : placement.elevation + placement.z;
    }

    public void setZ(float z) {
        setTranslationZ(z - getElevation());
    }

    public float getRotation() {
        return placement == null ? 0 : placement.rotation;
    }

    public void setRotation(float degrees) {
        if (!isSame(getRotation(), degrees)) {
            placement().rotation = degrees;
            moved();
        }
    }

    public float getRotationX() {
        return placement == null ? 0 : placement.rotationX;
    }

    public void setRotationX(float degrees) {
        if (!isSame(getRotationX(), degrees)) {
            placement().rotationX = degrees;
            moved();
        }
    }

    public float getRotationY() {
        return placement == null ? 0 : placement.rotationY;
    }

    public void setRotationY(float degrees) {
        if (!isSame(getRotationY(), degrees)) {
            placement().rotationY = degrees;
            moved();
        }
    }

    public float getScaleX() {
        return placement == null ? 1 : placement.scaleX;
    }

    public void setScaleX(float scale) {
        if (!isSame(getScaleX(), scale)) {
            placement().scaleX = scale;
            moved();
        }
    }

    public float getScaleY() {
        return placement == null ? 1 : placement.scaleY;
    }

    public void setScaleY(float scale) {
        if (!isSame(getScaleY(), scale)) {
            placement().scaleY = scale;
            moved();
        }
    }

    public float getPivotX() {
        return isPivotSet() ? placement.pivotX : getWidth() / 2f;
    }

    public float getPivotY() {
        return isPivotSet() ? placement.pivotY : getHeight() / 2f;
    }

    public void setPivotX(float x) {
        float y = getPivotY();
        placement().hasPivot = true;
        placement.pivotX = x;
        placement.pivotY = y;
        moved();
    }

    public void setPivotY(float y) {
        float x = getPivotX();
        placement().hasPivot = true;
        placement.pivotX = x;
        placement.pivotY = y;
        moved();
    }

    public boolean isPivotSet() {
        return placement != null && placement.hasPivot;
    }

    public void resetPivot() {
        if (isPivotSet()) {
            placement.hasPivot = false;
            moved();
        }
    }

    public float getCameraDistance() {
        return 1280;
    }

    public void setCameraDistance(float distance) {
    }

    public ViewPropertyAnimator animate() {
        animator = animator == null ? new ViewPropertyAnimator(this) : animator;
        return animator;
    }

    public void setStateListAnimator(StateListAnimator animator) {
        if (stateAnimator != null) {
            stateAnimator.setTarget(null);
        }
        stateAnimator = animator;
        if (animator != null) {
            animator.setTarget(this);
            if (root != null) {
                animator.setState(getDrawableState());
            }
        }
    }

    public StateListAnimator getStateListAnimator() {
        return stateAnimator;
    }

    public void startAnimation(Animation animation) {
        animation.setStartTime(Animation.START_ON_FIRST_FRAME);
        setAnimation(animation);
        invalidate(true);
    }

    public void setAnimation(Animation animation) {
        this.animation = animation;
        if (animation != null) {
            animation.reset();
        }
    }

    public Animation getAnimation() {
        return animation;
    }

    public void clearAnimation() {
        if (animation != null) {
            animation.detach();
            animation = null;
        }
        invalidateParent();
    }

    protected void onAnimationStart() {
    }

    protected void onAnimationEnd() {
    }

    public Matrix getAnimationMatrix() {
        return animationMatrix;
    }

    public void setAnimationMatrix(Matrix matrix) {
        animationMatrix = matrix;
        invalidateParent();
    }

    public void setTransitionName(String name) {
        transitionName = name;
    }

    public String getTransitionName() {
        return transitionName;
    }

    public void setTransitionVisibility(int visibility) {
        this.visibility = visibility;
    }

    // ---- Places on the screen ----

    public void getHitRect(Rect result) {
        result.set(left, top, right, bottom);
        if (hasMatrix()) {
            RectF area = new RectF(0, 0, right - left, bottom - top);
            getMatrix().mapRect(area);
            result.set((int) area.left + left, (int) area.top + top, (int) area.right + left, (int) area.bottom
                    + top);
        }
    }

    public void getDrawingRect(Rect result) {
        result.set(scrollX, scrollY, scrollX + getWidth(), scrollY + getHeight());
    }

    public void getFocusedRect(Rect result) {
        getDrawingRect(result);
    }

    public boolean getGlobalVisibleRect(Rect result, Point offset) {
        int width = getWidth();
        int height = getHeight();
        if (width <= 0 || height <= 0) {
            return false;
        }
        result.set(0, 0, width, height);
        if (offset != null) {
            offset.set(-scrollX, -scrollY);
        }
        return parent == null || parent.getChildVisibleRect(this, result, offset);
    }

    public final boolean getGlobalVisibleRect(Rect result) {
        return getGlobalVisibleRect(result, null);
    }

    public final boolean getLocalVisibleRect(Rect result) {
        Point offset = new Point();
        if (!getGlobalVisibleRect(result, offset)) {
            return false;
        }
        result.offset(-offset.x, -offset.y);
        return true;
    }

    /** Turns a place in the view into one in its window. */
    void toWindow(float[] place) {
        View view = this;
        while (true) {
            if (view.hasMatrix()) {
                view.getMatrix().mapPoints(place);
            }
            place[0] += view.left;
            place[1] += view.top;
            if (!(view.parent instanceof View)) {
                return;
            }
            view = (View) view.parent;
            place[0] -= view.scrollX;
            place[1] -= view.scrollY;
        }
    }

    public void getLocationInWindow(int[] result) {
        float[] place = {0, 0};
        if (root != null) {
            toWindow(place);
        }
        result[0] = Math.round(place[0]);
        result[1] = Math.round(place[1]);
    }

    public void getLocationOnScreen(int[] result) {
        getLocationInWindow(result);
        if (root != null) {
            result[0] += root.frame.left;
            result[1] += root.frame.top;
        }
    }

    public void getLocationInSurface(int[] result) {
        getLocationInWindow(result);
    }

    public void transformMatrixToGlobal(Matrix matrix) {
        if (parent instanceof View) {
            View above = (View) parent;
            above.transformMatrixToGlobal(matrix);
            matrix.preTranslate(-above.scrollX, -above.scrollY);
        } else if (root != null) {
            matrix.preTranslate(root.frame.left, root.frame.top);
        }
        matrix.preTranslate(left, top);
        if (hasMatrix()) {
            matrix.preConcat(getMatrix());
        }
    }

    public void transformMatrixToLocal(Matrix matrix) {
        Matrix way = new Matrix();
        transformMatrixToGlobal(way);
        Matrix back = new Matrix();
        way.invert(back);
        matrix.postConcat(back);
    }

    public void setSystemGestureExclusionRects(List<Rect> areas) {
    }

    public List<Rect> getSystemGestureExclusionRects() {
        return new ArrayList<>();
    }

    // ---- Drawing ----

    public void invalidate() {
        invalidate(false);
    }

    private void invalidateParent() {
        if (parent instanceof View) {
            ((View) parent).invalidate();
        } else {
            invalidate(true);
        }
    }

    void invalidate(boolean isMoving) {
        if (root == null || isInvalid && !isMoving) {
            return;
        }
        isInvalid = true;
        float more = placement == null ? 0 : (placement.elevation + placement.z) * 2;
        damage(-more, -more, right - left + more, bottom - top + more);
    }

    public void invalidate(Rect area) {
        invalidate(area.left, area.top, area.right, area.bottom);
    }

    public void invalidate(int left, int top, int right, int bottom) {
        if (root != null && !isInvalid) {
            damage(left - scrollX, top - scrollY, right - scrollX, bottom - scrollY);
        }
    }

    void invalidateBars() {
        invalidate();
    }

    /** Tells the window that a part of it has to be drawn again. */
    private void damage(float left, float top, float right, float bottom) {
        RectF area = AREA;
        area.set(left, top, right, bottom);
        View view = this;
        while (true) {
            if (view.visibility != VISIBLE && view != this) {
                return;
            }
            if (view.hasMatrix()) {
                view.getMatrix().mapRect(area);
            }
            area.offset(view.left, view.top);
            if (!(view.parent instanceof ViewGroup)) {
                break;
            }
            ViewGroup above = (ViewGroup) view.parent;
            if (view.animation != null || view.animationMatrix != null) {
                area.set(0, 0, above.getWidth(), above.getHeight());
            } else {
                area.offset(-above.scrollX, -above.scrollY);
            }
            if (above.getClipChildren() && !area.intersect(0, 0, above.getWidth(), above.getHeight())) {
                return;
            }
            view = above;
        }
        if (root != null) {
            root.damage(area);
        }
    }

    public void postInvalidate() {
        if (root == null) {
            return;
        }
        if (Looper.myLooper() == Looper.getMainLooper()) {
            invalidate();
        } else {
            handler().post(this::invalidate);
        }
    }

    public void postInvalidate(int left, int top, int right, int bottom) {
        if (root != null) {
            handler().post(() -> invalidate(left, top, right, bottom));
        }
    }

    public void postInvalidateDelayed(long delay) {
        if (root != null) {
            handler().postDelayed(this::invalidate, delay);
        }
    }

    public void postInvalidateDelayed(long delay, int left, int top, int right, int bottom) {
        postInvalidateDelayed(delay);
    }

    public void postInvalidateOnAnimation() {
        postInvalidate();
    }

    public void postInvalidateOnAnimation(int left, int top, int right, int bottom) {
        postInvalidate(left, top, right, bottom);
    }

    public boolean isDirty() {
        return isInvalid;
    }

    public void setWillNotDraw(boolean isOn) {
        willNotDraw = isOn;
    }

    public boolean willNotDraw() {
        return willNotDraw;
    }

    public boolean isOpaque() {
        return background != null && background.getOpacity() == android.graphics.PixelFormat.OPAQUE;
    }

    public int getSolidColor() {
        return 0;
    }

    public long getDrawingTime() {
        return root == null ? 0 : root.stage().drawingTime();
    }

    public boolean isHardwareAccelerated() {
        return false;
    }

    /** Draws it with everything that moves it. The canvas belongs to the view that it is in. */
    void drawInParent(Canvas canvas, View above) {
        isInvalid = false;
        int width = right - left;
        int height = bottom - top;
        float alpha = placement == null ? 1 : placement.alpha * placement.extraAlpha;
        Transformation change = null;
        if (animation != null) {
            change = animate(width, height, above);
            alpha *= change == null ? 1 : change.getAlpha();
        }
        if (alpha <= 0.002f) {
            return;
        }
        int count = canvas.save();
        canvas.translate(left, top);
        if (change != null) {
            canvas.concat(change.getMatrix());
        }
        if (animationMatrix != null) {
            canvas.concat(animationMatrix);
        }
        if (hasMatrix()) {
            canvas.concat(placement.matrix(width, height));
        }
        computeScroll();
        boolean isClipped = !(above instanceof ViewGroup) || ((ViewGroup) above).getClipChildren();
        boolean hasShadow = placement != null && placement.elevation + placement.z > 0;
        if (hasShadow) {
            drawShadow(canvas, alpha);
        }
        if (isClipped && canvas.quickReject(0, 0, width, height)) {
            canvas.restoreToCount(count);
            return;
        }
        if (alpha < 0.998f && !onSetAlpha((int) (alpha * 255)) || layerPaint != null) {
            Paint paint = layerPaint == null ? new Paint() : new Paint(layerPaint);
            paint.setAlpha((int) (paint.getAlpha() * alpha));
            canvas.saveLayer(isClipped ? new RectF(0, 0, width, height) : null, paint);
        }
        boolean isProjected = background != null && background.isProjected();
        if (isProjected) {
            canvas.translate(-scrollX, -scrollY);
            drawBackground(canvas);
            canvas.translate(scrollX, scrollY);
        }
        if (isClipped) {
            canvas.clipRect(0, 0, width, height);
        }
        if (clip != null) {
            canvas.clipRect(clip);
        }
        if (clipsToOutline) {
            Outline outline = outline();
            if (!outline.isEmpty()) {
                canvas.clipPath(outline.toPath());
            }
        }
        canvas.translate(-scrollX, -scrollY);
        skipsBackground = isProjected;
        if (willNotDraw && background == null && foreground == null && overlay == null && bars == null) {
            dispatchDraw(canvas);
        } else {
            draw(canvas);
        }
        skipsBackground = false;
        canvas.restoreToCount(count);
    }

    private boolean skipsBackground;

    private Transformation animate(int width, int height, View above) {
        if (!animation.isInitialized()) {
            animation.initialize(width, height, above == null ? width : above.getWidth(), above == null ? height
                    : above.getHeight());
            onAnimationStart();
        }
        Transformation change = new Transformation();
        Animation now = animation;
        boolean hasMore = now.getTransformation(AnimationUtils.currentAnimationTimeMillis(), change);
        if (hasMore) {
            invalidateParent();
        } else if (!now.getFillAfter()) {
            if (animation == now) {
                animation = null;
            }
            onAnimationEnd();
            invalidateParent();
            return null;
        }
        return change;
    }

    private Outline outline() {
        Outline outline = new Outline();
        placeBackground();
        if (outlineProvider != null) {
            outline.setAlpha(1);
            outlineProvider.getOutline(this, outline);
        }
        return outline;
    }

    private void drawShadow(Canvas canvas, float alpha) {
        Outline outline = outline();
        Rect area = new Rect();
        if (outline.isEmpty() || outline.getAlpha() <= 0 || !outline.getRect(area)) {
            return;
        }
        float height = placement.elevation + placement.z;
        canvas.drawShadow(area.left, area.top, area.right, area.bottom, Math.max(0, outline.getRadius()), height
                * 1.5f, height * 0.5f, (int) (64 * alpha * outline.getAlpha()));
    }

    public void draw(Canvas canvas) {
        isInvalid = false;
        if (!skipsBackground) {
            drawBackground(canvas);
        }
        onDraw(canvas);
        dispatchDraw(canvas);
        if (overlay != null) {
            overlay.draw(canvas);
        }
        onDrawForeground(canvas);
    }

    private void placeBackground() {
        if (areBoundsOld && background != null) {
            areBoundsOld = false;
            background.setBounds(0, 0, right - left, bottom - top);
        }
    }

    private void drawBackground(Canvas canvas) {
        if (background == null) {
            return;
        }
        placeBackground();
        if ((scrollX | scrollY) == 0) {
            background.draw(canvas);
        } else {
            canvas.translate(scrollX, scrollY);
            background.draw(canvas);
            canvas.translate(-scrollX, -scrollY);
        }
    }

    protected void onDraw(Canvas canvas) {
    }

    protected void dispatchDraw(Canvas canvas) {
    }

    public void onDrawForeground(Canvas canvas) {
        if (bars != null) {
            bars.draw(canvas);
        }
        if (foreground != null) {
            Rect whole = new Rect(0, 0, getWidth(), getHeight());
            Rect place = new Rect();
            Gravity.apply(foregroundGravity, foreground.getIntrinsicWidth(), foreground.getIntrinsicHeight(), whole,
                    place, getLayoutDirection());
            foreground.setBounds(place);
            canvas.translate(scrollX, scrollY);
            foreground.draw(canvas);
            canvas.translate(-scrollX, -scrollY);
        }
        if (isFocused && hasFocusHighlight && !isInTouchMode() && (background == null || !background
                .hasFocusStateSpecified())) {
            drawFocus(canvas);
        }
    }

    /** A frame that shows where the keys go. */
    private void drawFocus(Canvas canvas) {
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        TypedArray values = context.obtainStyledAttributes(new int[] {android.R.attr.colorAccent});
        paint.setColor(values.getColor(0, 0xFF888888));
        values.recycle();
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(2);
        canvas.drawRoundRect(scrollX + 1, scrollY + 1, scrollX + getWidth() - 1, scrollY + getHeight() - 1, 6, 6,
                paint);
    }

    protected final void onDrawScrollBars(Canvas canvas) {
        if (bars != null) {
            bars.draw(canvas);
        }
    }

    public Drawable getBackground() {
        return background;
    }

    public void setBackground(Drawable background) {
        setBackgroundDrawable(background);
    }

    public void setBackgroundColor(int color) {
        if (background instanceof ColorDrawable) {
            ((ColorDrawable) background.mutate()).setColor(color);
            invalidate();
        } else {
            setBackground(new ColorDrawable(color));
        }
    }

    public void setBackgroundResource(int id) {
        setBackground(id == 0 ? null : context.getDrawable(id));
    }

    public void setBackgroundDrawable(Drawable drawable) {
        if (background == drawable) {
            return;
        }
        boolean isNewSize = background == null || drawable == null || background.getMinimumWidth() != drawable
                .getMinimumWidth() || background.getMinimumHeight() != drawable.getMinimumHeight();
        if (background != null) {
            background.setCallback(null);
            background.setVisible(false, false);
        }
        background = drawable;
        areBoundsOld = true;
        if (drawable != null) {
            drawable.setLayoutDirection(getLayoutDirection());
            Rect padding = new Rect();
            if (drawable.getPadding(padding)) {
                boolean isTurned = isRtl();
                paddingLeft = isTurned && drawable.isAutoMirrored() ? padding.right : padding.left;
                paddingRight = isTurned && drawable.isAutoMirrored() ? padding.left : padding.right;
                paddingTop = padding.top;
                paddingBottom = padding.bottom;
                isNewSize = true;
            }
            tintBackground();
            drawable.setCallback(this);
            if (drawable.isStateful()) {
                drawable.setState(getDrawableState());
            }
            drawable.setVisible(isShown(), false);
        }
        if (isNewSize) {
            requestLayout();
        }
        invalidate(true);
    }

    private void tintBackground() {
        if (background != null && (backgroundTint != null || backgroundMode != null)) {
            Drawable own = background.mutate();
            if (backgroundTint != null) {
                own.setTintList(backgroundTint);
            }
            if (backgroundMode != null) {
                own.setTintMode(backgroundMode);
            }
        }
    }

    public void setBackgroundTintList(ColorStateList tint) {
        backgroundTint = tint;
        if (tint == null && background != null) {
            background.setTintList(null);
        }
        tintBackground();
        invalidate();
    }

    public ColorStateList getBackgroundTintList() {
        return backgroundTint;
    }

    public void setBackgroundTintMode(PorterDuff.Mode mode) {
        backgroundMode = mode;
        tintBackground();
        invalidate();
    }

    public PorterDuff.Mode getBackgroundTintMode() {
        return backgroundMode;
    }

    public void setBackgroundTintBlendMode(BlendMode mode) {
        setBackgroundTintMode(mode == null ? null : Drawable.modeOf(mode));
    }

    public Drawable getForeground() {
        return foreground;
    }

    public void setForeground(Drawable drawable) {
        if (foreground == drawable) {
            return;
        }
        if (foreground != null) {
            foreground.setCallback(null);
        }
        foreground = drawable;
        if (drawable != null) {
            drawable.setLayoutDirection(getLayoutDirection());
            tintForeground();
            drawable.setCallback(this);
            if (drawable.isStateful()) {
                drawable.setState(getDrawableState());
            }
        }
        requestLayout();
        invalidate();
    }

    private void tintForeground() {
        if (foreground != null && foregroundTint != null) {
            foreground.mutate().setTintList(foregroundTint);
            if (foregroundMode != null) {
                foreground.setTintMode(foregroundMode);
            }
        }
    }

    public void setForegroundTintList(ColorStateList tint) {
        foregroundTint = tint;
        tintForeground();
    }

    public ColorStateList getForegroundTintList() {
        return foregroundTint;
    }

    public void setForegroundTintMode(PorterDuff.Mode mode) {
        foregroundMode = mode;
        tintForeground();
    }

    public PorterDuff.Mode getForegroundTintMode() {
        return foregroundMode;
    }

    public int getForegroundGravity() {
        return foregroundGravity;
    }

    public void setForegroundGravity(int gravity) {
        foregroundGravity = gravity;
        invalidate();
    }

    public ViewOverlay getOverlay() {
        overlay = overlay == null ? this instanceof ViewGroup ? new ViewGroupOverlay(this) : new ViewOverlay(this)
                : overlay;
        return overlay;
    }

    public void setOutlineProvider(ViewOutlineProvider provider) {
        outlineProvider = provider;
        invalidateOutline();
    }

    public ViewOutlineProvider getOutlineProvider() {
        return outlineProvider;
    }

    public void invalidateOutline() {
        if (clipsToOutline || placement != null && placement.elevation > 0) {
            invalidate(true);
        }
    }

    public void setOutlineAmbientShadowColor(int color) {
    }

    public void setOutlineSpotShadowColor(int color) {
    }

    public int getOutlineAmbientShadowColor() {
        return 0xFF000000;
    }

    public int getOutlineSpotShadowColor() {
        return 0xFF000000;
    }

    public void setClipToOutline(boolean isOn) {
        clipsToOutline = isOn;
        invalidate();
    }

    public final boolean getClipToOutline() {
        return clipsToOutline;
    }

    public void setClipBounds(Rect area) {
        clip = area == null ? null : new Rect(area);
        invalidate();
    }

    public Rect getClipBounds() {
        return clip == null ? null : new Rect(clip);
    }

    public boolean getClipBounds(Rect result) {
        if (clip != null) {
            result.set(clip);
        }
        return clip != null;
    }

    public void setLayerType(int type, Paint paint) {
        layerType = type;
        layerPaint = type == LAYER_TYPE_NONE ? null : paint;
        invalidate();
    }

    public void setLayerPaint(Paint paint) {
        if (layerType != LAYER_TYPE_NONE) {
            setLayerType(layerType, paint);
        }
    }

    public int getLayerType() {
        return layerType;
    }

    public void buildLayer() {
    }

    public void setRenderEffect(android.graphics.RenderEffect effect) {
    }

    public void setForceDarkAllowed(boolean isAllowed) {
    }

    public boolean isForceDarkAllowed() {
        return false;
    }

    public void setDrawingCacheEnabled(boolean isOn) {
    }

    public boolean isDrawingCacheEnabled() {
        return false;
    }

    public void setDrawingCacheQuality(int quality) {
    }

    public void setDrawingCacheBackgroundColor(int color) {
    }

    public void buildDrawingCache() {
    }

    public void buildDrawingCache(boolean isScaled) {
    }

    public void destroyDrawingCache() {
    }

    public void setWillNotCacheDrawing(boolean isOn) {
    }

    public Bitmap getDrawingCache() {
        return getDrawingCache(false);
    }

    public Bitmap getDrawingCache(boolean isScaled) {
        if (getWidth() <= 0 || getHeight() <= 0) {
            return null;
        }
        Bitmap picture = Bitmap.createBitmap(getWidth(), getHeight(), Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(picture);
        canvas.translate(-scrollX, -scrollY);
        draw(canvas);
        return picture;
    }

    @Override
    public void invalidateDrawable(Drawable drawable) {
        if (!verifyDrawable(drawable)) {
            return;
        }
        Rect area = drawable.getDirtyBounds();
        if (drawable == background && drawable.isProjected()) {
            if (root != null) {
                damage(area.left, area.top, area.right, area.bottom);
            }
        } else if (drawable == background || drawable == foreground) {
            invalidate(area.left + scrollX, area.top + scrollY, area.right + scrollX, area.bottom + scrollY);
        } else {
            invalidate();
        }
    }

    @Override
    public void scheduleDrawable(Drawable drawable, Runnable what, long when) {
        if (verifyDrawable(drawable) && what != null) {
            handler().postAtTime(what, drawable, when);
        }
    }

    @Override
    public void unscheduleDrawable(Drawable drawable, Runnable what) {
        handler().removeCallbacks(what, drawable);
    }

    public void unscheduleDrawable(Drawable drawable) {
        if (drawable != null) {
            handler().removeCallbacksAndMessages(drawable);
        }
    }

    protected boolean verifyDrawable(Drawable drawable) {
        return drawable == background || drawable == foreground || overlay != null && overlay.drawables.contains(
                drawable);
    }

    // ---- States ----

    public final int[] getDrawableState() {
        if (states == null || areStatesOld) {
            states = onCreateDrawableState(0);
            areStatesOld = false;
        }
        return states;
    }

    protected int[] onCreateDrawableState(int extra) {
        if (copiesParentState && parent instanceof View) {
            return ((View) parent).onCreateDrawableState(extra);
        }
        int[] all = new int[8];
        int count = 0;
        if (isPressed) {
            all[count++] = android.R.attr.state_pressed;
        }
        if (isEnabled) {
            all[count++] = android.R.attr.state_enabled;
        }
        if (isFocused) {
            all[count++] = android.R.attr.state_focused;
        }
        if (isSelected) {
            all[count++] = android.R.attr.state_selected;
        }
        if (hasWindowFocus()) {
            all[count++] = android.R.attr.state_window_focused;
        }
        if (isActivated) {
            all[count++] = android.R.attr.state_activated;
        }
        if (isHovered) {
            all[count++] = android.R.attr.state_hovered;
        }
        int[] result = new int[count + extra];
        System.arraycopy(all, 0, result, 0, count);
        return result;
    }

    protected static int[] mergeDrawableStates(int[] states, int[] more) {
        int end = states.length;
        while (end > 0 && states[end - 1] == 0) {
            end--;
        }
        System.arraycopy(more, 0, states, end, more.length);
        return states;
    }

    public void refreshDrawableState() {
        areStatesOld = true;
        drawableStateChanged();
        if (parent != null) {
            parent.childDrawableStateChanged(this);
        }
    }

    protected void drawableStateChanged() {
        boolean isNew = false;
        if (background != null && background.isStateful()) {
            isNew |= background.setState(getDrawableState());
        }
        if (foreground != null && foreground.isStateful()) {
            isNew |= foreground.setState(getDrawableState());
        }
        if (stateAnimator != null) {
            stateAnimator.setState(getDrawableState());
        }
        if (isNew) {
            invalidate();
        }
    }

    public void jumpDrawablesToCurrentState() {
        if (background != null) {
            background.jumpToCurrentState();
        }
        if (foreground != null) {
            foreground.jumpToCurrentState();
        }
        if (stateAnimator != null) {
            stateAnimator.jumpToCurrentState();
        }
    }

    public void drawableHotspotChanged(float x, float y) {
        if (background != null) {
            background.setHotspot(x, y);
        }
        if (foreground != null) {
            foreground.setHotspot(x, y);
        }
        dispatchDrawableHotspotChanged(x, y);
    }

    public void dispatchDrawableHotspotChanged(float x, float y) {
    }

    public void setDuplicateParentStateEnabled(boolean isOn) {
        copiesParentState = isOn;
    }

    public boolean isDuplicateParentStateEnabled() {
        return copiesParentState;
    }

    public int getVisibility() {
        return visibility;
    }

    public void setVisibility(int visibility) {
        if (this.visibility == visibility) {
            return;
        }
        int old = this.visibility;
        if (old == VISIBLE) {
            invalidate(true);
        }
        if (visibility != VISIBLE && hasFocus()) {
            clearFocus();
        }
        this.visibility = visibility;
        isInvalid = false;
        if (old == GONE || visibility == GONE) {
            requestLayout();
        }
        invalidate(true);
        if (parent instanceof ViewGroup) {
            ((ViewGroup) parent).onChildVisibilityChanged(this, old, visibility);
        }
        dispatchVisibilityChanged(this, visibility);
        if (root != null) {
            tellShown(isShown());
        }
    }

    protected void dispatchVisibilityChanged(View changed, int visibility) {
        onVisibilityChanged(changed, visibility);
    }

    protected void onVisibilityChanged(View changed, int visibility) {
    }

    void tellShown(boolean isShown) {
        isShown &= visibility == VISIBLE;
        if (isShownWell != isShown) {
            isShownWell = isShown;
            onVisibilityAggregated(isShown);
        }
    }

    public void onVisibilityAggregated(boolean isVisible) {
        if (background != null) {
            background.setVisible(isVisible, false);
        }
        if (foreground != null) {
            foreground.setVisible(isVisible, false);
        }
        if (!isVisible) {
            cancelLongPress();
        }
    }

    public boolean isShown() {
        View view = this;
        while (view.visibility == VISIBLE) {
            if (view.parent == null) {
                return false;
            }
            if (!(view.parent instanceof View)) {
                return true;
            }
            view = (View) view.parent;
        }
        return false;
    }

    public boolean isEnabled() {
        return isEnabled;
    }

    public void setEnabled(boolean isEnabled) {
        if (this.isEnabled == isEnabled) {
            return;
        }
        this.isEnabled = isEnabled;
        if (!isEnabled && isFocused) {
            clearFocus();
        }
        if (!isEnabled) {
            cancelLongPress();
        }
        refreshDrawableState();
        invalidate();
    }

    public boolean isPressed() {
        return isPressed;
    }

    public void setPressed(boolean isPressed) {
        if (this.isPressed != isPressed) {
            this.isPressed = isPressed;
            refreshDrawableState();
        }
        dispatchSetPressed(isPressed);
    }

    protected void dispatchSetPressed(boolean isPressed) {
    }

    public boolean isSelected() {
        return isSelected;
    }

    public void setSelected(boolean isSelected) {
        if (this.isSelected != isSelected) {
            this.isSelected = isSelected;
            invalidate();
            refreshDrawableState();
            dispatchSetSelected(isSelected);
        }
    }

    protected void dispatchSetSelected(boolean isSelected) {
    }

    public boolean isActivated() {
        return isActivated;
    }

    public void setActivated(boolean isActivated) {
        if (this.isActivated != isActivated) {
            this.isActivated = isActivated;
            invalidate();
            refreshDrawableState();
            dispatchSetActivated(isActivated);
        }
    }

    protected void dispatchSetActivated(boolean isActivated) {
    }

    public boolean isHovered() {
        return isHovered;
    }

    public void setHovered(boolean isHovered) {
        if (this.isHovered != isHovered) {
            this.isHovered = isHovered;
            refreshDrawableState();
            onHoverChanged(isHovered);
        }
    }

    public void onHoverChanged(boolean isHovered) {
    }

    // ---- The mouse ----

    public boolean isClickable() {
        return isClickable;
    }

    public void setClickable(boolean isClickable) {
        this.isClickable = isClickable;
    }

    public boolean isLongClickable() {
        return isLongClickable;
    }

    public void setLongClickable(boolean isLongClickable) {
        this.isLongClickable = isLongClickable;
    }

    public boolean isContextClickable() {
        return isContextClickable;
    }

    public void setContextClickable(boolean isContextClickable) {
        this.isContextClickable = isContextClickable;
    }

    public void setAllowClickWhenDisabled(boolean isAllowed) {
    }

    public void setOnClickListener(OnClickListener listener) {
        isClickable = true;
        onClick = listener;
    }

    public boolean hasOnClickListeners() {
        return onClick != null;
    }

    public void setOnLongClickListener(OnLongClickListener listener) {
        isLongClickable = true;
        onLongClick = listener;
    }

    public boolean hasOnLongClickListeners() {
        return onLongClick != null;
    }

    public void setOnContextClickListener(OnContextClickListener listener) {
        isContextClickable = true;
        onContextClick = listener;
    }

    public void setOnTouchListener(OnTouchListener listener) {
        onTouch = listener;
    }

    public void setOnHoverListener(OnHoverListener listener) {
        onHover = listener;
    }

    public void setOnGenericMotionListener(OnGenericMotionListener listener) {
        onGenericMotion = listener;
    }

    public void setOnCapturedPointerListener(OnCapturedPointerListener listener) {
    }

    public void setOnDragListener(OnDragListener listener) {
        onDrag = listener;
    }

    public void setOnCreateContextMenuListener(OnCreateContextMenuListener listener) {
        isLongClickable = true;
        onCreateContextMenu = listener;
    }

    public boolean performClick() {
        if (onClick == null) {
            return false;
        }
        onClick.onClick(this);
        return true;
    }

    public boolean callOnClick() {
        return performClick();
    }

    public boolean performLongClick() {
        return performLongClick(Float.NaN, Float.NaN);
    }

    public boolean performLongClick(float x, float y) {
        if (onLongClick != null && onLongClick.onLongClick(this)) {
            return true;
        }
        if (Float.isNaN(x) ? showContextMenu() : showContextMenu(x, y)) {
            return true;
        }
        return showTooltip();
    }

    private boolean showTooltip() {
        if (tooltip == null || tooltip.length() == 0) {
            return false;
        }
        root.showTooltip(this, tooltip);
        return true;
    }

    public boolean performContextClick(float x, float y) {
        return performContextClick();
    }

    public boolean performContextClick() {
        return onContextClick != null && onContextClick.onContextClick(this);
    }

    public boolean showContextMenu() {
        return parent != null && parent.showContextMenuForChild(this);
    }

    public boolean showContextMenu(float x, float y) {
        return parent != null && parent.showContextMenuForChild(this, x, y);
    }

    public void createContextMenu(ContextMenu menu) {
        onCreateContextMenu(menu);
        if (onCreateContextMenu != null) {
            onCreateContextMenu.onCreateContextMenu(menu, this, getContextMenuInfo());
        }
        if (menu instanceof uno.MenuList) {
            ((uno.MenuList) menu).setInfo(getContextMenuInfo());
        }
        if (parent != null) {
            parent.createContextMenu(menu);
        }
    }

    protected void onCreateContextMenu(ContextMenu menu) {
    }

    protected ContextMenu.ContextMenuInfo getContextMenuInfo() {
        return null;
    }

    public ActionMode startActionMode(ActionMode.Callback callback) {
        return startActionMode(callback, ActionMode.TYPE_PRIMARY);
    }

    public ActionMode startActionMode(ActionMode.Callback callback, int type) {
        return parent == null ? null : parent.startActionModeForChild(this, callback, type);
    }

    public boolean dispatchTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            stopNestedScroll();
        }
        boolean isHandled = isEnabled && onTouch != null && onTouch.onTouch(this, event) || onTouchEvent(event);
        if (event.getActionMasked() == MotionEvent.ACTION_UP || event.getActionMasked() == MotionEvent.ACTION_CANCEL) {
            stopNestedScroll();
        }
        return isHandled;
    }

    public boolean onFilterTouchEventForSecurity(MotionEvent event) {
        return true;
    }

    public void setFilterTouchesWhenObscured(boolean isOn) {
    }

    public boolean getFilterTouchesWhenObscured() {
        return false;
    }

    public boolean onTouchEvent(MotionEvent event) {
        boolean isMine = isClickable || isLongClickable || isContextClickable;
        int action = event.getActionMasked();
        if (!isEnabled) {
            if (action == MotionEvent.ACTION_UP && isPressed) {
                setPressed(false);
            }
            return isMine;
        }
        if (touchDelegate != null && touchDelegate.onTouchEvent(event)) {
            return true;
        }
        if (!isMine) {
            return false;
        }
        float x = event.getX();
        float y = event.getY();
        switch (action) {
            case MotionEvent.ACTION_DOWN:
                hasLongPressed = false;
                drawableHotspotChanged(x, y);
                setPressed(true);
                waitForLongPress(x, y);
                break;
            case MotionEvent.ACTION_MOVE:
                drawableHotspotChanged(x, y);
                int slop = ViewConfiguration.getTouchSlop();
                if (x < -slop || y < -slop || x >= getWidth() + slop || y >= getHeight() + slop) {
                    cancelLongPress();
                    setPressed(false);
                }
                break;
            case MotionEvent.ACTION_UP:
                cancelLongPress();
                if (isPressed) {
                    boolean takesFocus = isFocusable() && isFocusableInTouchMode && !isFocused && requestFocus();
                    if (!hasLongPressed && !takesFocus) {
                        performClick();
                    }
                    handler().postDelayed(() -> setPressed(false), ViewConfiguration.getPressedStateDuration());
                }
                break;
            case MotionEvent.ACTION_CANCEL:
                cancelLongPress();
                setPressed(false);
                break;
            default:
                break;
        }
        return true;
    }

    private void waitForLongPress(float x, float y) {
        cancelLongPress();
        if (isLongClickable || tooltip != null) {
            longPress = () -> {
                longPress = null;
                if (isPressed && root != null && performLongClick(x, y)) {
                    hasLongPressed = true;
                }
            };
            handler().postDelayed(longPress, ViewConfiguration.getLongPressTimeout());
        }
    }

    public void cancelLongPress() {
        if (longPress != null) {
            handler().removeCallbacks(longPress);
            longPress = null;
        }
    }

    public final void cancelPendingInputEvents() {
        dispatchCancelPendingInputEvents();
    }

    void dispatchCancelPendingInputEvents() {
        onCancelPendingInputEvents();
    }

    public void onCancelPendingInputEvents() {
        cancelLongPress();
    }

    public boolean dispatchTrackballEvent(MotionEvent event) {
        return onTrackballEvent(event);
    }

    public boolean onTrackballEvent(MotionEvent event) {
        return false;
    }

    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        int action = event.getAction();
        if (action == MotionEvent.ACTION_HOVER_ENTER || action == MotionEvent.ACTION_HOVER_MOVE || action
                == MotionEvent.ACTION_HOVER_EXIT) {
            return dispatchHoverEvent(event);
        }
        if (dispatchGenericPointerEvent(event)) {
            return true;
        }
        return handleGenericMotion(event);
    }

    boolean handleGenericMotion(MotionEvent event) {
        return onGenericMotion != null && isEnabled && onGenericMotion.onGenericMotion(this, event)
                || onGenericMotionEvent(event);
    }

    protected boolean dispatchGenericPointerEvent(MotionEvent event) {
        return false;
    }

    protected boolean dispatchGenericFocusedEvent(MotionEvent event) {
        return false;
    }

    public boolean onGenericMotionEvent(MotionEvent event) {
        return false;
    }

    protected boolean dispatchHoverEvent(MotionEvent event) {
        return onHover != null && isEnabled && onHover.onHover(this, event) || onHoverEvent(event);
    }

    public boolean onHoverEvent(MotionEvent event) {
        if (!isEnabled || !isClickable && !isLongClickable && !isContextClickable) {
            return false;
        }
        setHovered(event.getAction() != MotionEvent.ACTION_HOVER_EXIT);
        return true;
    }

    /** The deepest view under a place, with everything around it. */
    void collectUnder(float x, float y, List<View> result) {
        result.add(this);
    }

    public boolean dispatchCapturedPointerEvent(MotionEvent event) {
        return false;
    }

    public boolean onCapturedPointerEvent(MotionEvent event) {
        return false;
    }

    public void requestPointerCapture() {
    }

    public void releasePointerCapture() {
    }

    public boolean hasPointerCapture() {
        return false;
    }

    public void onPointerCaptureChange(boolean hasCapture) {
    }

    public void dispatchPointerCaptureChanged(boolean hasCapture) {
    }

    public final void requestUnbufferedDispatch(MotionEvent event) {
    }

    public final void requestUnbufferedDispatch(int source) {
    }

    public void setPointerIcon(PointerIcon icon) {
    }

    public PointerIcon getPointerIcon() {
        return null;
    }

    public PointerIcon onResolvePointerIcon(MotionEvent event, int index) {
        return null;
    }

    public void setTouchDelegate(TouchDelegate delegate) {
        touchDelegate = delegate;
    }

    public TouchDelegate getTouchDelegate() {
        return touchDelegate;
    }

    public final boolean startDrag(ClipData data, DragShadowBuilder shadow, Object state, int flags) {
        return startDragAndDrop(data, shadow, state, flags);
    }

    public final boolean startDragAndDrop(ClipData data, DragShadowBuilder shadow, Object state, int flags) {
        return false;
    }

    public final void cancelDragAndDrop() {
    }

    public final void updateDragShadow(DragShadowBuilder shadow) {
    }

    public boolean onDragEvent(DragEvent event) {
        return false;
    }

    public boolean dispatchDragEvent(DragEvent event) {
        return onDrag != null && isEnabled && onDrag.onDrag(this, event) || onDragEvent(event);
    }

    public void setTooltipText(CharSequence text) {
        tooltip = text;
    }

    public CharSequence getTooltipText() {
        return tooltip;
    }

    public boolean performHapticFeedback(int kind) {
        return false;
    }

    public boolean performHapticFeedback(int kind, int flags) {
        return false;
    }

    public void setHapticFeedbackEnabled(boolean isOn) {
    }

    public boolean isHapticFeedbackEnabled() {
        return false;
    }

    public void playSoundEffect(int sound) {
    }

    public void setSoundEffectsEnabled(boolean isOn) {
    }

    public boolean isSoundEffectsEnabled() {
        return false;
    }

    // ---- Keys ----

    public void setOnKeyListener(OnKeyListener listener) {
        onKey = listener;
    }

    public KeyEvent.DispatcherState getKeyDispatcherState() {
        return root == null ? null : root.keys;
    }

    public boolean dispatchKeyEventPreIme(KeyEvent event) {
        return onKeyPreIme(event.getKeyCode(), event);
    }

    public boolean onKeyPreIme(int code, KeyEvent event) {
        return false;
    }

    public boolean dispatchKeyEvent(KeyEvent event) {
        return onKey != null && isEnabled && onKey.onKey(this, event.getKeyCode(), event) || event.dispatch(this,
                getKeyDispatcherState(), this);
    }

    public boolean dispatchKeyShortcutEvent(KeyEvent event) {
        return onKeyShortcut(event.getKeyCode(), event);
    }

    public boolean onKeyShortcut(int code, KeyEvent event) {
        return false;
    }

    public void addOnUnhandledKeyEventListener(OnUnhandledKeyEventListener listener) {
        keyListeners = keyListeners == null ? new ArrayList<>() : keyListeners;
        keyListeners.add(listener);
    }

    public void removeOnUnhandledKeyEventListener(OnUnhandledKeyEventListener listener) {
        if (keyListeners != null) {
            keyListeners.remove(listener);
        }
    }

    boolean dispatchUnhandledKey(KeyEvent event) {
        if (keyListeners != null) {
            for (int i = keyListeners.size() - 1; i >= 0; i--) {
                if (keyListeners.get(i).onUnhandledKeyEvent(this, event)) {
                    return true;
                }
            }
        }
        return false;
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (!KeyEvent.isConfirmKey(code)) {
            return false;
        }
        if (!isEnabled) {
            return true;
        }
        if (event.getRepeatCount() == 0 && (isClickable || isLongClickable)) {
            drawableHotspotChanged(getWidth() / 2f, getHeight() / 2f);
            setPressed(true);
            return true;
        }
        return isPressed;
    }

    @Override
    public boolean onKeyUp(int code, KeyEvent event) {
        if (KeyEvent.isConfirmKey(code)) {
            if (!isEnabled) {
                return true;
            }
            if (isClickable && isPressed) {
                setPressed(false);
                performClick();
                return true;
            }
        }
        return false;
    }

    @Override
    public boolean onKeyLongPress(int code, KeyEvent event) {
        return false;
    }

    @Override
    public boolean onKeyMultiple(int code, int count, KeyEvent event) {
        return false;
    }

    public boolean onCheckIsTextEditor() {
        return false;
    }

    public InputConnection onCreateInputConnection(EditorInfo info) {
        return null;
    }

    public boolean checkInputConnectionProxy(View view) {
        return false;
    }

    // ---- Focus ----

    public boolean isInTouchMode() {
        return uno.Stage.get().isInTouchMode();
    }

    public final boolean isFocusable() {
        return focusable == FOCUSABLE_AUTO ? isClickable : focusable == FOCUSABLE;
    }

    public int getFocusable() {
        return focusable;
    }

    public void setFocusable(boolean isFocusable) {
        setFocusable(isFocusable ? FOCUSABLE : NOT_FOCUSABLE);
    }

    public void setFocusable(int focusable) {
        this.focusable = focusable;
        if (!isFocusable()) {
            isFocusableInTouchMode = false;
            if (isFocused) {
                clearFocus();
            }
        }
    }

    public final boolean isFocusableInTouchMode() {
        return isFocusableInTouchMode;
    }

    public void setFocusableInTouchMode(boolean isOn) {
        isFocusableInTouchMode = isOn;
        if (isOn) {
            focusable = FOCUSABLE;
        }
    }

    public boolean isFocused() {
        return isFocused;
    }

    public boolean hasFocus() {
        return isFocused;
    }

    public final boolean getRevealOnFocusHint() {
        return revealsOnFocus;
    }

    public void setRevealOnFocusHint(boolean isOn) {
        revealsOnFocus = isOn;
    }

    public boolean hasFocusable() {
        return visibility == VISIBLE && isFocusable();
    }

    public boolean hasExplicitFocusable() {
        return visibility == VISIBLE && focusable == FOCUSABLE;
    }

    public View findFocus() {
        return isFocused ? this : null;
    }

    boolean canTakeFocus() {
        return visibility == VISIBLE && isFocusable() && isEnabled && (isFocusableInTouchMode || !isInTouchMode());
    }

    public final boolean requestFocus() {
        return requestFocus(FOCUS_DOWN);
    }

    public final boolean requestFocus(int direction) {
        return requestFocus(direction, null);
    }

    public boolean requestFocus(int direction, Rect from) {
        return focusMyself(direction, from);
    }

    boolean focusMyself(int direction, Rect from) {
        if (!canTakeFocus()) {
            return false;
        }
        for (ViewParent each = parent; each instanceof ViewGroup; each = each.getParent()) {
            if (((ViewGroup) each).getDescendantFocusability() == ViewGroup.FOCUS_BLOCK_DESCENDANTS) {
                return false;
            }
        }
        if (isFocused) {
            return true;
        }
        View old = parent == null ? null : getRootView().findFocus();
        isFocused = true;
        if (parent != null) {
            parent.requestChildFocus(this, this);
        }
        getViewTreeObserver().tellFocus(old, this);
        onFocusChanged(true, direction, from);
        refreshDrawableState();
        return true;
    }

    public final boolean requestFocusFromTouch() {
        uno.Stage.get().setTouchMode(false);
        return requestFocus(FOCUS_DOWN);
    }

    public boolean restoreDefaultFocus() {
        return requestFocus(FOCUS_DOWN);
    }

    public void clearFocus() {
        if (isFocused) {
            loseFocus();
            if (parent != null) {
                parent.clearChildFocus(this);
            }
            getViewTreeObserver().tellFocus(this, null);
        }
    }

    /** Takes the focus away without telling the views around it. */
    void loseFocus() {
        if (isFocused) {
            isFocused = false;
            onFocusChanged(false, 0, null);
            refreshDrawableState();
        }
    }

    protected void onFocusChanged(boolean hasFocus, int direction, Rect from) {
        if (!hasFocus && isPressed) {
            setPressed(false);
        }
        invalidate();
        if (onFocusChange != null) {
            onFocusChange.onFocusChange(this, hasFocus);
        }
    }

    public void setOnFocusChangeListener(OnFocusChangeListener listener) {
        onFocusChange = listener;
    }

    public OnFocusChangeListener getOnFocusChangeListener() {
        return onFocusChange;
    }

    public View focusSearch(int direction) {
        return parent == null ? null : parent.focusSearch(this, direction);
    }

    public View keyboardNavigationClusterSearch(View from, int direction) {
        return null;
    }

    public boolean dispatchUnhandledMove(View focused, int direction) {
        return false;
    }

    View findUserSetNextFocus(View top, int direction) {
        int wanted = direction == FOCUS_LEFT ? nextFocus[0] : direction == FOCUS_RIGHT ? nextFocus[1] : direction
                == FOCUS_UP ? nextFocus[2] : direction == FOCUS_DOWN ? nextFocus[3] : direction == FOCUS_FORWARD
                ? nextFocus[4] : NO_ID;
        return wanted == NO_ID ? null : top.findViewById(wanted);
    }

    public ArrayList<View> getFocusables(int direction) {
        ArrayList<View> result = new ArrayList<>();
        addFocusables(result, direction);
        return result;
    }

    public void addFocusables(ArrayList<View> result, int direction) {
        addFocusables(result, direction, isInTouchMode() ? FOCUSABLES_TOUCH_MODE : FOCUSABLES_ALL);
    }

    public void addFocusables(ArrayList<View> result, int direction, int mode) {
        if (isFocusable() && isEnabled && visibility == VISIBLE && getWidth() > 0 && getHeight() > 0 && ((mode
                & FOCUSABLES_TOUCH_MODE) == 0 || isFocusableInTouchMode)) {
            result.add(this);
        }
    }

    public void addKeyboardNavigationClusters(Collection<View> result, int direction) {
    }

    public ArrayList<View> getTouchables() {
        ArrayList<View> result = new ArrayList<>();
        addTouchables(result);
        return result;
    }

    public void addTouchables(ArrayList<View> result) {
        if ((isClickable || isLongClickable) && isEnabled) {
            result.add(this);
        }
    }

    public int getNextFocusLeftId() {
        return nextFocus[0];
    }

    public void setNextFocusLeftId(int id) {
        nextFocus[0] = id;
    }

    public int getNextFocusRightId() {
        return nextFocus[1];
    }

    public void setNextFocusRightId(int id) {
        nextFocus[1] = id;
    }

    public int getNextFocusUpId() {
        return nextFocus[2];
    }

    public void setNextFocusUpId(int id) {
        nextFocus[2] = id;
    }

    public int getNextFocusDownId() {
        return nextFocus[3];
    }

    public void setNextFocusDownId(int id) {
        nextFocus[3] = id;
    }

    public int getNextFocusForwardId() {
        return nextFocus[4];
    }

    public void setNextFocusForwardId(int id) {
        nextFocus[4] = id;
    }

    public void setNextClusterForwardId(int id) {
    }

    public int getNextClusterForwardId() {
        return NO_ID;
    }

    public final boolean isFocusedByDefault() {
        return false;
    }

    public void setFocusedByDefault(boolean isOn) {
    }

    public final boolean isKeyboardNavigationCluster() {
        return false;
    }

    public void setKeyboardNavigationCluster(boolean isOn) {
    }

    public void setDefaultFocusHighlightEnabled(boolean isOn) {
        hasFocusHighlight = isOn;
    }

    public final boolean getDefaultFocusHighlightEnabled() {
        return hasFocusHighlight;
    }

    // ---- Scrolling ----

    private ScrollBars bars() {
        bars = bars == null ? new ScrollBars(this) : bars;
        return bars;
    }

    public final int getScrollX() {
        return scrollX;
    }

    public final int getScrollY() {
        return scrollY;
    }

    public void setScrollX(int x) {
        scrollTo(x, scrollY);
    }

    public void setScrollY(int y) {
        scrollTo(scrollX, y);
    }

    public void scrollTo(int x, int y) {
        if (scrollX == x && scrollY == y) {
            return;
        }
        int oldX = scrollX;
        int oldY = scrollY;
        scrollX = x;
        scrollY = y;
        onScrollChanged(x, y, oldX, oldY);
        if (!awakenScrollBars()) {
            invalidate();
        }
    }

    public void scrollBy(int x, int y) {
        scrollTo(scrollX + x, scrollY + y);
    }

    protected void onScrollChanged(int x, int y, int oldX, int oldY) {
        if (onScrollChange != null) {
            onScrollChange.onScrollChange(this, x, y, oldX, oldY);
        }
        if (root != null) {
            root.observer.tellScrolled();
        }
    }

    public void setOnScrollChangeListener(OnScrollChangeListener listener) {
        onScrollChange = listener;
    }

    public void computeScroll() {
    }

    protected int computeHorizontalScrollRange() {
        return getWidth();
    }

    protected int computeHorizontalScrollOffset() {
        return scrollX;
    }

    protected int computeHorizontalScrollExtent() {
        return getWidth();
    }

    protected int computeVerticalScrollRange() {
        return getHeight();
    }

    protected int computeVerticalScrollOffset() {
        return scrollY;
    }

    protected int computeVerticalScrollExtent() {
        return getHeight();
    }

    public boolean canScrollHorizontally(int direction) {
        int offset = computeHorizontalScrollOffset();
        int range = computeHorizontalScrollRange() - computeHorizontalScrollExtent();
        return range != 0 && (direction < 0 ? offset > 0 : offset < range - 1);
    }

    public boolean canScrollVertically(int direction) {
        int offset = computeVerticalScrollOffset();
        int range = computeVerticalScrollRange() - computeVerticalScrollExtent();
        return range != 0 && (direction < 0 ? offset > 0 : offset < range - 1);
    }

    protected boolean awakenScrollBars() {
        return bars != null && bars.show(bars.delay);
    }

    protected boolean awakenScrollBars(int delay) {
        return bars != null && bars.show(delay);
    }

    protected boolean awakenScrollBars(int delay, boolean invalidates) {
        return awakenScrollBars(delay);
    }

    public boolean isVerticalScrollBarEnabled() {
        return bars != null && bars.isVertical;
    }

    public void setVerticalScrollBarEnabled(boolean isOn) {
        if (isOn || bars != null) {
            bars().isVertical = isOn;
            invalidate();
        }
    }

    public boolean isHorizontalScrollBarEnabled() {
        return bars != null && bars.isHorizontal;
    }

    public void setHorizontalScrollBarEnabled(boolean isOn) {
        if (isOn || bars != null) {
            bars().isHorizontal = isOn;
            invalidate();
        }
    }

    public boolean isScrollbarFadingEnabled() {
        return bars == null || bars.isFading;
    }

    public void setScrollbarFadingEnabled(boolean isOn) {
        bars().isFading = isOn;
    }

    public int getScrollBarSize() {
        return bars().size;
    }

    public void setScrollBarSize(int size) {
        bars().size = size;
    }

    public int getScrollBarStyle() {
        return bars == null ? SCROLLBARS_INSIDE_OVERLAY : bars.style;
    }

    public void setScrollBarStyle(int style) {
        bars().style = style;
    }

    public int getScrollBarFadeDuration() {
        return bars == null ? 0 : bars.fade;
    }

    public void setScrollBarFadeDuration(int milliseconds) {
        bars().fade = milliseconds;
    }

    public int getScrollBarDefaultDelayBeforeFade() {
        return bars == null ? 0 : bars.delay;
    }

    public void setScrollBarDefaultDelayBeforeFade(int milliseconds) {
        bars().delay = milliseconds;
    }

    public int getVerticalScrollbarPosition() {
        return bars == null ? 0 : bars.position;
    }

    public void setVerticalScrollbarPosition(int position) {
        bars().position = position;
    }

    public int getVerticalScrollbarWidth() {
        return bars == null ? 0 : bars.size;
    }

    protected int getHorizontalScrollbarHeight() {
        return bars == null ? 0 : bars.size;
    }

    public void setVerticalScrollbarThumbDrawable(Drawable drawable) {
        bars().thumb = drawable;
    }

    public void setVerticalScrollbarTrackDrawable(Drawable drawable) {
        bars().track = drawable;
    }

    public void setHorizontalScrollbarThumbDrawable(Drawable drawable) {
        bars().flatThumb = drawable;
    }

    public void setHorizontalScrollbarTrackDrawable(Drawable drawable) {
        bars().flatTrack = drawable;
    }

    public Drawable getVerticalScrollbarThumbDrawable() {
        return bars == null ? null : bars.thumb;
    }

    public Drawable getVerticalScrollbarTrackDrawable() {
        return bars == null ? null : bars.track;
    }

    public Drawable getHorizontalScrollbarThumbDrawable() {
        return bars == null ? null : bars.flatThumb;
    }

    public Drawable getHorizontalScrollbarTrackDrawable() {
        return bars == null ? null : bars.flatTrack;
    }

    public boolean isScrollContainer() {
        return isScrollContainer;
    }

    public void setScrollContainer(boolean isContainer) {
        isScrollContainer = isContainer;
    }

    public int getOverScrollMode() {
        return overScrollMode;
    }

    public void setOverScrollMode(int mode) {
        overScrollMode = mode;
    }

    /** Scrolls, but not over the end. Returns whether it came to the end. */
    protected boolean overScrollBy(int x, int y, int nowX, int nowY, int rangeX, int rangeY, int overX, int overY,
            boolean isTouched) {
        int newX = Math.max(0, Math.min(nowX + x, rangeX));
        int newY = Math.max(0, Math.min(nowY + y, rangeY));
        boolean isEndX = newX != nowX + x;
        boolean isEndY = newY != nowY + y;
        onOverScrolled(newX, newY, isEndX, isEndY);
        return isEndX || isEndY;
    }

    protected void onOverScrolled(int x, int y, boolean isEndX, boolean isEndY) {
    }

    public boolean isHorizontalFadingEdgeEnabled() {
        return false;
    }

    public void setHorizontalFadingEdgeEnabled(boolean isOn) {
    }

    public boolean isVerticalFadingEdgeEnabled() {
        return false;
    }

    public void setVerticalFadingEdgeEnabled(boolean isOn) {
    }

    public void setFadingEdgeLength(int length) {
    }

    public int getVerticalFadingEdgeLength() {
        return 0;
    }

    public int getHorizontalFadingEdgeLength() {
        return 0;
    }

    protected float getTopFadingEdgeStrength() {
        return 0;
    }

    protected float getBottomFadingEdgeStrength() {
        return 0;
    }

    protected float getLeftFadingEdgeStrength() {
        return 0;
    }

    protected float getRightFadingEdgeStrength() {
        return 0;
    }

    public void setScrollIndicators(int indicators) {
    }

    public void setScrollIndicators(int indicators, int mask) {
    }

    public int getScrollIndicators() {
        return 0;
    }

    public boolean requestRectangleOnScreen(Rect area) {
        return requestRectangleOnScreen(area, false);
    }

    public boolean requestRectangleOnScreen(Rect area, boolean isAtOnce) {
        View child = this;
        ViewParent above = parent;
        Rect place = new Rect(area);
        boolean hasScrolled = false;
        while (above != null) {
            hasScrolled |= above.requestChildRectangleOnScreen(child, place, isAtOnce);
            place.offset(child.left - child.scrollX, child.top - child.scrollY);
            if (!(above instanceof View)) {
                break;
            }
            child = (View) above;
            above = child.parent;
        }
        return hasScrolled;
    }

    public void setNestedScrollingEnabled(boolean isOn) {
        isNestedScroller = isOn;
    }

    public boolean isNestedScrollingEnabled() {
        return isNestedScroller;
    }

    public boolean startNestedScroll(int axes) {
        if (nestedParent != null) {
            return true;
        }
        if (isNestedScroller) {
            View child = this;
            for (ViewParent each = parent; each != null; each = each.getParent()) {
                if (each.onStartNestedScroll(child, this, axes)) {
                    nestedParent = each;
                    each.onNestedScrollAccepted(child, this, axes);
                    return true;
                }
                if (each instanceof View) {
                    child = (View) each;
                }
            }
        }
        return false;
    }

    public void stopNestedScroll() {
        if (nestedParent != null) {
            ViewParent old = nestedParent;
            nestedParent = null;
            old.onStopNestedScroll(this);
        }
    }

    public boolean hasNestedScrollingParent() {
        return nestedParent != null;
    }

    public boolean dispatchNestedScroll(int usedX, int usedY, int restX, int restY, int[] offset) {
        if (nestedParent == null || (usedX | usedY | restX | restY) == 0) {
            return false;
        }
        int[] before = new int[2];
        getLocationInWindow(before);
        nestedParent.onNestedScroll(this, usedX, usedY, restX, restY);
        moveOffset(before, offset);
        return true;
    }

    private void moveOffset(int[] before, int[] offset) {
        if (offset != null) {
            getLocationInWindow(offset);
            offset[0] -= before[0];
            offset[1] -= before[1];
        }
    }

    public boolean dispatchNestedPreScroll(int x, int y, int[] used, int[] offset) {
        if (nestedParent == null || (x | y) == 0) {
            return false;
        }
        int[] before = new int[2];
        getLocationInWindow(before);
        used = used == null ? new int[2] : used;
        used[0] = 0;
        used[1] = 0;
        nestedParent.onNestedPreScroll(this, x, y, used);
        moveOffset(before, offset);
        return used[0] != 0 || used[1] != 0;
    }

    public boolean dispatchNestedFling(float x, float y, boolean isUsed) {
        return nestedParent != null && nestedParent.onNestedFling(this, x, y, isUsed);
    }

    public boolean dispatchNestedPreFling(float x, float y) {
        return nestedParent != null && nestedParent.onNestedPreFling(this, x, y);
    }

    // ---- Remembering ----

    public void saveHierarchyState(SparseArray<Parcelable> result) {
        dispatchSaveInstanceState(result);
    }

    protected void dispatchSaveInstanceState(SparseArray<Parcelable> result) {
        if (id != NO_ID && savesState) {
            Parcelable state = onSaveInstanceState();
            if (state != null) {
                result.put(id, state);
            }
        }
    }

    protected Parcelable onSaveInstanceState() {
        return BaseSavedState.EMPTY_STATE;
    }

    public void restoreHierarchyState(SparseArray<Parcelable> states) {
        dispatchRestoreInstanceState(states);
    }

    protected void dispatchRestoreInstanceState(SparseArray<Parcelable> states) {
        Parcelable state = id == NO_ID ? null : states.get(id);
        if (state != null) {
            onRestoreInstanceState(state);
        }
    }

    protected void onRestoreInstanceState(Parcelable state) {
    }

    public void setSaveEnabled(boolean isOn) {
        savesState = isOn;
    }

    public boolean isSaveEnabled() {
        return savesState;
    }

    public void setSaveFromParentEnabled(boolean isOn) {
    }

    public boolean isSaveFromParentEnabled() {
        return true;
    }

    public void setHasTransientState(boolean hasState) {
        transients = Math.max(0, transients + (hasState ? 1 : -1));
    }

    public boolean hasTransientState() {
        return transients > 0;
    }

    public void dispatchStartTemporaryDetach() {
        onStartTemporaryDetach();
    }

    public void onStartTemporaryDetach() {
        cancelLongPress();
    }

    public void dispatchFinishTemporaryDetach() {
        onFinishTemporaryDetach();
    }

    public void onFinishTemporaryDetach() {
    }

    public final boolean isTemporarilyDetached() {
        return false;
    }

    public void bringToFront() {
        if (parent != null) {
            parent.bringChildToFront(this);
        }
    }

    public boolean gatherTransparentRegion(Region region) {
        return true;
    }

    public void onScreenStateChanged(int state) {
    }

    public void dispatchDisplayHint(int hint) {
    }

    // ---- Help for people who can't see the screen ----

    public CharSequence getContentDescription() {
        return description;
    }

    public void setContentDescription(CharSequence text) {
        description = text;
    }

    public final CharSequence getStateDescription() {
        return stateText;
    }

    public void setStateDescription(CharSequence text) {
        stateText = text;
    }

    public CharSequence getAccessibilityPaneTitle() {
        return paneTitle;
    }

    public void setAccessibilityPaneTitle(CharSequence title) {
        paneTitle = title;
    }

    public void setAccessibilityDelegate(AccessibilityDelegate delegate) {
        this.delegate = delegate;
    }

    public AccessibilityDelegate getAccessibilityDelegate() {
        return delegate;
    }

    public void setAccessibilityHeading(boolean isHeading) {
    }

    public boolean isAccessibilityHeading() {
        return false;
    }

    public void setAccessibilityLiveRegion(int mode) {
    }

    public int getAccessibilityLiveRegion() {
        return ACCESSIBILITY_LIVE_REGION_NONE;
    }

    public void setAccessibilityTraversalBefore(int id) {
    }

    public void setAccessibilityTraversalAfter(int id) {
    }

    public int getAccessibilityTraversalBefore() {
        return NO_ID;
    }

    public int getAccessibilityTraversalAfter() {
        return NO_ID;
    }

    public void setScreenReaderFocusable(boolean isOn) {
    }

    public boolean isScreenReaderFocusable() {
        return false;
    }

    public void setLabelFor(int id) {
    }

    public int getLabelFor() {
        return NO_ID;
    }

    public int getImportantForAccessibility() {
        return important;
    }

    public void setImportantForAccessibility(int mode) {
        important = mode;
    }

    public boolean isImportantForAccessibility() {
        return important != IMPORTANT_FOR_ACCESSIBILITY_NO;
    }

    public ViewParent getParentForAccessibility() {
        return parent;
    }

    public void addChildrenForAccessibility(ArrayList<View> result) {
    }

    public boolean isAccessibilityFocused() {
        return false;
    }

    public CharSequence getAccessibilityClassName() {
        return View.class.getName();
    }

    public AccessibilityNodeProvider getAccessibilityNodeProvider() {
        return delegate == null ? null : delegate.getAccessibilityNodeProvider(this);
    }

    public AccessibilityNodeInfo createAccessibilityNodeInfo() {
        AccessibilityNodeInfo info = AccessibilityNodeInfo.obtain(this);
        onInitializeAccessibilityNodeInfo(info);
        return info;
    }

    public void onInitializeAccessibilityNodeInfo(AccessibilityNodeInfo info) {
        if (delegate != null) {
            delegate.onInitializeAccessibilityNodeInfo(this, info);
        }
    }

    public void addExtraDataToAccessibilityNodeInfo(AccessibilityNodeInfo info, String key, Bundle arguments) {
    }

    public void onInitializeAccessibilityEvent(AccessibilityEvent event) {
    }

    public void onPopulateAccessibilityEvent(AccessibilityEvent event) {
    }

    public boolean dispatchPopulateAccessibilityEvent(AccessibilityEvent event) {
        return false;
    }

    @Override
    public void sendAccessibilityEvent(int type) {
    }

    @Override
    public void sendAccessibilityEventUnchecked(AccessibilityEvent event) {
    }

    public void announceForAccessibility(CharSequence text) {
    }

    boolean performActionItself(int action) {
        return action == AccessibilityNodeInfo.ACTION_CLICK && isClickable && performClick() || action
                == AccessibilityNodeInfo.ACTION_LONG_CLICK && isLongClickable && performLongClick();
    }

    public boolean performAccessibilityAction(int action, Bundle arguments) {
        return delegate == null ? performActionItself(action) : delegate.performAccessibilityAction(this, action,
                arguments);
    }

    public boolean dispatchNestedPrePerformAccessibilityAction(int action, Bundle arguments) {
        return false;
    }

    public void setAccessibilityDataSensitive(int mode) {
    }

    // ---- Filling in forms, which nothing here does ----

    public void setAutofillHints(String... hints) {
    }

    public String[] getAutofillHints() {
        return null;
    }

    public void setImportantForAutofill(int mode) {
    }

    public int getImportantForAutofill() {
        return IMPORTANT_FOR_AUTOFILL_NO;
    }

    public final boolean isImportantForAutofill() {
        return false;
    }

    public final AutofillId getAutofillId() {
        return new AutofillId(System.identityHashCode(this));
    }

    public void setAutofillId(AutofillId id) {
    }

    public int getAutofillType() {
        return AUTOFILL_TYPE_NONE;
    }

    public AutofillValue getAutofillValue() {
        return null;
    }

    public void autofill(AutofillValue value) {
    }

    public void autofill(SparseArray<AutofillValue> values) {
    }

    public void onProvideAutofillVirtualStructure(ViewStructure structure, int flags) {
    }

    public void onProvideAutofillStructure(ViewStructure structure, int flags) {
    }

    public void onProvideStructure(ViewStructure structure) {
    }

    public void onProvideVirtualStructure(ViewStructure structure) {
    }

    public void setImportantForContentCapture(int mode) {
    }

    public void setRequestedFrameRate(float rate) {
    }

    @Override
    public String toString() {
        String name = "";
        if (id != NO_ID && resources != null && id >>> 24 != 0) {
            try {
                name = " " + resources.getResourceEntryName(id);
            } catch (Resources.NotFoundException error) {
                name = " #" + Integer.toHexString(id);
            }
        }
        return getClass().getName() + "{" + Integer.toHexString(System.identityHashCode(this)) + " " + left + ","
                + top + "-" + right + "," + bottom + name + "}";
    }

    static long now() {
        return SystemClock.uptimeMillis();
    }
}

