package android.text.style;

import android.text.TextPaint;

public class SuggestionSpan extends CharacterStyle {
    public static final int FLAG_EASY_CORRECT = 1;

    public SuggestionSpan(android.content.Context context, String[] suggestions, int flags) {
    }

    @Override
    public void updateDrawState(TextPaint paint) {
    }
}
