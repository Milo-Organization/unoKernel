package android.view;

import android.graphics.Rect;
import android.os.Bundle;
import android.view.accessibility.AccessibilityEvent;

public interface ViewParent {
    void requestLayout();

    boolean isLayoutRequested();

    void requestTransparentRegion(View child);

    void invalidateChild(View child, Rect area);

    ViewParent invalidateChildInParent(int[] place, Rect area);

    default void onDescendantInvalidated(View child, View target) {
        if (getParent() != null) {
            getParent().onDescendantInvalidated(child, target);
        }
    }

    ViewParent getParent();

    void requestChildFocus(View child, View focused);

    void recomputeViewAttributes(View child);

    void clearChildFocus(View child);

    boolean getChildVisibleRect(View child, Rect area, android.graphics.Point offset);

    View focusSearch(View from, int direction);

    View keyboardNavigationClusterSearch(View from, int direction);

    void bringChildToFront(View child);

    void focusableViewAvailable(View view);

    boolean showContextMenuForChild(View view);

    boolean showContextMenuForChild(View view, float x, float y);

    void createContextMenu(ContextMenu menu);

    ActionMode startActionModeForChild(View view, ActionMode.Callback callback);

    ActionMode startActionModeForChild(View view, ActionMode.Callback callback, int type);

    void childDrawableStateChanged(View child);

    void requestDisallowInterceptTouchEvent(boolean isDisallowed);

    boolean requestChildRectangleOnScreen(View child, Rect area, boolean isAtOnce);

    boolean requestSendAccessibilityEvent(View child, AccessibilityEvent event);

    void childHasTransientStateChanged(View child, boolean hasState);

    void requestFitSystemWindows();

    ViewParent getParentForAccessibility();

    void notifySubtreeAccessibilityStateChanged(View child, View source, int kind);

    boolean canResolveLayoutDirection();

    boolean isLayoutDirectionResolved();

    int getLayoutDirection();

    boolean canResolveTextDirection();

    boolean isTextDirectionResolved();

    int getTextDirection();

    boolean canResolveTextAlignment();

    boolean isTextAlignmentResolved();

    int getTextAlignment();

    boolean onStartNestedScroll(View child, View target, int axes);

    void onNestedScrollAccepted(View child, View target, int axes);

    void onStopNestedScroll(View target);

    void onNestedScroll(View target, int usedX, int usedY, int restX, int restY);

    void onNestedPreScroll(View target, int x, int y, int[] used);

    boolean onNestedFling(View target, float x, float y, boolean isUsed);

    boolean onNestedPreFling(View target, float x, float y);

    boolean onNestedPrePerformAccessibilityAction(View target, int action, Bundle arguments);
}
