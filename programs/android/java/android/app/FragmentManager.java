package android.app;

import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.content.res.TypedArray;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.AttributeSet;
import android.util.SparseArray;
import android.view.Menu;
import android.view.MenuInflater;
import android.view.MenuItem;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import java.util.ArrayList;
import java.util.List;

/** Knows all fragments of a screen and brings them to life together with it. */
@Deprecated
public class FragmentManager {
    public static final int POP_BACK_STACK_INCLUSIVE = 1;

    public interface OnBackStackChangedListener {
        void onBackStackChanged();
    }

    public interface BackStackEntry {
        int getId();

        String getName();
    }

    public abstract static class FragmentLifecycleCallbacks {
    }

    private final Activity activity;
    final List<Fragment> added = new ArrayList<>();
    private final List<Fragment> all = new ArrayList<>();
    private final List<FragmentTransaction> waiting = new ArrayList<>();
    private final List<FragmentTransaction> back = new ArrayList<>();
    private final List<OnBackStackChangedListener> listeners = new ArrayList<>();
    private final SparseArray<Object[]> codes = new SparseArray<>();
    private final Handler handler = new Handler(Looper.getMainLooper());
    private int nextCode = 0x10000;
    private int state;
    Fragment owner;

    FragmentManager(Activity activity) {
        this.activity = activity;
    }

    public FragmentTransaction beginTransaction() {
        return new FragmentTransaction(this);
    }

    int commit(FragmentTransaction what) {
        waiting.add(what);
        handler.post(this::executePendingTransactions);
        return back.size();
    }

    public boolean executePendingTransactions() {
        boolean isAny = false;
        while (!waiting.isEmpty()) {
            FragmentTransaction each = waiting.remove(0);
            each.run();
            if (each.isKept) {
                back.add(each);
                tellBack();
            }
            isAny = true;
        }
        return isAny;
    }

    private void tellBack() {
        for (OnBackStackChangedListener listener : new ArrayList<>(listeners)) {
            listener.onBackStackChanged();
        }
    }

    void change(int kind, Fragment fragment, boolean isKept) {
        switch (kind) {
            case FragmentTransaction.ADD:
                fragment.manager = this;
                fragment.isAdded = true;
                fragment.isRemoving = false;
                added.add(fragment);
                if (!all.contains(fragment)) {
                    all.add(fragment);
                }
                move(fragment, state);
                break;
            case FragmentTransaction.REMOVE:
                added.remove(fragment);
                fragment.isAdded = false;
                fragment.isRemoving = true;
                move(fragment, isKept ? Fragment.CREATED : Fragment.NOTHING);
                if (!isKept) {
                    all.remove(fragment);
                }
                break;
            case FragmentTransaction.HIDE:
            case FragmentTransaction.SHOW:
                fragment.isHidden = kind == FragmentTransaction.HIDE;
                if (fragment.view != null) {
                    fragment.view.setVisibility(fragment.isHidden ? View.GONE : View.VISIBLE);
                }
                fragment.onHiddenChanged(fragment.isHidden);
                break;
            default:
                fragment.isDetached = kind == FragmentTransaction.DETACH;
                move(fragment, fragment.isDetached ? Fragment.CREATED : state);
        }
        if (fragment.hasMenu) {
            activity.invalidateOptionsMenu();
        }
    }

    void moveTo(int state) {
        this.state = state;
        executePendingTransactions();
        for (Fragment fragment : new ArrayList<>(all)) {
            boolean isWhole = fragment.isAdded && !fragment.isDetached;
            move(fragment, isWhole ? state : Math.min(state, Fragment.CREATED));
        }
    }

    private void move(Fragment fragment, int wanted) {
        while (fragment.state < wanted) {
            up(fragment);
        }
        while (fragment.state > wanted) {
            down(fragment);
        }
    }

    private void up(Fragment fragment) {
        fragment.state++;
        switch (fragment.state) {
            case Fragment.CREATED:
                fragment.activity = activity;
                fragment.manager = this;
                fragment.onAttach((Context) activity);
                activity.onAttachFragment(fragment);
                fragment.onCreate(fragment.saved);
                break;
            case Fragment.CREATED_VIEW:
                makeView(fragment);
                fragment.onActivityCreated(fragment.saved);
                if (fragment.view != null && fragment.savedViews != null) {
                    fragment.view.restoreHierarchyState(fragment.savedViews);
                    fragment.savedViews = null;
                }
                fragment.onViewStateRestored(fragment.saved);
                break;
            case Fragment.STARTED:
                fragment.onStart();
                break;
            default:
                fragment.onResume();
                fragment.saved = null;
        }
        if (fragment.children != null) {
            fragment.children.moveTo(fragment.state);
        }
    }

