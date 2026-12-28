package java.lang.reflect;

public class InvocationTargetException extends ReflectiveOperationException {
    public InvocationTargetException(Throwable cause) {
        super(null, cause);
    }

    public InvocationTargetException(Throwable cause, String message) {
        super(message, cause);
    }

    public Throwable getTargetException() {
        return getCause();
    }
}
