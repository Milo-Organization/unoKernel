package android.os;

public final class CancellationSignal {
    public interface OnCancelListener {
        void onCancel();
    }

    private boolean isCanceled;
    private OnCancelListener listener;

    public boolean isCanceled() {
        return isCanceled;
    }

    public void throwIfCanceled() {
        if (isCanceled) {
            throw new OperationCanceledException();
        }
    }

    public void cancel() {
        if (!isCanceled) {
            isCanceled = true;
            if (listener != null) {
                listener.onCancel();
            }
        }
    }

    public void setOnCancelListener(OnCancelListener listener) {
        this.listener = listener;
    }
}
