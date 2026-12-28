package android.text.method;

import android.text.InputType;

public class TextKeyListener extends BaseKeyListener {
    public enum Capitalize {
        NONE, SENTENCES, WORDS, CHARACTERS
    }

    private static final TextKeyListener ONE = new TextKeyListener();

    public static TextKeyListener getInstance() {
        return ONE;
    }

    public static TextKeyListener getInstance(boolean isCorrecting, Capitalize capitalize) {
        return ONE;
    }

    @Override
    public int getInputType() {
        return InputType.TYPE_CLASS_TEXT;
    }
}
