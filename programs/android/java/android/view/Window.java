package android.view;

import android.app.ActionBar;
import android.content.Context;
import android.content.res.Configuration;
import android.content.res.TypedArray;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcelable;
import android.util.SparseArray;
import android.util.TypedValue;
import android.view.accessibility.AccessibilityEvent;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toolbar;
import java.util.List;
import uno.Frame;
import uno.MenuList;
import uno.TitleBar;

/** Everything of a screen or a dialog: the bar with the title, the views and what the theme says about them. */
public abstract class Window {
    public static final int DECOR_CAPTION_SHADE_AUTO = 0;
    public static final int DECOR_CAPTION_SHADE_DARK = 2;
    public static final int DECOR_CAPTION_SHADE_LIGHT = 1;
    public static final int FEATURE_ACTION_BAR = 8;
    public static final int FEATURE_ACTION_BAR_OVERLAY = 9;
    public static final int FEATURE_ACTION_MODE_OVERLAY = 10;
    public static final int FEATURE_ACTIVITY_TRANSITIONS = 13;
    public static final int FEATURE_CONTENT_TRANSITIONS = 12;
    public static final int FEATURE_CONTEXT_MENU = 6;
    public static final int FEATURE_CUSTOM_TITLE = 7;
    public static final int FEATURE_INDETERMINATE_PROGRESS = 5;
    public static final int FEATURE_LEFT_ICON = 3;
    public static final int FEATURE_NO_TITLE = 1;
    public static final int FEATURE_OPTIONS_PANEL = 0;
    public static final int FEATURE_PROGRESS = 2;
    public static final int FEATURE_RIGHT_ICON = 4;
    public static final int FEATURE_SWIPE_TO_DISMISS = 11;
    public static final int ID_ANDROID_CONTENT = 16908290;
    public static final String NAVIGATION_BAR_BACKGROUND_TRANSITION_NAME = "android:navigation:background";
    public static final int PROGRESS_END = 10000;
    public static final int PROGRESS_INDETERMINATE_OFF = -4;
    public static final int PROGRESS_INDETERMINATE_ON = -3;
    public static final int PROGRESS_SECONDARY_END = 30000;
    public static final int PROGRESS_SECONDARY_START = 20000;
    public static final int PROGRESS_START = 0;
    public static final int PROGRESS_VISIBILITY_OFF = -2;
    public static final int PROGRESS_VISIBILITY_ON = -1;
    public static final String STATUS_BAR_BACKGROUND_TRANSITION_NAME = "android:status:background";

    public interface Callback {
        boolean dispatchKeyEvent(KeyEvent event);

        boolean dispatchKeyShortcutEvent(KeyEvent event);

        boolean dispatchTouchEvent(MotionEvent event);

        boolean dispatchTrackballEvent(MotionEvent event);

        boolean dispatchGenericMotionEvent(MotionEvent event);

        boolean dispatchPopulateAccessibilityEvent(AccessibilityEvent event);

        View onCreatePanelView(int feature);

        boolean onCreatePanelMenu(int feature, Menu menu);

        boolean onPreparePanel(int feature, View view, Menu menu);

        boolean onMenuOpened(int feature, Menu menu);

        boolean onMenuItemSelected(int feature, MenuItem item);

        void onWindowAttributesChanged(WindowManager.LayoutParams params);

        void onContentChanged();

        void onWindowFocusChanged(boolean hasFocus);

        void onAttachedToWindow();

        void onDetachedFromWindow();

        void onPanelClosed(int feature, Menu menu);

        boolean onSearchRequested();

        boolean onSearchRequested(SearchEvent event);

        ActionMode onWindowStartingActionMode(ActionMode.Callback callback);

        ActionMode onWindowStartingActionMode(ActionMode.Callback callback, int type);

        void onActionModeStarted(ActionMode mode);

        void onActionModeFinished(ActionMode mode);

        default void onProvideKeyboardShortcuts(List<KeyboardShortcutGroup> groups, Menu menu, int device) {
        }

        default void onPointerCaptureChanged(boolean hasCapture) {
        }
    }

    public interface OnFrameMetricsAvailableListener {
        void onFrameMetricsAvailable(Window window, FrameMetrics metrics, int dropped);
    }

