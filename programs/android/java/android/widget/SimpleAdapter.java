package android.widget;

import android.content.Context;
import android.content.res.Resources;
import android.net.Uri;
import android.view.ContextThemeWrapper;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Shows maps: each key belongs to one view of the layout. */
public class SimpleAdapter extends BaseAdapter implements Filterable, ThemedSpinnerAdapter {
    public interface ViewBinder {
        boolean setViewValue(View view, Object data, String text);
    }

    private final LayoutInflater inflater;
    private LayoutInflater dropDownInflater;
    private List<? extends Map<String, ?>> all;
    private List<? extends Map<String, ?>> shown;
    private final int layout;
    private int dropDown;
    private final String[] keys;
    private final int[] views;
    private ViewBinder binder;
    private Filter filter;

    public SimpleAdapter(Context context, List<? extends Map<String, ?>> data, int layout, String[] keys,
            int[] views) {
        inflater = LayoutInflater.from(context);
        all = data;
        shown = data;
        this.layout = layout;
        this.dropDown = layout;
        this.keys = keys;
        this.views = views;
    }

    @Override
    public int getCount() {
        return shown.size();
    }

    @Override
    public Object getItem(int position) {
        return shown.get(position);
    }

    @Override
    public long getItemId(int position) {
        return position;
    }

    private View make(LayoutInflater from, int position, View old, ViewGroup parent, int layout) {
        View result = old == null ? from.inflate(layout, parent, false) : old;
        Map<String, ?> values = shown.get(position);
        for (int i = 0; values != null && i < keys.length; i++) {
            View view = result.findViewById(views[i]);
            if (view != null) {
                fill(view, values.get(keys[i]));
            }
        }
        return result;
    }

    private void fill(View view, Object data) {
        String text = data == null ? "" : data.toString();
        if (binder != null && binder.setViewValue(view, data, text)) {
            return;
        }
        if (view instanceof Checkable && data instanceof Boolean) {
            ((Checkable) view).setChecked((Boolean) data);
        } else if (view instanceof TextView) {
            setViewText((TextView) view, text);
        } else if (view instanceof ImageView && data instanceof Integer) {
            setViewImage((ImageView) view, (Integer) data);
        } else if (view instanceof ImageView) {
            setViewImage((ImageView) view, text);
        } else {
            throw new IllegalStateException(view.getClass().getName()
                    + " is not a view that can be bounds by this SimpleAdapter");
        }
    }

    @Override
    public View getView(int position, View old, ViewGroup parent) {
        return make(inflater, position, old, parent, layout);
    }

    @Override
    public View getDropDownView(int position, View old, ViewGroup parent) {
        return make(dropDownInflater == null ? inflater : dropDownInflater, position, old, parent, dropDown);
    }

    public void setDropDownViewResource(int layout) {
        dropDown = layout;
    }

    @Override
    public void setDropDownViewTheme(Resources.Theme theme) {
        dropDownInflater = theme == null ? null : LayoutInflater.from(new ContextThemeWrapper(inflater.getContext(),
                theme));
    }

    @Override
    public Resources.Theme getDropDownViewTheme() {
        return dropDownInflater == null ? null : dropDownInflater.getContext().getTheme();
    }

    public ViewBinder getViewBinder() {
        return binder;
    }

    public void setViewBinder(ViewBinder binder) {
        this.binder = binder;
    }

    public void setViewImage(ImageView view, int id) {
        view.setImageResource(id);
    }

    public void setViewImage(ImageView view, String text) {
        try {
            view.setImageResource(Integer.parseInt(text));
        } catch (NumberFormatException error) {
            view.setImageURI(Uri.parse(text));
        }
    }

    public void setViewText(TextView view, String text) {
        view.setText(text);
    }

    @Override
    public Filter getFilter() {
        if (filter == null) {
            filter = new Filter() {
                @Override
                protected FilterResults performFiltering(CharSequence text) {
                    String wanted = text == null ? "" : text.toString().toLowerCase();
                    List<Map<String, ?>> found = new ArrayList<>();
                    for (Map<String, ?> each : all) {
                        boolean fits = wanted.isEmpty();
                        for (String key : keys) {
                            for (String word : String.valueOf(each.get(key)).split(" ")) {
                                fits |= word.toLowerCase().startsWith(wanted);
                            }
                        }
                        if (fits) {
                            found.add(each);
                        }
                    }
                    FilterResults results = new FilterResults();
                    results.values = found;
                    results.count = found.size();
                    return results;
                }

                @Override
                @SuppressWarnings("unchecked")
                protected void publishResults(CharSequence text, FilterResults results) {
                    shown = (List<? extends Map<String, ?>>) results.values;
                    notifyDataSetChanged();
                }
            };
        }
        return filter;
    }
}
