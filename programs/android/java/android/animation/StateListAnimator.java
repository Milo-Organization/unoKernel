package android.animation;

import android.util.StateSet;
import android.view.View;
import java.util.ArrayList;
import java.util.List;

public class StateListAnimator {
    private final List<int[]> sets = new ArrayList<>();
    private final List<Animator> animators = new ArrayList<>();
    private Animator running;
    private int current = -1;
    private View target;

    public void addState(int[] states, Animator animator) {
        sets.add(states);
        animators.add(animator);
    }

    public void setTarget(View target) {
        this.target = target;
        for (Animator animator : animators) {
            animator.setTarget(target);
        }
    }

    public void setState(int[] states) {
        int found = -1;
        for (int i = 0; i < sets.size() && found < 0; i++) {
            found = StateSet.stateSetMatches(sets.get(i), states) ? i : -1;
        }
        if (found == current) {
            return;
        }
        if (running != null) {
            running.cancel();
        }
        current = found;
        running = found < 0 ? null : animators.get(found);
        if (running != null && target != null) {
            running.start();
        }
    }

    public void jumpToCurrentState() {
        if (running != null) {
            running.end();
        }
    }
}
