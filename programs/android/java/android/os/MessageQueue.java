package android.os;

import java.util.ArrayList;
import java.util.List;

public final class MessageQueue {
    public interface IdleHandler {
        /** Returns whether it wants to be called again. */
        boolean queueIdle();
    }

    /** Waits for what happens outside of the app. Only the main thread has one. */
    public interface Source {
        /** Waits so many milliseconds at most, or until `wake`. */
        void await(long milliseconds);

        void wake();
    }

    static final long NEVER = Long.MAX_VALUE;
    private Message first;
    private boolean isQuitting;
    private final List<IdleHandler> idle = new ArrayList<>();
    private Source source;

    MessageQueue() {
    }

    public void setSource(Source source) {
        this.source = source;
    }

    public synchronized void addIdleHandler(IdleHandler handler) {
        idle.add(handler);
    }

    public synchronized void removeIdleHandler(IdleHandler handler) {
        idle.remove(handler);
    }

    public synchronized boolean isIdle() {
        return first == null || first.when > SystemClock.uptimeMillis();
    }

    boolean add(Message message, long when) {
        synchronized (this) {
            if (isQuitting) {
                return false;
            }
            message.when = when;
            if (first == null || when < first.when) {
                message.next = first;
                first = message;
            } else {
                Message before = first;
                while (before.next != null && before.next.when <= when) {
                    before = before.next;
                }
                message.next = before.next;
                before.next = message;
            }
            notifyAll();
        }
        if (source != null) {
            source.wake();
        }
        return true;
    }

    synchronized boolean remove(Handler target, Runnable callback, int what, Object object, boolean isAll,
            boolean onlyLook) {
        boolean isFound = false;
        Message before = null;
        for (Message each = first; each != null; each = each.next) {
            boolean isRight = each.target == target && (object == null || each.obj == object)
                    && (isAll || (callback != null ? each.callback == callback
                    : each.callback == null && each.what == what));
            if (!isRight) {
                before = each;
                continue;
            }
            isFound = true;
            if (onlyLook) {
                break;
            }
            if (before == null) {
                first = each.next;
            } else {
                before.next = each.next;
            }
        }
        return isFound;
    }

    /** The next message, as soon as it is time for it. Nothing after `quit`. */
    Message next() {
        boolean wasIdle = false;
        while (true) {
            long wait = NEVER;
            List<IdleHandler> handlers = null;
            synchronized (this) {
                if (first != null) {
                    wait = first.when - SystemClock.uptimeMillis();
                    if (wait <= 0) {
                        Message message = first;
                        first = message.next;
                        message.next = null;
                        return message;
                    }
                } else if (isQuitting) {
                    return null;
                }
                if (!wasIdle && !idle.isEmpty()) {
                    handlers = new ArrayList<>(idle);
                }
            }
            if (handlers != null) {
                wasIdle = true;
                for (IdleHandler handler : handlers) {
                    if (!handler.queueIdle()) {
                        removeIdleHandler(handler);
                    }
                }
                continue;
            }
            if (source != null) {
                source.await(wait);
                continue;
            }
            synchronized (this) {
                if (first == null ? !isQuitting : first.when > SystemClock.uptimeMillis()) {
                    try {
                        if (wait == NEVER) {
                            wait();
                        } else {
                            wait(wait);
                        }
                    } catch (InterruptedException error) {
                        // It looks again.
                    }
                }
            }
        }
    }

    void quit(boolean isSafe) {
        synchronized (this) {
            isQuitting = true;
            long now = SystemClock.uptimeMillis();
            if (!isSafe || first != null && first.when > now) {
                first = null;
            }
            for (Message each = first; each != null; each = each.next) {
                if (each.next != null && each.next.when > now) {
                    each.next = null;
                }
            }
            notifyAll();
        }
        if (source != null) {
            source.wake();
        }
    }
}