    private final Context context;
    private final WindowManager.LayoutParams params = new WindowManager.LayoutParams();
    private Callback callback;
    private WindowManager manager;
    private int features = 1 << FEATURE_OPTIONS_PANEL | 1 << FEATURE_CONTEXT_MENU;
    private Frame frame;
    private FrameLayout content;
    private LinearLayout column;
    private TitleBar bar;
    private TextView titleView;
    private MenuList menu;
    private CharSequence title = "";
    private Drawable background;
    private boolean hasBackground;
    private boolean isFloating;
    private boolean closesOutside;
    private boolean isCloseSet;
    private boolean hasDim;
    private float dimAmount = -1;
    private int statusColor;
    private int navigationColor;
    private float elevation = -1;
    private boolean isMenuPlanned;
    private uno.BarMode mode;

    public Window(Context context) {
        this.context = context;
    }

    public final Context getContext() {
        return context;
    }

    public final TypedArray getWindowStyle() {
        return context.obtainStyledAttributes(new int[] {android.R.attr.windowBackground,
            android.R.attr.windowIsFloating});
    }

    public void setContainer(Window container) {
    }

    public final Window getContainer() {
        return null;
    }

    public final boolean hasChildren() {
        return false;
    }

    public void setWindowManager(WindowManager manager, IBinder token, String name) {
        this.manager = manager;
    }

    public void setWindowManager(WindowManager manager, IBinder token, String name, boolean isFast) {
        this.manager = manager;
    }

    public WindowManager getWindowManager() {
        return manager;
    }

    public void setCallback(Callback callback) {
        this.callback = callback;
    }

    public final Callback getCallback() {
        return callback;
    }

    // ---- What the window is like ----

    private void changed() {
        if (frame != null && frame.getParent() instanceof ViewRoot) {
            ((ViewRoot) frame.getParent()).change(params);
        }
        if (callback != null) {
            callback.onWindowAttributesChanged(params);
        }
    }

    public void setLayout(int width, int height) {
        params.width = width;
        params.height = height;
        changed();
    }

    public void setGravity(int gravity) {
        params.gravity = gravity;
        changed();
    }

    public void setType(int type) {
        params.type = type;
        changed();
    }

    public void setFormat(int format) {
        params.format = format;
        changed();
    }

    public void setWindowAnimations(int style) {
        params.windowAnimations = style;
    }

    public void setSoftInputMode(int mode) {
        params.softInputMode = mode;
    }

    public void addFlags(int flags) {
        setFlags(flags, flags);
    }

    public void clearFlags(int flags) {
        setFlags(0, flags);
    }

    public void setFlags(int flags, int mask) {
        if ((mask & WindowManager.LayoutParams.FLAG_DIM_BEHIND) != 0) {
            hasDim = true;
        }
        params.flags = params.flags & ~mask | flags & mask;
        changed();
    }

    public void setColorMode(int mode) {
    }

    public int getColorMode() {
        return 0;
    }

    public void setDimAmount(float amount) {
        dimAmount = amount;
        params.dimAmount = amount;
        changed();
    }

    public void setBackgroundBlurRadius(int radius) {
    }

    public void setAttributes(WindowManager.LayoutParams params) {
        this.params.copyFrom(params);
        changed();
    }

    public final WindowManager.LayoutParams getAttributes() {
        return params;
    }

    public void setSustainedPerformanceMode(boolean isOn) {
    }

    public void setHideOverlayWindows(boolean isOn) {
    }

    public boolean requestFeature(int feature) {
        if (content != null) {
            throw new android.util.AndroidRuntimeException("requestFeature() must be called before adding content");
        }
        if (feature == FEATURE_NO_TITLE) {
            features &= ~(1 << FEATURE_ACTION_BAR);
        }
        features |= 1 << feature;
        return true;
    }

    protected final void removeFeature(int feature) {
        features &= ~(1 << feature);
    }

    public boolean hasFeature(int feature) {
        return (features & 1 << feature) != 0;
    }

    protected final int getFeatures() {
        return features;
    }

    protected final int getLocalFeatures() {
        return features;
    }

