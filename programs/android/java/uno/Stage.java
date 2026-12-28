package uno;

import android.content.res.Configuration;
import android.content.res.Resources;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.os.Handler;
import android.os.Looper;
import android.os.MessageQueue;
import android.os.SystemClock;
import android.util.DisplayMetrics;
import android.view.Choreographer;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewRoot;
import android.view.WindowManager;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;
import java.util.Locale;

/**
 * The window of the app with everything in it.
 *
 * All screens, dialogs and menus of the app are layers that are drawn into the same picture. The mouse and the
 * keyboard go to the layer they are meant for.
 */
public final class Stage implements MessageQueue.Source {
    private static final Stage ONE = new Stage();
    private static final int LEFT = 1;
    private static final int RIGHT = 2;
    private static final long REST_BEFORE_TOOLTIP = 700;

    /** Something that waits for the next picture. */
    private static final class Waiting {
        final Runnable what;
        final Choreographer.FrameCallback callback;

        Waiting(Runnable what, Choreographer.FrameCallback callback) {
            this.what = what;
            this.callback = callback;
        }
    }

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final List<ViewRoot> roots = new ArrayList<>();
    private final List<Waiting> waiting = new ArrayList<>();
    private final ArrayDeque<int[]> events = new ArrayDeque<>();
    private final Rect dirty = new Rect();
    private final Runnable frame = this::frame;
    private int width;
    private int height;
    private Bitmap picture;
    private int seed;
    private boolean isDark;
    private boolean isActive = true;
    private boolean isInTouchMode = true;
    private long drawingTime;

    private float mouseX = -1;
    private float mouseY = -1;
    private int buttons;
    private int held;
    private ViewRoot touched;
    private ViewRoot hovered;
    private View explained;
    private final Runnable explain = this::explain;
    private final int[] pressedAt = new int[0x200];
    private final long[] pressedSince = new long[0x200];

    private Stage() {
        Arrays.fill(pressedAt, -1);
    }

    public static Stage get() {
        return ONE;
    }

    boolean open(String title, boolean isWide) {
        int[] room = Screen.room();
        width = Math.min(isWide ? 900 : 420, room[0]);
        height = Math.min(isWide ? 560 : 760, room[1]);
        if (!Screen.open(title, width, height)) {
            return false;
        }
        int[] look = Screen.look();
        seed = look[0];
        isDark = look[1] != 0;
        width = look[2];
        height = look[3];
        picture = Bitmap.createScreen(width, height);
        describe();
        Looper.getMainLooper().getQueue().setSource(this);
        return true;
    }

    /** Tells the resources how big the window is and which colors the desktop has. */
    private Configuration describe() {
        Locale locale = Locale.getDefault();
        Packed.device(width, height, 160, isDark, seed, locale.getLanguage(), locale.getCountry(),
                android.os.Build.VERSION.SDK_INT);
        Configuration now = new Configuration(Resources.getSystem().getConfiguration());
        now.screenWidthDp = width;
        now.screenHeightDp = height;
        now.smallestScreenWidthDp = Math.min(width, height);
        now.orientation = width > height ? Configuration.ORIENTATION_LANDSCAPE : Configuration.ORIENTATION_PORTRAIT;
        now.uiMode = Configuration.UI_MODE_TYPE_NORMAL | (isDark ? Configuration.UI_MODE_NIGHT_YES
                : Configuration.UI_MODE_NIGHT_NO);
        now.densityDpi = 160;
        now.fontScale = 1;
        now.keyboard = Configuration.KEYBOARD_QWERTY;
        now.hardKeyboardHidden = Configuration.HARDKEYBOARDHIDDEN_NO;
        DisplayMetrics metrics = new DisplayMetrics();
        metrics.setToDefaults();
        metrics.widthPixels = width;
        metrics.heightPixels = height;
        metrics.density = 1;
        metrics.scaledDensity = 1;
        metrics.densityDpi = 160;
        metrics.xdpi = 160;
        metrics.ydpi = 160;
        Resources.getSystem().updateConfiguration(now, metrics);
        return now;
    }

    public int width() {
        return width;
    }

    public int height() {
        return height;
    }

    public long drawingTime() {
        return drawingTime;
    }

    public boolean isInTouchMode() {
        return isInTouchMode;
    }

