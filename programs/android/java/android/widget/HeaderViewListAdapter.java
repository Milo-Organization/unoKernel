package android.widget;

import android.database.DataSetObserver;
import android.view.View;
import android.view.ViewGroup;
import java.util.ArrayList;

/** Puts views that never change before and after the things of another adapter. */
public class HeaderViewListAdapter implements WrapperListAdapter, Filterable {
    private final ListAdapter inner;
    private final ArrayList<ListView.FixedViewInfo> heads;
    private final ArrayList<ListView.FixedViewInfo> feet;

    public HeaderViewListAdapter(ArrayList<ListView.FixedViewInfo> heads, ArrayList<ListView.FixedViewInfo> feet,
            ListAdapter inner) {
        this.heads = heads == null ? new ArrayList<>() : heads;
        this.feet = feet == null ? new ArrayList<>() : feet;
        this.inner = inner;
    }

    public int getHeadersCount() {
        return heads.size();
    }

    public int getFootersCount() {
        return feet.size();
    }

    private int innerCount() {
        return inner == null ? 0 : inner.getCount();
    }

    @Override
    public boolean isEmpty() {
        return inner == null || inner.isEmpty();
    }

    private static boolean remove(ArrayList<ListView.FixedViewInfo> from, View view) {
        for (int i = 0; i < from.size(); i++) {
            if (from.get(i).view == view) {
                from.remove(i);
                return true;
            }
        }
        return false;
    }

    public boolean removeHeader(View view) {
        return remove(heads, view);
    }

    public boolean removeFooter(View view) {
        return remove(feet, view);
    }

    @Override
    public int getCount() {
        return heads.size() + innerCount() + feet.size();
    }

    /** The view that never changes at a position, or null if the position belongs to the other adapter. */
    private ListView.FixedViewInfo fixed(int position) {
        if (position < heads.size()) {
            return heads.get(position);
        }
        int place = position - heads.size() - innerCount();
        return place >= 0 ? feet.get(place) : null;
    }

    @Override
    public boolean areAllItemsEnabled() {
        for (ListView.FixedViewInfo each : heads) {
            if (!each.isSelectable) {
                return false;
            }
        }
        for (ListView.FixedViewInfo each : feet) {
            if (!each.isSelectable) {
                return false;
            }
        }
        return inner == null || inner.areAllItemsEnabled();
    }

    @Override
    public boolean isEnabled(int position) {
        ListView.FixedViewInfo fixed = fixed(position);
        return fixed != null ? fixed.isSelectable : inner.isEnabled(position - heads.size());
    }

    @Override
    public Object getItem(int position) {
        ListView.FixedViewInfo fixed = fixed(position);
        return fixed != null ? fixed.data : inner.getItem(position - heads.size());
    }

    @Override
    public long getItemId(int position) {
        return position >= heads.size() && position < heads.size() + innerCount() ? inner.getItemId(position - heads
                .size()) : -1;
    }

    @Override
    public boolean hasStableIds() {
        return inner != null && inner.hasStableIds();
    }

    @Override
    public View getView(int position, View old, ViewGroup parent) {
        ListView.FixedViewInfo fixed = fixed(position);
        return fixed != null ? fixed.view : inner.getView(position - heads.size(), old, parent);
    }

    @Override
    public int getItemViewType(int position) {
        return fixed(position) != null ? AdapterView.ITEM_VIEW_TYPE_HEADER_OR_FOOTER : inner.getItemViewType(position
                - heads.size());
    }

    @Override
    public int getViewTypeCount() {
        return inner == null ? 1 : inner.getViewTypeCount();
    }

    @Override
    public void registerDataSetObserver(DataSetObserver observer) {
        if (inner != null) {
            inner.registerDataSetObserver(observer);
        }
    }

    @Override
    public void unregisterDataSetObserver(DataSetObserver observer) {
        if (inner != null) {
            inner.unregisterDataSetObserver(observer);
        }
    }

    @Override
    public Filter getFilter() {
        return inner instanceof Filterable ? ((Filterable) inner).getFilter() : null;
    }

    @Override
    public ListAdapter getWrappedAdapter() {
        return inner;
    }
}
