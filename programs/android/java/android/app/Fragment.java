package android.app;

import android.content.ComponentCallbacks2;
import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.os.Bundle;
import android.os.Parcelable;
import android.util.AndroidRuntimeException;
import android.util.AttributeSet;
import android.util.SparseArray;
import android.view.ContextMenu;
import android.view.LayoutInflater;
import android.view.Menu;
import android.view.MenuInflater;
import android.view.MenuItem;
import android.view.View;
import android.view.ViewGroup;

/** A part of a screen of the old kind. Newer apps bring their own. */
@Deprecated
public class Fragment implements ComponentCallbacks2, View.OnCreateContextMenuListener {
    static final int NOTHING = 0;
    static final int CREATED = 1;
    static final int CREATED_VIEW = 2;
    static final int STARTED = 3;
    static final int RESUMED = 4;

    public static class InstantiationException extends AndroidRuntimeException {
        public InstantiationException(String message, Exception cause) {
            super(message, cause);
        }
    }

    int state;
    Activity activity;
    FragmentManager manager;
    FragmentManager children;
    int id;
    int containerId;
    String tag;
    ViewGroup container;
    View view;
    Bundle arguments;
    Bundle saved;
    SparseArray<Parcelable> savedViews;
    boolean isAdded;
    boolean isHidden;
    boolean isDetached;
    boolean isRemoving;
    boolean isInLayout;
    boolean isKept;
    boolean hasMenu;
    Fragment target;
    int targetCode;

    public Fragment() {
    }

    public static Fragment instantiate(Context context, String name) {
        return instantiate(context, name, null);
    }

    public static Fragment instantiate(Context context, String name, Bundle arguments) {
        try {
            Fragment result = (Fragment) Class.forName(name).getConstructor().newInstance();
            result.arguments = arguments;
            return result;
        } catch (ReflectiveOperationException error) {
            throw new InstantiationException("Unable to instantiate fragment " + name, error);
        }
    }

    public void setArguments(Bundle arguments) {
        this.arguments = arguments;
    }

    public final Bundle getArguments() {
        return arguments;
    }

    public final int getId() {
        return id;
    }

    public final String getTag() {
        return tag;
    }

    public final Activity getActivity() {
        return activity;
    }

    public Context getContext() {
        return activity;
    }

    public final Object getHost() {
        return activity;
    }

    public final Resources getResources() {
        if (activity == null) {
            throw new IllegalStateException("Fragment " + this + " not attached to Activity");
        }
        return activity.getResources();
    }

    public final CharSequence getText(int id) {
        return getResources().getText(id);
    }

    public final String getString(int id) {
        return getResources().getString(id);
    }

    public final String getString(int id, Object... values) {
        return getResources().getString(id, values);
    }

    public final FragmentManager getFragmentManager() {
        return manager;
    }

    public final FragmentManager getChildFragmentManager() {
        if (children == null) {
            children = new FragmentManager(activity);
            children.owner = this;
            children.moveTo(state);
        }
        return children;
    }

    public final Fragment getParentFragment() {
        return manager == null ? null : manager.owner;
    }

    public final boolean isAdded() {
        return activity != null && isAdded;
    }

    public final boolean isDetached() {
        return isDetached;
    }

    public final boolean isRemoving() {
        return isRemoving;
    }

    public final boolean isInLayout() {
        return isInLayout;
    }

    public final boolean isResumed() {
        return state >= RESUMED;
    }

    public final boolean isVisible() {
        return isAdded() && !isHidden && view != null && view.isShown();
    }

    public final boolean isHidden() {
        return isHidden;
    }

    public void setRetainInstance(boolean isOn) {
        isKept = isOn;
    }

    public final boolean getRetainInstance() {
        return isKept;
    }

    public void setHasOptionsMenu(boolean hasMenu) {
        this.hasMenu = hasMenu;
        if (activity != null) {
            activity.invalidateOptionsMenu();
        }
    }

    public void setMenuVisibility(boolean isVisible) {
    }

    public void setUserVisibleHint(boolean isVisible) {
    }

    public boolean getUserVisibleHint() {
        return true;
    }

    public void setTargetFragment(Fragment target, int code) {
        this.target = target;
        targetCode = code;
    }

    public final Fragment getTargetFragment() {
        return target;
    }

    public final int getTargetRequestCode() {
        return targetCode;
    }

    public void startActivity(Intent intent) {
        startActivity(intent, null);
    }

    public void startActivity(Intent intent, Bundle options) {
        activity.startActivity(intent, options);
    }

    public void startActivityForResult(Intent intent, int code) {
        startActivityForResult(intent, code, null);
    }

    public void startActivityForResult(Intent intent, int code, Bundle options) {
        activity.startActivityForResult(intent, code < 0 ? code : manager.code(this, code), options);
    }

    public void onActivityResult(int code, int result, Intent data) {
    }

    public final void requestPermissions(String[] permissions, int code) {
        activity.requestPermissions(permissions, code);
    }

    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
    }

    public LayoutInflater onGetLayoutInflater(Bundle saved) {
        return activity.getLayoutInflater();
    }

    public final LayoutInflater getLayoutInflater() {
        return activity.getLayoutInflater();
    }

    public void onInflate(AttributeSet attributes, Bundle saved) {
    }

    public void onInflate(Context context, AttributeSet attributes, Bundle saved) {
        onInflate(activity, attributes, saved);
    }

    public void onInflate(Activity activity, AttributeSet attributes, Bundle saved) {
        onInflate(attributes, saved);
    }

    public void onAttachFragment(Fragment child) {
    }

    public void onAttach(Context context) {
        onAttach(activity);
    }

    public void onAttach(Activity activity) {
    }

    public void onCreate(Bundle saved) {
    }

    public View onCreateView(LayoutInflater inflater, ViewGroup container, Bundle saved) {
        return null;
    }

    public void onViewCreated(View view, Bundle saved) {
    }

    public View getView() {
        return view;
    }

    public void onActivityCreated(Bundle saved) {
    }

    public void onViewStateRestored(Bundle saved) {
    }

    public void onStart() {
    }

    public void onResume() {
    }

    public void onSaveInstanceState(Bundle state) {
    }

    public void onPause() {
    }

    public void onStop() {
    }

    public void onDestroyView() {
    }

    public void onDestroy() {
    }

    public void onDetach() {
    }

    public void onHiddenChanged(boolean isHidden) {
    }

    @Override
    public void onConfigurationChanged(Configuration configuration) {
    }

    @Override
    public void onLowMemory() {
    }

    @Override
    public void onTrimMemory(int level) {
    }

    public void onCreateOptionsMenu(Menu menu, MenuInflater inflater) {
    }

    public void onPrepareOptionsMenu(Menu menu) {
    }

    public void onDestroyOptionsMenu() {
    }

    public boolean onOptionsItemSelected(MenuItem item) {
        return false;
    }

    @Override
    public void onCreateContextMenu(ContextMenu menu, View view, ContextMenu.ContextMenuInfo info) {
        activity.onCreateContextMenu(menu, view, info);
    }

    public void registerForContextMenu(View view) {
        view.setOnCreateContextMenuListener(this);
    }

    public void unregisterForContextMenu(View view) {
        view.setOnCreateContextMenuListener(null);
    }

    public boolean onContextItemSelected(MenuItem item) {
        return false;
    }
}