    public static int getDefaultFeatures(Context context) {
        return 1 << FEATURE_OPTIONS_PANEL | 1 << FEATURE_CONTEXT_MENU;
    }

    // ---- Views ----

    private void readTheme() {
        TypedValue value = new TypedValue();
        android.content.res.Resources.Theme theme = context.getTheme();
        isFloating = flag(theme, value, android.R.attr.windowIsFloating, false);
        if (isFloating) {
            if (params.width == ViewGroup.LayoutParams.MATCH_PARENT) {
                params.width = ViewGroup.LayoutParams.WRAP_CONTENT;
            }
            if (params.height == ViewGroup.LayoutParams.MATCH_PARENT) {
                params.height = ViewGroup.LayoutParams.WRAP_CONTENT;
            }
        }
        if (flag(theme, value, android.R.attr.windowNoTitle, false)) {
            features |= 1 << FEATURE_NO_TITLE;
        } else if (flag(theme, value, android.R.attr.windowActionBar, false) && !hasFeature(FEATURE_NO_TITLE)) {
            features |= 1 << FEATURE_ACTION_BAR;
        }
        if (flag(theme, value, android.R.attr.windowActionBarOverlay, false)) {
            features |= 1 << FEATURE_ACTION_BAR_OVERLAY;
        }
        if (!hasDim && flag(theme, value, android.R.attr.backgroundDimEnabled, isFloating)) {
            params.flags |= WindowManager.LayoutParams.FLAG_DIM_BEHIND;
        }
        if (dimAmount < 0) {
            params.dimAmount = theme.resolveAttribute(android.R.attr.backgroundDimAmount, value, true)
                    ? value.getFloat() : 0.5f;
        }
        if (!isCloseSet) {
            closesOutside = flag(theme, value, android.R.attr.windowCloseOnTouchOutside, false);
        }
        if (flag(theme, value, android.R.attr.windowIsTranslucent, false) || isFloating) {
            params.format = PixelFormat.TRANSLUCENT;
        }
        if (theme.resolveAttribute(android.R.attr.statusBarColor, value, true)) {
            statusColor = value.data;
        }
        if (theme.resolveAttribute(android.R.attr.navigationBarColor, value, true)) {
            navigationColor = value.data;
        }
    }

    private static boolean flag(android.content.res.Resources.Theme theme, TypedValue value, int attribute,
            boolean fallback) {
        return theme.resolveAttribute(attribute, value, true) ? value.data != 0 : fallback;
    }

    private Drawable themeDrawable(int attribute) {
        TypedArray values = context.obtainStyledAttributes(new int[] {attribute});
        Drawable result = values.getDrawable(0);
        values.recycle();
        return result;
    }

    private void install() {
        if (content != null) {
            return;
        }
        readTheme();
        if (frame == null) {
            frame = new Frame(context, this);
            frame.setFocusableInTouchMode(false);
            frame.setClipChildren(true);
        }
        frame.setBackground(hasBackground ? background : themeDrawable(android.R.attr.windowBackground));
        content = new FrameLayout(context);
        content.setId(ID_ANDROID_CONTENT);
        content.setFocusable(false);
        if (isFloating) {
            leastSize();
        }
        column = new LinearLayout(context);
        column.setOrientation(LinearLayout.VERTICAL);
        boolean isOver = hasFeature(FEATURE_ACTION_BAR_OVERLAY);
        if (hasFeature(FEATURE_ACTION_BAR)) {
            Toolbar toolbar = new Toolbar(context, null, android.R.attr.actionBarStyle);
            bar = new TitleBar(toolbar, this);
            bar.setTitle(title);
            if (isOver) {
                frame.addView(content, -1, -1);
                frame.addView(toolbar, -1, -2);
            } else {
                column.addView(toolbar, new LinearLayout.LayoutParams(-1, -2));
            }
        } else if (!hasFeature(FEATURE_NO_TITLE) && isFloating) {
            titleView = new TextView(context);
            titleView.setId(android.R.id.title);
            titleView.setTextAppearance(android.R.style.TextAppearance_DeviceDefault_DialogWindowTitle);
            titleView.setPadding(24, 20, 24, 8);
            titleView.setText(title);
            column.addView(titleView, new LinearLayout.LayoutParams(-1, -2));
        }
        if (bar == null || !isOver) {
            column.addView(content, isFloating ? new LinearLayout.LayoutParams(-1, -2)
                    : new LinearLayout.LayoutParams(-1, 0, 1));
            frame.addView(column, isFloating ? new FrameLayout.LayoutParams(-1, -2)
                    : new FrameLayout.LayoutParams(-1, -1));
        }
        float height = elevation;
        if (height < 0) {
            TypedArray values = context.obtainStyledAttributes(new int[] {android.R.attr.windowElevation});
            height = values.getDimension(0, isFloating ? 16 : 0);
            values.recycle();
        }
        frame.setElevation(height);
        if (bar != null) {
            invalidatePanelMenu(FEATURE_OPTIONS_PANEL);
        }
    }

