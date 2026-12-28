package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.View;
import android.view.ViewGroup;

/** Of its buttons only one can be on. */
public class RadioGroup extends LinearLayout {
    public interface OnCheckedChangeListener {
        void onCheckedChanged(RadioGroup group, int id);
    }

    public static class LayoutParams extends LinearLayout.LayoutParams {
        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
        }

        public LayoutParams(int width, int height) {
            super(width, height);
        }

        public LayoutParams(int width, int height, float weight) {
            super(width, height, weight);
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
        }

        public LayoutParams(MarginLayoutParams other) {
            super(other);
        }
    }

    private int checked = View.NO_ID;
    private boolean isChanging;
    private OnCheckedChangeListener listener;
    private OnHierarchyChangeListener watcher;

    public RadioGroup(Context context) {
        this(context, null);
    }

    public RadioGroup(Context context, AttributeSet attributes) {
        super(context, attributes);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.checkedButton,
            android.R.attr.orientation});
        checked = values.getResourceId(0, View.NO_ID);
        setOrientation(values.getInt(1, VERTICAL));
        values.recycle();
        super.setOnHierarchyChangeListener(new OnHierarchyChangeListener() {
            @Override
            public void onChildViewAdded(View parent, View child) {
                if (child instanceof RadioButton) {
                    if (child.getId() == View.NO_ID) {
                        child.setId(View.generateViewId());
                    }
                    ((RadioButton) child).groupListener = RadioGroup.this::changed;
                }
                if (watcher != null) {
                    watcher.onChildViewAdded(parent, child);
                }
            }

            @Override
            public void onChildViewRemoved(View parent, View child) {
                if (child instanceof RadioButton) {
                    ((RadioButton) child).groupListener = null;
                }
                if (watcher != null) {
                    watcher.onChildViewRemoved(parent, child);
                }
            }
        });
    }

    private void changed(CompoundButton button, boolean isChecked) {
        if (isChanging) {
            return;
        }
        isChanging = true;
        if (checked != View.NO_ID && checked != button.getId()) {
            turn(checked, false);
        }
        isChanging = false;
        select(button.getId());
    }

    private void select(int id) {
        boolean isNew = id != checked;
        checked = id;
        if (isNew && listener != null) {
            listener.onCheckedChanged(this, id);
        }
    }

    private void turn(int id, boolean isOn) {
        View found = findViewById(id);
        if (found instanceof RadioButton) {
            ((RadioButton) found).setChecked(isOn);
        }
    }

    @Override
    public void setOnHierarchyChangeListener(OnHierarchyChangeListener listener) {
        watcher = listener;
    }

    @Override
    protected void onFinishInflate() {
        super.onFinishInflate();
        if (checked != View.NO_ID) {
            isChanging = true;
            turn(checked, true);
            isChanging = false;
        }
    }

    @Override
    public void addView(View child, int index, ViewGroup.LayoutParams params) {
        if (child instanceof RadioButton && ((RadioButton) child).isChecked()) {
            isChanging = true;
            if (checked != View.NO_ID) {
                turn(checked, false);
            }
            isChanging = false;
            select(child.getId());
        }
        super.addView(child, index, params);
    }

    public void check(int id) {
        if (id != View.NO_ID && id == checked) {
            return;
        }
        isChanging = true;
        if (checked != View.NO_ID) {
            turn(checked, false);
        }
        if (id != View.NO_ID) {
            turn(id, true);
        }
        isChanging = false;
        select(id);
    }

    public int getCheckedRadioButtonId() {
        return checked;
    }

    public void clearCheck() {
        check(View.NO_ID);
    }

    public void setOnCheckedChangeListener(OnCheckedChangeListener listener) {
        this.listener = listener;
    }

    @Override
    public LayoutParams generateLayoutParams(AttributeSet attributes) {
        return new LayoutParams(getContext(), attributes);
    }

    @Override
    protected LinearLayout.LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
    }

    @Override
    protected boolean checkLayoutParams(ViewGroup.LayoutParams params) {
        return params instanceof LayoutParams;
    }

    @Override
    protected LinearLayout.LayoutParams generateLayoutParams(ViewGroup.LayoutParams params) {
        return params instanceof MarginLayoutParams ? new LayoutParams((MarginLayoutParams) params)
                : new LayoutParams(params);
    }
}

