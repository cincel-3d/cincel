//! Walks a parsed TypeScript program and records which byte ranges are type syntax, then blanks
//! them. Statements that vanish entirely (interfaces, `declare`, type-only imports) start with `;`
//! so the code around them cannot fuse across the gap (`a = b` + blank + `(c)` must not become
//! a call).

use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;

/// Class member modifiers that only exist in TypeScript.
const TYPE_ONLY_MODIFIERS: [&str; 7] =
    ["public", "private", "protected", "readonly", "override", "abstract", "declare"];

pub(crate) struct Eraser<'s> {
    source: &'s str,
    bytes: Vec<u8>,
    unsupported: Option<(&'static str, usize)>,
}

impl<'s> Eraser<'s> {
    pub fn new(source: &'s str) -> Self {
        Self { source, bytes: source.as_bytes().to_vec(), unsupported: None }
    }

    /// First construct that cannot be blanked, with its byte offset.
    pub fn unsupported(&self) -> Option<(&'static str, usize)> {
        self.unsupported
    }

    pub fn finish(self) -> String {
        // Only ASCII bytes were overwritten, and only whole UTF-8 sequences, so this cannot fail.
        String::from_utf8(self.bytes).expect("blanking keeps UTF-8 valid")
    }

    /// Spaces over `start..end`, keeping line breaks (and multi-byte characters, which can only sit
    /// inside erased string-literal types) so lines stay put.
    fn blank(&mut self, start: usize, end: usize) {
        for index in start..end.min(self.bytes.len()) {
            if !matches!(self.bytes[index], b'\n' | b'\r') {
                self.bytes[index] = b' ';
            }
        }
    }

    fn blank_span(&mut self, span: Span) {
        self.blank(span.start as usize, span.end as usize);
    }

    fn blank_statement(&mut self, span: Span) {
        self.blank_span(span);
        self.bytes[span.start as usize] = b';';
    }

    fn reject(&mut self, message: &'static str, span: Span) {
        self.unsupported.get_or_insert((message, span.start as usize));
    }

    /// Blanks a `?` or `!` marker that follows `after`, skipping whitespace (`x?: T`, `y!: T`).
    fn blank_marker_after(&mut self, after: u32) {
        let rest = &self.source[after as usize..];
        let skipped = rest.len() - rest.trim_start().len();
        let at = after as usize + skipped;
        if matches!(self.bytes.get(at), Some(b'?' | b'!')) {
            self.blank(at, at + 1);
        }
    }

    /// Blanks TypeScript-only modifier words between `start` and `end` (a member's start and key).
    fn blank_modifiers(&mut self, start: u32, end: u32) {
        let text = &self.source[start as usize..end as usize];
        let mut offset = 0;
        for word in text.split_inclusive(|character: char| !character.is_alphanumeric() && character != '_') {
            let trimmed = word.trim_end_matches(|character: char| !character.is_alphanumeric() && character != '_');
            if TYPE_ONLY_MODIFIERS.contains(&trimmed) {
                let at = start as usize + offset;
                self.blank(at, at + trimmed.len());
            }
            offset += word.len();
        }
    }

    fn is_type_only_statement(statement: &Statement) -> bool {
        match statement {
            Statement::ImportDeclaration(import) => import.import_kind.is_type(),
            Statement::ExportNamedDeclaration(export) => export.export_kind.is_type(),
            Statement::ExportDeclaration(export) => Self::is_type_only_declaration(&export.declaration),
            _ => statement.as_declaration().is_some_and(Self::is_type_only_declaration),
        }
    }

    fn is_type_only_declaration(declaration: &Declaration) -> bool {
        match declaration {
            Declaration::TSInterfaceDeclaration(_) | Declaration::TSTypeAliasDeclaration(_) => true,
            Declaration::TSNamespaceDeclaration(namespace) => namespace.declare,
            Declaration::TSGlobalDeclaration(global) => global.declare,
            Declaration::VariableDeclaration(variables) => variables.declare,
            Declaration::FunctionDeclaration(function) => function.declare || function.body.is_none(),
            Declaration::ClassDeclaration(class) => class.declare,
            _ => false,
        }
    }
}

