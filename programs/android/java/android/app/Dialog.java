package android.app;

import android.content.Context;
import android.content.ContextWrapper;
import android.content.DialogInterface;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.util.TypedValue;
import android.view.ActionMode;
import android.view.ContextMenu;
import android.view.ContextThemeWrapper;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.LayoutInflater;
import android.view.Menu;
import android.view.MenuItem;
import android.view.MotionEvent;
import android.view.SearchEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityEvent;
import uno.AppWindow;
import uno.WindowList;

public class Dialog implements DialogInterface, Window.Callback, KeyEvent.Callback,
        View.OnCreateContextMenuListener {
    private final Context context;
    private final Window window;
    private final WindowManager manager;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private Activity owner;
    private boolean isCreated;
    private boolean isShowing;
    private boolean isCancelled;
    private boolean isCancelable = true;
    private OnCancelListener onCancel;
    private OnDismissListener onDismiss;
    private OnShowListener onShow;
    private OnKeyListener onKey;
    private Message cancelMessage;
    private Message dismissMessage;

    public Dialog(Context context) {
        this(context, 0);
    }

    public Dialog(Context context, int theme) {
        this.context = new ContextThemeWrapper(context, theme != 0 ? theme : attribute(context,
                android.R.attr.dialogTheme, android.R.style.Theme_DeviceDefault_Dialog));
        Activity activity = activity(context);
        owner = activity;
        manager = new WindowList(activity);
        window = new AppWindow(this.context);
        window.setCallback(this);
        window.setWindowManager(manager, null, null);
        window.setGravity(Gravity.CENTER);
    }

    protected Dialog(Context context, boolean isCancelable, OnCancelListener listener) {
        this(context);
        this.isCancelable = isCancelable;
        onCancel = listener;
    }

    static int attribute(Context context, int attribute, int fallback) {
        TypedValue value = new TypedValue();
        return context.getTheme().resolveAttribute(attribute, value, true) && value.resourceId != 0
                ? value.resourceId : fallback;
    }

    /** The activity that a context belongs to. */
    private static Activity activity(Context context) {
        Context each = context;
        while (each instanceof ContextWrapper) {
            if (each instanceof Activity) {
                return (Activity) each;
            }
            each = ((ContextWrapper) each).getBaseContext();
        }
        return null;
    }

    public final Context getContext() {
        return context;
    }

    public ActionBar getActionBar() {
        return window.bar();
    }

    public final void setOwnerActivity(Activity activity) {
        owner = activity;
    }

    public final Activity getOwnerActivity() {
        return owner;
    }

    public boolean isShowing() {
        return isShowing && window.getDecorView().getVisibility() == View.VISIBLE;
    }

    public void create() {
        if (!isCreated) {
            isCreated = true;
            onCreate(null);
        }
    }

    public void show() {
        if (isShowing) {
            window.getDecorView().setVisibility(View.VISIBLE);
            return;
        }
        if (owner != null && owner.isDestroyed()) {
            throw new WindowManager.BadTokenException("Unable to add window -- is your activity running?");
        }
        isCancelled = false;
        create();
        onStart();
        isShowing = true;
        window.getDecorView().setVisibility(View.VISIBLE);
        manager.addView(window.getDecorView(), window.getAttributes());
        if (onShow != null) {
            handler.post(() -> onShow.onShow(this));
        }
    }

    public void hide() {
        window.getDecorView().setVisibility(View.GONE);
    }

    @Override
    public void dismiss() {
        if (!Looper.getMainLooper().isCurrentThread()) {
            handler.post(this::dismiss);
            return;
        }
        if (!isShowing) {
            return;
        }
        isShowing = false;
        if (uno.Stage.get().find(window.getDecorView()) != null) {
            manager.removeViewImmediate(window.getDecorView());
        }
        window.closeAllPanels();
        onStop();
        if (onDismiss != null) {
            handler.post(() -> onDismiss.onDismiss(this));
        }
        if (dismissMessage != null) {
            Message.obtain(dismissMessage).sendToTarget();
        }
    }

    @Override
    public void cancel() {
        if (!isCancelled) {
            isCancelled = true;
            if (onCancel != null) {
                handler.post(() -> onCancel.onCancel(this));
            }
            if (cancelMessage != null) {
                Message.obtain(cancelMessage).sendToTarget();
            }
        }
        dismiss();
    }

    protected void onCreate(Bundle saved) {
    }

    protected void onStart() {
    }

    protected void onStop() {
    }

    public Bundle onSaveInstanceState() {
        Bundle state = new Bundle();
        state.putBoolean("android:dialogShowing", isShowing);
        if (isCreated) {
            state.putBundle("android:dialogHierarchy", window.saveHierarchyState());
        }
        return state;
    }

    public void onRestoreInstanceState(Bundle state) {
        Bundle views = state.getBundle("android:dialogHierarchy");
        if (views != null) {
            create();
            window.restoreHierarchyState(views);
            if (state.getBoolean("android:dialogShowing")) {
                show();
            }
        }
    }

    // ---- Views ----

    public Window getWindow() {
        return window;
    }

    public View getCurrentFocus() {
        return window.getCurrentFocus();
    }

    public <T extends View> T findViewById(int id) {
        return window.findViewById(id);
    }

    public final <T extends View> T requireViewById(int id) {
        return window.requireViewById(id);
    }

    public void setContentView(int id) {
        window.setContentView(id);
    }

    public void setContentView(View view) {
        window.setContentView(view);
    }

    public void setContentView(View view, ViewGroup.LayoutParams params) {
        window.setContentView(view, params);
    }

    public void addContentView(View view, ViewGroup.LayoutParams params) {
        window.addContentView(view, params);
    }

    public void setTitle(CharSequence title) {
        window.setTitle(title);
    }

    public void setTitle(int id) {
        setTitle(context.getText(id));
    }

    public final boolean requestWindowFeature(int feature) {
        return window.requestFeature(feature);
    }

    public LayoutInflater getLayoutInflater() {
        return window.getLayoutInflater();
    }

    public final void setVolumeControlStream(int stream) {
    }

    // ---- Closing ----

    public void setCancelable(boolean isCancelable) {
        this.isCancelable = isCancelable;
    }

    public void setCanceledOnTouchOutside(boolean isOn) {
        if (isOn) {
            isCancelable = true;
        }
        window.setCloseOnTouchOutside(isOn);
    }

    public void setOnCancelListener(OnCancelListener listener) {
        onCancel = listener;
    }

    public void setOnDismissListener(OnDismissListener listener) {
        onDismiss = listener;
    }

    public void setOnShowListener(OnShowListener listener) {
        onShow = listener;
    }

    public void setOnKeyListener(OnKeyListener listener) {
        onKey = listener;
    }

    public void setCancelMessage(Message message) {
        cancelMessage = message;
    }

    public void setDismissMessage(Message message) {
        dismissMessage = message;
    }

    public void onBackPressed() {
        if (isCancelable) {
            cancel();
        }
    }

    // ---- Events ----

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (code == KeyEvent.KEYCODE_BACK) {
            event.startTracking();
            return true;
        }
        return false;
    }

    @Override
    public boolean onKeyUp(int code, KeyEvent event) {
        if (code == KeyEvent.KEYCODE_BACK && event.isTracking() && !event.isCanceled()) {
            onBackPressed();
            return true;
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

    public boolean onKeyShortcut(int code, KeyEvent event) {
        return false;
    }

    public boolean onTouchEvent(MotionEvent event) {
        if (isCancelable && isShowing && window.shouldCloseOnTouch(event)) {
            cancel();
            return true;
        }
        return false;
    }

    public boolean onTrackballEvent(MotionEvent event) {
        return false;
    }

    public boolean onGenericMotionEvent(MotionEvent event) {
        return false;
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (onKey != null && onKey.onKey(this, event.getKeyCode(), event) || window.superDispatchKeyEvent(event)) {
            return true;
        }
        return event.dispatch(this, window.getDecorView().getKeyDispatcherState(), this);
    }

    @Override
    public boolean dispatchKeyShortcutEvent(KeyEvent event) {
        return window.superDispatchKeyShortcutEvent(event) || onKeyShortcut(event.getKeyCode(), event);
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        return window.superDispatchTouchEvent(event) || onTouchEvent(event);
    }

    @Override
    public boolean dispatchTrackballEvent(MotionEvent event) {
        return onTrackballEvent(event);
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        return window.superDispatchGenericMotionEvent(event) || onGenericMotionEvent(event);
    }

    @Override
    public boolean dispatchPopulateAccessibilityEvent(AccessibilityEvent event) {
        return false;
    }

    @Override
    public void onWindowAttributesChanged(WindowManager.LayoutParams params) {
    }

    @Override
    public void onContentChanged() {
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
    }

    @Override
    public void onAttachedToWindow() {
    }

    @Override
    public void onDetachedFromWindow() {
    }

    // ---- Menus ----

    @Override
    public View onCreatePanelView(int feature) {
        return null;
    }

    @Override
    public boolean onCreatePanelMenu(int feature, Menu menu) {
        return feature == Window.FEATURE_OPTIONS_PANEL && onCreateOptionsMenu(menu);
    }

    @Override
    public boolean onPreparePanel(int feature, View view, Menu menu) {
        return onPrepareOptionsMenu(menu) && menu.hasVisibleItems();
    }

    @Override
    public boolean onMenuOpened(int feature, Menu menu) {
        return true;
    }

    @Override
    public boolean onMenuItemSelected(int feature, MenuItem item) {
        return feature == Window.FEATURE_CONTEXT_MENU ? onContextItemSelected(item) : onOptionsItemSelected(item);
    }

    @Override
    public void onPanelClosed(int feature, Menu menu) {
        if (feature == Window.FEATURE_CONTEXT_MENU) {
            onContextMenuClosed(menu);
        } else {
            onOptionsMenuClosed(menu);
        }
    }

    public boolean onCreateOptionsMenu(Menu menu) {
        return true;
    }

    public boolean onPrepareOptionsMenu(Menu menu) {
        return true;
    }

    public boolean onOptionsItemSelected(MenuItem item) {
        return false;
    }

    public void onOptionsMenuClosed(Menu menu) {
    }

    public void openOptionsMenu() {
        window.openPanel(Window.FEATURE_OPTIONS_PANEL, null);
    }

    public void closeOptionsMenu() {
        window.closePanel(Window.FEATURE_OPTIONS_PANEL);
    }

    public void invalidateOptionsMenu() {
        window.invalidatePanelMenu(Window.FEATURE_OPTIONS_PANEL);
    }

    @Override
    public void onCreateContextMenu(ContextMenu menu, View view, ContextMenu.ContextMenuInfo info) {
    }

    public void registerForContextMenu(View view) {
        view.setOnCreateContextMenuListener(this);
    }

    public void unregisterForContextMenu(View view) {
        view.setOnCreateContextMenuListener(null);
    }

    public void openContextMenu(View view) {
        view.showContextMenu();
    }

    public boolean onContextItemSelected(MenuItem item) {
        return false;
    }

    public void onContextMenuClosed(Menu menu) {
    }

    @Override
    public boolean onSearchRequested() {
        return false;
    }

    @Override
    public boolean onSearchRequested(SearchEvent event) {
        return false;
    }

    @Override
    public ActionMode onWindowStartingActionMode(ActionMode.Callback callback) {
        return null;
    }

    @Override
    public ActionMode onWindowStartingActionMode(ActionMode.Callback callback, int type) {
        return onWindowStartingActionMode(callback);
    }

    @Override
    public void onActionModeStarted(ActionMode mode) {
    }

    @Override
    public void onActionModeFinished(ActionMode mode) {
    }
}
