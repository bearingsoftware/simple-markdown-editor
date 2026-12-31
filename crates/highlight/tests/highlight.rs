//! Fenced-code highlighting (MDEDIT-190).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stdout
)]

use std::time::Instant;

use mdedit_highlight::{MAX_BODY_BYTES, MAX_LINE_BYTES, highlight, highlight_within};
use mdedit_language::Token;
use mdedit_offsets::ByteSpan;
use proptest::prelude::*;

fn drawn(code: &str, spans: &[(ByteSpan, Token)]) -> Vec<(String, Token)> {
    spans
        .iter()
        .map(|(span, token)| (span.slice(code).to_string(), *token))
        .collect()
}

fn tokens_of(info: &str, code: &str) -> Vec<(String, Token)> {
    let spans = highlight_within(info, code, u64::MAX)
        .unwrap_or_else(|| panic!("{info:?} should be a known language"));
    drawn(code, &spans)
}

fn has(found: &[(String, Token)], text: &str, token: Token) -> bool {
    found.iter().any(|(t, k)| *k == token && t.contains(text))
}

/// The invariants every result owes the caller, whatever the input was.
fn assert_invariants(code: &str, spans: &[(ByteSpan, Token)]) {
    let mut previous_end = 0usize;
    for (span, _) in spans {
        let (start, end) = (span.start().get(), span.end().get());
        assert!(start < end, "empty span {start}..{end}");
        assert!(start >= previous_end, "overlap or disorder at {start}");
        assert!(end <= code.len(), "span {start}..{end} past {}", code.len());
        assert!(code.is_char_boundary(start), "{start} splits a character");
        assert!(code.is_char_boundary(end), "{end} splits a character");
        previous_end = end;
    }
}

#[test]
fn rust_has_a_keyword_a_string_and_a_comment() {
    let found = tokens_of("rust", "// note\nfn main() {\n    let s = \"hi\";\n}\n");
    assert!(has(&found, "// note", Token::Comment), "{found:?}");
    assert!(has(&found, "fn", Token::Key), "{found:?}");
    assert!(has(&found, "\"hi\"", Token::String), "{found:?}");
}

#[test]
fn json_has_a_string_and_a_number() {
    let found = tokens_of("json", "{\"a\": [1, true, \"x\"]}\n");
    assert!(has(&found, "\"x\"", Token::String), "{found:?}");
    assert!(has(&found, "1", Token::Number), "{found:?}");
}

#[test]
fn python_has_a_keyword_a_string_and_a_comment() {
    let found = tokens_of("python", "# note\ndef f():\n    return 'x'\n");
    assert!(has(&found, "# note", Token::Comment), "{found:?}");
    assert!(has(&found, "def", Token::Key), "{found:?}");
    assert!(has(&found, "'x'", Token::String), "{found:?}");
}

#[test]
fn shell_has_a_keyword_a_string_and_a_comment() {
    let found = tokens_of("sh", "# note\nif true; then echo \"x\"; fi\n");
    assert!(has(&found, "# note", Token::Comment), "{found:?}");
    assert!(has(&found, "if", Token::Key), "{found:?}");
    assert!(has(&found, "\"x\"", Token::String), "{found:?}");
}

#[test]
fn the_info_string_is_case_insensitive_and_only_its_first_word_counts() {
    let found = tokens_of("  Rust   no_run ", "fn f() {}\n");
    assert!(has(&found, "fn", Token::Key), "{found:?}");
}

#[test]
fn an_unknown_info_string_is_none() {
    assert!(highlight("not-a-language-at-all", "fn main() {}\n").is_none());
    assert!(highlight(&"x".repeat(10_000), "fn main() {}\n").is_none());
}

#[test]
fn language_is_never_sniffed() {
    let json = "{\"a\": 1, \"b\": [true, null]}\n";
    assert!(highlight("", json).is_none());
    assert!(highlight("   ", json).is_none());

    for info in ["text", "txt"] {
        let spans = highlight(info, json).unwrap_or_default();
        assert!(
            spans.iter().all(|(_, token)| *token != Token::Number),
            "a JSON body under `{info}` must not be highlighted as JSON: {spans:?}"
        );
    }
}

