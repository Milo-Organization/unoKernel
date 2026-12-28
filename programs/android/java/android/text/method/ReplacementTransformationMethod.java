package android.text.method;

import android.graphics.Rect;
import android.view.View;

public abstract class ReplacementTransformationMethod implements TransformationMethod {
    protected abstract char[] getOriginal();

    protected abstract char[] getReplacement();

    @Override
    public CharSequence getTransformation(CharSequence text, View view) {
        String result = text.toString();
        char[] from = getOriginal();
        char[] to = getReplacement();
        for (int i = 0; i < from.length; i++) {
            result = result.replace(from[i], to[i]);
        }
        return result;
    }

    @Override
    public void onFocusChanged(View view, CharSequence text, boolean isFocused, int direction, Rect from) {
    }
}
