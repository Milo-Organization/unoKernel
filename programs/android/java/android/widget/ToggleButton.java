package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;

public class ToggleButton extends CompoundButton {
    private CharSequence on;
    private CharSequence off;

    public ToggleButton(Context context) {
        this(context, null);
    }

    public ToggleButton(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.buttonStyleToggle);
    }

    public ToggleButton(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public ToggleButton(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.textOn,
            android.R.attr.textOff}, fromTheme, style);
        on = values.getText(0);
        off = values.getText(1);
        values.recycle();
        refresh();
    }

    private void refresh() {
        CharSequence text = isChecked() ? on : off;
        if (text != null) {
            setText(text);
        }
    }

    @Override
    public void setChecked(boolean isChecked) {
        super.setChecked(isChecked);
        refresh();
    }

    public CharSequence getTextOn() {
        return on;
    }

    public void setTextOn(CharSequence text) {
        on = text;
        refresh();
    }

    public CharSequence getTextOff() {
        return off;
    }

    public void setTextOff(CharSequence text) {
        off = text;
        refresh();
    }
}
