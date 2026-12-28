package java.util.stream;

import java.util.List;
import java.util.function.Function;

/** Makes one thing out of all items of a stream. */
public final class Collector<T, A, R> {
    final Function<List<T>, R> make;

    Collector(Function<List<T>, R> make) {
        this.make = make;
    }
}