    private void makeView(Fragment fragment) {
        if (fragment.view != null) {
            return;
        }
        if (fragment.containerId != 0) {
            fragment.container = owner != null && owner.view != null ? owner.view.findViewById(fragment.containerId)
                    : activity.findViewById(fragment.containerId);
            if (fragment.container == null) {
                throw new IllegalArgumentException("No view found for id 0x" + Integer.toHexString(
                        fragment.containerId) + " for fragment " + fragment);
            }
        }
        fragment.view = fragment.onCreateView(fragment.onGetLayoutInflater(fragment.saved), fragment.container,
                fragment.saved);
        if (fragment.view != null) {
            if (fragment.container != null) {
                fragment.container.addView(fragment.view);
            }
            if (fragment.isHidden) {
                fragment.view.setVisibility(View.GONE);
            }
            fragment.onViewCreated(fragment.view, fragment.saved);
        }
    }

    private void down(Fragment fragment) {
        fragment.state--;
        if (fragment.children != null) {
            fragment.children.moveTo(fragment.state);
        }
        switch (fragment.state) {
            case Fragment.STARTED:
                fragment.onPause();
                break;
            case Fragment.CREATED_VIEW:
                fragment.onStop();
                break;
            case Fragment.CREATED:
                if (fragment.view != null) {
                    fragment.savedViews = new SparseArray<>();
                    fragment.view.saveHierarchyState(fragment.savedViews);
                }
                fragment.onDestroyView();
                if (fragment.container != null && fragment.view != null) {
                    fragment.container.removeView(fragment.view);
                }
                fragment.view = null;
                fragment.container = null;
                break;
            default:
                fragment.onDestroy();
                fragment.onDetach();
                fragment.activity = null;
        }
    }

