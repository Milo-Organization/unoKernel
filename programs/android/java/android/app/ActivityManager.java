package android.app;

import android.content.pm.ConfigurationInfo;
import android.graphics.Bitmap;
import android.os.Debug;
import java.util.ArrayList;
import java.util.List;

public class ActivityManager {
    public static final int LOCK_TASK_MODE_LOCKED = 1;
    public static final int LOCK_TASK_MODE_NONE = 0;
    public static final int LOCK_TASK_MODE_PINNED = 2;
    public static final int MOVE_TASK_NO_USER_ACTION = 2;
    public static final int MOVE_TASK_WITH_HOME = 1;
    public static final int RECENT_IGNORE_UNAVAILABLE = 2;
    public static final int RECENT_WITH_EXCLUDED = 1;

    public static class MemoryInfo {
        public long availMem;
        public long totalMem;
        public long threshold;
        public boolean lowMemory;
    }

    public static class RunningAppProcessInfo {
        public static final int IMPORTANCE_BACKGROUND = 400;
        public static final int IMPORTANCE_CACHED = 400;
        public static final int IMPORTANCE_CANT_SAVE_STATE = 350;
        public static final int IMPORTANCE_EMPTY = 500;
        public static final int IMPORTANCE_FOREGROUND = 100;
        public static final int IMPORTANCE_FOREGROUND_SERVICE = 125;
        public static final int IMPORTANCE_GONE = 1000;
        public static final int IMPORTANCE_PERCEPTIBLE = 230;
        public static final int IMPORTANCE_PERCEPTIBLE_PRE_26 = 130;
        public static final int IMPORTANCE_SERVICE = 300;
        public static final int IMPORTANCE_TOP_SLEEPING = 325;
        public static final int IMPORTANCE_TOP_SLEEPING_PRE_28 = 150;
        public static final int IMPORTANCE_VISIBLE = 200;
        public static final int REASON_PROVIDER_IN_USE = 1;
        public static final int REASON_SERVICE_IN_USE = 2;
        public static final int REASON_UNKNOWN = 0;
        public String processName;
        public int pid;
        public int uid;
        public String[] pkgList;
        public int importance = IMPORTANCE_FOREGROUND;

        public RunningAppProcessInfo() {
        }

        public RunningAppProcessInfo(String name, int id, String[] packages) {
            processName = name;
            pid = id;
            pkgList = packages;
        }
    }

    public static class TaskDescription {
        private final String label;
        private final int color;

        public TaskDescription() {
            this(null, null, 0);
        }

        public TaskDescription(String label) {
            this(label, null, 0);
        }

        public TaskDescription(String label, int icon) {
            this(label, null, 0);
        }

        public TaskDescription(String label, int icon, int color) {
            this(label, null, color);
        }

        public TaskDescription(String label, Bitmap icon) {
            this(label, icon, 0);
        }

        public TaskDescription(String label, Bitmap icon, int color) {
            this.label = label;
            this.color = color;
        }

        public String getLabel() {
            return label;
        }

        public int getPrimaryColor() {
            return color;
        }

        public static class Builder {
            private String label;
            private int color;

            public Builder setLabel(String label) {
                this.label = label;
                return this;
            }

            public Builder setIcon(int id) {
                return this;
            }

            public Builder setPrimaryColor(int color) {
                this.color = color;
                return this;
            }

            public Builder setBackgroundColor(int color) {
                return this;
            }

            public Builder setStatusBarColor(int color) {
                return this;
            }

            public Builder setNavigationBarColor(int color) {
                return this;
            }

            public TaskDescription build() {
                return new TaskDescription(label, null, color);
            }
        }
    }

    public int getMemoryClass() {
        return (int) (Runtime.getRuntime().maxMemory() >> 20);
    }

    public int getLargeMemoryClass() {
        return getMemoryClass();
    }

    public boolean isLowRamDevice() {
        return false;
    }

    public void getMemoryInfo(MemoryInfo info) {
        Runtime runtime = Runtime.getRuntime();
        info.totalMem = runtime.maxMemory();
        info.availMem = runtime.maxMemory() - runtime.totalMemory() + runtime.freeMemory();
        info.threshold = info.totalMem / 16;
        info.lowMemory = info.availMem < info.threshold;
    }

    public static void getMyMemoryState(RunningAppProcessInfo info) {
        info.importance = RunningAppProcessInfo.IMPORTANCE_FOREGROUND;
    }

    public List<RunningAppProcessInfo> getRunningAppProcesses() {
        String name = Application.getProcessName();
        List<RunningAppProcessInfo> result = new ArrayList<>();
        result.add(new RunningAppProcessInfo(name, android.os.Process.myPid(), new String[] {name}));
        return result;
    }

    public Debug.MemoryInfo[] getProcessMemoryInfo(int[] processes) {
        return new Debug.MemoryInfo[0];
    }

    public ConfigurationInfo getDeviceConfigurationInfo() {
        return new ConfigurationInfo();
    }

    public int getLauncherLargeIconDensity() {
        return 240;
    }

    public int getLauncherLargeIconSize() {
        return 72;
    }

    public static boolean isUserAMonkey() {
        return false;
    }

    public static boolean isRunningInTestHarness() {
        return false;
    }

    public boolean isBackgroundRestricted() {
        return false;
    }

    public int getLockTaskModeState() {
        return LOCK_TASK_MODE_NONE;
    }

    public boolean clearApplicationUserData() {
        return false;
    }
}
