package android.app;

import android.content.ActivityNotFoundException;
import android.content.ComponentCallbacks;
import android.content.ComponentCallbacks2;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentSender;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.database.Cursor;
import android.graphics.drawable.Drawable;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.PersistableBundle;
import android.util.AttributeSet;
import android.util.SparseArray;
import android.util.TypedValue;
import android.view.ActionMode;
import android.view.ContextMenu;
import android.view.ContextThemeWrapper;
import android.view.KeyEvent;
import android.view.LayoutInflater;
import android.view.Menu;
import android.view.MenuInflater;
import android.view.MenuItem;
import android.view.MotionEvent;
import android.view.SearchEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityEvent;
import android.widget.Toolbar;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import uno.App;
import uno.AppWindow;
import uno.Stage;
import uno.WindowList;

/** One screen of an app. */
public class Activity extends ContextThemeWrapper implements LayoutInflater.Factory2, Window.Callback,
        KeyEvent.Callback, View.OnCreateContextMenuListener, ComponentCallbacks2 {
    public static final int RESULT_CANCELED = 0;
    public static final int RESULT_OK = -1;
    public static final int RESULT_FIRST_USER = 1;
    public static final int DEFAULT_KEYS_DISABLE = 0;
    public static final int DEFAULT_KEYS_DIALER = 1;
    public static final int DEFAULT_KEYS_SHORTCUT = 2;
    public static final int DEFAULT_KEYS_SEARCH_LOCAL = 3;
    public static final int DEFAULT_KEYS_SEARCH_GLOBAL = 4;
    public static final int OVERRIDE_TRANSITION_OPEN = 0;
    public static final int OVERRIDE_TRANSITION_CLOSE = 1;
    protected static final int[] FOCUSED_STATE_SET = {android.R.attr.state_focused};

    public interface ScreenCaptureCallback {
        void onScreenCaptured();
    }

    /** What an activity hands on to the one that replaces it. */
    private static Object kept;

    private Application application;
    private Intent intent;
    private ActivityInfo info;
    private Window window;
    private WindowManager manager;
    private MenuInflater menuInflater;
    private CharSequence title;
    private int titleColor;
    private int result = RESULT_CANCELED;
    private Intent resultData;
    private Object last;
    private int orientation;
    private boolean isFinishing;
    private boolean isDestroyed;
    private boolean isChanging;
    private boolean isResumed;
    private boolean wasStarted;
    private boolean wasStopped;
    private boolean isCalled;
    private boolean isShown;
    private final List<Application.ActivityLifecycleCallbacks> callbacks = new ArrayList<>();
    private final List<ComponentCallbacks> components = new ArrayList<>();
    private final SparseArray<Dialog> dialogs = new SparseArray<>();
    private final Handler handler = new Handler();
    private final FragmentManager fragments = new FragmentManager(this);

    public Activity() {
    }

    // ---- What the app class does with it ----

    public final void attach(Context context, Application application, Intent intent, ActivityInfo info) {
        this.application = application;
        this.intent = intent;
        this.info = info;
        last = kept;
        kept = null;
        manager = new WindowList(this);
        attachBaseContext(context);
        window = new AppWindow(this);
        window.setCallback(this);
        window.setWindowManager(manager, null, null);
        window.setSoftInputMode(info.softInputMode);
        orientation = info.screenOrientation;
        title = info.loadLabel(getPackageManager());
        window.setTitle(title);
        LayoutInflater.from(this).setPrivateFactory(this);
    }

    /** Lets an object get to the activity that is made next. */
    public static void keep(Object object) {
        kept = object;
    }

    private void tell(Consumer<Application.ActivityLifecycleCallbacks> what) {
        application.tell(what);
        for (Application.ActivityLifecycleCallbacks callback : new ArrayList<>(callbacks)) {
            what.accept(callback);
        }
    }

    private void check(String method) {
        if (!isCalled) {
            throw new SuperNotCalledException("Activity " + getComponentName().flattenToShortString()
                    + " did not call through to super." + method + "()");
        }
    }

    public final void performCreate(Bundle saved) {
        if (saved != null) {
            saved.setClassLoader(getClassLoader());
        }
        tell(each -> each.onActivityPreCreated(this, saved));
        isCalled = false;
        onCreate(saved);
        check("onCreate");
        tell(each -> each.onActivityPostCreated(this, saved));
        fragments.moveTo(Fragment.CREATED_VIEW);
    }

    public final void performStart(Bundle saved) {
        boolean isFirst = !wasStarted;
        wasStarted = true;
        if (wasStopped) {
            wasStopped = false;
            isCalled = false;
            onRestart();
            check("onRestart");
        }
        tell(each -> each.onActivityPreStarted(this));
        isCalled = false;
        onStart();
        check("onStart");
        fragments.moveTo(Fragment.STARTED);
        tell(each -> each.onActivityPostStarted(this));
        if (isFirst) {
            if (saved != null) {
                onRestoreInstanceState(saved);
            }
            onPostCreate(saved);
        }
        Stage.get().setShown(this, true);
    }

    public final void performResume() {
        tell(each -> each.onActivityPreResumed(this));
        isResumed = true;
        isCalled = false;
        onResume();
        check("onResume");
        fragments.moveTo(Fragment.RESUMED);
        onPostResume();
        tell(each -> each.onActivityPostResumed(this));
        if (!isFinishing) {
            if (!isShown && window.peekDecorView() == null) {
                window.getDecorView();
            }
            showWindow();
            uno.Screen.title(String.valueOf(title));
            if (orientation != ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED) {
                turn();
            }
        }
    }

    private void showWindow() {
        if (!isShown) {
            isShown = true;
            WindowManager.LayoutParams place = window.getAttributes();
            place.type = WindowManager.LayoutParams.TYPE_BASE_APPLICATION;
            manager.addView(window.getDecorView(), place);
        }
    }

    public final void performPause() {
        tell(each -> each.onActivityPrePaused(this));
        isResumed = false;
        fragments.moveTo(Fragment.STARTED);
        isCalled = false;
        onPause();
        check("onPause");
        tell(each -> each.onActivityPostPaused(this));
    }

    public final void performStop() {
        if (!isFinishing) {
            performSave(new Bundle());
        }
        tell(each -> each.onActivityPreStopped(this));
        fragments.moveTo(Fragment.CREATED_VIEW);
        isCalled = false;
        onStop();
        check("onStop");
        wasStopped = true;
        tell(each -> each.onActivityPostStopped(this));
        Stage.get().setShown(this, false);
    }

    public final void performDestroy(boolean isChanging) {
        this.isChanging = isChanging;
        tell(each -> each.onActivityPreDestroyed(this));
        fragments.moveTo(Fragment.NOTHING);
        isCalled = false;
        onDestroy();
        check("onDestroy");
        isDestroyed = true;
        for (int i = 0; i < dialogs.size(); i++) {
            dialogs.valueAt(i).dismiss();
        }
        tell(each -> each.onActivityPostDestroyed(this));
    }

    public final void performSave(Bundle state) {
        tell(each -> each.onActivityPreSaveInstanceState(this, state));
        onSaveInstanceState(state);
        tell(each -> each.onActivityPostSaveInstanceState(this, state));
    }

    public final Object performRetain() {
        isChanging = true;
        return onRetainNonConfigurationInstance();
    }

    public final void performNewIntent(Intent intent) {
        onNewIntent(intent);
    }

    public final void performResult(int code, int result, Intent data) {
        if (fragments.result(code, result, data)) {
            return;
        }
        onActivityResult(code, result, data);
    }

    public final boolean wasStarted() {
        return wasStarted;
    }

    /** Whether one can see through it to what is below. */
    public final boolean isTranslucent() {
        TypedValue value = new TypedValue();
        Resources.Theme theme = getTheme();
        return theme.resolveAttribute(android.R.attr.windowIsTranslucent, value, true) && value.data != 0
                || theme.resolveAttribute(android.R.attr.windowIsFloating, value, true) && value.data != 0;
    }

    // ---- A life ----

    protected void onCreate(Bundle saved) {
        isCalled = true;
        if (saved != null) {
            fragments.restore(saved.getBundle("android:fragments"));
        }
        fragments.moveTo(Fragment.CREATED);
        tell(each -> each.onActivityCreated(this, saved));
    }

    public void onCreate(Bundle saved, PersistableBundle kept) {
        onCreate(saved);
    }

    protected void onPostCreate(Bundle saved) {
        onTitleChanged(title, titleColor);
    }

    public void onPostCreate(Bundle saved, PersistableBundle kept) {
        onPostCreate(saved);
    }

    protected void onStart() {
        isCalled = true;
        tell(each -> each.onActivityStarted(this));
    }

    protected void onRestart() {
        isCalled = true;
    }

    protected void onResume() {
        isCalled = true;
        tell(each -> each.onActivityResumed(this));
    }

    protected void onPostResume() {
    }

    public void onTopResumedActivityChanged(boolean isTop) {
    }

    protected void onPause() {
        isCalled = true;
        tell(each -> each.onActivityPaused(this));
    }

    protected void onStop() {
        isCalled = true;
        tell(each -> each.onActivityStopped(this));
    }

    protected void onDestroy() {
        isCalled = true;
        tell(each -> each.onActivityDestroyed(this));
    }

    protected void onUserLeaveHint() {
    }

    public void onUserInteraction() {
    }

    protected void onNewIntent(Intent intent) {
    }

    protected void onSaveInstanceState(Bundle state) {
        state.putBundle("android:viewHierarchyState", window.saveHierarchyState());
        state.putBundle("android:fragments", fragments.save());
        tell(each -> each.onActivitySaveInstanceState(this, state));
    }

    public void onSaveInstanceState(Bundle state, PersistableBundle kept) {
        onSaveInstanceState(state);
    }

    protected void onRestoreInstanceState(Bundle saved) {
        window.restoreHierarchyState(saved.getBundle("android:viewHierarchyState"));
    }

    public void onRestoreInstanceState(Bundle saved, PersistableBundle kept) {
        if (saved != null) {
            onRestoreInstanceState(saved);
        }
    }

    public void onStateNotSaved() {
    }

    public Object getLastNonConfigurationInstance() {
        return last;
    }

    public Object onRetainNonConfigurationInstance() {
        return null;
    }

    @Override
    public void onConfigurationChanged(Configuration configuration) {
        for (ComponentCallbacks each : new ArrayList<>(components)) {
            each.onConfigurationChanged(configuration);
        }
        fragments.configure(configuration);
    }

    @Override
    public void onLowMemory() {
    }

    @Override
    public void onTrimMemory(int level) {
    }

    @Override
    public void registerComponentCallbacks(ComponentCallbacks callback) {
        components.add(callback);
    }

    @Override
    public void unregisterComponentCallbacks(ComponentCallbacks callback) {
        components.remove(callback);
    }

    public void registerActivityLifecycleCallbacks(Application.ActivityLifecycleCallbacks callback) {
        callbacks.add(callback);
    }

    public void unregisterActivityLifecycleCallbacks(Application.ActivityLifecycleCallbacks callback) {
        callbacks.remove(callback);
    }

    public boolean isFinishing() {
        return isFinishing;
    }

    public boolean isDestroyed() {
        return isDestroyed;
    }

    public boolean isChangingConfigurations() {
        return isChanging;
    }

    public int getChangingConfigurations() {
        return isChanging ? ActivityInfo.CONFIG_UI_MODE : 0;
    }

    public final boolean isResumed() {
        return isResumed;
    }

    public void finish() {
        if (!isFinishing) {
            isFinishing = true;
            App.get().finish(this, result, resultData);
        }
    }

    public void finishAffinity() {
        App.get().finishAll(this);
    }

    public void finishAndRemoveTask() {
        finishAffinity();
    }

    public void finishAfterTransition() {
        finish();
    }

    public void finishActivity(int code) {
    }

    public void recreate() {
        App.get().recreate(this);
    }

    public boolean moveTaskToBack(boolean isAny) {
        return false;
    }

    public boolean isTaskRoot() {
        return App.get().isLowest(this);
    }

    public int getTaskId() {
        return 1;
    }

    public final void setResult(int result) {
        setResult(result, null);
    }

    public final void setResult(int result, Intent data) {
        this.result = result;
        resultData = data;
    }

    // ---- What it is ----

    public Intent getIntent() {
        return intent;
    }

    public void setIntent(Intent intent) {
        this.intent = intent;
    }

    public final Application getApplication() {
        return application;
    }

    public final boolean isChild() {
        return false;
    }

    public final Activity getParent() {
        return null;
    }

    public ComponentName getComponentName() {
        return new ComponentName(getPackageName(), info.name);
    }

    public ComponentName getCallingActivity() {
        return null;
    }

    public String getCallingPackage() {
        return null;
    }

    public Uri getReferrer() {
        return null;
    }

    public Uri onProvideReferrer() {
        return null;
    }

    public String getLocalClassName() {
        String name = info.name;
        String owner = getPackageName() + ".";
        return name.startsWith(owner) ? name.substring(owner.length()) : name;
    }

    public SharedPreferences getPreferences(int mode) {
        return getSharedPreferences(getLocalClassName(), mode);
    }

    @Override
    public boolean isUiContext() {
        return true;
    }

    @Override
    public Object getSystemService(String name) {
        return WINDOW_SERVICE.equals(name) ? manager : super.getSystemService(name);
    }

    public WindowManager getWindowManager() {
        return manager;
    }

    public Window getWindow() {
        return window;
    }

    public LayoutInflater getLayoutInflater() {
        return window.getLayoutInflater();
    }

    public MenuInflater getMenuInflater() {
        if (menuInflater == null) {
            menuInflater = new MenuInflater(this);
        }
        return menuInflater;
    }

    public ActionBar getActionBar() {
        return window.bar();
    }

    public void setActionBar(Toolbar toolbar) {
        window.setBar(toolbar);
    }

    @Override
    protected void onApplyThemeResource(Resources.Theme theme, int id, boolean isFirst) {
        super.onApplyThemeResource(theme, id, isFirst);
    }

    // ---- Views ----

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

    public <T extends View> T findViewById(int id) {
        return window.findViewById(id);
    }

    public final <T extends View> T requireViewById(int id) {
        return window.requireViewById(id);
    }

    public View getCurrentFocus() {
        return window.getCurrentFocus();
    }

    public void setFinishOnTouchOutside(boolean isOn) {
        window.setCloseOnTouchOutside(isOn);
    }

    public final boolean requestWindowFeature(int feature) {
        return window.requestFeature(feature);
    }

    public final void setFeatureDrawable(int feature, Drawable drawable) {
    }

    public final void setFeatureDrawableResource(int feature, int id) {
    }

    public void setVisible(boolean isVisible) {
        window.getDecorView().setVisibility(isVisible ? View.VISIBLE : View.INVISIBLE);
    }

    public void setTitle(CharSequence title) {
        this.title = title;
        window.setTitle(title);
        onTitleChanged(title, titleColor);
        if (isResumed) {
            uno.Screen.title(String.valueOf(title));
        }
    }

    public void setTitle(int id) {
        setTitle(getText(id));
    }

    public void setTitleColor(int color) {
        titleColor = color;
        onTitleChanged(title, color);
    }

    public final CharSequence getTitle() {
        return title;
    }

    public final int getTitleColor() {
        return titleColor;
    }

    protected void onTitleChanged(CharSequence title, int color) {
    }

    protected void onChildTitleChanged(Activity child, CharSequence title) {
    }

    public void setTaskDescription(ActivityManager.TaskDescription description) {
    }

    @Override
    public View onCreateView(String name, Context context, AttributeSet attributes) {
        return null;
    }

    @Override
    public View onCreateView(View parent, String name, Context context, AttributeSet attributes) {
        return "fragment".equals(name) ? fragments.inflate(parent, context, attributes) : onCreateView(name, context,
                attributes);
    }

    @Override
    public void onContentChanged() {
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
    }

    public boolean hasWindowFocus() {
        return window.isActive();
    }

    @Override
    public void onAttachedToWindow() {
    }

    @Override
    public void onDetachedFromWindow() {
    }

    @Override
    public void onWindowAttributesChanged(WindowManager.LayoutParams params) {
    }

    private void turn() {
        switch (orientation) {
            case ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE:
            case ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE:
            case ActivityInfo.SCREEN_ORIENTATION_REVERSE_LANDSCAPE:
            case ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE:
                Stage.get().turn(true);
                break;
            default:
                // A high window is what it starts with, and the user may want it wider.
        }
    }

    public void setRequestedOrientation(int orientation) {
        this.orientation = orientation;
        if (isResumed) {
            turn();
        }
    }

    public int getRequestedOrientation() {
        return orientation;
    }

    public void setImmersive(boolean isOn) {
    }

    public boolean isImmersive() {
        return false;
    }

    public void setShowWhenLocked(boolean isOn) {
    }

    public void setTurnScreenOn(boolean isOn) {
    }

    public boolean setTranslucent(boolean isOn) {
        return false;
    }

    public boolean isInMultiWindowMode() {
        return false;
    }

    public void onMultiWindowModeChanged(boolean isOn) {
    }

    public void onMultiWindowModeChanged(boolean isOn, Configuration configuration) {
        onMultiWindowModeChanged(isOn);
    }

    public boolean isInPictureInPictureMode() {
        return false;
    }

    public void enterPictureInPictureMode() {
    }

    public void onPictureInPictureModeChanged(boolean isOn) {
    }

    public void onPictureInPictureModeChanged(boolean isOn, Configuration configuration) {
        onPictureInPictureModeChanged(isOn);
    }

    public final void setVolumeControlStream(int stream) {
    }

    public final int getVolumeControlStream() {
        return -1;
    }

    public void overridePendingTransition(int in, int out) {
    }

    public void overridePendingTransition(int in, int out, int color) {
    }

    public void overrideActivityTransition(int kind, int in, int out) {
    }

    public void overrideActivityTransition(int kind, int in, int out, int color) {
    }

    public void postponeEnterTransition() {
    }

    public void startPostponedEnterTransition() {
    }

    public void onEnterAnimationComplete() {
    }

    public void reportFullyDrawn() {
    }

    public final void runOnUiThread(Runnable what) {
        if (getMainLooper().isCurrentThread()) {
            what.run();
        } else {
            handler.post(what);
        }
    }

    // ---- Keys and the mouse ----

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        onUserInteraction();
        if (window.superDispatchKeyEvent(event)) {
            return true;
        }
        return event.dispatch(this, window.getDecorView().getKeyDispatcherState(), this);
    }

    @Override
    public boolean dispatchKeyShortcutEvent(KeyEvent event) {
        onUserInteraction();
        return window.superDispatchKeyShortcutEvent(event) || window.performPanelShortcut(
                Window.FEATURE_OPTIONS_PANEL, event.getKeyCode(), event, 0) || onKeyShortcut(event.getKeyCode(),
                event);
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        if (event.getAction() == MotionEvent.ACTION_DOWN) {
            onUserInteraction();
        }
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

    public boolean onTouchEvent(MotionEvent event) {
        if (window.shouldCloseOnTouch(event)) {
            finish();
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

    public final void setDefaultKeyMode(int mode) {
    }

    /** Goes back to the screen before. The first one stays, because the window has a button to close it. */
    public void onBackPressed() {
        if (!fragments.popBackStackImmediate() && !isTaskRoot()) {
            finish();
        }
    }

    // ---- Menus ----

    @Override
    public View onCreatePanelView(int feature) {
        return null;
    }

    @Override
    public boolean onCreatePanelMenu(int feature, Menu menu) {
        if (feature != Window.FEATURE_OPTIONS_PANEL) {
            return false;
        }
        boolean isShown = onCreateOptionsMenu(menu);
        fragments.createMenu(menu, getMenuInflater());
        return isShown;
    }

    @Override
    public boolean onPreparePanel(int feature, View view, Menu menu) {
        return feature != Window.FEATURE_OPTIONS_PANEL || onPrepareOptionsMenu(menu) && menu.hasVisibleItems();
    }

    @Override
    public boolean onMenuOpened(int feature, Menu menu) {
        return true;
    }

    @Override
    public boolean onMenuItemSelected(int feature, MenuItem item) {
        if (feature == Window.FEATURE_CONTEXT_MENU) {
            return onContextItemSelected(item) || fragments.contextItem(item);
        }
        if (onOptionsItemSelected(item) || fragments.optionsItem(item)) {
            return true;
        }
        return item.getItemId() == android.R.id.home && onNavigateUp();
    }

    @Override
    public void onPanelClosed(int feature, Menu menu) {
        if (feature == Window.FEATURE_CONTEXT_MENU) {
            onContextMenuClosed(menu);
        } else if (feature == Window.FEATURE_OPTIONS_PANEL) {
            onOptionsMenuClosed(menu);
        }
    }

    public void invalidateOptionsMenu() {
        window.invalidatePanelMenu(Window.FEATURE_OPTIONS_PANEL);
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

    public void closeContextMenu() {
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

    public ActionMode startActionMode(ActionMode.Callback callback) {
        return window.getDecorView().startActionMode(callback);
    }

    public ActionMode startActionMode(ActionMode.Callback callback, int type) {
        return window.getDecorView().startActionMode(callback, type);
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

    // ---- Going up ----

    public Intent getParentActivityIntent() {
        return info.parentActivityName == null ? null : new Intent().setClassName(getPackageName(),
                info.parentActivityName);
    }

    public boolean shouldUpRecreateTask(Intent intent) {
        return false;
    }

    public boolean onNavigateUp() {
        Intent up = getParentActivityIntent();
        return up != null && navigateUpTo(up);
    }

    public boolean navigateUpTo(Intent up) {
        up.addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP);
        if (isTaskRoot()) {
            startActivity(up);
        }
        finish();
        return true;
    }

    // ---- Other screens ----

    @Override
    public void startActivity(Intent intent) {
        startActivity(intent, null);
    }

    @Override
    public void startActivity(Intent intent, Bundle options) {
        startActivityForResult(intent, -1, options);
    }

    @Override
    public void startActivities(Intent[] intents, Bundle options) {
        for (Intent each : intents) {
            startActivity(each, options);
        }
    }

    public void startActivityForResult(Intent intent, int code) {
        startActivityForResult(intent, code, null);
    }

    public void startActivityForResult(Intent intent, int code, Bundle options) {
        App.get().start(this, intent, code);
    }

    public boolean startActivityIfNeeded(Intent intent, int code) {
        startActivityForResult(intent, code);
        return true;
    }

    public boolean startActivityIfNeeded(Intent intent, int code, Bundle options) {
        return startActivityIfNeeded(intent, code);
    }

    public void startIntentSenderForResult(IntentSender sender, int code, Intent fill, int mask, int values,
            int extra) throws IntentSender.SendIntentException {
        startIntentSenderForResult(sender, code, fill, mask, values, extra, null);
    }

    public void startIntentSenderForResult(IntentSender sender, int code, Intent fill, int mask, int values,
            int extra, Bundle options) throws IntentSender.SendIntentException {
        startIntentSender(sender, fill, mask, values, extra, options);
    }

    protected void onActivityResult(int code, int result, Intent data) {
    }

    public void onActivityReenter(int result, Intent data) {
    }

    public PendingIntent createPendingResult(int code, Intent data, int flags) {
        throw new ActivityNotFoundException("Pending results are not supported.");
    }

    // ---- Permissions ----

    public final void requestPermissions(String[] permissions, int code) {
        App.get().permissions().ask(this, permissions, code);
    }

    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
    }

    public boolean shouldShowRequestPermissionRationale(String permission) {
        return false;
    }

    @Override
    public int checkCallingPermission(String permission) {
        return PackageManager.PERMISSION_DENIED;
    }

    // ---- Fragments ----

    @Deprecated
    public FragmentManager getFragmentManager() {
        return fragments;
    }

    @Deprecated
    public void onAttachFragment(Fragment fragment) {
    }

    // ---- Dialogs of the old kind ----

    @Deprecated
    protected Dialog onCreateDialog(int id) {
        return null;
    }

    @Deprecated
    protected Dialog onCreateDialog(int id, Bundle arguments) {
        return onCreateDialog(id);
    }

    @Deprecated
    protected void onPrepareDialog(int id, Dialog dialog) {
        dialog.setOwnerActivity(this);
    }

    @Deprecated
    protected void onPrepareDialog(int id, Dialog dialog, Bundle arguments) {
        onPrepareDialog(id, dialog);
    }

    @Deprecated
    public final void showDialog(int id) {
        showDialog(id, null);
    }

    @Deprecated
    public final boolean showDialog(int id, Bundle arguments) {
        Dialog dialog = dialogs.get(id);
        if (dialog == null) {
            dialog = onCreateDialog(id, arguments);
            if (dialog == null) {
                return false;
            }
            dialogs.put(id, dialog);
        }
        onPrepareDialog(id, dialog, arguments);
        dialog.show();
        return true;
    }

    @Deprecated
    public final void dismissDialog(int id) {
        Dialog dialog = dialogs.get(id);
        if (dialog == null) {
            throw new IllegalArgumentException("no dialog with id " + id + " was ever shown via Activity#showDialog");
        }
        dialog.dismiss();
    }

    @Deprecated
    public final void removeDialog(int id) {
        Dialog dialog = dialogs.get(id);
        if (dialog != null) {
            dialog.dismiss();
            dialogs.remove(id);
        }
    }

    @Deprecated
    public void startManagingCursor(Cursor cursor) {
    }

    @Deprecated
    public void stopManagingCursor(Cursor cursor) {
    }
}
