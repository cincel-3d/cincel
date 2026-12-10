//! TypeScript → JavaScript by blanking: every piece of type syntax is overwritten with spaces, the
//! way Node.js and TypeScript's `erasableSyntaxOnly` do it. Nothing moves, so runtime errors already
//! point at the right line and column, and no transformer or code generator is needed. Syntax
//! that needs generated code (enum, namespace, parameter properties) is rejected with a fix.

use crate::erase::Eraser;
use crate::error::ScriptError;
use oxc_allocator::Allocator;
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_span::SourceType;

pub(crate) const SCRIPT_FILE: &str = "script.ts";

#[derive(Debug)]
pub(crate) struct Stripped {
    pub javascript: String,
}

impl Stripped {
    /// Blanking keeps every line where it was.
    pub fn source_line(&self, javascript_line: u32) -> Option<u32> {
        (javascript_line > 0).then_some(javascript_line)
    }
}

pub(crate) fn strip_types(source: &str) -> Result<Stripped, ScriptError> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    if let Some(diagnostic) = parsed.diagnostics.first() {
        let line = diagnostic.labels.first().map(|label| line_of_offset(source, label.offset() as usize));
        return Err(ScriptError::syntax(diagnostic.message.to_string(), line));
    }
    let mut eraser = Eraser::new(source);
    eraser.visit_program(&parsed.program);
    if let Some((message, offset)) = eraser.unsupported() {
        return Err(ScriptError::syntax(message.to_string(), Some(line_of_offset(source, offset))));
    }
    Ok(Stripped { javascript: eraser.finish() })
}

pub(crate) fn line_of_offset(source: &str, offset: usize) -> u32 {
    source[..offset.min(source.len())].matches('\n').count() as u32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn javascript(source: &str) -> String {
        let stripped = strip_types(source).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(stripped.javascript.len(), source.len(), "blanking keeps every offset");
        stripped.javascript.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn annotations_generics_and_casts_vanish() {
        let source = "function f<T>(a: number, b?: string): T[] { return [a as unknown as T, b!]; }\nconst n: number = f<number>(1)!;";
        assert_eq!(javascript(source), "function f (a , b ) { return [a , b ]; } const n = f (1) ;");
    }

    #[test]
    fn removed_statements_cannot_merge_neighbours() {
        let source = "let a = b\ninterface Size { x: number }\n(c)()";
        assert_eq!(javascript(source), "let a = b ; (c)()");
    }

    #[test]
    fn class_modifiers_and_signatures_vanish() {
        let source = "abstract class A implements B, C {\n  private readonly x!: number;\n  declare y: string;\n  [key: string]: unknown;\n  public get(): number;\n  public get() { return this.x; }\n}";
        assert_eq!(javascript(source), "class A { x ; get() { return this.x; } }");
    }

    #[test]
    fn code_generating_syntax_is_rejected_with_its_line() {
        let error = strip_types("const a = 1;\nenum Side { Left, Right }").unwrap_err().to_string();
        assert!(error.starts_with("L2") && error.contains("const object"), "{error}");
    }
}
