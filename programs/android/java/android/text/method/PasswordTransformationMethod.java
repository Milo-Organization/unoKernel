package android.text.method;

import android.graphics.Rect;
import android.view.View;
import java.util.Arrays;

public class PasswordTransformationMethod implements TransformationMethod {
    private static final PasswordTransformationMethod ONE = new PasswordTransformationMethod();

    public static PasswordTransformationMethod getInstance() {
        return ONE;
    }

    @Override
    public CharSequence getTransformation(CharSequence text, View view) {
        char[] dots = new char[text.length()];
        Arrays.fill(dots, '\u2022');
        return new String(dots);
    }

    @Override
    public void onFocusChanged(View view, CharSequence text, boolean isFocused, int direction, Rect from) {
    }
}