    private void leastSize() {
        TypedValue wide = new TypedValue();
        TypedValue high = new TypedValue();
        boolean hasWide = context.getTheme().resolveAttribute(android.R.attr.windowMinWidthMajor, wide, true);
        boolean hasHigh = context.getTheme().resolveAttribute(android.R.attr.windowMinWidthMinor, high, true);
        frame.setLeast(hasWide ? wide : null, hasHigh ? high : null);
    }

    public void setContentView(int id) {
        install();
        content.removeAllViews();
        getLayoutInflater().inflate(id, content);
        told();
    }

    public void setContentView(View view) {
        setContentView(view, new ViewGroup.LayoutParams(-1, -1));
    }

    public void setContentView(View view, ViewGroup.LayoutParams params) {
        install();
        content.removeAllViews();
        content.addView(view, params);
        told();
    }

    public void addContentView(View view, ViewGroup.LayoutParams params) {
        install();
        content.addView(view, params);
        told();
    }

    private void told() {
        if (callback != null) {
            callback.onContentChanged();
        }
    }

    public View getDecorView() {
        install();
        return frame;
    }

    public View peekDecorView() {
        return frame;
    }

    public <T extends View> T findViewById(int id) {
        return getDecorView().findViewById(id);
    }

    public final <T extends View> T requireViewById(int id) {
        T view = findViewById(id);
        if (view == null) {
            throw new IllegalArgumentException("ID does not reference a View inside this Window");
        }
        return view;
    }

    public LayoutInflater getLayoutInflater() {
        return LayoutInflater.from(context);
    }

    public View getCurrentFocus() {
        return frame == null ? null : frame.findFocus();
    }

    public WindowInsetsController getInsetsController() {
        return getDecorView().getWindowInsetsController();
    }

    public boolean isFloating() {
        return isFloating;
    }

    public final boolean isActive() {
        return frame != null && frame.hasWindowFocus();
    }

    // ---- Looks ----

    public void setTitle(CharSequence title) {
        this.title = title == null ? "" : title;
        params.setTitle(this.title);
        if (bar != null) {
            bar.setTitle(this.title);
        }
        if (titleView != null) {
            titleView.setText(this.title);
        }
    }

    public void setTitleColor(int color) {
        if (titleView != null) {
            titleView.setTextColor(color);
        }
    }

    public void setBackgroundDrawable(Drawable drawable) {
        background = drawable;
        hasBackground = true;
        if (frame != null) {
            frame.setBackground(drawable);
        }
    }

    public void setBackgroundDrawableResource(int id) {
        setBackgroundDrawable(id == 0 ? new ColorDrawable(0) : context.getDrawable(id));
    }

    public void setElevation(float elevation) {
        this.elevation = elevation;
        if (frame != null) {
            frame.setElevation(elevation);
        }
    }

    public void setClipToOutline(boolean isOn) {
        getDecorView().setClipToOutline(isOn);
    }

    public int getStatusBarColor() {
        return statusColor;
    }

    public void setStatusBarColor(int color) {
        statusColor = color;
    }

    public int getNavigationBarColor() {
        return navigationColor;
    }

    public void setNavigationBarColor(int color) {
        navigationColor = color;
    }

    public void setNavigationBarDividerColor(int color) {
    }

