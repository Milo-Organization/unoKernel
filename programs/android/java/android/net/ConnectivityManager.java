package android.net;

import android.os.Handler;
import android.os.Looper;

/** Says that there is a network. Whether it works shows when someone uses it. */
public class ConnectivityManager {
    public static final String CONNECTIVITY_ACTION = "android.net.conn.CONNECTIVITY_CHANGE";
    public static final String EXTRA_CAPTIVE_PORTAL = "android.net.extra.CAPTIVE_PORTAL";
    public static final String EXTRA_CAPTIVE_PORTAL_URL = "android.net.extra.CAPTIVE_PORTAL_URL";
    public static final String EXTRA_EXTRA_INFO = "extraInfo";
    public static final String EXTRA_IS_FAILOVER = "isFailover";
    public static final String EXTRA_NETWORK = "android.net.extra.NETWORK";
    public static final String EXTRA_NETWORK_INFO = "networkInfo";
    public static final String EXTRA_NETWORK_REQUEST = "android.net.extra.NETWORK_REQUEST";
    public static final String EXTRA_NETWORK_TYPE = "networkType";
    public static final String EXTRA_NO_CONNECTIVITY = "noConnectivity";
    public static final String EXTRA_OTHER_NETWORK_INFO = "otherNetwork";
    public static final String EXTRA_REASON = "reason";
    public static final int RESTRICT_BACKGROUND_STATUS_DISABLED = 1;
    public static final int RESTRICT_BACKGROUND_STATUS_ENABLED = 3;
    public static final int RESTRICT_BACKGROUND_STATUS_WHITELISTED = 2;
    public static final int TYPE_BLUETOOTH = 7;
    public static final int TYPE_DUMMY = 8;
    public static final int TYPE_ETHERNET = 9;
    public static final int TYPE_MOBILE = 0;
    public static final int TYPE_MOBILE_DUN = 4;
    public static final int TYPE_MOBILE_HIPRI = 5;
    public static final int TYPE_MOBILE_MMS = 2;
    public static final int TYPE_MOBILE_SUPL = 3;
    public static final int TYPE_VPN = 17;
    public static final int TYPE_WIFI = 1;
    public static final int TYPE_WIMAX = 6;

    public static class NetworkCallback {
        public void onAvailable(Network network) {
        }

        public void onLosing(Network network, int time) {
        }

        public void onLost(Network network) {
        }

        public void onUnavailable() {
        }

        public void onCapabilitiesChanged(Network network, NetworkCapabilities capabilities) {
        }
    }

    public NetworkInfo getActiveNetworkInfo() {
        return new NetworkInfo();
    }

    public NetworkInfo getNetworkInfo(int kind) {
        return kind == TYPE_WIFI ? new NetworkInfo() : null;
    }

    public NetworkInfo[] getAllNetworkInfo() {
        return new NetworkInfo[] {new NetworkInfo()};
    }

    public Network getActiveNetwork() {
        return new Network();
    }

    public Network[] getAllNetworks() {
        return new Network[] {new Network()};
    }

    public NetworkCapabilities getNetworkCapabilities(Network network) {
        return network == null ? null : new NetworkCapabilities();
    }

    public boolean isActiveNetworkMetered() {
        return false;
    }

    public int getRestrictBackgroundStatus() {
        return RESTRICT_BACKGROUND_STATUS_DISABLED;
    }

    public void registerDefaultNetworkCallback(NetworkCallback callback) {
        new Handler(Looper.getMainLooper()).post(() -> {
            Network network = new Network();
            callback.onAvailable(network);
            callback.onCapabilitiesChanged(network, new NetworkCapabilities());
        });
    }

    public void registerDefaultNetworkCallback(NetworkCallback callback, Handler handler) {
        registerDefaultNetworkCallback(callback);
    }

    public void registerNetworkCallback(NetworkRequest request, NetworkCallback callback) {
        registerDefaultNetworkCallback(callback);
    }

    public void registerNetworkCallback(NetworkRequest request, NetworkCallback callback, Handler handler) {
        registerDefaultNetworkCallback(callback);
    }

    public void requestNetwork(NetworkRequest request, NetworkCallback callback) {
        registerDefaultNetworkCallback(callback);
    }

    public void unregisterNetworkCallback(NetworkCallback callback) {
    }
}
