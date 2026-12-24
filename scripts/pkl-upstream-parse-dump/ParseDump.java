package org.pkl.parser;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.pkl.parser.syntax.Module;
import org.pkl.parser.syntax.Node;

/**
 * Parse-dump harness for upstream Pkl.
 *
 * <p>This intentionally lives in package {@code org.pkl.parser} so it can call
 * upstream {@link Parser} entrypoints and access {@link ParserError#getPartialParseResult()}.
 *
 * <p>Span indices are in Java {@code char} offsets (UTF-16 code units), matching
 * upstream {@code Span(charIndex, length)} behavior.
 */
public final class ParseDump {
  private static final String SCHEMA_VERSION = "pkl-upstream-parse-dump.v0";

  private enum Entry {
    MODULE,
    EXPR,
    REPL
  }

  private ParseDump() {}

  public static void main(String[] args) throws Exception {
    Entry entry = Entry.MODULE;
    String inputPath = null;
    int maxLeafTextLen = 160;
    int maxDepth = 200;

    for (int i = 0; i < args.length; i++) {
      String arg = args[i];
      if (arg.equals("--entry")) {
        if (i + 1 >= args.length) {
          throw new IllegalArgumentException("--entry requires a value (module|expr|repl)");
        }
        entry = parseEntry(args[++i]);
        continue;
      }
      if (arg.startsWith("--entry=")) {
        entry = parseEntry(arg.substring("--entry=".length()));
        continue;
      }
      if (arg.equals("--max-leaf-text")) {
        if (i + 1 >= args.length) {
          throw new IllegalArgumentException("--max-leaf-text requires an integer");
        }
        maxLeafTextLen = Integer.parseInt(args[++i]);
        continue;
      }
      if (arg.startsWith("--max-leaf-text=")) {
        maxLeafTextLen = Integer.parseInt(arg.substring("--max-leaf-text=".length()));
        continue;
      }
      if (arg.equals("--max-depth")) {
        if (i + 1 >= args.length) {
          throw new IllegalArgumentException("--max-depth requires an integer");
        }
        maxDepth = Integer.parseInt(args[++i]);
        continue;
      }
      if (arg.startsWith("--max-depth=")) {
        maxDepth = Integer.parseInt(arg.substring("--max-depth=".length()));
        continue;
      }
      if (arg.equals("-h") || arg.equals("--help")) {
        printUsage();
        return;
      }
      if (arg.startsWith("-")) {
        throw new IllegalArgumentException("unknown flag: " + arg);
      }
      if (inputPath == null) {
        inputPath = arg;
      } else {
        throw new IllegalArgumentException("unexpected extra argument: " + arg);
      }
    }

    if (inputPath == null) {
      printUsage();
      throw new IllegalArgumentException("missing input file path (or '-')");
    }

    String input = readInput(inputPath);
    char[] source = input.toCharArray();

    Parser parser = new Parser();
    Node root = null;
    ParserError parseError = null;

    try {
      switch (entry) {
        case MODULE -> root = parser.parseModule(input);
        case EXPR -> root = parser.parseExpressionInput(input);
        case REPL -> root = parser.parseReplInput(input);
      }
    } catch (ParserError err) {
      parseError = err;
      if (entry == Entry.MODULE) {
        Module partial = err.getPartialParseResult();
        if (partial != null) {
          root = partial;
        }
      }
    }

    System.out.println("# " + SCHEMA_VERSION);
    System.out.println("# entry: " + entry.name().toLowerCase());
    System.out.println("# fields: path\tkind\tstart_utf16\tend_utf16\tlen\tleaf_text_json");

    if (parseError != null) {
      System.out.println("# error: " + jsonString(parseError.getMessage()));
      Span errSpan = parseError.span();
      System.out.println(
          "# error_span_utf16: "
              + errSpan.charIndex()
              + ".."
              + (errSpan.charIndex() + errSpan.length()));
    }

    if (root == null) {
      System.exit(1);
      return;
    }

    dumpNode(root, "0", source, 0, maxDepth, maxLeafTextLen);

    if (parseError != null) {
      System.exit(1);
    }
  }

  private static void printUsage() {
    System.out.println(
        "Usage: ParseDump [--entry module|expr|repl] [--max-leaf-text N] [--max-depth N] <file.pkl|->");
  }

  private static Entry parseEntry(String raw) {
    return switch (raw) {
      case "module" -> Entry.MODULE;
      case "expr" -> Entry.EXPR;
      case "repl" -> Entry.REPL;
      default ->
          throw new IllegalArgumentException(
              "invalid --entry: " + raw + " (expected module|expr|repl)");
    };
  }

  private static String readInput(String inputPath) throws IOException {
    if (inputPath.equals("-")) {
      StringBuilder buf = new StringBuilder();
      try (BufferedReader reader =
          new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8))) {
        String line;
        while ((line = reader.readLine()) != null) {
          buf.append(line);
          buf.append('\n');
        }
      }
      return buf.toString();
    }

    return Files.readString(Path.of(inputPath), StandardCharsets.UTF_8);
  }

  private static void dumpNode(
      Node node,
      String path,
      char[] source,
      int depth,
      int maxDepth,
      int maxLeafTextLen) {
    if (depth > maxDepth) {
      return;
    }

    Span span = node.span();
    int start = span.charIndex();
    int len = span.length();
    int end = start + len;
    String kind = node.getClass().getSimpleName();

    List<? extends Node> children = safeChildren(node);
    boolean isLeaf = children == null || children.isEmpty();

    String leafText = "";
    if (isLeaf) {
      leafText = new String(source, start, len);
      if (leafText.length() > maxLeafTextLen && maxLeafTextLen >= 0) {
        leafText = leafText.substring(0, maxLeafTextLen) + "…";
      }
    }

    System.out.println(
        path
            + "\t"
            + kind
            + "\t"
            + start
            + "\t"
            + end
            + "\t"
            + len
            + "\t"
            + jsonString(leafText));

    if (children == null) {
      return;
    }

    for (int i = 0; i < children.size(); i++) {
      Node child = children.get(i);
      String childPath = path + "." + i;
      if (child == null) {
        System.out.println(
            childPath + "\t<null>\t-1\t-1\t0\t" + jsonString(""));
        continue;
      }
      dumpNode(child, childPath, source, depth + 1, maxDepth, maxLeafTextLen);
    }
  }

  @SuppressWarnings("unchecked")
  private static List<? extends Node> safeChildren(Node node) {
    // Upstream Node.children() is declared as `List<? extends @Nullable Node>`.
    // Java's type system doesn't let us represent the nullable element type here,
    // but at runtime it's a normal List with null entries.
    return (List<? extends Node>) node.children();
  }

  private static String jsonString(String raw) {
    StringBuilder out = new StringBuilder(raw.length() + 2);
    out.append('"');
    for (int i = 0; i < raw.length(); i++) {
      char ch = raw.charAt(i);
      switch (ch) {
        case '"' -> out.append("\\\"");
        case '\\' -> out.append("\\\\");
        case '\b' -> out.append("\\b");
        case '\f' -> out.append("\\f");
        case '\n' -> out.append("\\n");
        case '\r' -> out.append("\\r");
        case '\t' -> out.append("\\t");
        default -> {
          if (ch < 0x20) {
            out.append(String.format("\\u%04x", (int) ch));
          } else {
            out.append(ch);
          }
        }
      }
    }
    out.append('"');
    return out.toString();
  }
}