    public int getNavigationBarDividerColor() {
        return 0;
    }

    public void setStatusBarContrastEnforced(boolean isOn) {
    }

    public boolean isStatusBarContrastEnforced() {
        return false;
    }

    public void setNavigationBarContrastEnforced(boolean isOn) {
    }

    public boolean isNavigationBarContrastEnforced() {
        return false;
    }

    public void setDecorFitsSystemWindows(boolean isOn) {
    }

    public void setDecorCaptionShade(int shade) {
    }

    public void setResizingCaptionDrawable(Drawable drawable) {
    }

    public void setFeatureInt(int feature, int value) {
    }

    public void setFeatureDrawable(int feature, Drawable drawable) {
    }

    public void setFeatureDrawableResource(int feature, int id) {
    }

    public void setFeatureDrawableAlpha(int feature, int alpha) {
    }

    public void setChildDrawable(int feature, Drawable drawable) {
    }

    public void setChildInt(int feature, int value) {
    }

    public void setUiOptions(int options) {
    }

    public void setUiOptions(int options, int mask) {
    }

    public void setIcon(int id) {
    }

    public void setLogo(int id) {
    }

    public void setLocalFocus(boolean hasFocus, boolean isInTouchMode) {
    }

    public void setVolumeControlStream(int stream) {
    }

    public int getVolumeControlStream() {
        return -1;
    }

    public void takeKeyEvents(boolean isOn) {
    }

    public void setSystemGestureExclusionRects(List<Rect> areas) {
    }

    public void setPreferMinimalPostProcessing(boolean isOn) {
    }

    public final void addOnFrameMetricsAvailableListener(OnFrameMetricsAvailableListener listener,
            android.os.Handler handler) {
    }

    public final void removeOnFrameMetricsAvailableListener(OnFrameMetricsAvailableListener listener) {
    }

    public void setAllowEnterTransitionOverlap(boolean isOn) {
    }

    public void setAllowReturnTransitionOverlap(boolean isOn) {
    }

    // ---- Closing with a click next to it ----

    public void setCloseOnTouchOutside(boolean isOn) {
        closesOutside = isOn;
        isCloseSet = true;
    }

    /** Whether an activity or a dialog should close because of this. */
    public boolean shouldCloseOnTouch(MotionEvent event) {
        return closesOutside && frame != null && (event.getAction() == MotionEvent.ACTION_DOWN && frame.isOutside(
                event) || event.getAction() == MotionEvent.ACTION_OUTSIDE);
    }

    // ---- The menu ----

    /** The bar with the title, if there is one. */
    public ActionBar bar() {
        install();
        return bar;
    }

    /** The app has its own bar. */
    public void setBar(Toolbar toolbar) {
        bar = toolbar == null ? null : new TitleBar(toolbar, this);
        if (bar != null) {
            bar.setTitle(title);
        }
        menu = null;
        invalidatePanelMenu(FEATURE_OPTIONS_PANEL);
    }

    public void invalidatePanelMenu(int feature) {
        if (!isMenuPlanned && frame != null && feature == FEATURE_OPTIONS_PANEL) {
            isMenuPlanned = true;
            frame.post(() -> {
                isMenuPlanned = false;
                makeMenu();
            });
        }
    }

    private boolean makeMenu() {
        if (callback == null) {
            return false;
        }
        MenuList made = new MenuList(context);
        made.setListener(item -> callback != null && callback.onMenuItemSelected(FEATURE_OPTIONS_PANEL, item));
        boolean isShown = callback.onCreatePanelMenu(FEATURE_OPTIONS_PANEL, made) && callback.onPreparePanel(
                FEATURE_OPTIONS_PANEL, null, made);
        menu = isShown ? made : null;
        if (bar != null) {
            bar.setMenu(menu);
        }
        return isShown;
    }

    public void openPanel(int feature, KeyEvent event) {
        if (feature != FEATURE_OPTIONS_PANEL || menu == null && !makeMenu()) {
            return;
        }
        callback.onPreparePanel(feature, null, menu);
        callback.onMenuOpened(feature, menu);
        if (bar == null || !bar.openMenu()) {
            uno.MenuPopup popup = new uno.MenuPopup(context, menu, frame);
            popup.setOnClose(() -> callback.onPanelClosed(feature, menu));
            popup.showAt(frame.getWidth(), 0);
        }
    }

