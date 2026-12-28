package android.widget;

import android.content.Context;
import android.graphics.PixelFormat;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.view.LayoutInflater;
import android.view.View;
import android.view.WindowManager;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;

/** A short message that goes away on its own. */
public class Toast {
    public static final int LENGTH_SHORT = 0;
    public static final int LENGTH_LONG = 1;
    private static final ArrayDeque<Toast> WAITING = new ArrayDeque<>();
    private static Toast now;

    /** Hears when the message comes and goes. */
    public abstract static class Callback {
        public void onToastShown() {
        }

        public void onToastHidden() {
        }
    }

    private final Context context;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final List<Callback> callbacks = new ArrayList<>();
    private View view;
    private CharSequence text;
    private int duration;
    private int gravity = Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL;
    private int x;
    private int y = 56;
    private float marginX;
    private float marginY;
    private final Runnable end = this::end;

    public Toast(Context context) {
        this.context = context;
    }

    public static Toast makeText(Context context, CharSequence text, int duration) {
        Toast toast = new Toast(context);
        toast.text = text;
        toast.duration = duration;
        return toast;
    }

    public static Toast makeText(Context context, int id, int duration) {
        return makeText(context, context.getResources().getText(id), duration);
    }

    public void show() {
        if (view == null && text == null) {
            throw new RuntimeException("setView must have been called");
        }
        handler.post(() -> {
            if (now == this) {
                handler.removeCallbacks(end);
                handler.postDelayed(end, time());
                return;
            }
            if (!WAITING.contains(this)) {
                WAITING.add(this);
            }
            if (now == null) {
                next();
            } else if (now.view == null || now.text != null) {
                // Nobody wants to wait for a message that is already old.
                now.end();
            }
        });
    }

    private long time() {
        return duration == LENGTH_LONG ? 3500 : duration == LENGTH_SHORT ? 2000 : duration;
    }

    private View shown;

    private static void next() {
        now = WAITING.poll();
        if (now != null) {
            now.begin();
        }
    }

    private void begin() {
        shown = view;
        if (shown == null) {
            shown = LayoutInflater.from(context).inflate(uno.R.layout.look_toast, null);
            ((TextView) shown.findViewById(android.R.id.message)).setText(text);
        }
        WindowManager.LayoutParams params = new WindowManager.LayoutParams(WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.WRAP_CONTENT, x, y, WindowManager.LayoutParams.TYPE_TOAST,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE,
                PixelFormat.TRANSLUCENT);
        params.gravity = gravity;
        params.horizontalMargin = marginX;
        params.verticalMargin = marginY;
        ((WindowManager) context.getApplicationContext().getSystemService(Context.WINDOW_SERVICE)).addView(shown,
                params);
        for (Callback callback : new ArrayList<>(callbacks)) {
            callback.onToastShown();
        }
        handler.postDelayed(end, time());
    }

    private void end() {
        handler.removeCallbacks(end);
        if (now != this) {
            return;
        }
        ((WindowManager) context.getApplicationContext().getSystemService(Context.WINDOW_SERVICE)).removeView(shown);
        shown = null;
        for (Callback callback : new ArrayList<>(callbacks)) {
            callback.onToastHidden();
        }
        next();
    }

    public void cancel() {
        handler.post(() -> {
            WAITING.remove(this);
            if (now == this) {
                end();
            }
        });
    }

    public void setText(CharSequence text) {
        this.text = text;
        if (now == this && shown != null && view == null) {
            ((TextView) shown.findViewById(android.R.id.message)).setText(text);
        }
    }

    public void setText(int id) {
        setText(context.getText(id));
    }

    public void setView(View view) {
        this.view = view;
    }

    public View getView() {
        return view;
    }

    public void setDuration(int duration) {
        this.duration = duration;
    }

    public int getDuration() {
        return duration;
    }

    public void setGravity(int gravity, int x, int y) {
        this.gravity = gravity;
        this.x = x;
        this.y = y;
    }

    public int getGravity() {
        return gravity;
    }

    public int getXOffset() {
        return x;
    }

    public int getYOffset() {
        return y;
    }

    public void setMargin(float horizontal, float vertical) {
        marginX = horizontal;
        marginY = vertical;
    }

    public float getHorizontalMargin() {
        return marginX;
    }

    public float getVerticalMargin() {
        return marginY;
    }

    public void addCallback(Callback callback) {
        callbacks.add(callback);
    }

    public void removeCallback(Callback callback) {
        callbacks.remove(callback);
    }
}

