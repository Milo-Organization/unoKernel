package android.widget;

import android.content.Context;
import android.util.AttributeSet;
import android.view.View;
import android.view.ViewGroup;

/** Has two views and changes between them. */
public class ViewSwitcher extends ViewAnimator {
    public interface ViewFactory {
        View makeView();
    }

    private ViewFactory factory;

    public ViewSwitcher(Context context) {
        super(context);
    }

    public ViewSwitcher(Context context, AttributeSet attributes) {
        super(context, attributes);
    }

    @Override
    public void addView(View child, int index, ViewGroup.LayoutParams params) {
        if (getChildCount() >= 2) {
            throw new IllegalStateException("Can't add more than 2 views to a ViewSwitcher");
        }
        super.addView(child, index, params);
    }

    public View getNextView() {
        return getChildAt(shown == 0 ? 1 : 0);
    }

    public void setFactory(ViewFactory factory) {
        this.factory = factory;
        for (int i = 0; i < 2; i++) {
            View child = factory.makeView();
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            addView(child, params == null ? new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)
                    : params);
        }
    }

    public void reset() {
        if (getChildCount() > 0) {
            getChildAt(0).setVisibility(GONE);
        }
        if (getChildCount() > 1) {
            getChildAt(1).setVisibility(GONE);
        }
    }
}
