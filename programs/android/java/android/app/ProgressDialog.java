package android.app;

import android.content.Context;
import android.os.Bundle;
import android.view.Gravity;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;

@Deprecated
public class ProgressDialog extends AlertDialog {
    public static final int STYLE_SPINNER = 0;
    public static final int STYLE_HORIZONTAL = 1;

    private int style = STYLE_SPINNER;
    private boolean isEndless;
    private int most = 100;
    private int progress;
    private int second;
    private CharSequence text;
    private ProgressBar bar;
    private TextView label;

    public ProgressDialog(Context context) {
        this(context, 0);
    }

    public ProgressDialog(Context context, int theme) {
        super(context, theme);
    }

    public static ProgressDialog show(Context context, CharSequence title, CharSequence message) {
        return show(context, title, message, false);
    }

    public static ProgressDialog show(Context context, CharSequence title, CharSequence message, boolean isEndless) {
        return show(context, title, message, isEndless, false, null);
    }

    public static ProgressDialog show(Context context, CharSequence title, CharSequence message, boolean isEndless,
            boolean isCancelable) {
        return show(context, title, message, isEndless, isCancelable, null);
    }

    public static ProgressDialog show(Context context, CharSequence title, CharSequence message, boolean isEndless,
            boolean isCancelable, OnCancelListener listener) {
        ProgressDialog dialog = new ProgressDialog(context);
        dialog.setTitle(title);
        dialog.setMessage(message);
        dialog.setIndeterminate(isEndless);
        dialog.setCancelable(isCancelable);
        dialog.setOnCancelListener(listener);
        dialog.show();
        return dialog;
    }

    @Override
    protected void onCreate(Bundle saved) {
        Context context = getContext();
        LinearLayout row = new LinearLayout(context);
        boolean isWide = style == STYLE_HORIZONTAL;
        row.setOrientation(isWide ? LinearLayout.VERTICAL : LinearLayout.HORIZONTAL);
        row.setGravity(isWide ? Gravity.NO_GRAVITY : Gravity.CENTER_VERTICAL);
        row.setPadding(24, 24, 24, 24);
        bar = new ProgressBar(context, null, isWide ? android.R.attr.progressBarStyleHorizontal
                : android.R.attr.progressBarStyle);
        label = new TextView(context);
        label.setText(text);
        if (isWide) {
            row.addView(label, -1, -2);
            row.addView(bar, -1, -2);
        } else {
            row.addView(bar, 40, 40);
            label.setPadding(20, 0, 0, 0);
            row.addView(label, -2, -2);
        }
        setView(row);
        super.onCreate(saved);
        update();
    }

    private void update() {
        if (bar != null) {
            bar.setIndeterminate(isEndless || style == STYLE_SPINNER);
            bar.setMax(most);
            bar.setProgress(progress);
            bar.setSecondaryProgress(second);
        }
    }

    @Override
    public void setMessage(CharSequence message) {
        text = message;
        if (label != null) {
            label.setText(message);
        }
    }

    public void setProgressStyle(int style) {
        this.style = style;
    }

    public void setProgress(int progress) {
        this.progress = progress;
        update();
    }

    public int getProgress() {
        return progress;
    }

    public void setSecondaryProgress(int progress) {
        second = progress;
        update();
    }

    public int getSecondaryProgress() {
        return second;
    }

    public void setMax(int most) {
        this.most = most;
        update();
    }

    public int getMax() {
        return most;
    }

    public void incrementProgressBy(int more) {
        setProgress(progress + more);
    }

    public void setIndeterminate(boolean isEndless) {
        this.isEndless = isEndless;
        update();
    }

    public boolean isIndeterminate() {
        return isEndless;
    }

    public void setProgressNumberFormat(String format) {
    }

    public void setProgressPercentFormat(java.text.NumberFormat format) {
    }
}
