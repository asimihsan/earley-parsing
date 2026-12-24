package org.pkl.parser

import org.junit.jupiter.api.Test

class DebugTokenDumpTest {

  private class DebugLexer(input: String) : Lexer(input) {
    fun newLinesBetweenPublic(): Int = newLinesBetween
  }

  @Test
  fun dumpTokensForStringInterpolationAndBrackets() {
    val code =
      """
      // string interpolation + raw string delimiter
      x = #"hello \#(name)!"#
      // member predicate vs nested index / bracket adjacency
      y = new {
        [[a[b]]] = 1
      }
      """
        .trimIndent()

    val lexer = DebugLexer(code)

    val lines = buildList {
      while (true) {
        val token = lexer.next()
        val span = lexer.span()
        val text = lexer.text().replace("\n", "\\n").replace("\r", "\\r")
        add(
          "${"%4d".format(span.charIndex())}..${"%4d".format(span.charIndex() + span.length())} " +
            "nl=${lexer.newLinesBetweenPublic()} ${token.name.padEnd(18)} ${text.take(80)}"
        )
        if (token == Token.EOF) break
      }
    }

    // Keep output human-sized and deterministic.
    println(lines.take(80).joinToString("\n"))
  }

  private data class Affix(val token: Token, val span: Span, val newLinesBetween: Int, val text: String)

  private data class ParserToken(
    val token: Token,
    val span: Span,
    val newLinesBetween: Int,
    val precededBySemicolon: Boolean,
    val skippedAffixes: List<Affix>,
    val text: String,
  )

  /**
   * Mimics `Parser.forceNext()` semantics:
   * - skip affix tokens (`//`, `/* */`, `;`)
   * - aggregate newline counts across skipped affixes
   * - track whether a semicolon was skipped
   *
   * Reference: `pkl-parser/src/main/java/org/pkl/parser/Parser.java` (look for `forceNext`).
   */
  private fun nextParserToken(lexer: DebugLexer): ParserToken {
    var token = lexer.next()
    var precededBySemicolon = false
    var aggregatedNewLines = lexer.newLinesBetweenPublic()
    val skipped = mutableListOf<Affix>()

    while (token.isAffix()) {
      precededBySemicolon = precededBySemicolon || token == Token.SEMICOLON
      skipped.add(Affix(token, lexer.span(), lexer.newLinesBetweenPublic(), lexer.text()))
      token = lexer.next()
      aggregatedNewLines += lexer.newLinesBetweenPublic()
    }

    return ParserToken(
      token = token,
      span = lexer.span(),
      newLinesBetween = aggregatedNewLines,
      precededBySemicolon = precededBySemicolon,
      skippedAffixes = skipped,
      text = lexer.text(),
    )
  }

  @Test
  fun dumpParserTokensForAffixAggregation() {
    val code =
      // based on `errors/binopDifferentLine.pkl` + `listings2/numberLiterals.pkl`
      """
      binop_result: Int = 1

      /*comment*/-

      /*comment*/ 1

      x = 1;; +; 2;
      """
        .trimIndent()

    val lexer = DebugLexer(code)

    val lines = buildList {
      while (true) {
        val tk = nextParserToken(lexer)
        val span = tk.span
        val text = tk.text.replace("\n", "\\n").replace("\r", "\\r")
        add(
          "${"%4d".format(span.charIndex())}..${"%4d".format(span.charIndex() + span.length())} " +
            "nl=${tk.newLinesBetween} semi=${tk.precededBySemicolon} " +
            "${tk.token.name.padEnd(18)} ${text.take(80)}"
        )
        for (affix in tk.skippedAffixes) {
          val aSpan = affix.span
          val aText = affix.text.replace("\n", "\\n").replace("\r", "\\r")
          add(
            "  skipped ${"%4d".format(aSpan.charIndex())}..${"%4d".format(aSpan.charIndex() + aSpan.length())} " +
              "nl=${affix.newLinesBetween} ${affix.token.name.padEnd(12)} ${aText.take(80)}"
          )
        }
        if (tk.token == Token.EOF) break
      }
    }

    // Keep output human-sized and deterministic.
    println(lines.take(120).joinToString("\n"))
  }
}

