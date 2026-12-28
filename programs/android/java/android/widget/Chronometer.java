package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.os.SystemClock;
import android.text.format.DateUtils;
import android.util.AttributeSet;

/** Shows how long ago something was, and goes on every second. */
public class Chronometer extends TextView {
    public interface OnChronometerTickListener {
        void onChronometerTick(Chronometer chronometer);
    }

    private long base = SystemClock.elapsedRealtime();
    private boolean isStarted;
    private boolean isDown;
    private String format;
    private OnChronometerTickListener listener;
    private final Runnable tick = this::tick;

    public Chronometer(Context context) {
        this(context, null);
    }

    public Chronometer(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public Chronometer(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public Chronometer(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme == 0 ? android.R.attr.textViewStyle : fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.format,
            android.R.attr.countDown}, fromTheme, style);
        format = values.getString(0);
        isDown = values.getBoolean(1, false);
        values.recycle();
        show();
    }

    private void tick() {
        if (isStarted && isAttachedToWindow()) {
            show();
            if (listener != null) {
                listener.onChronometerTick(this);
            }
            long passed = Math.abs(SystemClock.elapsedRealtime() - base);
            postDelayed(tick, 1000 - passed % 1000);
        }
    }

    private void show() {
        long now = SystemClock.elapsedRealtime();
        long seconds = (isDown ? base - now : now - base) / 1000;
        String text = (seconds < 0 ? "-" : "") + DateUtils.formatElapsedTime(Math.abs(seconds));
        setText(format == null ? text : String.format(format, text));
    }

    public void setBase(long base) {
        this.base = base;
        show();
    }

    public long getBase() {
        return base;
    }

    public void setFormat(String format) {
        this.format = format;
        show();
    }

    public String getFormat() {
        return format;
    }

    public void setCountDown(boolean isOn) {
        isDown = isOn;
        show();
    }

    public boolean isCountDown() {
        return isDown;
    }

    public void setOnChronometerTickListener(OnChronometerTickListener listener) {
        this.listener = listener;
    }

    public OnChronometerTickListener getOnChronometerTickListener() {
        return listener;
    }

    public void start() {
        isStarted = true;
        removeCallbacks(tick);
        tick();
    }

    public void stop() {
        isStarted = false;
        removeCallbacks(tick);
    }

    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        if (isStarted) {
            start();
        }
    }

    @Override
    protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        removeCallbacks(tick);
    }
}
