package android.app;

import android.view.View;
import java.util.ArrayList;
import java.util.List;

@Deprecated
public class FragmentTransaction {
    public static final int TRANSIT_ENTER_MASK = 0x1000;
    public static final int TRANSIT_EXIT_MASK = 0x2000;
    public static final int TRANSIT_UNSET = -1;
    public static final int TRANSIT_NONE = 0;
    public static final int TRANSIT_FRAGMENT_OPEN = 1 | TRANSIT_ENTER_MASK;
    public static final int TRANSIT_FRAGMENT_CLOSE = 2 | TRANSIT_EXIT_MASK;
    public static final int TRANSIT_FRAGMENT_FADE = 3 | TRANSIT_ENTER_MASK;
    static final int ADD = 0;
    static final int REMOVE = 1;
    static final int HIDE = 2;
    static final int SHOW = 3;
    static final int DETACH = 4;
    static final int ATTACH = 5;

    /** One change, and how to undo it. */
    static final class Step {
        final int kind;
        final Fragment fragment;

        Step(int kind, Fragment fragment) {
            this.kind = kind;
            this.fragment = fragment;
        }
    }

    final List<Step> steps = new ArrayList<>();
    private final FragmentManager manager;
    private final List<Runnable> later = new ArrayList<>();
    private final List<Object[]> replaced = new ArrayList<>();
    boolean isKept;
    String name;

    FragmentTransaction(FragmentManager manager) {
        this.manager = manager;
    }

    private FragmentTransaction step(int kind, Fragment fragment) {
        steps.add(new Step(kind, fragment));
        return this;
    }

    public FragmentTransaction add(Fragment fragment, String tag) {
        return add(0, fragment, tag);
    }

    public FragmentTransaction add(int container, Fragment fragment) {
        return add(container, fragment, null);
    }

    public FragmentTransaction add(int container, Fragment fragment, String tag) {
        fragment.containerId = container;
        fragment.id = container;
        fragment.tag = tag;
        return step(ADD, fragment);
    }

    public FragmentTransaction replace(int container, Fragment fragment) {
        return replace(container, fragment, null);
    }

    public FragmentTransaction replace(int container, Fragment fragment, String tag) {
        replaced.add(new Object[] {steps.size(), container, fragment});
        return add(container, fragment, tag);
    }

    public FragmentTransaction remove(Fragment fragment) {
        return step(REMOVE, fragment);
    }

    public FragmentTransaction hide(Fragment fragment) {
        return step(HIDE, fragment);
    }

    public FragmentTransaction show(Fragment fragment) {
        return step(SHOW, fragment);
    }

    public FragmentTransaction detach(Fragment fragment) {
        return step(DETACH, fragment);
    }

    public FragmentTransaction attach(Fragment fragment) {
        return step(ATTACH, fragment);
    }

    public boolean isEmpty() {
        return steps.isEmpty();
    }

    public FragmentTransaction setPrimaryNavigationFragment(Fragment fragment) {
        return this;
    }

    public FragmentTransaction setCustomAnimations(int in, int out) {
        return this;
    }

    public FragmentTransaction setCustomAnimations(int in, int out, int backIn, int backOut) {
        return this;
    }

    public FragmentTransaction addSharedElement(View view, String name) {
        return this;
    }

    public FragmentTransaction setTransition(int kind) {
        return this;
    }

    public FragmentTransaction setTransitionStyle(int style) {
        return this;
    }

    public FragmentTransaction addToBackStack(String name) {
        isKept = true;
        this.name = name;
        return this;
    }

    public boolean isAddToBackStackAllowed() {
        return true;
    }

    public FragmentTransaction disallowAddToBackStack() {
        return this;
    }

    public FragmentTransaction setBreadCrumbTitle(CharSequence title) {
        return this;
    }

    public FragmentTransaction setReorderingAllowed(boolean isAllowed) {
        return this;
    }

    public FragmentTransaction runOnCommit(Runnable what) {
        later.add(what);
        return this;
    }

    public int commit() {
        return manager.commit(this);
    }

    public int commitAllowingStateLoss() {
        return manager.commit(this);
    }

    public void commitNow() {
        manager.commit(this);
        manager.executePendingTransactions();
    }

    public void commitNowAllowingStateLoss() {
        commitNow();
    }

    /** Does all changes. What a replaced fragment was is only known now. */
    void run() {
        for (int i = replaced.size() - 1; i >= 0; i--) {
            Object[] each = replaced.get(i);
            for (Fragment old : new ArrayList<>(manager.added)) {
                if (old.containerId == (Integer) each[1] && old != each[2]) {
                    steps.add((Integer) each[0], new Step(REMOVE, old));
                }
            }
        }
        replaced.clear();
        for (Step step : steps) {
            manager.change(step.kind, step.fragment, isKept);
        }
        for (Runnable each : later) {
            each.run();
        }
    }

    void undo() {
        for (int i = steps.size() - 1; i >= 0; i--) {
            Step step = steps.get(i);
            manager.change(step.kind ^ 1, step.fragment, false);
        }
    }
}
