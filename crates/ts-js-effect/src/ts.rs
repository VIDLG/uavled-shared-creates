//! Lightweight TypeScript type annotation stripper for LED effect scripts.
//!
//! Handles the common TS patterns used in LED effects:
//! - Variable type annotations: `let x: number = 0` → `let x = 0`
//! - Function parameter types: `function f(x: number)` → `function f(x)`
//! - Function return types: `function f(): void {` → `function f() {`
//! - Destructuring type annotations: `const [r,g,b]: [number,number,number]` → `const [r,g,b]`
//! - `interface` / `type` blocks: removed entirely
//! - `declare` statements: removed entirely
//!
//! This is NOT a full TypeScript parser — it handles the predictable subset
//! of TS used in short LED effect scripts (typically < 50 lines).

/// Strip TypeScript type annotations from source code, producing valid JavaScript.
pub fn strip_types(source: &str) -> String {
    let mut output = String::with_capacity(source.len());
    let mut in_block_skip = false; // inside interface/type block to skip
    let mut brace_depth: i32 = 0; // track braces inside skipped block

    for line in source.lines() {
        let trimmed = line.trim();

        // Skip empty lines and comments (pass through)
        if trimmed.is_empty() || trimmed.starts_with("//") {
            output.push_str(line);
            output.push('\n');
            continue;
        }

        // Handle block comment lines (simple pass-through)
        if trimmed.starts_with("/*") || trimmed.starts_with("*") || trimmed.ends_with("*/") {
            output.push_str(line);
            output.push('\n');
            continue;
        }

        // Skip `declare` lines entirely
        if trimmed.starts_with("declare ") {
            continue;
        }

        // Track interface/type blocks for removal
        if !in_block_skip {
            if trimmed.starts_with("interface ") || starts_with_type_alias(trimmed) {
                if trimmed.contains('{') {
                    in_block_skip = true;
                    brace_depth = count_braces_delta(trimmed);
                    if brace_depth <= 0 {
                        // Single-line interface/type with balanced braces
                        in_block_skip = false;
                    }
                }
                // Single-line type alias without braces: `type Foo = number;`
                continue;
            }
        }

        if in_block_skip {
            brace_depth += count_braces_delta(trimmed);
            if brace_depth <= 0 {
                in_block_skip = false;
            }
            continue;
        }

        // Process the line: strip type annotations
        let processed = strip_line_types(line);
        output.push_str(&processed);
        output.push('\n');
    }

    output
}

/// Check if a trimmed line starts with a type alias declaration.
/// Matches `type Foo = ...` but not `typeof`.
fn starts_with_type_alias(trimmed: &str) -> bool {
    if !trimmed.starts_with("type ") {
        return false;
    }
    // Ensure it's `type Name = ...` or `type Name {`
    let rest = &trimmed[5..].trim_start();
    // Should start with an identifier followed by = or {
    rest.chars().next().map_or(false, |c| c.is_ascii_alphabetic() || c == '_')
}

/// Count net brace depth change in a line (outside strings).
fn count_braces_delta(line: &str) -> i32 {
    let mut delta = 0i32;
    let mut in_string = false;
    let mut string_char = ' ';

    for c in line.chars() {
        if in_string {
            if c == string_char {
                in_string = false;
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                in_string = true;
                string_char = c;
            }
            '{' => delta += 1,
            '}' => delta -= 1,
            _ => {}
        }
    }
    delta
}

/// Strip type annotations from a single line of code.
fn strip_line_types(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut result = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        // Skip string contents
        if chars[i] == '\'' || chars[i] == '"' {
            let quote = chars[i];
            result.push(quote);
            i += 1;
            while i < len && chars[i] != quote {
                if chars[i] == '\\' && i + 1 < len {
                    result.push(chars[i]);
                    result.push(chars[i + 1]);
                    i += 2;
                } else {
                    result.push(chars[i]);
                    i += 1;
                }
            }
            if i < len {
                result.push(chars[i]); // closing quote
                i += 1;
            }
            continue;
        }

        // Skip line comments
        if chars[i] == '/' && i + 1 < len && chars[i + 1] == '/' {
            // Copy rest of line as-is
            while i < len {
                result.push(chars[i]);
                i += 1;
            }
            break;
        }

        // Detect `: type_annotation` pattern
        if chars[i] == ':' {
            // Look at what comes before to decide if this is a type annotation
            let before = result.trim_end();
            let is_type_annotation = is_before_type_context(before);

            if is_type_annotation {
                // Skip the colon and the type annotation
                i += 1; // skip ':'
                i = skip_type_annotation(&chars, i);
                continue;
            }
        }

        // Detect ` as TypeName` pattern (type assertion)
        if chars[i] == ' ' && i + 3 < len && chars[i + 1] == 'a' && chars[i + 2] == 's' && chars[i + 3] == ' ' {
            // Check it's not part of an identifier
            let after_as = skip_whitespace(&chars, i + 3);
            if after_as < len && (chars[after_as].is_ascii_alphabetic() || chars[after_as] == '_') {
                // Peek: is the word after 'as' a type name?
                let type_end = skip_identifier(&chars, after_as);
                let type_name: String = chars[after_as..type_end].iter().collect();
                if is_type_name(&type_name) {
                    // Skip ` as TypeName`
                    i = type_end;
                    continue;
                }
            }
        }

        result.push(chars[i]);
        i += 1;
    }

    result
}

