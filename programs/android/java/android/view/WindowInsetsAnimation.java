package android.view;

import java.util.List;

public final class WindowInsetsAnimation {
    public static final class Bounds {
    }

    public abstract static class Callback {
        public static final int DISPATCH_MODE_STOP = 0;
        public static final int DISPATCH_MODE_CONTINUE_ON_SUBTREE = 1;
        private final int mode;

        public Callback(int mode) {
            this.mode = mode;
        }

        public final int getDispatchMode() {
            return mode;
        }

        public void onPrepare(WindowInsetsAnimation animation) {
        }

        public Bounds onStart(WindowInsetsAnimation animation, Bounds bounds) {
            return bounds;
        }

        public abstract WindowInsets onProgress(WindowInsets insets, List<WindowInsetsAnimation> running);

        public void onEnd(WindowInsetsAnimation animation) {
        }
    }

    public int getTypeMask() {
        return 0;
    }
}
