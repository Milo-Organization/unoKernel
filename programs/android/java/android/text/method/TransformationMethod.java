package android.text.method;

import android.graphics.Rect;
import android.view.View;

public interface TransformationMethod {
    CharSequence getTransformation(CharSequence text, View view);

    void onFocusChanged(View view, CharSequence text, boolean isFocused, int direction, Rect from);
}
