package android.text.method;

import android.text.InputFilter;
import android.text.Spanned;

public abstract class NumberKeyListener extends BaseKeyListener implements InputFilter {
    protected abstract char[] getAcceptedChars();

    @Override
    public CharSequence filter(CharSequence text, int start, int end, Spanned old, int from, int to) {
        String allowed = new String(getAcceptedChars());
        StringBuilder result = new StringBuilder();
        for (int i = start; i < end; i++) {
            if (allowed.indexOf(text.charAt(i)) >= 0) {
                result.append(text.charAt(i));
            }
        }
        return result.length() == end - start ? null : result.toString();
    }
}