#[test]
fn mid_edit_fences_still_satisfy_the_invariants() {
    let cases: &[(&str, &str)] = &[
        ("rust", "let s = \"never closed\n"),
        ("rust", "/* never closed\nfn main() {\n"),
        ("rust", "fn mai"),
        ("rust", "let x = 1;\nfn f() {\n    if x"),
        ("json", "{\"a\": \"unterminated"),
        ("json", "{\"a\": [1, 2,"),
        ("python", "def f(:\n    \"\"\"never closed\n"),
        ("sh", "echo \"never closed\nif ["),
        ("yaml", "a: [1, 2\nb: \"x\n  - c"),
        ("html", "<div class=\"a"),
        ("c", "#include <std"),
        ("js", "const x = `template ${"),
    ];
    for (info, code) in cases {
        let spans = highlight(info, code).unwrap_or_default();
        assert_invariants(code, &spans);
    }
}

#[test]
fn awkward_text_satisfies_the_invariants() {
    let long = "a".repeat(10_000);
    let long_string = format!("let s = \"{long}\";\n");
    let cases: Vec<String> = vec![
        "fn f() {}\r\nlet s = \"x\";\r\n// c\r\n".into(),
        "fn f() {}\r\n".into(),
        "\r\n\r\n".into(),
        "let s = \"héllo wörld 日本語 🦀\"; // 🦀 comment\n".into(),
        "// 日本語\nfn 日本() {}\n".into(),
        "\u{feff}fn main() {}\n".into(),
        long.clone(),
        long_string,
        format!("// {long}\nfn f() {{}}\n"),
        "\n".into(),
        String::new(),
        "\0\0\0\n".into(),
        "fn f() {}".into(),
        "\"".into(),
        "'".into(),
        "/*".into(),
        "r#\"".into(),
        "((((((((((((((((((((((((((((((((((((((((((((((((((\n".into(),
        "\\\n\\\n\\\n".into(),
        "    \t  \n".into(),
    ];
    for info in ["rust", "json", "python", "sh", "js", "html", "yaml"] {
        for code in &cases {
            let spans = highlight(info, code).unwrap_or_default();
            assert_invariants(code, &spans);
        }
    }
}

#[test]
fn a_work_budget_of_one_line_colours_only_that_line() {
    let body = "// one\nfn f() {}\n// three\n";
    let first = u64::try_from("// one\n".len()).unwrap();
    let spans = highlight_within("rust", body, (first + 32) * (first + 32)).unwrap();
    assert_invariants(body, &spans);
    let found = drawn(body, &spans);
    assert!(has(&found, "// one", Token::Comment), "{found:?}");
    assert!(
        spans.iter().all(|(span, _)| span.end().get() <= 7),
        "{found:?}"
    );
}

#[test]
fn a_generous_work_budget_colours_every_line() {
    let body = "// one\nfn f() {}\n// three\n";
    let spans = highlight_within("rust", body, u64::MAX).unwrap();
    assert_invariants(body, &spans);
    let found = drawn(body, &spans);
    assert!(has(&found, "// three", Token::Comment), "{found:?}");
}

#[test]
fn a_work_budget_one_short_colours_nothing() {
    let body = "// one\nfn f() {}\n// three\n";
    let first = u64::try_from("// one\n".len()).unwrap();
    let spans = highlight_within("rust", body, (first + 32) * (first + 32) - 1).unwrap();
    assert!(spans.is_empty(), "{:?}", drawn(body, &spans));
}

