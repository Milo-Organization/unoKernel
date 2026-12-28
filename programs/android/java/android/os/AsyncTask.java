package android.os;

import java.util.concurrent.Callable;
import java.util.concurrent.CancellationException;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public abstract class AsyncTask<Params, Progress, Result> {
    public enum Status {
        PENDING, RUNNING, FINISHED
    }

    public static final Executor SERIAL_EXECUTOR = Executors.newSingleThreadExecutor();
    public static final Executor THREAD_POOL_EXECUTOR = Executors.newFixedThreadPool(4);

    private final Handler handler = new Handler(Looper.getMainLooper());
    private volatile Status status = Status.PENDING;
    private volatile boolean isCancelled;
    private FutureTask<Result> future;

    protected abstract Result doInBackground(Params... params);

    protected void onPreExecute() {
    }

    protected void onPostExecute(Result result) {
    }

    protected void onProgressUpdate(Progress... values) {
    }

    protected void onCancelled(Result result) {
        onCancelled();
    }

    protected void onCancelled() {
    }

    public final AsyncTask<Params, Progress, Result> execute(Params... params) {
        return executeOnExecutor(SERIAL_EXECUTOR, params);
    }

    public final AsyncTask<Params, Progress, Result> executeOnExecutor(Executor executor, Params... params) {
        if (status != Status.PENDING) {
            throw new IllegalStateException("Cannot execute task: the task has already been executed");
        }
        status = Status.RUNNING;
        onPreExecute();
        future = new FutureTask<Result>(new Callable<Result>() {
            @Override
            public Result call() {
                return doInBackground(params);
            }
        }) {
            @Override
            protected void done() {
                Result result = null;
                try {
                    result = get();
                } catch (CancellationException | InterruptedException error) {
                    // It has no result.
                } catch (ExecutionException error) {
                    handler.post(() -> {
                        throw new RuntimeException("An error occurred while executing doInBackground()",
                                error.getCause());
                    });
                    return;
                }
                Result last = result;
                handler.post(() -> finish(last));
            }
        };
        executor.execute(future);
        return this;
    }

    public static void execute(Runnable action) {
        SERIAL_EXECUTOR.execute(action);
    }

    private void finish(Result result) {
        if (isCancelled) {
            onCancelled(result);
        } else {
            onPostExecute(result);
        }
        status = Status.FINISHED;
    }

    protected final void publishProgress(Progress... values) {
        if (!isCancelled) {
            handler.post(() -> onProgressUpdate(values));
        }
    }

    public final Status getStatus() {
        return status;
    }

    public final boolean isCancelled() {
        return isCancelled;
    }

    public final boolean cancel(boolean canInterrupt) {
        isCancelled = true;
        return future != null && future.cancel(canInterrupt);
    }

    public final Result get() throws InterruptedException, ExecutionException {
        return future.get();
    }

    public final Result get(long time, TimeUnit unit) throws InterruptedException, ExecutionException,
            TimeoutException {
        return future.get(time, unit);
    }
}
