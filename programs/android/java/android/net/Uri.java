package android.net;

import java.io.File;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;

public final class Uri implements android.os.Parcelable, Comparable<Uri> {
    public static final Uri EMPTY = new Uri("");
    private static final String HEX = "0123456789ABCDEF";

    private final String text;
    private final String scheme;
    private final String authority;
    private final String path;
    private final String query;
    private final String fragment;

    private Uri(String text) {
        this.text = text;
        int hash = text.indexOf('#');
        fragment = hash < 0 ? null : text.substring(hash + 1);
        String rest = hash < 0 ? text : text.substring(0, hash);
        int colon = rest.indexOf(':');
        int stop = rest.indexOf('/');
        int mark = rest.indexOf('?');
        boolean hasScheme = colon > 0 && (stop < 0 || colon < stop) && (mark < 0 || colon < mark);
        scheme = hasScheme ? rest.substring(0, colon) : null;
        rest = hasScheme ? rest.substring(colon + 1) : rest;
        mark = rest.indexOf('?');
        query = mark < 0 ? null : rest.substring(mark + 1);
        rest = mark < 0 ? rest : rest.substring(0, mark);
        if (rest.startsWith("//")) {
            int end = rest.indexOf('/', 2);
            authority = end < 0 ? rest.substring(2) : rest.substring(2, end);
            path = end < 0 ? "" : rest.substring(end);
        } else {
            authority = null;
            path = rest;
        }
    }

    public static Uri parse(String text) {
        return new Uri(text);
    }

    public static Uri fromFile(File file) {
        return new Uri("file://" + encode(file.getAbsolutePath(), "/"));
    }

    public static Uri fromParts(String scheme, String part, String fragment) {
        return new Uri(encode(scheme) + ":" + encode(part) + (fragment == null ? "" : "#" + encode(fragment)));
    }

    public static Uri withAppendedPath(Uri base, String part) {
        return base.buildUpon().appendEncodedPath(part).build();
    }

    public static String encode(String text) {
        return encode(text, null);
    }

    public static String encode(String text, String allowed) {
        if (text == null) {
            return null;
        }
        StringBuilder result = new StringBuilder();
        for (byte each : text.getBytes(java.nio.charset.StandardCharsets.UTF_8)) {
            char letter = (char) (each & 0xFF);
            boolean isFine = letter >= 'a' && letter <= 'z' || letter >= 'A' && letter <= 'Z' || letter >= '0'
                    && letter <= '9' || "_-!.~'()*".indexOf(letter) >= 0 || letter < 128 && allowed != null
                    && allowed.indexOf(letter) >= 0;
            if (isFine) {
                result.append(letter);
            } else {
                result.append('%').append(HEX.charAt(letter >> 4)).append(HEX.charAt(letter & 15));
            }
        }
        return result.toString();
    }

    public static String decode(String text) {
        if (text == null || text.indexOf('%') < 0) {
            return text;
        }
        byte[] from = text.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        byte[] result = new byte[from.length];
        int count = 0;
        for (int i = 0; i < from.length; i++) {
            int high = from[i] == '%' && i + 2 < from.length ? Character.digit((char) from[i + 1], 16) : -1;
            int low = high < 0 ? -1 : Character.digit((char) from[i + 2], 16);
            if (low >= 0) {
                result[count++] = (byte) (high << 4 | low);
                i += 2;
            } else {
                result[count++] = from[i];
            }
        }
        return new String(result, 0, count, java.nio.charset.StandardCharsets.UTF_8);
    }

    public boolean isHierarchical() {
        return scheme == null || path.startsWith("/") || authority != null || path.isEmpty();
    }

    public boolean isOpaque() {
        return !isHierarchical();
    }

    public boolean isRelative() {
        return scheme == null;
    }

    public boolean isAbsolute() {
        return scheme != null;
    }

    public String getScheme() {
        return scheme;
    }

    public String getSchemeSpecificPart() {
        return decode(getEncodedSchemeSpecificPart());
    }

    public String getEncodedSchemeSpecificPart() {
        return (authority == null ? "" : "//" + authority) + path + (query == null ? "" : "?" + query);
    }

    public String getAuthority() {
        return decode(authority);
    }

    public String getEncodedAuthority() {
        return authority;
    }

    public String getUserInfo() {
        int at = authority == null ? -1 : authority.lastIndexOf('@');
        return at < 0 ? null : decode(authority.substring(0, at));
    }

    public String getHost() {
        if (authority == null) {
            return null;
        }
        String host = authority.substring(authority.lastIndexOf('@') + 1);
        int colon = host.lastIndexOf(':');
        return decode(colon > host.lastIndexOf(']') ? host.substring(0, colon) : host);
    }

    public int getPort() {
        int colon = authority == null ? -1 : authority.lastIndexOf(':');
        try {
            return colon <= (authority == null ? 0 : authority.lastIndexOf(']')) ? -1 : Integer.parseInt(
                    authority.substring(colon + 1));
        } catch (NumberFormatException error) {
            return -1;
        }
    }

