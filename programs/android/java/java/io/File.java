package java.io;

import java.util.ArrayList;
import java.util.List;

public class File implements Serializable, Comparable<File> {
    public static final char separatorChar = '/';
    public static final String separator = "/";
    public static final char pathSeparatorChar = ':';
    public static final String pathSeparator = ":";

    private final String path;

    public File(String path) {
        StringBuilder clean = new StringBuilder();
        for (int i = 0; i < path.length(); i++) {
            char letter = path.charAt(i);
            if (letter != '/' || clean.length() == 0 || clean.charAt(clean.length() - 1) != '/') {
                clean.append(letter);
            }
        }
        if (clean.length() > 1 && clean.charAt(clean.length() - 1) == '/') {
            clean.setLength(clean.length() - 1);
        }
        this.path = clean.toString();
    }

    public File(String folder, String name) {
        this(folder == null ? name : folder + "/" + name);
    }

    public File(File folder, String name) {
        this(folder == null ? name : folder.path + "/" + name);
    }

    public String getName() {
        return path.substring(path.lastIndexOf('/') + 1);
    }

    public String getPath() {
        return path;
    }

    public String getParent() {
        int place = path.lastIndexOf('/');
        return place < 0 || path.length() == 1 ? null : place == 0 ? "/" : path.substring(0, place);
    }

    public File getParentFile() {
        String parent = getParent();
        return parent == null ? null : new File(parent);
    }

    public boolean isAbsolute() {
        return path.startsWith("/");
    }

    public String getAbsolutePath() {
        return isAbsolute() ? path : "/" + path;
    }

    public File getAbsoluteFile() {
        return new File(getAbsolutePath());
    }

    public String getCanonicalPath() throws IOException {
        List<String> parts = new ArrayList<>();
        for (String part : getAbsolutePath().split("/")) {
            if (part.equals("..")) {
                if (!parts.isEmpty()) {
                    parts.remove(parts.size() - 1);
                }
            } else if (!part.isEmpty() && !part.equals(".")) {
                parts.add(part);
            }
        }
        return "/" + String.join("/", parts);
    }

    public File getCanonicalFile() throws IOException {
        return new File(getCanonicalPath());
    }

    private long describe(int what) {
        return Disk.describe(getAbsolutePath(), what);
    }

    public boolean exists() {
        return describe(Disk.KIND) != 0;
    }

    public boolean isFile() {
        return describe(Disk.KIND) == 1;
    }

    public boolean isDirectory() {
        return describe(Disk.KIND) == 2;
    }

    public boolean isHidden() {
        return getName().startsWith(".");
    }

    public boolean canRead() {
        return exists();
    }

    public boolean canWrite() {
        return exists();
    }

    public boolean canExecute() {
        return exists();
    }

    public boolean setReadable(boolean isReadable) {
        return exists();
    }

    public boolean setWritable(boolean isWritable) {
        return exists();
    }

    public boolean setLastModified(long time) {
        return false;
    }

    public long length() {
        return describe(Disk.SIZE);
    }

    public long lastModified() {
        return describe(Disk.TIME);
    }

    public long getFreeSpace() {
        return 1L << 30;
    }

    public long getUsableSpace() {
        return 1L << 30;
    }

    public long getTotalSpace() {
        return 1L << 30;
    }

    public boolean createNewFile() throws IOException {
        if (exists()) {
            return false;
        }
        if (!Disk.write(getAbsolutePath(), new byte[0], 0)) {
            throw new IOException("cannot create " + path);
        }
        return true;
    }

    public static File createTempFile(String start, String end) throws IOException {
        return createTempFile(start, end, null);
    }

    public static File createTempFile(String start, String end, File folder) throws IOException {
        String real = folder == null ? System.getProperty("java.io.tmpdir") : folder.path;
        File file;
        do {
            file = new File(real, start + Long.toHexString(System.nanoTime()) + (end == null ? ".tmp" : end));
        } while (!file.createNewFile());
        return file;
    }

    public boolean mkdir() {
        return !exists() && Disk.makeFolder(getAbsolutePath());
    }

    public boolean mkdirs() {
        if (exists()) {
            return false;
        }
        File parent = getAbsoluteFile().getParentFile();
        if (parent != null && !parent.exists()) {
            parent.mkdirs();
        }
        return mkdir();
    }

    public boolean delete() {
        return exists() && Disk.remove(getAbsolutePath());
    }

    public void deleteOnExit() {
    }

    public boolean renameTo(File other) {
        if (other.isFile()) {
            other.delete();
        }
        return Disk.move(getAbsolutePath(), other.getAbsolutePath());
    }

    public String[] list() {
        return isDirectory() ? Disk.list(getAbsolutePath()) : null;
    }

    public String[] list(FilenameFilter filter) {
        String[] names = list();
        if (names == null || filter == null) {
            return names;
        }
        List<String> left = new ArrayList<>();
        for (String name : names) {
            if (filter.accept(this, name)) {
                left.add(name);
            }
        }
        return left.toArray(new String[0]);
    }

    public File[] listFiles() {
        return listFiles((FilenameFilter) null);
    }

    public File[] listFiles(FilenameFilter filter) {
        String[] names = list(filter);
        if (names == null) {
            return null;
        }
        File[] files = new File[names.length];
        for (int i = 0; i < files.length; i++) {
            files[i] = new File(this, names[i]);
        }
        return files;
    }

    public File[] listFiles(FileFilter filter) {
        return listFiles((folder, name) -> filter.accept(new File(folder, name)));
    }

    @Override
    public int compareTo(File other) {
        return path.compareTo(other.path);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof File && ((File) other).path.equals(path);
    }

    @Override
    public int hashCode() {
        return path.hashCode();
    }

    @Override
    public String toString() {
        return path;
    }
}
