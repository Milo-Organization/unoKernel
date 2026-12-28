package android.text.method;

import android.graphics.Rect;
import android.view.View;

public class AllCapsTransformationMethod implements TransformationMethod {
    public AllCapsTransformationMethod(android.content.Context context) {
    }

    @Override
    public CharSequence getTransformation(CharSequence text, View view) {
        return text == null ? null : text.toString().toUpperCase();
    }

    @Override
    public void onFocusChanged(View view, CharSequence text, boolean isFocused, int direction, Rect from) {
    }
}