    /** Makes the view of a fragment that is written in a layout. */
    View inflate(View parent, Context context, AttributeSet attributes) {
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.id,
            android.R.attr.tag, android.R.attr.name});
        String name = attributes.getAttributeValue(null, "class");
        name = name == null ? values.getString(2) : name;
        int id = values.getResourceId(0, View.NO_ID);
        String tag = values.getString(1);
        values.recycle();
        if (name == null) {
            return null;
        }
        try {
            if (!Fragment.class.isAssignableFrom(Class.forName(name))) {
                return null;
            }
        } catch (ClassNotFoundException error) {
            return null;
        }
        Fragment fragment = id != View.NO_ID ? findFragmentById(id) : findFragmentByTag(tag);
        if (fragment == null) {
            fragment = Fragment.instantiate(context, name);
            fragment.id = id;
            fragment.tag = tag;
            fragment.isInLayout = true;
            fragment.activity = activity;
            fragment.manager = this;
            fragment.isAdded = true;
            added.add(fragment);
            all.add(fragment);
            fragment.onInflate((Context) activity, attributes, fragment.saved);
        }
        move(fragment, Math.max(state, Fragment.CREATED));
        makeView(fragment);
        View view = fragment.view;
        if (view == null) {
            view = new FrameLayout(context);
        }
        if (view.getId() == View.NO_ID && id != View.NO_ID) {
            view.setId(id);
        }
        return view;
    }

    public Fragment findFragmentById(int id) {
        for (int i = all.size() - 1; i >= 0; i--) {
            if (all.get(i).id == id && (all.get(i).isAdded || !back.isEmpty())) {
                return all.get(i);
            }
        }
        return null;
    }

    public Fragment findFragmentByTag(String tag) {
        for (int i = all.size() - 1; i >= 0; i--) {
            if (tag != null && tag.equals(all.get(i).tag)) {
                return all.get(i);
            }
        }
        return null;
    }

    public List<Fragment> getFragments() {
        return new ArrayList<>(added);
    }

    public Fragment getPrimaryNavigationFragment() {
        return null;
    }

    public boolean isDestroyed() {
        return activity.isDestroyed();
    }

    public boolean isStateSaved() {
        return false;
    }

    public void invalidateOptionsMenu() {
        activity.invalidateOptionsMenu();
    }

    // ---- Going back ----

    public void popBackStack() {
        handler.post(this::popBackStackImmediate);
    }

    public void popBackStack(String name, int flags) {
        handler.post(() -> popBackStackImmediate(name, flags));
    }

    public boolean popBackStackImmediate() {
        executePendingTransactions();
        if (back.isEmpty()) {
            return false;
        }
        back.remove(back.size() - 1).undo();
        tellBack();
        return true;
    }

    public boolean popBackStackImmediate(String name, int flags) {
        executePendingTransactions();
        if (name == null) {
            boolean isAny = popBackStackImmediate();
            while (isAny && (flags & POP_BACK_STACK_INCLUSIVE) != 0 && !back.isEmpty()) {
                popBackStackImmediate();
            }
            return isAny;
        }
        int place = back.size() - 1;
        while (place >= 0 && !name.equals(back.get(place).name)) {
            place--;
        }
        if (place < 0) {
            return false;
        }
        int rest = (flags & POP_BACK_STACK_INCLUSIVE) != 0 ? place : place + 1;
        while (back.size() > rest) {
            popBackStackImmediate();
        }
        return true;
    }

    public int getBackStackEntryCount() {
        return back.size();
    }

    public BackStackEntry getBackStackEntryAt(int index) {
        String name = back.get(index).name;
        return new BackStackEntry() {
            @Override
            public int getId() {
                return index;
            }

            @Override
            public String getName() {
                return name;
            }
        };
    }

    public void addOnBackStackChangedListener(OnBackStackChangedListener listener) {
        listeners.add(listener);
    }

    public void removeOnBackStackChangedListener(OnBackStackChangedListener listener) {
        listeners.remove(listener);
    }

    public void registerFragmentLifecycleCallbacks(FragmentLifecycleCallbacks callback, boolean isDeep) {
    }

    public void unregisterFragmentLifecycleCallbacks(FragmentLifecycleCallbacks callback) {
    }

    // ---- Things that the activity hears ----

    int code(Fragment fragment, int code) {
        codes.put(nextCode, new Object[] {fragment, code});
        return nextCode++;
    }

    boolean result(int code, int result, Intent data) {
        Object[] meant = codes.get(code);
        if (meant == null) {
            return false;
        }
        codes.remove(code);
        ((Fragment) meant[0]).onActivityResult((Integer) meant[1], result, data);
        return true;
    }

    void configure(Configuration configuration) {
        for (Fragment each : getFragments()) {
            each.onConfigurationChanged(configuration);
        }
    }

    void createMenu(Menu menu, MenuInflater inflater) {
        for (Fragment each : getFragments()) {
            if (each.hasMenu && !each.isHidden) {
                each.onCreateOptionsMenu(menu, inflater);
                each.onPrepareOptionsMenu(menu);
            }
        }
    }

    boolean optionsItem(MenuItem item) {
        for (Fragment each : getFragments()) {
            if (each.hasMenu && !each.isHidden && each.onOptionsItemSelected(item)) {
                return true;
            }
        }
        return false;
    }

    boolean contextItem(MenuItem item) {
        for (Fragment each : getFragments()) {
            if (each.onContextItemSelected(item)) {
                return true;
            }
        }
        return false;
    }

    // ---- Keeping them while the screen is built anew ----

    Bundle save() {
        Bundle result = new Bundle();
        ArrayList<Bundle> list = new ArrayList<>();
        for (Fragment each : all) {
            if (!each.isAdded) {
                continue;
            }
            Bundle one = new Bundle();
            Bundle state = new Bundle();
            each.onSaveInstanceState(state);
            one.putString("name", each.getClass().getName());
            one.putInt("id", each.id);
            one.putInt("container", each.containerId);
            one.putString("tag", each.tag);
            one.putBoolean("hidden", each.isHidden);
            one.putBoolean("layout", each.isInLayout);
            one.putBundle("arguments", each.arguments);
            one.putBundle("state", state);
            if (each.view != null) {
                SparseArray<android.os.Parcelable> views = new SparseArray<>();
                each.view.saveHierarchyState(views);
                one.putSparseParcelableArray("views", views);
            }
            list.add(one);
        }
        result.putParcelableArrayList("all", list);
        return result;
    }

    void restore(Bundle saved) {
        ArrayList<Bundle> list = saved == null ? null : saved.getParcelableArrayList("all");
        if (list == null) {
            return;
        }
        for (Bundle one : list) {
            Fragment fragment = Fragment.instantiate(activity, one.getString("name"), one.getBundle("arguments"));
            fragment.id = one.getInt("id");
            fragment.containerId = one.getInt("container");
            fragment.tag = one.getString("tag");
            fragment.isHidden = one.getBoolean("hidden");
            fragment.isInLayout = one.getBoolean("layout");
            fragment.saved = one.getBundle("state");
            fragment.savedViews = one.getSparseParcelableArray("views");
            fragment.manager = this;
            fragment.isAdded = true;
            added.add(fragment);
            all.add(fragment);
        }
    }
}
