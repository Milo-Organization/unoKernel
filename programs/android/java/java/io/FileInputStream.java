package java.io;

public class FileInputStream extends ByteArrayInputStream {
    private final File file;

    public FileInputStream(File file) throws FileNotFoundException {
        super(all(file));
        this.file = file;
    }

    public FileInputStream(String path) throws FileNotFoundException {
        this(new File(path));
    }

    public FileInputStream(FileDescriptor file) {
        super(new byte[0]);
        this.file = file.file;
        try {
            buf = all(this.file);
            count = buf.length;
        } catch (FileNotFoundException error) {
            throw new IllegalStateException(error);
        }
    }

    private static byte[] all(File file) throws FileNotFoundException {
        byte[] bytes = Disk.read(file.getAbsolutePath());
        if (bytes == null) {
            throw new FileNotFoundException(file.getPath() + ": open failed");
        }
        return bytes;
    }

    public final FileDescriptor getFD() {
        return new FileDescriptor(file);
    }
}
