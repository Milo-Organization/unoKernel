package java.lang;

public final class StackTraceElement implements java.io.Serializable {
    private final String type;
    private final String method;
    private final String file;
    private final int line;

    public StackTraceElement(String type, String method, String file, int line) {
        this.type = type;
        this.method = method;
        this.file = file;
        this.line = line;
    }

    public String getClassName() {
        return type;
    }

    public String getMethodName() {
        return method;
    }

    public String getFileName() {
        return file;
    }

    public int getLineNumber() {
        return line;
    }

    public boolean isNativeMethod() {
        return false;
    }

    @Override
    public String toString() {
        return type + "." + method + "(" + (file == null ? "Unknown Source" : file) + ")";
    }
}
