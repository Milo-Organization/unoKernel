package java.util;

public class Properties extends Hashtable<Object, Object> {
    protected Properties defaults;

    public Properties() {
    }

    public Properties(Properties defaults) {
        this.defaults = defaults;
    }

    public String getProperty(String name) {
        Object value = get(name);
        return value instanceof String ? (String) value : defaults == null ? null : defaults.getProperty(name);
    }

    public String getProperty(String name, String other) {
        String value = getProperty(name);
        return value == null ? other : value;
    }

    public Object setProperty(String name, String value) {
        return put(name, value);
    }

    public Set<String> stringPropertyNames() {
        Set<String> names = new HashSet<>();
        for (Object name : keySet()) {
            names.add((String) name);
        }
        return names;
    }
}