#[test]
fn a_line_just_over_the_cap_ends_colouring() {
    for (long_len, coloured) in [(MAX_LINE_BYTES + 1, false), (MAX_LINE_BYTES, true)] {
        let long = format!("// {}\n", "a".repeat(long_len - 4));
        assert_eq!(long.len(), long_len);
        let body = format!("// short\n{long}// last\n");
        let spans = highlight_within("rust", &body, u64::MAX).unwrap();
        assert_invariants(&body, &spans);
        let found = drawn(&body, &spans);
        assert!(has(&found, "// short", Token::Comment), "{found:?}");
        assert_eq!(
            has(&found, "aaaa", Token::Comment),
            coloured,
            "{long_len}: {found:?}"
        );
        assert_eq!(
            has(&found, "// last", Token::Comment),
            coloured,
            "{long_len}: {found:?}"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_text_in_any_language_satisfies_the_invariants(
        code in "(?s).{0,200}",
        info in prop::sample::select(vec!["rust", "json", "python", "sh", "js", "html", "toml"]),
    ) {
        let spans = highlight(info, &code).unwrap_or_default();
        assert_invariants(&code, &spans);
    }

    #[test]
    fn code_shaped_text_satisfies_the_invariants(
        code in r#"([a-z{}()\[\]"'#/*\\ \t\r\n日é🦀]|fn |let |if |<|>|=){0,120}"#,
        info in prop::sample::select(vec!["rust", "json", "python", "sh", "js", "html"]),
    ) {
        let spans = highlight(info, &code).unwrap_or_default();
        assert_invariants(&code, &spans);
    }
}

/// Parses a few sample lines with every bundled syntax and prints the ones that error, for the
/// decision record. Run it with `--run-ignored only --no-capture`.
#[test]
#[ignore = "prints a list for the decision record"]
fn every_bundled_syntax_parses() {
    let samples = [
        "// comment",
        "# comment",
        "let x = \"string\" + 12;",
        "fn main() { if (a) { return; } }",
        "<div class=\"a\">text</div>",
        "{\"a\": [1, true, null]}",
        "def f(x): return x * 2",
        "SELECT * FROM t WHERE a = 'b';",
        "/* block */ int main(void) { return 0; }",
        "`${x}` \"\"\"doc\"\"\" r#\"raw\"# <<EOF",
    ];
    let failing = mdedit_highlight::syntaxes_that_error(&samples);
    println!("{} syntaxes error under fancy-regex:", failing.len());
    for name in &failing {
        println!("  {name}");
    }
}

/// Prints every language the bundled set covers, for the decision record. Run it with
/// `--run-ignored only --no-capture`.
#[test]
#[ignore = "prints a list for the decision record"]
fn bundled_languages() {
    let names = mdedit_highlight::language_names();
    println!("{} languages:", names.len());
    println!("{}", names.join(", "));
    for wanted in [
        "toml",
        "ts",
        "typescript",
        "dockerfile",
        "powershell",
        "ps1",
        "bash",
        "sh",
        "json",
        "yaml",
        "rust",
        "python",
    ] {
        println!("{wanted}: {}", highlight(wanted, "x\n").is_some());
    }
}

/// Times `highlight` in a release build on the fences the work budget has to bound. Each fence is
/// about 120 KiB. Every syntax but PowerShell is warmed first, so regex compilation is not timed.
#[test]
#[ignore = "a measurement"]
fn highlight_cost() {
    fn warm(info: &str) {
        let _ = highlight(info, "x\n");
    }
    fn timed(label: &str, info: &str, unit: &str, lines: usize) {
        let code = unit.repeat(lines);
        let started = Instant::now();
        let spans = highlight(info, &code).unwrap();
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let last = code.len() - unit.len();
        let coloured = spans.iter().any(|(span, _)| span.end().get() > last);
        println!(
            "{label}: {} bytes, {elapsed:.1} ms, {} spans, last line coloured: {coloured}",
            code.len(),
            spans.len()
        );
    }

    let ps = "$a = @{ k = 1; l = 0x1F }; if ($a -eq 2) { 1..3 | ForEach-Object { $_ * 2 } } # c\n";
    timed("powershell first touch, 300 lines", "powershell", ps, 300);

    let line = "    let value_1: u32 = compute(\"name 1\", 1); // note 1\n";
    warm("rust");
    timed("rust 300 lines", "rust", line, 300);
    timed("rust 1000 lines", "rust", line, 1000);

    let hostile = format!("{}!\n", "a".repeat(1000));
    let hostile_lines = 120 * 1024 / hostile.len();
    warm("rust");
    timed("rust hostile", "rust", &hostile, hostile_lines);
    warm("js");
    timed("js hostile", "js", &hostile, hostile_lines);

    warm("rust");
    timed("rust a-newline, 2-byte lines", "rust", "a\n", 60_000);
    timed(
        "rust 1-newline, 2-byte lines (coloured)",
        "rust",
        "1\n",
        60_000,
    );
    warm("js");
    timed("js a-newline, 2-byte lines", "js", "a\n", 60_000);
    timed("js 1-newline, 2-byte lines (coloured)", "js", "1\n", 60_000);

    let comment32 = format!("// {}\n", "x".repeat(28));
    timed(
        "js 32-byte comment lines",
        "js",
        &comment32,
        120 * 1024 / 32,
    );
}

/// Times the first `highlight` call, which loads the syntax set. One load per process, so run the
/// test binary repeatedly and take the median.
#[test]
#[ignore = "a measurement"]
fn cold_load() {
    let started = std::time::Instant::now();
    let _ = highlight("rust", "fn main() {}\n");
    println!(
        "cold load: {:.2} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );
}

const OLD_SAMPLES: [&str; 10] = [
    "// comment",
    "# comment",
    "let x = \"string\" + 12;",
    "fn main() { if (a) { return; } }",
    "<div class=\"a\">text</div>",
    "{\"a\": [1, true, null]}",
    "def f(x): return x * 2",
    "SELECT * FROM t WHERE a = 'b';",
    "/* block */ int main(void) { return 0; }",
    "`${x}` \"\"\"doc\"\"\" r#\"raw\"# <<EOF",
];

const VENDORED: [&str; 4] = ["TOML", "Dockerfile", "Kotlin", "PowerShell"];

#[test]
fn toml_has_a_key_a_string_and_a_comment() {
    let found = tokens_of("toml", "# note\n[package]\nname = \"x\"\nn = 1\n");
    assert!(has(&found, "# note", Token::Comment), "{found:?}");
    assert!(has(&found, "\"x\"", Token::String), "{found:?}");
    assert!(has(&found, "name", Token::Tag), "{found:?}");
    assert!(has(&found, "1", Token::Number), "{found:?}");
}

#[test]
fn dockerfile_has_an_instruction_a_string_and_a_comment() {
    let found = tokens_of("dockerfile", "# note\nFROM rust:1\nLABEL a=\"b\"\n");
    assert!(has(&found, "# note", Token::Comment), "{found:?}");
    assert!(has(&found, "FROM", Token::Key), "{found:?}");
    assert!(has(&found, "\"b\"", Token::String), "{found:?}");
}

#[test]
fn kotlin_has_a_keyword_a_string_and_a_comment() {
    let found = tokens_of("kotlin", "// note\nfun main() {\n    val s = \"hi\"\n}\n");
    assert!(has(&found, "// note", Token::Comment), "{found:?}");
    assert!(has(&found, "fun", Token::Key), "{found:?}");
    assert!(has(&found, "\"hi\"", Token::String), "{found:?}");
}

#[test]
fn powershell_has_a_keyword_a_string_and_a_comment() {
    let found = tokens_of(
        "powershell",
        "# note\nfunction Get-Thing {\n    $s = \"hi\"\n}\n",
    );
    assert!(has(&found, "# note", Token::Comment), "{found:?}");
    assert!(has(&found, "function", Token::Key), "{found:?}");
    assert!(has(&found, "\"hi\"", Token::String), "{found:?}");
}

#[test]
fn aliases_name_a_language_and_colour_a_keyword() {
    for (info, code, keyword) in [
        ("ts", "const x = 1;\n", "const"),
        ("tsx", "const x = 1;\n", "const"),
        ("typescript", "const x = 1;\n", "const"),
        ("jsx", "const x = 1;\n", "const"),
        ("mts", "const x = 1;\n", "const"),
        ("cts", "const x = 1;\n", "const"),
        ("pwsh", "function F {}\n", "function"),
        ("ps1", "function F {}\n", "function"),
        ("ps", "function F {}\n", "function"),
        ("kt", "fun f() {}\n", "fun"),
        ("kts", "fun f() {}\n", "fun"),
        ("docker", "FROM a\n", "FROM"),
    ] {
        let found = tokens_of(info, code);
        assert!(has(&found, keyword, Token::Key), "{info}: {found:?}");
    }
}

#[test]
fn typescript_is_drawn_exactly_as_javascript() {
    let code = "const f = (a, b) => `t${a}`; // note\nlet s = \"x\";\n";
    assert_eq!(
        highlight_within("ts", code, u64::MAX),
        highlight_within("js", code, u64::MAX)
    );
    assert!(highlight_within("js", code, u64::MAX).is_some_and(|spans| !spans.is_empty()));
}

#[test]
fn vendored_syntaxes_parse_their_samples() {
    let own: [(&str, &[&str]); 4] = [
        (
            "TOML",
            &[
                "[server.tls]\nkey = \"v\" # c\nports = [1, 2]\nt = { a = 1.5, b = true }",
                "dt = 1979-05-27T07:32:00Z\nmulti = '''\nline'''",
            ],
        ),
        (
            "Dockerfile",
            &[
                "FROM rust:1 AS build\nRUN cargo build --release && echo \"done\"",
                "ENV A=b \\",
                "    C=d",
                "COPY --from=build /a /b\nCMD [\"x\", \"y\"]",
            ],
        ),
        (
            "Kotlin",
            &[
                "package a.b\nclass C<T>(val x: Int) : Base() { fun f(): String = \"$x ${x + 1}\" }",
                "val r = \"\"\"raw\"\"\".trimIndent() // c\n@Suppress(\"x\") suspend fun g() = when (x) { is A -> 1; else -> 2 }",
            ],
        ),
        (
            "PowerShell",
            &[
                "function Get-Thing { param([string]$Name = 'x') Write-Host \"hi $Name\" }",
                "$a = @{ k = 1; l = 0x1F }; if ($a -eq 2) { 1..3 | ForEach-Object { $_ * 2 } } # c\n<# block #>",
            ],
        ),
    ];
    let mut broken = Vec::new();
    for (name, lines) in own {
        let mut samples: Vec<&str> = OLD_SAMPLES.to_vec();
        samples.extend(lines);
        if !mdedit_highlight::syntaxes_that_error_in(&[name], &samples).is_empty() {
            broken.push(name);
        }
    }
    assert!(broken.is_empty(), "error under fancy-regex: {broken:?}");
    let names = mdedit_highlight::language_names();
    for name in VENDORED {
        assert!(names.iter().any(|n| n == name), "{name} is not bundled");
    }
}

#[test]
fn vendored_syntaxes_use_no_features_syntect_5_ignores() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("syntaxes");
    let mut checked = 0;
    for dir in std::fs::read_dir(&root).unwrap() {
        for file in std::fs::read_dir(dir.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|e| e != "sublime-syntax") {
                continue;
            }
            checked += 1;
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                let key = line.trim_start().trim_start_matches("- ").trim_start();
                let bad = key.starts_with("extends:")
                    || key.starts_with("branch_point:")
                    || key.starts_with("fail:")
                    || key.strip_prefix("pop:").is_some_and(|v| {
                        v.trim().chars().next().is_some_and(|c| c.is_ascii_digit())
                    });
                assert!(!bad, "{}:{}: {line}", path.display(), n + 1);
            }
        }
    }
    assert_eq!(checked, VENDORED.len());
}

