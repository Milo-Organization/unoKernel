package android.os;

public final class PowerManager {
    public static final int PARTIAL_WAKE_LOCK = 1;
    public static final int SCREEN_DIM_WAKE_LOCK = 6;
    public static final int SCREEN_BRIGHT_WAKE_LOCK = 10;
    public static final int FULL_WAKE_LOCK = 26;
    public static final int ACQUIRE_CAUSES_WAKEUP = 0x10000000;

    public final class WakeLock {
        private boolean isHeld;

        public void acquire() {
            isHeld = true;
        }

        public void acquire(long milliseconds) {
            isHeld = true;
        }

        public void release() {
            isHeld = false;
        }

        public boolean isHeld() {
            return isHeld;
        }

        public void setReferenceCounted(boolean isCounted) {
        }
    }

    public WakeLock newWakeLock(int level, String tag) {
        return new WakeLock();
    }

    public boolean isInteractive() {
        return true;
    }

    public boolean isScreenOn() {
        return true;
    }

    public boolean isPowerSaveMode() {
        return false;
    }

    public boolean isDeviceIdleMode() {
        return false;
    }

    public boolean isIgnoringBatteryOptimizations(String name) {
        return true;
    }
}
