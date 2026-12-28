package uno;

import android.app.Service;
import android.content.ComponentName;
import android.content.Intent;
import android.content.ServiceConnection;
import android.os.IBinder;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** The parts of an app that work without a window of their own. */
public final class Services {
    private static final class Running {
        final Service service;
        final ComponentName name;
        final List<ServiceConnection> bound = new ArrayList<>();
        IBinder binder;
        boolean isStarted;
        boolean wasBound;
        Intent boundBy;
        int count;

        Running(Service service, ComponentName name) {
            this.service = service;
            this.name = name;
        }
    }

    private final App app;
    private final Map<String, Running> running = new HashMap<>();

    Services(App app) {
        this.app = app;
    }

    private Running get(Intent intent, boolean makes) {
        Manifest.Part part = app.part(app.manifest().services, intent);
        if (part == null) {
            return null;
        }
        Running found = running.get(part.info.name);
        if (found == null && makes) {
            Service service = (Service) App.make(part.info.name);
            found = new Running(service, new ComponentName(part.info.packageName, part.info.name));
            running.put(part.info.name, found);
            service.attach(app.context(), app.application(), this::end);
            service.onCreate();
        }
        return found;
    }

    ComponentName start(Intent intent) {
        Intent copy = new Intent(intent);
        Manifest.Part part = app.part(app.manifest().services, copy);
        if (part == null) {
            return null;
        }
        app.handler().post(() -> {
            Running found = get(copy, true);
            found.isStarted = true;
            found.count++;
            found.service.onStartCommand(copy, 0, found.count);
        });
        return new ComponentName(part.info.packageName, part.info.name);
    }

    boolean stop(Intent intent) {
        Running found = get(intent, false);
        if (found == null) {
            return false;
        }
        found.isStarted = false;
        finish(found);
        return true;
    }

    /** A service ends itself. */
    private void end(Service service, int count) {
        for (Running each : new ArrayList<>(running.values())) {
            if (each.service == service && (count < 0 || count == each.count)) {
                each.isStarted = false;
                finish(each);
            }
        }
    }

    private void finish(Running found) {
        if (found.isStarted || !found.bound.isEmpty()) {
            return;
        }
        app.handler().post(() -> {
            if (!found.isStarted && found.bound.isEmpty() && running.remove(found.service.getClass().getName())
                    != null) {
                found.service.onDestroy();
            }
        });
    }

    boolean bind(Intent intent, ServiceConnection connection) {
        Intent copy = new Intent(intent);
        if (app.part(app.manifest().services, copy) == null) {
            return false;
        }
        app.handler().post(() -> {
            Running found = get(copy, true);
            found.bound.add(connection);
            if (!found.wasBound) {
                found.wasBound = true;
                found.boundBy = copy;
                found.binder = found.service.onBind(copy);
            }
            if (found.binder == null) {
                connection.onNullBinding(found.name);
            } else {
                connection.onServiceConnected(found.name, found.binder);
            }
        });
        return true;
    }

    void unbind(ServiceConnection connection) {
        for (Running each : new ArrayList<>(running.values())) {
            if (each.bound.remove(connection)) {
                if (each.bound.isEmpty() && each.wasBound) {
                    each.wasBound = false;
                    each.service.onUnbind(each.boundBy);
                }
                finish(each);
            }
        }
    }

    boolean isEmpty() {
        for (Running each : running.values()) {
            if (each.isStarted) {
                return false;
            }
        }
        return true;
    }

    void endAll() {
        for (Running each : new ArrayList<>(running.values())) {
            each.service.onDestroy();
        }
        running.clear();
    }
}
