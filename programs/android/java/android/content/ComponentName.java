package android.content;

public final class ComponentName implements android.os.Parcelable, Cloneable, Comparable<ComponentName> {
    private final String owner;
    private final String name;

    public ComponentName(String owner, String name) {
        this.owner = owner;
        this.name = name;
    }

    public ComponentName(Context context, String name) {
        this(context.getPackageName(), name);
    }

    public ComponentName(Context context, Class<?> kind) {
        this(context.getPackageName(), kind.getName());
    }

    public static ComponentName createRelative(String owner, String name) {
        return new ComponentName(owner, name.startsWith(".") ? owner + name : name);
    }

    public static ComponentName createRelative(Context context, String name) {
        return createRelative(context.getPackageName(), name);
    }

    public String getPackageName() {
        return owner;
    }

    public String getClassName() {
        return name;
    }

    public String getShortClassName() {
        return name.startsWith(owner + ".") ? name.substring(owner.length()) : name;
    }

    public String flattenToString() {
        return owner + "/" + name;
    }

    public String flattenToShortString() {
        return owner + "/" + getShortClassName();
    }

    public static ComponentName unflattenFromString(String text) {
        int slash = text.indexOf('/');
        return slash < 0 || slash + 1 >= text.length() ? null : createRelative(text.substring(0, slash),
                text.substring(slash + 1));
    }

    @Override
    public ComponentName clone() {
        return new ComponentName(owner, name);
    }

    @Override
    public int compareTo(ComponentName other) {
        return flattenToString().compareTo(other.flattenToString());
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof ComponentName && compareTo((ComponentName) other) == 0;
    }

    @Override
    public int hashCode() {
        return owner.hashCode() + name.hashCode();
    }

    @Override
    public String toString() {
        return "ComponentInfo{" + flattenToString() + "}";
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(android.os.Parcel parcel, int flags) {
        parcel.writeValue(this);
    }
}