impl<'a> Visit<'a> for Eraser<'_> {
    fn visit_statement(&mut self, it: &Statement<'a>) {
        if Self::is_type_only_statement(it) {
            self.blank_statement(it.span());
            return;
        }
        match it {
            Statement::TSEnumDeclaration(enumeration) => self.reject(
                "enum needs generated code; use a const object, e.g. const Side = { Left: 0, Right: 1 }",
                enumeration.span,
            ),
            Statement::TSNamespaceDeclaration(namespace) => {
                self.reject("namespace needs generated code; use plain functions or objects", namespace.span)
            }
            Statement::TSImportEqualsDeclaration(import) => {
                self.reject("`import x =` is not supported; scripts have no imports", import.span)
            }
            _ => walk::walk_statement(self, it),
        }
    }

    fn visit_ts_type_annotation(&mut self, it: &TSTypeAnnotation<'a>) {
        self.blank_span(it.span);
    }

    fn visit_ts_type_parameter_declaration(&mut self, it: &TSTypeParameterDeclaration<'a>) {
        self.blank_span(it.span);
    }

    fn visit_ts_type_parameter_instantiation(&mut self, it: &TSTypeParameterInstantiation<'a>) {
        self.blank_span(it.span);
    }

    fn visit_ts_as_expression(&mut self, it: &TSAsExpression<'a>) {
        self.blank(it.expression.span().end as usize, it.span.end as usize);
        self.visit_expression(&it.expression);
    }

    fn visit_ts_satisfies_expression(&mut self, it: &TSSatisfiesExpression<'a>) {
        self.blank(it.expression.span().end as usize, it.span.end as usize);
        self.visit_expression(&it.expression);
    }

    fn visit_ts_non_null_expression(&mut self, it: &TSNonNullExpression<'a>) {
        self.blank(it.span.end as usize - 1, it.span.end as usize);
        self.visit_expression(&it.expression);
    }

    fn visit_ts_type_assertion(&mut self, it: &TSTypeAssertion<'a>) {
        self.reject("`<T>value` casts are not supported; write `value as T`", it.span);
    }

    fn visit_formal_parameter(&mut self, it: &FormalParameter<'a>) {
        if it.accessibility.is_some() || it.readonly || it.r#override {
            self.reject("parameter properties need generated code; assign the field in the constructor body", it.span);
        }
        if it.optional {
            self.blank_marker_after(it.pattern.span().end);
        }
        walk::walk_formal_parameter(self, it);
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        if it.definite {
            self.blank_marker_after(it.id.span().end);
        }
        walk::walk_variable_declarator(self, it);
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        if let Some(this_parameter) = &it.this_param {
            self.blank_span(this_parameter.span);
            self.blank_marker_comma(this_parameter.span.end);
        }
        walk::walk_function(self, it, flags);
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        if it.r#abstract {
            self.blank_modifiers(it.span.start, it.body.span.start);
        }
        if let (Some(first), Some(last)) = (it.implements.first(), it.implements.last()) {
            let keyword =
                self.source[..first.span.start as usize].rfind("implements").unwrap_or(first.span.start as usize);
            self.blank(keyword, last.span.end as usize);
        }
        walk::walk_class(self, it);
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        if it.declare || it.r#type.is_abstract() {
            self.blank_span(it.span);
            return;
        }
        self.blank_modifiers(it.span.start, it.key.span().start);
        if it.optional || it.definite {
            self.blank_marker_after(it.key.span().end);
        }
        walk::walk_property_definition(self, it);
    }

    fn visit_method_definition(&mut self, it: &MethodDefinition<'a>) {
        if it.value.body.is_none() {
            // Overload signature or abstract method: only the implementation exists at runtime.
            self.blank_span(it.span);
            return;
        }
        self.blank_modifiers(it.span.start, it.key.span().start);
        walk::walk_method_definition(self, it);
    }

    fn visit_ts_index_signature(&mut self, it: &TSIndexSignature<'a>) {
        self.blank_span(it.span);
    }
}

impl Eraser<'_> {
    /// Blanks the comma that follows a removed `this` parameter, if any.
    fn blank_marker_comma(&mut self, after: u32) {
        let rest = &self.source[after as usize..];
        let skipped = rest.len() - rest.trim_start().len();
        let at = after as usize + skipped;
        if self.bytes.get(at) == Some(&b',') {
            self.blank(at, at + 1);
        }
    }
}
