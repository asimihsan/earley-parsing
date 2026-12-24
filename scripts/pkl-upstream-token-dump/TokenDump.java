package org.pkl.parser;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Token-dump harness for upstream Pkl.
 *
 * <p>This intentionally lives in package {@code org.pkl.parser} so it can access
 * upstream's package/protected metadata (like {@code Lexer.newLinesBetween})
 * and replicate {@code Parser.forceNext()} semantics.
 *
 * <p>Span indices are in Java {@code char} offsets (UTF-16 code units), matching
 * upstream {@code Span(charIndex, length)} behavior.
 */
public final class TokenDump {
  private static final String SCHEMA_VERSION = "pkl-upstream-token-dump.v0";

  private enum Mode {
    PARSER,
    LEXER
  }

  private TokenDump() {}

  public static void main(String[] args) throws Exception {
    Mode mode = Mode.PARSER;
    String inputPath = null;

    for (int i = 0; i < args.length; i++) {
      String arg = args[i];
      if (arg.equals("--mode")) {
        if (i + 1 >= args.length) {
          throw new IllegalArgumentException("--mode requires a value (parser|lexer)");
        }
        mode = parseMode(args[++i]);
        continue;
      }
      if (arg.startsWith("--mode=")) {
        mode = parseMode(arg.substring("--mode=".length()));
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
    Lexer lexer = new Lexer(input);

    System.out.println("# " + SCHEMA_VERSION);
    System.out.println("# fields: idx\tkind\tstart_utf16\tend_utf16\tlen\tnewlines_between\tpreceded_by_semicolon\tlexeme_json");

    int idx = 0;
    while (true) {
      DumpToken tok;
      if (mode == Mode.LEXER) {
        tok = nextLexerToken(lexer);
      } else {
        tok = nextParserToken(lexer);
      }

      System.out.println(tok.toLine(idx));
      idx++;

      if (tok.token == Token.EOF) {
        break;
      }
    }
  }

  private static void printUsage() {
    System.out.println("Usage: TokenDump [--mode parser|lexer] <file.pkl|->");
  }

  private static Mode parseMode(String raw) {
    if (raw.equals("parser")) return Mode.PARSER;
    if (raw.equals("lexer")) return Mode.LEXER;
    throw new IllegalArgumentException("invalid --mode: " + raw + " (expected parser|lexer)");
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

  private static DumpToken nextLexerToken(Lexer lexer) {
    Token token = lexer.next();
    Span span = lexer.span();
    int newlinesBetween = lexer.newLinesBetween;
    boolean precededBySemicolon = false;
    String lexeme = lexer.textFor(span.charIndex(), span.length());
    return new DumpToken(token, span, newlinesBetween, precededBySemicolon, lexeme);
  }

  /**
   * Replicate upstream Parser.forceNext() semantics:
   *
   * <ul>
   *   <li>Read a token.
   *   <li>Accumulate {@code newLinesBetween} across skipped affixes.
   *   <li>Compute {@code precededBySemicolon} if any skipped token was {@code ;}.
   * </ul>
   */
  private static DumpToken nextParserToken(Lexer lexer) {
    Token token = lexer.next();
    boolean precededBySemicolon = false;
    int newlinesBetween = lexer.newLinesBetween;

    while (token.isAffix()) {
      precededBySemicolon = precededBySemicolon || token == Token.SEMICOLON;
      token = lexer.next();
      newlinesBetween += lexer.newLinesBetween;
    }

    Span span = lexer.span();
    String lexeme = lexer.textFor(span.charIndex(), span.length());
    return new DumpToken(token, span, newlinesBetween, precededBySemicolon, lexeme);
  }

  private static final class DumpToken {
    final Token token;
    final Span span;
    final int newlinesBetween;
    final boolean precededBySemicolon;
    final String lexeme;

    DumpToken(
        Token token, Span span, int newlinesBetween, boolean precededBySemicolon, String lexeme) {
      this.token = token;
      this.span = span;
      this.newlinesBetween = newlinesBetween;
      this.precededBySemicolon = precededBySemicolon;
      this.lexeme = lexeme;
    }

    String toLine(int idx) {
      int start = span.charIndex();
      int len = span.length();
      int end = start + len;
      return idx
          + "\t"
          + token.text()
          + "\t"
          + start
          + "\t"
          + end
          + "\t"
          + len
          + "\t"
          + newlinesBetween
          + "\t"
          + (precededBySemicolon ? "true" : "false")
          + "\t"
          + jsonString(lexeme);
    }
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

