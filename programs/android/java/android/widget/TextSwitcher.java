package android.widget;

import android.content.Context;
import android.util.AttributeSet;

public class TextSwitcher extends ViewSwitcher {
    public TextSwitcher(Context context) {
        super(context);
    }

    public TextSwitcher(Context context, AttributeSet attributes) {
        super(context, attributes);
    }

    public void setText(CharSequence text) {
        ((TextView) getNextView()).setText(text);
        showNext();
    }

    public void setCurrentText(CharSequence text) {
        ((TextView) getCurrentView()).setText(text);
    }
}
