package android.widget;

import android.content.Context;
import android.graphics.Canvas;
import android.util.AttributeSet;
import android.view.View;

public final class Space extends View {
    public Space(Context context) {
        this(context, null);
    }

    public Space(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public Space(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public Space(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        if (getVisibility() == VISIBLE) {
            setVisibility(INVISIBLE);
        }
    }

    @Override
    public void draw(Canvas canvas) {
    }

    @Override
    protected void onMeasure(int width, int height) {
        setMeasuredDimension(resolveSize(getSuggestedMinimumWidth(), width), resolveSize(getSuggestedMinimumHeight(),
                height));
    }
}
