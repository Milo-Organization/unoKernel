package android.view.accessibility;

import java.util.ArrayList;
import java.util.List;

public class AccessibilityRecord {
    private final List<CharSequence> text = new ArrayList<>();
    private CharSequence className;
    private CharSequence description;

    public List<CharSequence> getText() {
        return text;
    }

    public void setClassName(CharSequence name) {
        className = name;
    }

    public CharSequence getClassName() {
        return className;
    }

    public void setContentDescription(CharSequence text) {
        description = text;
    }

    public CharSequence getContentDescription() {
        return description;
    }

    public void setSource(android.view.View view) {
    }

    public void setSource(android.view.View view, int id) {
    }

    public void setChecked(boolean isOn) {
    }

    public void setEnabled(boolean isOn) {
    }

    public void setScrollable(boolean isOn) {
    }

    public void setFromIndex(int index) {
    }

    public void setToIndex(int index) {
    }

    public void setItemCount(int count) {
    }

    public void setCurrentItemIndex(int index) {
    }

    public void setScrollX(int x) {
    }

    public void setScrollY(int y) {
    }

    public void setMaxScrollX(int x) {
    }

    public void setMaxScrollY(int y) {
    }

    public void setPassword(boolean isOn) {
    }

    public void setAddedCount(int count) {
    }

    public void setRemovedCount(int count) {
    }

    public void setBeforeText(CharSequence text) {
    }
}
