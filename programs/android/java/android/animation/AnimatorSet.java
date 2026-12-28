package android.animation;

import android.os.Handler;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Several animators, one after the other or together. */
public final class AnimatorSet extends Animator {
    /** An animator and those that have to begin or end before it starts. */
    private static final class Node {
        final Animator animator;
        final List<Node> with = new ArrayList<>();
        final List<Node> after = new ArrayList<>();
        long wait;
        boolean hasStarted;
        boolean hasEnded;

        Node(Animator animator) {
            this.animator = animator;
        }
    }

    public class Builder {
        private final Node node;

        Builder(Node node) {
            this.node = node;
        }

        public Builder with(Animator other) {
            node(other).with.add(node);
            return this;
        }

        public Builder before(Animator other) {
            node(other).after.add(node);
            return this;
        }

        public Builder after(Animator other) {
            node.after.add(node(other));
            return this;
        }

        public Builder after(long delay) {
            node.wait = delay;
            return this;
        }
    }

    private List<Node> nodes = new ArrayList<>();
    private final Handler handler = android.os.Looper.myLooper() == null ? null : new Handler();
    private long delay;
    private long duration = -1;
    private TimeInterpolator interpolator;
    private boolean isStarted;
    private boolean isEnding;

    private Node node(Animator animator) {
        for (Node node : nodes) {
            if (node.animator == animator) {
                return node;
            }
        }
        Node node = new Node(animator);
        nodes.add(node);
        return node;
    }

    public Builder play(Animator animator) {
        return animator == null ? null : new Builder(node(animator));
    }

    public void playTogether(Animator... animators) {
        for (Animator animator : animators) {
            node(animator);
        }
    }

    public void playTogether(Collection<Animator> animators) {
        for (Animator animator : animators) {
            node(animator);
        }
    }

    public void playSequentially(Animator... animators) {
        playSequentially(java.util.Arrays.asList(animators));
    }

    public void playSequentially(List<Animator> animators) {
        Node last = null;
        for (Animator animator : animators) {
            Node node = node(animator);
            if (last != null) {
                node.after.add(last);
            }
            last = node;
        }
    }

    public ArrayList<Animator> getChildAnimations() {
        ArrayList<Animator> all = new ArrayList<>();
        for (Node node : nodes) {
            all.add(node.animator);
        }
        return all;
    }

    @Override
    public void setTarget(Object target) {
        for (Node node : nodes) {
            node.animator.setTarget(target);
        }
    }

    @Override
    public void setInterpolator(TimeInterpolator interpolator) {
        this.interpolator = interpolator;
    }

    @Override
    public TimeInterpolator getInterpolator() {
        return interpolator;
    }

    @Override
    public long getStartDelay() {
        return delay;
    }

    @Override
    public void setStartDelay(long delay) {
        this.delay = Math.max(0, delay);
    }

    @Override
    public AnimatorSet setDuration(long duration) {
        this.duration = duration;
        return this;
    }

    @Override
    public long getDuration() {
        return duration;
    }

    @Override
    public long getTotalDuration() {
        long most = 0;
        for (Node node : nodes) {
            long end = end(node);
            if (end < 0) {
                return DURATION_INFINITE;
            }
            most = Math.max(most, end);
        }
        return delay + most;
    }

    private static long end(Node node) {
        long begin = 0;
        for (Node before : node.after) {
            long end = end(before);
            if (end < 0) {
                return -1;
            }
            begin = Math.max(begin, end);
        }
        long own = node.animator.getTotalDuration();
        return own < 0 ? -1 : begin + node.wait + own;
    }

    @Override
    public boolean isStarted() {
        return isStarted;
    }

    @Override
    public boolean isRunning() {
        return isStarted;
    }

    @Override
    public void start() {
        if (isStarted) {
            return;
        }
        isStarted = true;
        isEnding = false;
        isPaused = false;
        for (Node node : nodes) {
            node.hasStarted = false;
            node.hasEnded = false;
            if (duration >= 0) {
                node.animator.setDuration(duration);
            }
            if (interpolator != null) {
                node.animator.setInterpolator(interpolator);
            }
        }
        if (delay > 0) {
            handler.postDelayed(this::begin, delay);
        } else {
            begin();
        }
    }

    private void begin() {
        if (isStarted) {
            tellStart(false);
            goOn();
        }
    }

    /** Starts everything that does not wait for something else. */
    private void goOn() {
        boolean isOver = true;
        for (Node node : new ArrayList<>(nodes)) {
            if (!isStarted || isEnding) {
                return;
            }
            if (!node.hasStarted && isFree(node)) {
                node.hasStarted = true;
                if (node.wait > 0) {
                    handler.postDelayed(() -> start(node), node.wait);
                } else {
                    start(node);
                }
            }
        }
        for (Node node : nodes) {
            isOver &= node.hasEnded;
        }
        if (isOver && isStarted) {
            isStarted = false;
            tellEnd(false);
        }
    }

    private static boolean isFree(Node node) {
        for (Node before : node.after) {
            if (!before.hasEnded) {
                return false;
            }
        }
        for (Node other : node.with) {
            if (!other.hasStarted && !isFree(other)) {
                return false;
            }
        }
        return true;
    }

    private void start(Node node) {
        if (!isStarted) {
            return;
        }
        node.animator.addListener(new AnimatorListenerAdapter() {
            @Override
            public void onAnimationEnd(Animator animation) {
                animation.removeListener(this);
                node.hasEnded = true;
                if (!isEnding) {
                    goOn();
                }
            }
        });
        node.animator.start();
    }

    @Override
    public void cancel() {
        if (isStarted) {
            isEnding = true;
            tellCancel();
            for (Node node : new ArrayList<>(nodes)) {
                if (node.hasStarted && !node.hasEnded) {
                    node.animator.cancel();
                }
            }
            isStarted = false;
            tellEnd(false);
        }
    }

    @Override
    public void end() {
        if (!isStarted) {
            isStarted = true;
            tellStart(false);
            for (Node node : nodes) {
                node.hasEnded = false;
            }
        }
        isEnding = true;
        for (Node node : new ArrayList<>(nodes)) {
            if (!node.hasEnded) {
                node.animator.end();
                node.hasEnded = true;
            }
        }
        isStarted = false;
        tellEnd(false);
    }

    @Override
    public void pause() {
        super.pause();
        for (Node node : nodes) {
            node.animator.pause();
        }
    }

    @Override
    public void resume() {
        super.resume();
        for (Node node : nodes) {
            node.animator.resume();
        }
    }

    @Override
    public void reverse() {
        for (Node node : nodes) {
            node.animator.reverse();
        }
    }

    @Override
    public AnimatorSet clone() {
        AnimatorSet copy = (AnimatorSet) super.clone();
        copy.isStarted = false;
        copy.nodes = new ArrayList<>();
        Map<Node, Node> same = new HashMap<>();
        for (Node node : nodes) {
            Node other = new Node(node.animator.clone());
            other.wait = node.wait;
            same.put(node, other);
            copy.nodes.add(other);
        }
        for (Node node : nodes) {
            for (Node each : node.after) {
                same.get(node).after.add(same.get(each));
            }
            for (Node each : node.with) {
                same.get(node).with.add(same.get(each));
            }
        }
        return copy;
    }
}
