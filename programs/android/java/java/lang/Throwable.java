package java.lang;

import java.io.PrintStream;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;

public class Throwable implements java.io.Serializable {
    /** The runtime uses the names of these fields. */
    private String message;
    private Throwable cause;
    private int[] calls;
    private StackTraceElement[] trace;
    private List<Throwable> others;

    public Throwable() {
        fillInStackTrace();
    }

    public Throwable(String message) {
        this.message = message;
        fillInStackTrace();
    }

    public Throwable(String message, Throwable cause) {
        this.message = message;
        this.cause = cause;
        fillInStackTrace();
    }

    public Throwable(Throwable cause) {
        this.message = cause == null ? null : cause.toString();
        this.cause = cause;
        fillInStackTrace();
    }

    protected Throwable(String message, Throwable cause, boolean hasOthers, boolean hasTrace) {
        this.message = message;
        this.cause = cause;
        if (hasTrace) {
            fillInStackTrace();
        }
    }

    public Throwable fillInStackTrace() {
        rememberCalls();
        return this;
    }

    private native void rememberCalls();

    private native StackTraceElement[] readCalls();

    private native String describe();

    public String getMessage() {
        return message;
    }

    public String getLocalizedMessage() {
        return getMessage();
    }

    public Throwable getCause() {
        return cause;
    }

    public Throwable initCause(Throwable cause) {
        this.cause = cause;
        return this;
    }

    public StackTraceElement[] getStackTrace() {
        if (trace == null) {
            trace = readCalls();
        }
        return trace.clone();
    }

    public void setStackTrace(StackTraceElement[] trace) {
        this.trace = trace.clone();
    }

    public final void addSuppressed(Throwable other) {
        if (others == null) {
            others = new ArrayList<>();
        }
        others.add(other);
    }

    public final Throwable[] getSuppressed() {
        return others == null ? new Throwable[0] : others.toArray(new Throwable[0]);
    }

    public void printStackTrace() {
        printStackTrace(System.err);
    }

    public void printStackTrace(PrintStream to) {
        to.print(describe());
    }

    public void printStackTrace(PrintWriter to) {
        to.print(describe());
    }

    @Override
    public String toString() {
        String text = getLocalizedMessage();
        return text == null ? getClass().getName() : getClass().getName() + ": " + text;
    }
}
