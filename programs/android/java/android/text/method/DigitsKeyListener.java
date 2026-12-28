package android.text.method;

import android.text.InputType;
import android.text.Spanned;

public class DigitsKeyListener extends NumberKeyListener {
    private final String allowed;
    private final boolean isSigned;
    private final boolean isDecimal;

    public DigitsKeyListener() {
        this(false, false);
    }

    public DigitsKeyListener(boolean isSigned, boolean isDecimal) {
        this("0123456789" + (isSigned ? "+-" : "") + (isDecimal ? "." : ""), isSigned, isDecimal);
    }

    private DigitsKeyListener(String allowed, boolean isSigned, boolean isDecimal) {
        this.allowed = allowed;
        this.isSigned = isSigned;
        this.isDecimal = isDecimal;
    }

    public static DigitsKeyListener getInstance() {
        return new DigitsKeyListener();
    }

    public static DigitsKeyListener getInstance(boolean isSigned, boolean isDecimal) {
        return new DigitsKeyListener(isSigned, isDecimal);
    }

    public static DigitsKeyListener getInstance(String allowed) {
        return new DigitsKeyListener(allowed, false, false);
    }

    @Override
    protected char[] getAcceptedChars() {
        return allowed.toCharArray();
    }

    @Override
    public int getInputType() {
        return InputType.TYPE_CLASS_NUMBER | (isSigned ? InputType.TYPE_NUMBER_FLAG_SIGNED : 0) | (isDecimal
                ? InputType.TYPE_NUMBER_FLAG_DECIMAL : 0);
    }

    @Override
    public CharSequence filter(CharSequence text, int start, int end, Spanned old, int from, int to) {
        CharSequence result = super.filter(text, start, end, old, from, to);
        String added = result == null ? text.subSequence(start, end).toString() : result.toString();
        String rest = old.subSequence(0, from).toString() + old.subSequence(to, old.length());
        if (isDecimal && added.indexOf('.') >= 0 && rest.indexOf('.') >= 0) {
            added = added.replace(".", "");
        }
        if (isSigned && (added.lastIndexOf('-') > 0 || added.startsWith("-") && from > 0)) {
            added = added.replace("-", "");
        }
        return added.length() == end - start ? null : added;
    }
}
