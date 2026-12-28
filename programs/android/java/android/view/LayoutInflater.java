package android.view;

import android.content.Context;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.content.res.XmlResourceParser;
import android.util.AttributeSet;
import android.util.Xml;
import java.io.IOException;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.util.HashMap;
import java.util.Map;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Makes views from layout files. */
public abstract class LayoutInflater {
    public interface Filter {
        boolean onLoadClass(Class kind);
    }

    public interface Factory {
        View onCreateView(String name, Context context, AttributeSet attributes);
    }

    public interface Factory2 extends Factory {
        View onCreateView(View parent, String name, Context context, AttributeSet attributes);
    }

    /** Asks a new factory first and then the one that was there before. */
    private static final class BothFactories implements Factory2 {
        private final Factory first;
        private final Factory second;

        BothFactories(Factory first, Factory second) {
            this.first = first;
            this.second = second;
        }

        @Override
        public View onCreateView(String name, Context context, AttributeSet attributes) {
            View view = first.onCreateView(name, context, attributes);
            return view != null ? view : second.onCreateView(name, context, attributes);
        }

        @Override
        public View onCreateView(View parent, String name, Context context, AttributeSet attributes) {
            View view = ask(first, parent, name, context, attributes);
            return view != null ? view : ask(second, parent, name, context, attributes);
        }
    }

    private static final Class<?>[] WANTED = {Context.class, AttributeSet.class};
    private static final Map<String, Constructor<? extends View>> KNOWN = new HashMap<>();
    /** The theme that `android:theme` names. */
    private static final int[] THEME = {android.R.attr.theme};

    protected final Context mContext;
    private Factory factory;
    private Factory2 factory2;
    private Factory2 activity;
    private Filter filter;
    private boolean isSet;

    protected LayoutInflater(Context context) {
        mContext = context;
    }

    protected LayoutInflater(LayoutInflater original, Context context) {
        mContext = context;
        factory = original.factory;
        factory2 = original.factory2;
        activity = original.activity;
        filter = original.filter;
    }

    public static LayoutInflater from(Context context) {
        LayoutInflater inflater = (LayoutInflater) context.getSystemService(Context.LAYOUT_INFLATER_SERVICE);
        if (inflater == null) {
            throw new AssertionError("LayoutInflater not found.");
        }
        return inflater;
    }

    public abstract LayoutInflater cloneInContext(Context context);

    public Context getContext() {
        return mContext;
    }

    public final Factory getFactory() {
        return factory;
    }

    public final Factory2 getFactory2() {
        return factory2;
    }

    public void setFactory(Factory factory) {
        check(factory);
        this.factory = this.factory == null ? factory : new BothFactories(factory, this.factory);
        if (factory2 != null) {
            factory2 = (Factory2) this.factory;
        }
    }

    public void setFactory2(Factory2 factory) {
        check(factory);
        factory2 = this.factory == null ? factory : new BothFactories(factory, this.factory);
        this.factory = factory2;
    }

    private void check(Factory factory) {
        if (isSet) {
            throw new IllegalStateException("A factory has already been set on this LayoutInflater");
        }
        if (factory == null) {
            throw new NullPointerException("Given factory can not be null");
        }
        isSet = true;
    }

    /** The activity gets asked after the factories. */
    public void setPrivateFactory(Factory2 factory) {
        activity = factory;
    }

    public Filter getFilter() {
        return filter;
    }

    public void setFilter(Filter filter) {
        this.filter = filter;
    }

    public View inflate(int id, ViewGroup root) {
        return inflate(id, root, root != null);
    }

    public View inflate(int id, ViewGroup root, boolean isAdded) {
        try (XmlResourceParser parser = getContext().getResources().getLayout(id)) {
            return inflate(parser, root, isAdded);
        }
    }

    public View inflate(XmlPullParser parser, ViewGroup root) {
        return inflate(parser, root, root != null);
    }