/// Times each (syntax, sample line) pair, first call per syntax included, to find where
/// `vendored_syntaxes_parse_their_samples` spends its time.
#[test]
#[ignore = "a measurement"]
fn sample_timings() {
    let started = std::time::Instant::now();
    let _ = highlight("rust", "x\n");
    println!("load: {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
    let lines = [
        "// comment",
        "let x = \"string\" + 12;",
        "<div class=\"a\">text</div>",
        "`${x}` \"\"\"doc\"\"\" r#\"raw\"# <<EOF",
        "[server.tls]\nkey = \"v\" # c\nports = [1, 2]",
        "FROM rust:1 AS build\nRUN cargo build --release && echo \"done\"",
        "package a.b\nclass C<T>(val x: Int) : Base() { fun f(): String = \"$x ${x + 1}\" }",
        "$a = @{ k = 1; l = 0x1F }; if ($a -eq 2) { 1..3 | ForEach-Object { $_ * 2 } } # c\n<# block #>",
    ];
    for info in ["toml", "dockerfile", "kotlin", "powershell"] {
        for (i, line) in lines.iter().chain(lines.iter()).enumerate() {
            let started = std::time::Instant::now();
            let _ = highlight(info, line);
            println!(
                "{info:>10} sample {i}: {:>8.2} ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
    }
}

/// A comment line of exactly `len` bytes, newline included.
fn comment_line(len: usize) -> String {
    format!(
        "# {}
",
        "a".repeat(len - 3)
    )
}

#[test]
fn the_body_cap_is_exact() {
    assert_eq!(MAX_BODY_BYTES, 128 * 1024);
    // One short coloured line, then filler a single over-long line ends. The budget stops the parse
    // after the first line; only the length of the body decides whether it is parsed at all.
    let first = "# x
";
    let first_cost = u64::try_from(first.len() + 32).unwrap().pow(2);
    let at_cap = format!("{first}{}", "a".repeat(MAX_BODY_BYTES - first.len()));
    assert_eq!(at_cap.len(), MAX_BODY_BYTES);
    let spans = highlight_within("toml", &at_cap, first_cost).unwrap();
    assert!(!spans.is_empty());

    let over_cap = format!("{at_cap}x");
    assert_eq!(
        highlight_within("toml", &over_cap, first_cost),
        Some(Vec::new())
    );
}

#[test]
fn the_default_work_budget_is_eight_mebibytes() {
    // Each line costs (1024 + 32)^2, so 7 fit in 8 MiB and an 8th does not.
    let body = comment_line(MAX_LINE_BYTES).repeat(8);
    let spans = highlight("toml", &body).unwrap();
    assert_invariants(&body, &spans);
    let end = spans.last().unwrap().0.end().get();
    assert!(
        end > 6 * MAX_LINE_BYTES && end <= 7 * MAX_LINE_BYTES,
        "coloured to {end}"
    );
}

#[test]
fn the_work_budget_is_spent_across_lines() {
    let body = "# one
# two
# six
";
    let cost = 38 * 38;
    let both = highlight_within("toml", body, 2 * cost).unwrap();
    assert!(both.last().unwrap().0.end().get() > 6);
    let one_short = highlight_within("toml", body, 2 * cost - 1).unwrap();
    assert!(one_short.last().unwrap().0.end().get() <= 6);
}

#[test]
fn a_syntax_check_with_no_samples_reports_nothing() {
    assert!(mdedit_highlight::syntaxes_that_error(&[]).is_empty());
    assert!(mdedit_highlight::syntaxes_that_error_in(&["Rust"], &[]).is_empty());
}

/// A comment ends at a lone `\r` as it does at `\n` (MDEDIT-249).
#[test]
fn a_lone_cr_ends_a_line() {
    let lf = "// note\nlet a = 1;\n// more\n";
    let wanted = highlight("rust", lf);
    assert_eq!(highlight("rust", &lf.replace('\n', "\r")), wanted);
}
