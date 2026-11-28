// A made-up ticket desk. It is the input of the golden file of the rule of Java.
package desk;

import java.util.ArrayList;
import java.util.List;

/**
 * A desk that gives tickets.
class NotAClass {}
 */
@Deprecated
public final class Desk {
  private static final int LIMIT = Math.max(1, 3);
  private final List<String> tickets = new ArrayList<>();

  public Desk(int size) {
    if (size > LIMIT) {
      throw new IllegalArgumentException("size");
    }
  }

  /** Gives one ticket. */
  @SuppressWarnings(
      "unchecked")
  public synchronized <T> List<T> give(
      String name,
      T value
  ) {
    tickets.add(name);
    return List.of(value);
  }

  @Override public String toString() {
    return """
class AlsoText {
  public void notAMethod() {}
""";
  }

  static int count()
  {
    return '{';
  }
}

interface Counter {
  int next();

  default void reset() {}
}

public enum Color {
  RED("r"),
  GREEN("g");

  private final String code;

  Color(String code) {
    this.code = code;
  }
}

public record Ticket(String name, int number) {
  public String label() {
    return name + number;
  }
}

sealed interface Shape permits Square {}

non-sealed class Square implements Shape {}
