package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.text.format.DateFormat;
import android.util.AttributeSet;
import java.util.Calendar;
import java.util.TimeZone;

/** Shows the time or the date. */
public class TextClock extends TextView {
    public static final CharSequence DEFAULT_FORMAT_12_HOUR = "h:mm a";
    public static final CharSequence DEFAULT_FORMAT_24_HOUR = "H:mm";
    private CharSequence twelve;
    private CharSequence full;
    private String zone;
    private final Runnable tick = this::tick;

    public TextClock(Context context) {
        this(context, null);
    }

    public TextClock(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public TextClock(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public TextClock(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme == 0 ? android.R.attr.textViewStyle : fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.format12Hour,
            android.R.attr.format24Hour, android.R.attr.timeZone}, fromTheme, style);
        twelve = values.getText(0);
        full = values.getText(1);
        zone = values.getString(2);
        values.recycle();
        show();
    }

    private CharSequence format() {
        CharSequence chosen = is24HourModeEnabled() ? full == null ? twelve : full : twelve == null ? full : twelve;
        return chosen != null ? chosen : is24HourModeEnabled() ? DEFAULT_FORMAT_24_HOUR : DEFAULT_FORMAT_12_HOUR;
    }

    private void show() {
        Calendar now = zone == null ? Calendar.getInstance() : Calendar.getInstance(TimeZone.getTimeZone(zone));
        setText(DateFormat.format(format(), now));
    }

    private void tick() {
        show();
        if (isAttachedToWindow()) {
            boolean hasSeconds = format().toString().indexOf('s') >= 0;
            long step = hasSeconds ? 1000 : 60000;
            postDelayed(tick, step - System.currentTimeMillis() % step);
        }
    }

    public void refreshTime() {
        show();
    }

    public boolean is24HourModeEnabled() {
        return DateFormat.is24HourFormat(getContext());
    }

    public CharSequence getFormat12Hour() {
        return twelve;
    }

    public void setFormat12Hour(CharSequence format) {
        twelve = format;
        show();
    }

    public CharSequence getFormat24Hour() {
        return full;
    }

    public void setFormat24Hour(CharSequence format) {
        full = format;
        show();
    }

    public String getTimeZone() {
        return zone;
    }

    public void setTimeZone(String zone) {
        this.zone = zone;
        show();
    }

    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        removeCallbacks(tick);
        tick();
    }

    @Override
    protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        removeCallbacks(tick);
    }
}

