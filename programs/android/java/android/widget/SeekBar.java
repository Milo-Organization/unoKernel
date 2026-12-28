package android.widget;

import android.content.Context;
import android.util.AttributeSet;

public class SeekBar extends AbsSeekBar {
    public interface OnSeekBarChangeListener {
        void onProgressChanged(SeekBar bar, int progress, boolean byUser);

        void onStartTrackingTouch(SeekBar bar);

        void onStopTrackingTouch(SeekBar bar);
    }

    private OnSeekBarChangeListener listener;

    public SeekBar(Context context) {
        this(context, null);
    }

    public SeekBar(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.seekBarStyle);
    }

    public SeekBar(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public SeekBar(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
    }

    public void setOnSeekBarChangeListener(OnSeekBarChangeListener listener) {
        this.listener = listener;
    }

    @Override
    void onProgress(boolean byUser) {
        if (listener != null) {
            listener.onProgressChanged(this, getProgress(), byUser);
        }
    }

    @Override
    void onStart() {
        if (listener != null) {
            listener.onStartTrackingTouch(this);
        }
    }

    @Override
    void onStop() {
        if (listener != null) {
            listener.onStopTrackingTouch(this);
        }
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return SeekBar.class.getName();
    }
}
