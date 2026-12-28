package java.io;

import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;

public class BufferedReader extends Reader {
    private final Reader in;
    private char[] units = new char[4096];
    private int place;
    private int end;
    private int mark = -1;

    public BufferedReader(Reader in) {
        this.in = in;
    }

    public BufferedReader(Reader in, int room) {
        this(in);
    }

    private boolean fill() throws IOException {
        if (place < end) {
            return true;
        }
        if (mark < 0) {
            place = 0;
            end = 0;
        } else if (end == units.length) {
            units = java.util.Arrays.copyOf(units, end * 2);
        }
        int count = in.read(units, end, units.length - end);
        end += Math.max(count, 0);
        return count > 0;
    }

    @Override
    public synchronized int read() throws IOException {
        return fill() ? units[place++] : -1;
    }

    @Override
    public synchronized int read(char[] to, int start, int count) throws IOException {
        if (count == 0) {
            return 0;
        }
        if (!fill()) {
            return -1;
        }
        int real = Math.min(count, end - place);
        System.arraycopy(units, place, to, start, real);
        place += real;
        return real;
    }

    public synchronized String readLine() throws IOException {
        if (!fill()) {
            return null;
        }
        StringBuilder line = new StringBuilder();
        while (fill()) {
            int start = place;
            while (place < end && units[place] != '\n' && units[place] != '\r') {
                place++;
            }
            line.append(units, start, place - start);
            if (place < end) {
                char last = units[place++];
                if (last == '\r' && fill() && units[place] == '\n') {
                    place++;
                }
                break;
            }
        }
        return line.toString();
    }

    public Stream<String> lines() {
        List<String> lines = new ArrayList<>();
        try {
            for (String line = readLine(); line != null; line = readLine()) {
                lines.add(line);
            }
        } catch (IOException error) {
            throw new UncheckedIOException(error);
        }
        return Stream.from(lines);
    }

    @Override
    public boolean ready() throws IOException {
        return place < end || in.ready();
    }

    @Override
    public boolean markSupported() {
        return true;
    }

    @Override
    public void mark(int limit) {
        mark = place;
    }

    @Override
    public void reset() throws IOException {
        if (mark < 0) {
            throw new IOException("Stream not marked");
        }
        place = mark;
    }

    @Override
    public void close() throws IOException {
        in.close();
    }
}