    public void closePanel(int feature) {
        if (bar != null) {
            bar.closeMenu();
        }
    }

    public void togglePanel(int feature, KeyEvent event) {
        openPanel(feature, event);
    }

    public void closeAllPanels() {
        closePanel(FEATURE_OPTIONS_PANEL);
        if (mode != null) {
            mode.finish();
        }
    }

    public boolean performPanelShortcut(int feature, int code, KeyEvent event, int flags) {
        return menu != null && menu.performShortcut(code, event, flags);
    }

    public boolean performPanelIdentifierAction(int feature, int id, int flags) {
        return menu != null && menu.performIdentifierAction(id, flags);
    }

    public boolean performContextMenuIdentifierAction(int id, int flags) {
        return false;
    }

    public boolean isShortcutKey(int code, KeyEvent event) {
        return menu != null && menu.isShortcutKey(code, event);
    }

    /** Shows a bar for a while that belongs to what is selected. */
    public ActionMode startMode(ActionMode.Callback modeCallback, int type) {
        install();
        if (mode != null) {
            mode.finish();
        }
        uno.BarMode made = new uno.BarMode(context, modeCallback, () -> {
            uno.BarMode old = mode;
            mode = null;
            if (bar != null) {
                bar.toolbar().setVisibility(View.VISIBLE);
            }
            if (callback != null) {
                callback.onActionModeFinished(old);
            }
        });
        made.setType(type);
        if (!made.begin()) {
            return null;
        }
        mode = made;
        if (column.getParent() != null) {
            column.addView(made.bar(), 0, new LinearLayout.LayoutParams(-1, -2));
        } else {
            frame.addView(made.bar(), -1, -2);
        }
        if (bar != null) {
            bar.toolbar().setVisibility(View.GONE);
        }
        if (callback != null) {
            callback.onActionModeStarted(made);
        }
        return made;
    }

    /** A key that nobody wanted. */
    public boolean keyDown(KeyEvent event) {
        return event.getKeyCode() == KeyEvent.KEYCODE_MENU;
    }

    public boolean keyUp(KeyEvent event) {
        if (event.getKeyCode() == KeyEvent.KEYCODE_MENU) {
            openPanel(FEATURE_OPTIONS_PANEL, event);
            return true;
        }
        return false;
    }

    // ---- What the views do with events ----

    public boolean superDispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() == KeyEvent.KEYCODE_BACK && mode != null) {
            if (event.getAction() == KeyEvent.ACTION_UP) {
                mode.finish();
            }
            return true;
        }
        return frame.superKey(event);
    }

    public boolean superDispatchKeyShortcutEvent(KeyEvent event) {
        return frame.superShortcut(event);
    }

    public boolean superDispatchTouchEvent(MotionEvent event) {
        return frame.superTouch(event);
    }

    public boolean superDispatchTrackballEvent(MotionEvent event) {
        return false;
    }

    public boolean superDispatchGenericMotionEvent(MotionEvent event) {
        return frame.superMotion(event);
    }

    public void onConfigurationChanged(Configuration configuration) {
    }

    // ---- Keeping what is on the screen ----

    public Bundle saveHierarchyState() {
        Bundle result = new Bundle();
        if (content != null) {
            SparseArray<Parcelable> views = new SparseArray<>();
            content.saveHierarchyState(views);
            result.putSparseParcelableArray("android:views", views);
            View focused = content.findFocus();
            if (focused != null && focused.getId() != View.NO_ID) {
                result.putInt("android:focusedViewId", focused.getId());
            }
        }
        return result;
    }

    public void restoreHierarchyState(Bundle saved) {
        if (content == null || saved == null) {
            return;
        }
        SparseArray<Parcelable> views = saved.getSparseParcelableArray("android:views");
        if (views != null) {
            content.restoreHierarchyState(views);
        }
        View focused = content.findViewById(saved.getInt("android:focusedViewId", View.NO_ID));
        if (focused != null) {
            focused.requestFocus();
        }
    }
}
