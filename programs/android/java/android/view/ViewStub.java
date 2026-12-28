package android.view;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.util.AttributeSet;

/** Stands in for a layout that is made only when it is needed. */
public final class ViewStub extends View {
    public interface OnInflateListener {
        void onInflate(ViewStub stub, View view);
    }

    private int layout;
    private int wantedId = NO_ID;
    private View result;
    private LayoutInflater inflater;
    private OnInflateListener listener;

    public ViewStub(Context context) {
        this(context, 0);
    }

    public ViewStub(Context context, int layout) {
        super(context);
        this.layout = layout;
        setVisibility(GONE);
        setWillNotDraw(true);
    }

    public ViewStub(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public ViewStub(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public ViewStub(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.id,
            android.R.attr.layout, android.R.attr.inflatedId}, fromTheme, style);
        setId(values.getResourceId(0, NO_ID));
        layout = values.getResourceId(1, 0);
        wantedId = values.getResourceId(2, NO_ID);
        values.recycle();
        setVisibility(GONE);
        setWillNotDraw(true);
    }

    public int getInflatedId() {
        return wantedId;
    }

    public void setInflatedId(int id) {
        wantedId = id;
    }

    public int getLayoutResource() {
        return layout;
    }

    public void setLayoutResource(int id) {
        layout = id;
    }

    public void setLayoutInflater(LayoutInflater inflater) {
        this.inflater = inflater;
    }

    public LayoutInflater getLayoutInflater() {
        return inflater;
    }

    public void setOnInflateListener(OnInflateListener listener) {
        this.listener = listener;
    }

    public View inflate() {
        if (!(getParent() instanceof ViewGroup)) {
            throw new IllegalStateException("ViewStub must have a non-null ViewGroup viewParent");
        }
        if (layout == 0) {
            throw new IllegalArgumentException("ViewStub must have a valid layoutResource");
        }
        ViewGroup parent = (ViewGroup) getParent();
        View view = (inflater == null ? LayoutInflater.from(getContext()) : inflater).inflate(layout, parent, false);
        if (wantedId != NO_ID) {
            view.setId(wantedId);
        }
        int index = parent.indexOfChild(this);
        parent.removeViewInLayout(this);
        ViewGroup.LayoutParams params = getLayoutParams();
        if (params == null) {
            parent.addView(view, index);
        } else {
            parent.addView(view, index, params);
        }
        result = view;
        if (listener != null) {
            listener.onInflate(this, view);
        }
        return view;
    }

    @Override
    public void setVisibility(int visibility) {
        if (result != null) {
            result.setVisibility(visibility);
            return;
        }
        super.setVisibility(visibility);
        if ((visibility == VISIBLE || visibility == INVISIBLE) && getParent() != null) {
            inflate();
        }
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        setMeasuredDimension(0, 0);
    }

    @Override
    public void draw(Canvas canvas) {
    }
}