    public String getPath() {
        return isOpaque() ? null : decode(path);
    }

    public String getEncodedPath() {
        return isOpaque() ? null : path;
    }

    public String getQuery() {
        return decode(query);
    }

    public String getEncodedQuery() {
        return query;
    }

    public String getFragment() {
        return decode(fragment);
    }

    public String getEncodedFragment() {
        return fragment;
    }

    public List<String> getPathSegments() {
        List<String> parts = new ArrayList<>();
        if (!isOpaque()) {
            for (String part : path.split("/")) {
                if (!part.isEmpty()) {
                    parts.add(decode(part));
                }
            }
        }
        return Collections.unmodifiableList(parts);
    }

    public String getLastPathSegment() {
        List<String> parts = getPathSegments();
        return parts.isEmpty() ? null : parts.get(parts.size() - 1);
    }

    public Set<String> getQueryParameterNames() {
        Set<String> names = new LinkedHashSet<>();
        for (String part : query == null ? new String[0] : query.split("&")) {
            int equal = part.indexOf('=');
            if (!part.isEmpty()) {
                names.add(decode(equal < 0 ? part : part.substring(0, equal)));
            }
        }
        return names;
    }

    public List<String> getQueryParameters(String name) {
        List<String> values = new ArrayList<>();
        for (String part : query == null ? new String[0] : query.split("&")) {
            int equal = part.indexOf('=');
            if (decode(equal < 0 ? part : part.substring(0, equal)).equals(name)) {
                values.add(equal < 0 ? "" : decode(part.substring(equal + 1).replace('+', ' ')));
            }
        }
        return values;
    }

    public String getQueryParameter(String name) {
        List<String> values = getQueryParameters(name);
        return values.isEmpty() ? null : values.get(0);
    }

    public boolean getBooleanQueryParameter(String name, boolean fallback) {
        String value = getQueryParameter(name);
        return value == null ? fallback : !value.equalsIgnoreCase("false") && !value.equals("0");
    }

    public Uri normalizeScheme() {
        return scheme == null ? this : buildUpon().scheme(scheme.toLowerCase()).build();
    }

    public Builder buildUpon() {
        Builder builder = new Builder();
        builder.scheme = scheme;
        builder.authority = authority;
        builder.path = path;
        builder.query = query;
        builder.fragment = fragment;
        return builder;
    }

    public static final class Builder {
        private String scheme;
        private String authority;
        private String path = "";
        private String query;
        private String fragment;

        public Builder scheme(String scheme) {
            this.scheme = scheme;
            return this;
        }

        public Builder opaquePart(String part) {
            path = encode(part);
            return this;
        }

        public Builder encodedOpaquePart(String part) {
            path = part;
            return this;
        }

        public Builder authority(String authority) {
            return encodedAuthority(encode(authority, ":@"));
        }

        public Builder encodedAuthority(String authority) {
            this.authority = authority;
            return this;
        }

        public Builder path(String path) {
            return encodedPath(encode(path, "/"));
        }

        public Builder encodedPath(String path) {
            this.path = path;
            return this;
        }

        public Builder appendPath(String part) {
            return appendEncodedPath(encode(part));
        }

        public Builder appendEncodedPath(String part) {
            path = path.endsWith("/") ? path + part : path + "/" + part;
            return this;
        }

        public Builder query(String query) {
            return encodedQuery(encode(query, "=&"));
        }

        public Builder encodedQuery(String query) {
            this.query = query;
            return this;
        }

        public Builder appendQueryParameter(String name, String value) {
            String part = encode(name) + "=" + encode(value);
            query = query == null || query.isEmpty() ? part : query + "&" + part;
            return this;
        }

        public Builder clearQuery() {
            query = null;
            return this;
        }

        public Builder fragment(String fragment) {
            return encodedFragment(encode(fragment));
        }

        public Builder encodedFragment(String fragment) {
            this.fragment = fragment;
            return this;
        }

        public Uri build() {
            StringBuilder text = new StringBuilder();
            if (scheme != null) {
                text.append(scheme).append(':');
            }
            if (authority != null) {
                text.append("//").append(authority);
                if (!path.isEmpty() && !path.startsWith("/")) {
                    text.append('/');
                }
            }
            text.append(path);
            if (query != null) {
                text.append('?').append(query);
            }
            if (fragment != null) {
                text.append('#').append(fragment);
            }
            return new Uri(text.toString());
        }

        @Override
        public String toString() {
            return build().toString();
        }
    }

    @Override
    public int compareTo(Uri other) {
        return text.compareTo(other.text);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Uri && ((Uri) other).text.equals(text);
    }

    @Override
    public int hashCode() {
        return text.hashCode();
    }

    @Override
    public String toString() {
        return text;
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