    public View inflate(XmlPullParser parser, ViewGroup root, boolean isAdded) {
        AttributeSet attributes = Xml.asAttributeSet(parser);
        try {
            while (parser.getEventType() != XmlPullParser.START_TAG) {
                if (parser.next() == XmlPullParser.END_DOCUMENT) {
                    throw new InflateException("No start tag found!");
                }
            }
            if (parser.getName().equals("merge")) {
                if (root == null || !isAdded) {
                    throw new InflateException("<merge /> can be used only with a valid ViewGroup root and "
                            + "attachToRoot=true");
                }
                inflateInside(parser, root, mContext, attributes, false);
                return root;
            }
            View view = make(root, parser.getName(), mContext, attributes);
            ViewGroup.LayoutParams params = root == null ? null : root.generateLayoutParams(attributes);
            if (params != null && !isAdded) {
                view.setLayoutParams(params);
            }
            inflateInside(parser, view, view.getContext(), attributes, true);
            if (root != null && isAdded) {
                root.addView(view, params);
            }
            return root != null && isAdded ? root : view;
        } catch (XmlPullParserException | IOException error) {
            throw new InflateException(error.getMessage(), error);
        }
    }

    private void inflateInside(XmlPullParser parser, View parent, Context context, AttributeSet attributes,
            boolean finishes) throws XmlPullParserException, IOException {
        int depth = parser.getDepth();
        for (int event = parser.next(); event != XmlPullParser.END_DOCUMENT; event = parser.next()) {
            if (event == XmlPullParser.END_TAG && parser.getDepth() <= depth) {
                break;
            }
            if (event != XmlPullParser.START_TAG) {
                continue;
            }
            String name = parser.getName();
            switch (name) {
                case "requestFocus":
                    parent.requestFocus();
                    skip(parser);
                    break;
                case "tag":
                    TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.id,
                        android.R.attr.value});
                    parent.setTag(values.getResourceId(0, 0), values.getText(1));
                    values.recycle();
                    skip(parser);
                    break;
                case "include":
                    include(parser, context, (ViewGroup) parent, attributes);
                    break;
                case "merge":
                    throw new InflateException("<merge /> must be the root element");
                default:
                    View view = make(parent, name, context, attributes);
                    ViewGroup group = (ViewGroup) parent;
                    ViewGroup.LayoutParams params = group.generateLayoutParams(attributes);
                    inflateInside(parser, view, view.getContext(), attributes, true);
                    group.addView(view, params);
            }
        }
        if (finishes) {
            parent.onFinishInflate();
        }
    }

    private static void skip(XmlPullParser parser) throws XmlPullParserException, IOException {
        int depth = parser.getDepth();
        while (parser.next() != XmlPullParser.END_TAG || parser.getDepth() > depth) {
            // Nothing inside matters.
        }
    }

    /** Puts another layout file at the place of an `include` element. */
    private void include(XmlPullParser parser, Context context, ViewGroup parent, AttributeSet attributes)
            throws XmlPullParserException, IOException {
        context = themed(context, attributes);
        int layout = attributes.getAttributeResourceValue(null, "layout", 0);
        if (layout == 0) {
            String value = attributes.getAttributeValue(null, "layout");
            if (value != null && value.startsWith("?")) {
                android.util.TypedValue found = new android.util.TypedValue();
                int attribute = Integer.parseInt(value.substring(1));
                layout = context.getTheme().resolveAttribute(attribute, found, true) ? found.resourceId : 0;
            }
        }
        if (layout == 0) {
            throw new InflateException("You must specify a valid layout reference. The layout ID "
                    + attributes.getAttributeValue(null, "layout") + " is not valid.");
        }
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.id,
            android.R.attr.visibility, android.R.attr.layout_width, android.R.attr.layout_height});
        int id = values.getResourceId(0, View.NO_ID);
        int visibility = values.getInt(1, -1);
        boolean hasSize = values.hasValue(2) && values.hasValue(3);
        values.recycle();
        try (XmlResourceParser inner = context.getResources().getLayout(layout)) {
            while (inner.getEventType() != XmlPullParser.START_TAG) {
                if (inner.next() == XmlPullParser.END_DOCUMENT) {
                    throw new InflateException("No start tag found!");
                }
            }
            if (inner.getName().equals("merge")) {
                inflateInside(inner, parent, context, inner, false);
            } else {
                View view = make(parent, inner.getName(), context, inner);
                ViewGroup.LayoutParams params = parent.generateLayoutParams(hasSize ? attributes : inner);
                inflateInside(inner, view, view.getContext(), inner, true);
                if (id != View.NO_ID) {
                    view.setId(id);
                }
                if (visibility >= 0) {
                    view.setVisibility(visibility * 4);
                }
                parent.addView(view, params);
            }
        }
        skip(parser);
    }

    private static Context themed(Context context, AttributeSet attributes) {
        TypedArray values = context.obtainStyledAttributes(attributes, THEME);
        int theme = values.getResourceId(0, 0);
        values.recycle();
        return theme == 0 ? context : new ContextThemeWrapper(context, theme);
    }

    private static View ask(Factory factory, View parent, String name, Context context, AttributeSet attributes) {
        return factory instanceof Factory2 ? ((Factory2) factory).onCreateView(parent, name, context, attributes)
                : factory == null ? null : factory.onCreateView(name, context, attributes);
    }

    private View make(View parent, String name, Context context, AttributeSet attributes) {
        if (name.equals("view")) {
            name = attributes.getAttributeValue(null, "class");
        }
        context = themed(context, attributes);
        try {
            View view = ask(factory2 != null ? factory2 : factory, parent, name, context, attributes);
            if (view == null && activity != null) {
                view = activity.onCreateView(parent, name, context, attributes);
            }
            if (view == null) {
                view = name.indexOf('.') < 0 ? onCreateView(context, parent, name, attributes) : createView(context,
                        name, null, attributes);
            }
            return view;
        } catch (ClassNotFoundException error) {
            throw new InflateException(attributes.getPositionDescription() + ": Error inflating class " + name,
                    error);
        }
    }

    public final View createView(String name, String prefix, AttributeSet attributes) throws ClassNotFoundException,
            InflateException {
        return createView(mContext, name, prefix, attributes);
    }

    public final View createView(Context context, String name, String prefix, AttributeSet attributes)
            throws ClassNotFoundException, InflateException {
        String whole = prefix == null ? name : prefix + name;
        Constructor<? extends View> constructor = KNOWN.get(whole);
        try {
            if (constructor == null) {
                Class<? extends View> kind = Class.forName(whole, false, context.getClassLoader()).asSubclass(
                        View.class);
                if (filter != null && !filter.onLoadClass(kind)) {
                    throw new InflateException("Class not allowed to be inflated " + whole);
                }
                constructor = kind.getConstructor(WANTED);
                constructor.setAccessible(true);
                KNOWN.put(whole, constructor);
            }
            View view = constructor.newInstance(context, attributes);
            if (view instanceof ViewStub) {
                ((ViewStub) view).setLayoutInflater(cloneInContext(context));
            }
            return view;
        } catch (NoSuchMethodException | InstantiationException | IllegalAccessException | ClassCastException error) {
            throw new InflateException(attributes.getPositionDescription() + ": Error inflating class " + whole,
                    error);
        } catch (InvocationTargetException error) {
            throw new InflateException(attributes.getPositionDescription() + ": Error inflating class " + whole,
                    error.getCause());
        }
    }

    protected View onCreateView(String name, AttributeSet attributes) throws ClassNotFoundException {
        return createView(name, "android.view.", attributes);
    }

    protected View onCreateView(View parent, String name, AttributeSet attributes) throws ClassNotFoundException {
        return onCreateView(name, attributes);
    }

    public View onCreateView(Context context, View parent, String name, AttributeSet attributes)
            throws ClassNotFoundException {
        for (String prefix : new String[] {"android.widget.", "android.view.", "android.webkit.", "android.app."}) {
            try {
                return createView(context, name, prefix, attributes);
            } catch (ClassNotFoundException error) {
                // It is in another package.
            }
        }
        throw new ClassNotFoundException(name);
    }
}

