package android.widget;

import android.content.Context;
import android.content.res.Resources;
import android.view.ContextThemeWrapper;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;

/** Shows the texts of the things in a list. */
public class ArrayAdapter<T> extends BaseAdapter implements Filterable, ThemedSpinnerAdapter {
    private final Object lock = new Object();
    private final Context context;
    private final LayoutInflater inflater;
    private final int layout;
    private final int field;
    private int dropDown;
    private LayoutInflater dropDownInflater;
    private List<T> things;
    private List<T> all;
    private boolean tells = true;
    private Filter filter;

    public ArrayAdapter(Context context, int layout) {
        this(context, layout, 0, new ArrayList<>());
    }

    public ArrayAdapter(Context context, int layout, int field) {
        this(context, layout, field, new ArrayList<>());
    }

    public ArrayAdapter(Context context, int layout, T[] things) {
        this(context, layout, 0, Arrays.asList(things));
    }

    public ArrayAdapter(Context context, int layout, int field, T[] things) {
        this(context, layout, field, Arrays.asList(things));
    }

    public ArrayAdapter(Context context, int layout, List<T> things) {
        this(context, layout, 0, things);
    }

    public ArrayAdapter(Context context, int layout, int field, List<T> things) {
        this.context = context;
        this.inflater = LayoutInflater.from(context);
        this.layout = layout;
        this.dropDown = layout;
        this.field = field;
        this.things = things;
    }

    public static ArrayAdapter<CharSequence> createFromResource(Context context, int array, int layout) {
        return new ArrayAdapter<>(context, layout, 0, Arrays.asList(context.getResources().getTextArray(array)));
    }

    /** While a filter is on, changes go to the whole list. */
    private List<T> source() {
        return all != null ? all : things;
    }

    private void changed() {
        if (tells) {
            notifyDataSetChanged();
        }
    }

    public void add(T thing) {
        synchronized (lock) {
            source().add(thing);
        }
        changed();
    }

    public void addAll(Collection<? extends T> more) {
        synchronized (lock) {
            source().addAll(more);
        }
        changed();
    }

    @SafeVarargs
    public final void addAll(T... more) {
        synchronized (lock) {
            Collections.addAll(source(), more);
        }
        changed();
    }

    public void insert(T thing, int place) {
        synchronized (lock) {
            source().add(place, thing);
        }
        changed();
    }

    public void remove(T thing) {
        synchronized (lock) {
            source().remove(thing);
        }
        changed();
    }

    public void clear() {
        synchronized (lock) {
            source().clear();
        }
        changed();
    }

    public void sort(Comparator<? super T> order) {
        synchronized (lock) {
            Collections.sort(source(), order);
        }
        changed();
    }

    @Override
    public void notifyDataSetChanged() {
        super.notifyDataSetChanged();
        tells = true;
    }

    public void setNotifyOnChange(boolean isOn) {
        tells = isOn;
    }

    public Context getContext() {
        return context;
    }

    @Override
    public int getCount() {
        return things.size();
    }

    @Override
    public T getItem(int position) {
        return things.get(position);
    }

    public int getPosition(T thing) {
        return things.indexOf(thing);
    }

    @Override
    public long getItemId(int position) {
        return position;
    }

    private View make(LayoutInflater from, int position, View old, ViewGroup parent, int layout) {
        View view = old != null ? old : from.inflate(layout, parent, false);
        TextView text;
        try {
            text = field == 0 ? (TextView) view : view.findViewById(field);
        } catch (ClassCastException error) {
            throw new IllegalStateException("ArrayAdapter requires the resource ID to be a TextView", error);
        }
        if (text == null) {
            throw new RuntimeException("Failed to find view with ID " + context.getResources().getResourceName(field)
                    + " in item layout");
        }
        T thing = getItem(position);
        text.setText(thing instanceof CharSequence ? (CharSequence) thing : String.valueOf(thing));
        return view;
    }

    @Override
    public View getView(int position, View old, ViewGroup parent) {
        return make(inflater, position, old, parent, layout);
    }

    public void setDropDownViewResource(int layout) {
        dropDown = layout;
    }

    @Override
    public void setDropDownViewTheme(Resources.Theme theme) {
        dropDownInflater = theme == null || theme == inflater.getContext().getTheme() ? null : LayoutInflater.from(
                new ContextThemeWrapper(context, theme));
    }

    @Override
    public Resources.Theme getDropDownViewTheme() {
        return dropDownInflater == null ? null : dropDownInflater.getContext().getTheme();
    }

    @Override
    public View getDropDownView(int position, View old, ViewGroup parent) {
        return make(dropDownInflater == null ? inflater : dropDownInflater, position, old, parent, dropDown);
    }

    @Override
    public Filter getFilter() {
        if (filter == null) {
            filter = new Beginnings();
        }
        return filter;
    }

    /** Finds things one of whose words begins with the text. */
    private final class Beginnings extends Filter {
        @Override
        protected FilterResults performFiltering(CharSequence text) {
            List<T> from;
            synchronized (lock) {
                if (all == null) {
                    all = new ArrayList<>(things);
                }
                from = new ArrayList<>(all);
            }
            FilterResults results = new FilterResults();
            List<T> found = from;
            if (text != null && text.length() > 0) {
                String wanted = text.toString().toLowerCase();
                found = new ArrayList<>();
                for (T each : from) {
                    String name = String.valueOf(each).toLowerCase();
                    if (name.startsWith(wanted) || name.contains(" " + wanted)) {
                        found.add(each);
                    }
                }
            }
            results.values = found;
            results.count = found.size();
            return results;
        }

        @Override
        @SuppressWarnings("unchecked")
        protected void publishResults(CharSequence text, FilterResults results) {
            things = results.values == null ? new ArrayList<>() : (List<T>) results.values;
            if (results.count > 0) {
                notifyDataSetChanged();
            } else {
                notifyDataSetInvalidated();
            }
        }
    }
}
