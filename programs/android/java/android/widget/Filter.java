package android.widget;

import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;

/** Chooses the things that fit a text, on another thread. */
public abstract class Filter {
    public interface FilterListener {
        void onFilterComplete(int count);
    }

    protected static class FilterResults {
        public Object values;
        public int count;

        public FilterResults() {
        }
    }

    private static Handler worker;
    private final Handler main = new Handler(Looper.getMainLooper());
    private int newest;

    public Filter() {
    }

    private static synchronized Handler worker() {
        if (worker == null) {
            HandlerThread thread = new HandlerThread("Filter");
            thread.start();
            worker = new Handler(thread.getLooper());
        }
        return worker;
    }

    public final void filter(CharSequence text) {
        filter(text, null);
    }

    public final void filter(CharSequence text, FilterListener listener) {
        CharSequence copy = text == null ? null : text.toString();
        int number = ++newest;
        worker().post(() -> {
            FilterResults results;
            try {
                results = performFiltering(copy);
            } catch (RuntimeException error) {
                android.util.Log.w("Filter", "Filtering failed", error);
                results = new FilterResults();
            }
            FilterResults found = results;
            main.post(() -> {
                // A newer text makes an old answer worthless.
                if (number == newest) {
                    publishResults(copy, found);
                    if (listener != null) {
                        listener.onFilterComplete(found == null ? -1 : found.count);
                    }
                }
            });
        });
    }

    protected abstract FilterResults performFiltering(CharSequence text);

    protected abstract void publishResults(CharSequence text, FilterResults results);

    public CharSequence convertResultToString(Object result) {
        return result == null ? "" : result.toString();
    }
}
