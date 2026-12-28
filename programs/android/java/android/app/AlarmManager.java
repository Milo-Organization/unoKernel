package android.app;

import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import java.util.HashMap;
import java.util.Map;

/** Wakes the app up at some time, as long as it is open. */
public class AlarmManager {
    public static final String ACTION_NEXT_ALARM_CLOCK_CHANGED = "android.app.action.NEXT_ALARM_CLOCK_CHANGED";
    public static final String ACTION_SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED = "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED";
    public static final int ELAPSED_REALTIME = 3;
    public static final int ELAPSED_REALTIME_WAKEUP = 2;
    public static final long INTERVAL_DAY = 86400000l;
    public static final long INTERVAL_FIFTEEN_MINUTES = 900000l;
    public static final long INTERVAL_HALF_DAY = 43200000l;
    public static final long INTERVAL_HALF_HOUR = 1800000l;
    public static final long INTERVAL_HOUR = 3600000l;
    public static final int RTC = 1;
    public static final int RTC_WAKEUP = 0;

    public interface OnAlarmListener {
        void onAlarm();
    }

    public static final class AlarmClockInfo {
        private final long time;
        private final PendingIntent show;

        public AlarmClockInfo(long time, PendingIntent show) {
            this.time = time;
            this.show = show;
        }

        public long getTriggerTime() {
            return time;
        }

        public PendingIntent getShowIntent() {
            return show;
        }
    }

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Map<Object, Runnable> waiting = new HashMap<>();

    private synchronized void plan(int kind, long time, long again, Object what) {
        remove(what);
        boolean isClock = kind == RTC || kind == RTC_WAKEUP;
        long delay = time - (isClock ? System.currentTimeMillis() : SystemClock.elapsedRealtime());
        Runnable alarm = new Runnable() {
            @Override
            public void run() {
                if (again > 0) {
                    handler.postDelayed(this, again);
                } else {
                    synchronized (AlarmManager.this) {
                        waiting.remove(what);
                    }
                }
                if (what instanceof OnAlarmListener) {
                    ((OnAlarmListener) what).onAlarm();
                } else {
                    try {
                        ((PendingIntent) what).send();
                    } catch (PendingIntent.CanceledException error) {
                        handler.removeCallbacks(this);
                    }
                }
            }
        };
        waiting.put(what, alarm);
        handler.postDelayed(alarm, Math.max(0, delay));
    }

    private synchronized void remove(Object what) {
        Runnable old = waiting.remove(what);
        if (old != null) {
            handler.removeCallbacks(old);
        }
    }

    public void set(int kind, long time, PendingIntent what) {
        plan(kind, time, 0, what);
    }

    public void set(int kind, long time, String tag, OnAlarmListener listener, Handler handler) {
        plan(kind, time, 0, listener);
    }

    public void setExact(int kind, long time, PendingIntent what) {
        plan(kind, time, 0, what);
    }

    public void setExact(int kind, long time, String tag, OnAlarmListener listener, Handler handler) {
        plan(kind, time, 0, listener);
    }

    public void setAndAllowWhileIdle(int kind, long time, PendingIntent what) {
        plan(kind, time, 0, what);
    }

    public void setExactAndAllowWhileIdle(int kind, long time, PendingIntent what) {
        plan(kind, time, 0, what);
    }

    public void setAlarmClock(AlarmClockInfo info, PendingIntent what) {
        plan(RTC_WAKEUP, info.time, 0, what);
    }

    public void setWindow(int kind, long time, long length, PendingIntent what) {
        plan(kind, time, 0, what);
    }

    public void setRepeating(int kind, long time, long again, PendingIntent what) {
        plan(kind, time, again, what);
    }

    public void setInexactRepeating(int kind, long time, long again, PendingIntent what) {
        plan(kind, time, again, what);
    }

    public void cancel(PendingIntent what) {
        remove(what);
    }

    public void cancel(OnAlarmListener listener) {
        remove(listener);
    }

    public boolean canScheduleExactAlarms() {
        return true;
    }

    public AlarmClockInfo getNextAlarmClock() {
        return null;
    }
}