/// Check if the context before `:` suggests a type annotation.
fn is_before_type_context(before: &str) -> bool {
    if before.is_empty() {
        return false;
    }
    let last_char = before.chars().last().unwrap();

    // After identifier: `x: number`, `count: number`
    if last_char.is_ascii_alphabetic() || last_char == '_' {
        // Check for ternary: if there's an unmatched `?` on this line before us,
        // this `:` is the ternary else branch, not a type annotation.
        // Simple heuristic: count `?` vs `:` on the trimmed line so far.
        let trimmed = before.trim_start();
        let q_count = trimmed.chars().filter(|&c| c == '?').count();
        let c_count = trimmed.chars().filter(|&c| c == ':').count();
        if q_count > c_count {
            return false; // unmatched `?` → ternary colon
        }
        return true;
    }

    // After digit: `? 255 : 0` — this is a ternary, never a type annotation
    if last_char.is_ascii_digit() {
        return false;
    }

    // After `)`: return type `function f(): void`
    if last_char == ')' {
        return true;
    }

    // After `]`: destructuring type `const [a,b]: [number,number]`
    if last_char == ']' {
        return true;
    }

    false
}

/// Skip over a type annotation after `:`, returning the new index.
/// Handles: `number`, `void`, `string`, `boolean`, `[number, number, number]`, etc.
fn skip_type_annotation(chars: &[char], start: usize) -> usize {
    let mut i = start;
    let len = chars.len();

    // Skip leading whitespace
    i = skip_whitespace(chars, i);

    if i >= len {
        return i;
    }

    // Handle tuple/array type: [number, number, number]
    if chars[i] == '[' {
        let mut depth = 1;
        i += 1;
        while i < len && depth > 0 {
            match chars[i] {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        // Check for array suffix []
        let j = skip_whitespace(chars, i);
        if j + 1 < len && chars[j] == '[' && chars[j + 1] == ']' {
            i = j + 2;
        }
        return i;
    }

    // Handle simple type name (number, void, string, boolean, etc.)
    if chars[i].is_ascii_alphabetic() || chars[i] == '_' {
        let type_start = i;
        i = skip_identifier(chars, i);
        let type_name: String = chars[type_start..i].iter().collect();

        // Union types: `number | string`
        let j = skip_whitespace(chars, i);
        if j < len && chars[j] == '|' {
            i = j + 1;
            return skip_type_annotation(chars, i); // recurse for next type
        }

        // Array type: `number[]`
        if i + 1 < len && chars[i] == '[' && chars[i + 1] == ']' {
            i += 2;
        }

        // If not a known type, restore and don't skip (might be object property)
        if !is_type_name(&type_name) {
            return type_start; // don't skip — put back the colon
        }

        return i;
    }

    // If we can't parse the type, don't skip anything
    start
}

/// Check if a word is a TypeScript type name.
fn is_type_name(name: &str) -> bool {
    matches!(
        name,
        "number" | "string" | "boolean" | "void" | "any" | "never"
        | "null" | "undefined" | "object" | "unknown" | "bigint"
    ) || name.chars().next().map_or(false, |c| c.is_ascii_uppercase())
    // PascalCase names are likely type names
}

fn skip_whitespace(chars: &[char], start: usize) -> usize {
    let mut i = start;
    while i < chars.len() && chars[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn skip_identifier(chars: &[char], start: usize) -> usize {
    let mut i = start;
    while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_variable_types() {
        assert_eq!(
            strip_types("let x: number = 0;").trim(),
            "let x = 0;"
        );
        assert_eq!(
            strip_types("const count: number = getLedCount();").trim(),
            "const count = getLedCount();"
        );
        assert_eq!(
            strip_types("var frame: number = 0;").trim(),
            "var frame = 0;"
        );
    }

    #[test]
    fn test_strip_function_params() {
        assert_eq!(
            strip_types("function f(x: number, y: number) {").trim(),
            "function f(x, y) {"
        );
    }

    #[test]
    fn test_strip_return_type() {
        assert_eq!(
            strip_types("function update(): void {").trim(),
            "function update() {"
        );
    }

    #[test]
    fn test_strip_destructure_type() {
        assert_eq!(
            strip_types("const [r, g, b]: [number, number, number] = hsvToRgb(0, 255, 255);")
                .trim(),
            "const [r, g, b] = hsvToRgb(0, 255, 255);"
        );
    }

    #[test]
    fn test_strip_declare() {
        let input = "declare function setLed(i: number, r: number, g: number, b: number): void;\nlet x = 1;";
        assert_eq!(strip_types(input).trim(), "let x = 1;");
    }

    #[test]
    fn test_strip_interface() {
        let input = "interface Config {\n  speed: number;\n  color: string;\n}\nlet x = 1;";
        assert_eq!(strip_types(input).trim(), "let x = 1;");
    }

    #[test]
    fn test_strip_type_alias() {
        let input = "type RGB = [number, number, number];\nlet x = 1;";
        assert_eq!(strip_types(input).trim(), "let x = 1;");
    }

    #[test]
    fn test_preserve_strings() {
        assert_eq!(
            strip_types("let s: string = 'hello: world';").trim(),
            "let s = 'hello: world';"
        );
    }

    #[test]
    fn test_preserve_comments() {
        assert_eq!(
            strip_types("// this is a comment: with colon").trim(),
            "// this is a comment: with colon"
        );
    }

    #[test]
    fn test_full_effect() {
        let input = r#"let frame: number = 0;

function update(): void {
    const count: number = getLedCount();
    let i: number = 0;
    while (i < count) {
        const [r, g, b]: [number, number, number] = hsvToRgb(frame * 2, 255, 255);
        setLed(i, r, g, b);
        i++;
    }
    frame++;
}"#;
        let output = strip_types(input);
        assert!(output.contains("let frame = 0;"));
        assert!(output.contains("function update() {"));
        assert!(output.contains("const count = getLedCount();"));
        assert!(output.contains("const [r, g, b] = hsvToRgb(frame * 2, 255, 255);"));
        assert!(!output.contains(": number"));
        assert!(!output.contains(": void"));
    }
}