    /** Whether the user works with the mouse, not with the keyboard. */
    public void setTouchMode(boolean isOn) {
        if (isInTouchMode != isOn) {
            isInTouchMode = isOn;
            for (ViewRoot root : new ArrayList<>(roots)) {
                root.tellTouchMode(isOn);
            }
        }
    }

    /** Makes the window wide or high, for apps that want one of them. */
    public void turn(boolean isWide) {
        if (isWide != width > height) {
            Screen.resize(height, width);
        }
    }

    // ---- Layers ----

    private static int level(ViewRoot root) {
        return root.params().type >= WindowManager.LayoutParams.FIRST_SYSTEM_WINDOW ? 1 : 0;
    }

    public ViewRoot add(Object owner, View view, WindowManager.LayoutParams params) {
        ViewRoot root = new ViewRoot(this, owner, view, params);
        int place = roots.size();
        while (place > 0 && level(roots.get(place - 1)) > level(root)) {
            place--;
        }
        if (params.type == WindowManager.LayoutParams.TYPE_BASE_APPLICATION) {
            // Dialogs can be there before the screen that they belong to.
            while (place > 0 && owner != null && roots.get(place - 1).owner() == owner) {
                place--;
            }
        }
        roots.add(place, root);
        root.requestLayout();
        return root;
    }

    public ViewRoot find(View view) {
        for (ViewRoot root : roots) {
            if (root.view() == view) {
                return root;
            }
        }
        return null;
    }

    public void remove(ViewRoot root) {
        if (roots.remove(root)) {
            root.setFocused(false);
            if (touched == root) {
                touched = null;
            }
            if (hovered == root) {
                hovered = null;
            }
            root.close();
            plan();
        }
    }

    public void removeAll(Object owner) {
        for (ViewRoot root : new ArrayList<>(roots)) {
            if (root.owner() == owner) {
                remove(root);
            }
        }
    }

    public void setShown(Object owner, boolean isShown) {
        for (ViewRoot root : new ArrayList<>(roots)) {
            if (root.owner() == owner) {
                root.setShown(isShown);
            }
        }
    }

    /** Puts everything of an activity over all others. */
    public void raise(Object owner) {
        List<ViewRoot> own = new ArrayList<>();
        for (ViewRoot root : roots) {
            if (root.owner() == owner) {
                own.add(root);
            }
        }
        roots.removeAll(own);
        int place = roots.size();
        while (place > 0 && level(roots.get(place - 1)) > 0) {
            place--;
        }
        roots.addAll(place, own);
        damage(new Rect(0, 0, width, height));
    }

    private ViewRoot highestForKeys() {
        for (int i = roots.size() - 1; i >= 0; i--) {
            if (roots.get(i).takesKeys()) {
                return roots.get(i);
            }
        }
        return null;
    }

    private void settleFocus() {
        ViewRoot highest = isActive ? highestForKeys() : null;
        for (ViewRoot root : new ArrayList<>(roots)) {
            if (root != highest) {
                root.setFocused(false);
            }
        }
        if (highest != null) {
            highest.setFocused(true);
        }
    }

    /** The view that gets the keys. */
    public View focused() {
        ViewRoot root = highestForKeys();
        return root == null ? null : root.view().findFocus();
    }

    // ---- Drawing ----

