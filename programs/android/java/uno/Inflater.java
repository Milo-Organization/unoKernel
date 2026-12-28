package uno;

import android.content.Context;
import android.view.LayoutInflater;

public final class Inflater extends LayoutInflater {
    public Inflater(Context context) {
        super(context);
    }

    private Inflater(LayoutInflater original, Context context) {
        super(original, context);
    }

    @Override
    public LayoutInflater cloneInContext(Context context) {
        return new Inflater(this, context);
    }
}