    public void plan() {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            Choreographer.getInstance().postLast(frame);
        } else {
            handler.post(this::plan);
        }
    }

    public void nextFrame(Runnable what, long delay) {
        if (Looper.myLooper() != Looper.getMainLooper()) {
            handler.post(() -> nextFrame(what, delay));
            return;
        }
        Waiting[] entry = new Waiting[1];
        Choreographer.FrameCallback callback = time -> {
            waiting.remove(entry[0]);
            what.run();
        };
        entry[0] = new Waiting(what, callback);
        waiting.add(entry[0]);
        Choreographer.getInstance().postFrameCallbackDelayed(callback, delay);
    }

    public void forget(Runnable what) {
        if (Looper.myLooper() != Looper.getMainLooper()) {
            return;
        }
        for (Waiting each : new ArrayList<>(waiting)) {
            if (each.what == what) {
                waiting.remove(each);
                Choreographer.getInstance().removeFrameCallback(each.callback);
            }
        }
    }

    /** Takes everything off the window without asking anyone. */
    void clear() {
        roots.clear();
        damage(0, 0, width, height);
    }

    public void damage(Rect area) {
        damage(area.left, area.top, area.right, area.bottom);
    }

    public void damage(int left, int top, int right, int bottom) {
        left = Math.max(0, left);
        top = Math.max(0, top);
        right = Math.min(width, right);
        bottom = Math.min(height, bottom);
        if (left < right && top < bottom) {
            dirty.union(left, top, right, bottom);
            plan();
        }
    }

    private void frame() {
        drawingTime = SystemClock.uptimeMillis();
        for (ViewRoot root : new ArrayList<>(roots)) {
            root.layout();
        }
        settleFocus();
        if (dirty.isEmpty()) {
            return;
        }
        for (ViewRoot root : new ArrayList<>(roots)) {
            if (root.waitsWithDrawing()) {
                plan();
                return;
            }
        }
        Rect area = new Rect(dirty);
        dirty.setEmpty();
        Canvas canvas = new Canvas(picture);
        canvas.clipRect(area);
        int first = 0;
        for (int i = roots.size() - 1; i > 0; i--) {
            if (roots.get(i).coversAll()) {
                first = i;
                break;
            }
        }
        canvas.drawColor(isDark ? 0xFF000000 : 0xFFFFFFFF);
        for (ViewRoot root : new ArrayList<>(roots.subList(first, roots.size()))) {
            if (root.isShown()) {
                if (root.dim() > 0) {
                    canvas.drawColor((int) (root.dim() * 255) << 24);
                }
                root.draw(canvas);
            }
        }
        Screen.show(picture.screenPixels(), width, area.left, area.top, area.right, area.bottom);
    }

    // ---- What happens in the window ----

    @Override
    public void wake() {
        Screen.wake();
    }

    @Override
    public void await(long milliseconds) {
        int[] event = events.isEmpty() ? Screen.next(milliseconds) : events.poll();
        if (event == null) {
            return;
        }
        // Many moves of the mouse in a row are one.
        while (event[0] == Screen.MOUSE) {
            int[] next = events.isEmpty() ? Screen.next(0) : events.poll();
            if (next == null) {
                break;
            }
            if (next[0] != Screen.MOUSE || next[3] != event[3] || event[3] != buttons) {
                events.addFirst(next);
                break;
            }
            event = next;
        }
        handle(event);
    }

    private void handle(int[] event) {
        switch (event[0]) {
            case Screen.KEY:
                key(event[1], event[2] != 0, event[3], event[4]);
                break;
            case Screen.MOUSE:
                mouse(event[1], event[2], event[3]);
                break;
            case Screen.WHEEL:
                stopExplaining();
                ViewRoot below = below(mouseX, mouseY, false);
                if (below != null) {
                    below.wheel(mouseX, mouseY, -event[1], held);
                }
                break;
            case Screen.RESIZE:
                if (event[1] != width || event[2] != height) {
                    width = Math.max(1, event[1]);
                    height = Math.max(1, event[2]);
                    Screen.resize(width, height);
                    picture = Bitmap.createScreen(width, height);
                    change(false);
                }
                break;
            case Screen.FOCUS:
                isActive = event[1] != 0;
                Arrays.fill(pressedAt, -1);
                settleFocus();
                App.get().focus(isActive);
                break;
            case Screen.CLOSE:
                App.get().close();
                break;
            case Screen.LOOK:
                if (seed != event[1] || isDark != (event[2] != 0)) {
                    seed = event[1];
                    isDark = event[2] != 0;
                    change(true);
                }
                break;
            default:
        }
    }

    private void change(boolean isOtherLook) {
        Configuration now = describe();
        App.get().configure(now, isOtherLook);
        for (ViewRoot root : new ArrayList<>(roots)) {
            root.view().dispatchConfigurationChanged(now);
            root.resize();
        }
        dirty.setEmpty();
        damage(0, 0, width, height);
    }

    private void key(int key, boolean isPressed, int bits, int letter) {
        stopExplaining();
        held = Keys.held(bits);
        int code = Keys.code(key);
        long now = SystemClock.uptimeMillis();
        int place = key & 0x1FF;
        if (isPressed) {
            pressedAt[place]++;
            if (pressedAt[place] == 0) {
                pressedSince[place] = now;
            }
        }
        int count = isPressed ? pressedAt[place] : 0;
        if (!isPressed) {
            pressedAt[place] = -1;
        }
        boolean isAlt = (held & KeyEvent.META_ALT_ON) != 0;
        if (code == KeyEvent.KEYCODE_ESCAPE || code == KeyEvent.KEYCODE_DPAD_LEFT && isAlt) {
            code = KeyEvent.KEYCODE_BACK;
        }
        KeyEvent event = KeyEvent.of(pressedSince[place], now, isPressed, code, count, held, key, letter);
        settleFocus();
        ViewRoot root = highestForKeys();
        if (root != null) {
            root.key(event);
        }
    }

    /** The highest layer below the mouse. Nothing if a dialog keeps the mouse from the others. */
    private ViewRoot below(float x, float y, boolean tells) {
        for (int i = roots.size() - 1; i >= 0; i--) {
            ViewRoot root = roots.get(i);
            if (!root.takesMouse()) {
                continue;
            }
            if (root.contains(x, y)) {
                return root;
            }
            if (root.isModal()) {
                // It hears that the mouse went down outside, and may close then.
                return tells ? root : null;
            }
            if (tells) {
                root.touchOutside(x, y);
            }
        }
        return null;
    }

    private void mouse(int x, int y, int now) {
        mouseX = x;
        mouseY = y;
        int before = buttons;
        buttons = now;
        boolean isLeft = (now & LEFT) != 0;
        boolean wasLeft = (before & LEFT) != 0;
        if (isLeft && !wasLeft) {
            stopExplaining();
            hover(null);
            setTouchMode(true);
            touched = below(x, y, true);
            if (touched != null) {
                touched.touch(MotionEvent.ACTION_DOWN, x, y, held, MotionEvent.BUTTON_PRIMARY);
            }
        } else if (isLeft && touched != null) {
            touched.touch(MotionEvent.ACTION_MOVE, x, y, held, MotionEvent.BUTTON_PRIMARY);
        } else if (wasLeft && !isLeft) {
            ViewRoot root = touched;
            touched = null;
            if (root != null) {
                root.touch(MotionEvent.ACTION_UP, x, y, held, 0);
            }
        }
        if ((now & RIGHT) != 0 && (before & RIGHT) == 0 && !isLeft) {
            stopExplaining();
            setTouchMode(true);
            ViewRoot root = below(x, y, true);
            if (root != null) {
                root.ask(x, y);
            }
        }
        if (now == 0) {
            hover(below(x, y, false));
        }
    }

    private void hover(ViewRoot root) {
        if (hovered != null && hovered != root) {
            hovered.hover(-1, -1, held);
        }
        hovered = root;
        if (root != null) {
            root.hover(mouseX, mouseY, held);
        }
        View view = root == null ? null : root.explained();
        if (view != explained) {
            stopExplaining();
            explained = view;
        }
        handler.removeCallbacks(explain);
        if (view != null) {
            handler.postDelayed(explain, REST_BEFORE_TOOLTIP);
        }
    }

    private void explain() {
        if (hovered != null && explained != null && explained.isShown()) {
            hovered.showTooltip(explained, explained.getTooltipText());
        }
    }

    private void stopExplaining() {
        handler.removeCallbacks(explain);
        for (ViewRoot root : new ArrayList<>(roots)) {
            root.hideTooltip();
        }
    }

    // ---- The clipboard ----

    /** The text in the clipboard. The desktop needs a moment to send it. */
    public static String copied() {
        if (Looper.myLooper() != Looper.getMainLooper()) {
            return Screen.copied();
        }
        Screen.paste();
        long end = SystemClock.uptimeMillis() + 500;
        Collection<int[]> others = new ArrayList<>();
        for (long rest = 500; rest > 0; rest = end - SystemClock.uptimeMillis()) {
            int[] event = Screen.next(rest);
            if (event != null && event[0] == Screen.COPIED) {
                break;
            }
            if (event != null && event[0] != Screen.WOKEN) {
                others.add(event);
            }
        }
        ONE.events.addAll(others);
        return Screen.copied();
    }
}
